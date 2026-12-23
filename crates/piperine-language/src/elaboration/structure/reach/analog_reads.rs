//! `inst.analog.name` (part III §8.2.8, part IV §11 rule 6): a parent's read of a top-level `let` of a child's `analog` block,
//! at the value the child computes.
//!
//! The reader computes it: the part of the child's block the `let` depends on (`analog_slice.rs`) is lowered in the child's reach
//! frame, under the child's params and on the child's nodes, so its partials are the reader's. In the reader's `analog` block it is
//! lowered once for each child, ahead of the block's own statements, and read from the local that holds it; code that stands alone (a
//! `ddt` state, a `ddx` value, an operating-point variable) and every other block read it in place.

use std::collections::BTreeSet;
use std::rc::Rc;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::value::bound_lets::NamedValues;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::StructureLowering;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, CallClass, DeclarationId, DeclarationKind, LanguageItem, PomResolution, ProbeRole};
use crate::refusal::forms::{AnalogForm, ValueForm};
use crate::types::{Builtin, Callee};

use super::analog_slice::AnalogSlice;

/// The `analog` `let` a field read names.
#[derive(Debug, Clone, Copy)]
pub(in crate::elaboration) struct AnalogLetSite {
    /// The field read, in the reader's code.
    pub(in crate::elaboration) expression: BodyExpressionId,
    /// The `analog` block of the child that binds the `let`.
    pub(in crate::elaboration) block: DeclarationId,
    /// The binding of the `let`.
    pub(in crate::elaboration) binding: DeclarationId,
}

impl StructureLowering<'_, '_, '_> {
    /// The value of the `analog` `let` `site` of the child whose frame is `frame`.
    pub(in crate::elaboration) fn lower_analog_let(&mut self, scope: &mut ElaboratorScope, frame: usize, site: AnalogLetSite, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(site.block).kind else { return None };
        let statements = behavior.body.clone();
        let slice = Rc::new(AnalogSlice::of(self.state.design, &statements, &BTreeSet::from([site.binding])));
        if let Some(form) = self.unreadable_form(&slice) {
            self.refuse_analog_let(scope, site, form);
            return None;
        }
        if !scope.analog.in_analog_block || scope.reads_lets_as_values() {
            return self.read_analog_let_in_place(scope, frame, site, slice, ty, origin);
        }
        if let Some(value) = scope.analog.reached_lets.get(&(frame, site.binding)) {
            return Some(*value);
        }
        self.hold_analog_lets(scope, frame, site)?;
        let held = scope.analog.reached_lets.get(&(frame, site.binding)).copied();
        if held.is_none() {
            let span = self.state.design.expression_node(site.expression).span;
            self.refuse(scope.values.file, span, ValueForm::NameWithNoValueHere);
        }
        held
    }

    /// Lowers, ahead of the reader's `analog` block, the part of the child's block that computes every `let` of it the design
    /// reads, `site`'s among them, and records the local each is held in: one computation for each child, however many of its
    /// `let`s are read.
    fn hold_analog_lets(&mut self, scope: &mut ElaboratorScope, frame: usize, site: AnalogLetSite) -> Option<()> {
        let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(site.block).kind else { return None };
        let statements = behavior.body.clone();
        let wanted = self.analog_lets_read_of(site.block, &statements, site.binding);
        let slice = Rc::new(AnalogSlice::of(self.state.design, &statements, &wanted));
        let entry = self.enter_frame(scope, frame);
        let mut child = self.child_block_scope(scope, frame, site.block);
        child.values.locals = std::mem::take(&mut scope.values.locals);
        std::mem::swap(&mut child.analog.limits, &mut scope.analog.limits);
        std::mem::swap(&mut child.analog.stimuli, &mut scope.analog.stimuli);
        std::mem::swap(&mut child.analog.branches, &mut scope.analog.branches);
        std::mem::swap(&mut child.analog.reached_lets, &mut scope.analog.reached_lets);
        child.analog.slice = Some(slice);
        child.analog.in_analog_block = true;
        child.values.named = NamedValues::of_function(self.values().count_named_reads(&statements));
        let sources = self.state.digital.structure.noise_sources.len();
        let lowered = self.values().lower_statements(&mut child, &statements);
        let added_source = self.state.digital.structure.noise_sources.len() != sources;
        scope.values.locals = std::mem::take(&mut child.values.locals);
        std::mem::swap(&mut child.analog.limits, &mut scope.analog.limits);
        std::mem::swap(&mut child.analog.stimuli, &mut scope.analog.stimuli);
        std::mem::swap(&mut child.analog.branches, &mut scope.analog.branches);
        std::mem::swap(&mut child.analog.reached_lets, &mut scope.analog.reached_lets);
        self.leave_frame(scope, entry);
        if added_source {
            self.refuse_analog_let(scope, site, AnalogForm::AnalogLetPlacingModuleOrSource);
            return None;
        }
        let (mut lowered, value) = lowered?;
        // a trailing expression without `;` is a statement like any other, as in the block itself
        if let Some(value) = value {
            lowered.push(self.statement(piperine_ir::Statement::Expression(value)));
        }
        scope.analog.prelude.append(&mut child.analog.prelude);
        scope.analog.prelude.append(&mut lowered);
        for binding in wanted {
            if let Some(value) = self.held_value(&scope.values.locals, &child, binding) {
                scope.analog.reached_lets.insert((frame, binding), value);
            }
        }
        Some(())
    }

    /// The read of `binding` from the locals `child` bound it to: the local, or the `Option` its flag and payload make.
    fn held_value(&mut self, locals: &[piperine_ir::Local], child: &ElaboratorScope, binding: DeclarationId) -> Option<LoweredExpr> {
        let origin = self.state.locator.declaration(binding);
        if let Some((is, payload)) = child.values.options.get(&binding).copied() {
            let payload_type = locals.get(payload as usize)?.value_type.clone();
            let flag = self.emit(Expression::Local(is), ValueType::Bool, origin.clone());
            let payload = self.emit(Expression::Local(payload), payload_type.clone(), origin.clone());
            return Some(self.emit(Expression::OptionPack { is: flag, value: payload }, ValueType::Option(Box::new(payload_type)), origin));
        }
        let local = *child.values.local_index.get(&binding)?;
        let value_type = locals.get(local as usize)?.value_type.clone();
        Some(self.emit(Expression::Local(local), value_type, origin))
    }

    /// The read of the `let` in code with no local of its own: the statements it needs are lowered there, each `let` standing for
    /// its source.
    fn read_analog_let_in_place(&mut self, scope: &mut ElaboratorScope, frame: usize, site: AnalogLetSite, slice: Rc<AnalogSlice>, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(site.block).kind else { return None };
        let statements = behavior.body.clone();
        let entry = self.enter_frame(scope, frame);
        let mut child = self.child_block_scope(scope, frame, site.block);
        child.digital.no_locals = true;
        child.values.inline_lets = true;
        child.analog.slice = Some(slice);
        let lowered = self.values().lower_statements(&mut child, &statements);
        // the statements lowered bind no local, so they hold nothing: the value of the `let` is read from its source
        let read = match lowered {
            Some(_) if child.values.locals.is_empty() => self.values().lower_binding_path(&mut child, site.binding, site.expression, ty, origin),
            Some(_) => {
                self.refuse_analog_let(scope, site, AnalogForm::AnalogLetBindingLocalReadAlone);
                None
            }
            None => None,
        };
        self.leave_frame(scope, entry);
        read
    }

    /// A scope for the statements of the child's `analog` block `block`, in its frame `frame`: the child's params and keys, no name
    /// of the reader but its params (for a placement value read back in its frame), and how the reader's code is read (at a solution, differentiated).
    fn child_block_scope(&mut self, scope: &ElaboratorScope, frame: usize, block: DeclarationId) -> ElaboratorScope {
        let mut child = ElaboratorScope::new(self.state.design.declaration_data(block).file);
        child.values.frame = frame;
        child.values.keys = self.frame_bindings(frame);
        // a value the placement gives over a param of the reader is read in place, in the reader's frame
        child.values.params = scope.values.params.clone();
        child.values.unrolled = self.state.structure.frames[frame].unrolled.clone();
        child.digital.ordinals = self.state.structure.frames[frame].ordinals.clone();
        child.values.position = crate::types::PositionRow::numbered(23);
        child.analog.in_analog_code = true;
        child.analog.at_solution = scope.analog.at_solution;
        child.analog.value_input = scope.analog.value_input;
        child.analog.differentiated = scope.analog.differentiated;
        child.analog.symbolic_calls = scope.analog.symbolic_calls;
        child.analog.observed = scope.analog.observed;
        child
    }

    /// Every `let` of the block `block` that some field read of the design names and that a reader can compute, `requested` among
    /// them.
    fn analog_lets_read_of(&mut self, block: DeclarationId, statements: &[crate::pom::BodyStatementId], requested: DeclarationId) -> BTreeSet<DeclarationId> {
        let design = self.state.design;
        let read: BTreeSet<DeclarationId> = (0..design.expression_count())
            .filter_map(|index| design.analog_let_read(BodyExpressionId(index as u32)))
            .map(|read| read.binding)
            .filter(|binding| design.analog_let_block(*binding) == Some(block))
            .collect();
        let mut wanted = BTreeSet::from([requested]);
        for binding in read {
            let slice = AnalogSlice::of(design, statements, &BTreeSet::from([binding]));
            if self.unreadable_form(&slice).is_none() {
                wanted.insert(binding);
            }
        }
        wanted
    }

    /// Why a reader cannot compute what `slice` computes: a branch flow is the reader's own branch there, and a module, a noise
    /// source or an `ac_stim` would be placed a second time. The body `let`s the slice reads and the functions it calls are
    /// walked too; a `bound_step` a function reaches is not repeated, the child's own block places it.
    fn unreadable_form(&mut self, slice: &AnalogSlice) -> Option<AnalogForm> {
        let mut pending: Vec<BodyExpressionId> = slice.kept_expressions().to_vec();
        let mut walked = BTreeSet::new();
        while let Some(root) = pending.pop() {
            // a stimulus behind a call a trait dispatches, which the walk below has no body of
            if self.expression_reach(root).holds_stimulus {
                return Some(AnalogForm::AnalogLetPlacingModuleOrSource);
            }
            let mut inside = Vec::new();
            BodyWalk::new(self.state.design).descendants_depth_first(root, &mut inside);
            for expression in inside {
                if self.state.types.builtin(expression) == Some(Builtin::Inflow) {
                    return Some(AnalogForm::AnalogLetReadingBranchFlow);
                }
                match self.state.types.callee(expression) {
                    Some(Callee::Module(_) | Callee::Core(LanguageItem::Noise | LanguageItem::AcStim)) => return Some(AnalogForm::AnalogLetPlacingModuleOrSource),
                    Some(Callee::Function(function) | Callee::Method(function) | Callee::Bound { item: function }) => self.walk_function(function, &mut walked, &mut pending),
                    _ => {}
                }
                match &self.state.design.expression_node(expression).kind {
                    BodyExpressionKind::Call { callee, class, .. } if !matches!(class, CallClass::Instance { .. }) => {
                        if self.names_flow_probe(*callee) {
                            return Some(AnalogForm::AnalogLetReadingBranchFlow);
                        }
                    }
                    BodyExpressionKind::Path(path) => {
                        let Some(PomResolution::Declaration(binding)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { continue };
                        self.walk_function(binding, &mut walked, &mut pending);
                        if let Some(value) = self.body_let_value(binding).filter(|_| !self.is_placement_binding(binding))
                            && walked.insert(binding)
                        {
                            pending.push(value);
                        }
                    }
                    _ => {}
                }
            }
        }
        None
    }

    /// Adds to `pending`, once, the expressions of the body of `declaration` when it is a function.
    fn walk_function(&self, declaration: DeclarationId, walked: &mut BTreeSet<DeclarationId>, pending: &mut Vec<BodyExpressionId>) {
        if let DeclarationKind::Fn(function) = &self.state.design.declaration_data(declaration).kind
            && let Some(body) = &function.body
            && walked.insert(declaration)
        {
            pending.extend(self.body_expressions(body));
        }
    }

    /// Whether `callee` is the path of a probe of a flow (`i`, `flow`, or a probe written over them).
    fn names_flow_probe(&self, callee: BodyExpressionId) -> bool {
        match &self.state.design.expression_node(callee).kind {
            BodyExpressionKind::Path(path) => self.state.design.path_node(*path).segments.last().is_some_and(|segment| self.state.design.probe_role(segment.resolution) == Some(ProbeRole::Flow)),
            _ => false,
        }
    }

    /// Refuses the read `site` as `form`, naming the `let`.
    fn refuse_analog_let(&mut self, scope: &ElaboratorScope, site: AnalogLetSite, form: AnalogForm) {
        let span = self.state.design.expression_node(site.expression).span;
        let name = self.state.design.declaration_data(site.binding).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        self.refuse_with(scope.values.file, span, form, [name]);
    }
}
