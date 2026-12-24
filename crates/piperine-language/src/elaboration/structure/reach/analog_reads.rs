//! `inst.analog.name` (part III §8.2.8, part IV §11 rule 6): a parent's read of a top-level `let` of a child's `analog` block,
//! at the value the child computes.
//!
//! The reader computes it: the part of the child's block the `let` depends on (`analog_slice.rs`) is lowered in the child's reach
//! frame, under the child's params and on the child's nodes, so its partials are the reader's. In the reader's `analog` block it is
//! lowered once for each child, ahead of the block's own statements, and read from the local that holds it; code that stands alone (a
//! `ddt` state, a `ddx` value, an operating-point variable) and every other block read it in place.
//!
//! What the reader cannot compute the child does, and gives it as a potential (`published_lets.rs`).
//!
//! A signal the `let` reads is a node of the child, and a derivative through it follows the value the child contributes to it (§14.2.3),
//! which the reader computes again where a `ddx` asks for it (`signal_copies.rs`).

use std::collections::BTreeSet;
use std::rc::Rc;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::StructureLowering;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, CallClass, DeclarationId, DeclarationKind, LanguageItem, PomResolution, ProbeRole};
use crate::refusal::forms::ValueForm;
use crate::types::{Builtin, Callee};

use super::analog_slice::AnalogSlice;

/// What a value reads that the instance it belongs to alone computes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) enum InstanceForm {
    /// The flow of a branch or an `inflow()`: in the reader, the flow of a branch of its own.
    Flow,
    /// A module it places.
    Module,
    /// A noise source or an `ac_stim` it places.
    Source,
}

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
        if self.state.structure.nested_demands.publishes(site.binding) {
            // under these generic arguments a part may be no `f64`
            if self.published_type(frame, site.binding).is_none() {
                return self.publish_analog_let(scope, frame, site, origin);
            }
            return self.read_published_let(scope, frame, site.binding, &ty, &origin);
        }
        let design = self.state.design;
        let slice = self.state.structure.blocks.slice_of_let(design, site.block, site.binding);
        if !self.instance_forms(&slice).is_empty() || self.is_made_from_a_run_param(frame, site.binding) {
            return self.publish_analog_let(scope, frame, site, origin);
        }
        if !scope.analog.in_analog_block {
            return self.read_analog_let_in_place(scope, frame, site, slice, ty, origin);
        }
        if !scope.analog.reached_lets.contains_key(&(frame, site.binding)) {
            self.hold_analog_lets(scope, frame, site)?;
            if self.state.structure.nested_demands.has_wanted() && !scope.analog.reached_lets.contains_key(&(frame, site.binding)) {
                return self.publish_analog_let(scope, frame, site, origin);
            }
        }
        let held = scope.analog.reached_lets.get(&(frame, site.binding)).copied();
        let held = held.map(|local| self.emit(Expression::Local(local), scope.values.locals[local as usize].value_type.clone(), origin));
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
        let wanted = self.analog_lets_read_of(site.block, site.binding);
        let design = self.state.design;
        let slice = self.state.structure.blocks.slice(design, site.block, &wanted);
        let entry = self.enter_frame(scope, frame);
        let mut child = self.child_block_scope(scope, frame, site.block);
        child.lend_block_tables(scope);
        std::mem::swap(&mut child.analog.reached_lets, &mut scope.analog.reached_lets);
        child.analog.slice = Some(slice);
        child.analog.in_analog_block = true;
        child.values.named.open_root(child.values.locals.len());
        let sources = self.state.digital.structure.noise_sources.len();
        let lowered = self.values().lower_statements(&mut child, &statements);
        let mut bound = child.values.named.close();
        let added_source = self.state.digital.structure.noise_sources.len() != sources;
        child.lend_block_tables(scope);
        std::mem::swap(&mut child.analog.reached_lets, &mut scope.analog.reached_lets);
        self.leave_frame(scope, entry);
        if added_source {
            // a source behind a call a trait dispatches, met only as it is lowered
            self.publish_analog_let(scope, frame, site, self.expression_origin(site.expression))?;
            return Some(());
        }
        let (mut lowered, value) = lowered?;
        // a trailing expression without `;` is a statement like any other, as in the block itself
        if let Some(value) = value {
            lowered.push(self.statement(piperine_ir::Statement::Expression(value)));
        }
        scope.analog.prelude.append(&mut child.analog.prelude);
        // the body `let`s the part reads stand ahead of it (`bound_lets.rs`)
        bound.append(&mut lowered);
        scope.analog.prelude.append(&mut bound);
        for binding in wanted {
            if let Some(local) = child.values.local_index.get(&binding) {
                scope.analog.reached_lets.insert((frame, binding), *local);
            }
        }
        Some(())
    }

    /// The read of the `let` outside every `analog` block: the statements it needs are lowered there, over the locals of the code
    /// that reads it, and give the local that holds it. In the argument of an event, which binds no local, each `let` stands for its
    /// source.
    fn read_analog_let_in_place(&mut self, scope: &mut ElaboratorScope, frame: usize, site: AnalogLetSite, slice: Rc<AnalogSlice>, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(site.block).kind else { return None };
        let statements = behavior.body.clone();
        let entry = self.enter_frame(scope, frame);
        let mut child = self.child_block_scope(scope, frame, site.block);
        child.analog.slice = Some(slice);
        (child.digital.no_locals, child.values.inline_lets) = (scope.values.inline_lets, scope.values.inline_lets);
        child.values.locals = std::mem::take(&mut scope.values.locals);
        let before = child.values.locals.len();
        let lowered = self.values().lower_statements(&mut child, &statements);
        let bound = child.values.locals.len() > before;
        scope.values.locals = std::mem::take(&mut child.values.locals);
        let read = match lowered {
            Some(_) if scope.values.inline_lets && !bound => self.values().lower_binding_path(&mut child, site.binding, site.expression, ty, origin),
            // the code that reads binds no local: the child computes the value
            Some(_) if scope.values.inline_lets => {
                self.leave_frame(scope, entry);
                return self.publish_analog_let(scope, frame, site, origin);
            }
            Some((statements, _)) => child.values.local_index.get(&site.binding).copied().map(|local| {
                let held = self.emit(Expression::Local(local), scope.values.locals[local as usize].value_type.clone(), origin);
                self.values().after_statements(statements, held)
            }),
            None => None,
        };
        self.leave_frame(scope, entry);
        read
    }

    /// The signals `expressions` name, themselves or through the body `let`s they read.
    pub(super) fn signals_read_by(&self, expressions: &[BodyExpressionId]) -> BTreeSet<DeclarationId> {
        let design = self.state.design;
        let (mut found, mut followed) = (BTreeSet::new(), BTreeSet::new());
        let mut pending = expressions.to_vec();
        while let Some(root) = pending.pop() {
            let mut inside = Vec::new();
            BodyWalk::new(design).descendants_depth_first(root, &mut inside);
            for expression in inside {
                let BodyExpressionKind::Path(path) = &design.expression_node(expression).kind else { continue };
                let Some(PomResolution::Declaration(named)) = design.path_node(*path).segments.last().map(|segment| segment.resolution) else { continue };
                match &design.declaration_data(named).kind {
                    DeclarationKind::Signal(_) => {
                        found.insert(named);
                    }
                    DeclarationKind::Binding(_) if followed.insert(named) => pending.extend(self.body_let_source(named)),
                    _ => {}
                }
            }
        }
        found
    }

    /// A scope for the statements of the `analog` block `block` of the module of the frame `frame`: its params and keys, no name
    /// of the reader but its params (for a placement value read back in its frame), and in a frame of the body what its function values
    /// captured.
    pub(super) fn child_block_scope(&mut self, scope: &ElaboratorScope, frame: usize, block: DeclarationId) -> ElaboratorScope {
        let mut child = ElaboratorScope::new(self.state.design.declaration_data(block).file);
        child.values.frame = frame;
        child.values.keys = self.frame_bindings(frame);
        // a value the placement gives over a param of the reader is read in place, in the reader's frame
        child.values.params = scope.values.params.clone();
        child.values.unrolled = self.state.structure.frames[frame].unrolled.clone();
        child.digital.ordinals = self.state.structure.frames[frame].ordinals.clone();
        child.values.position = crate::types::PositionRow::numbered(23);
        child.analog.in_analog_code = true;
        if !self.state.structure.frames[frame].is_reached() {
            child.values.environment = scope.values.environment.clone();
            child.values.callables = scope.values.callables.clone();
            child.values.callable_environments = scope.values.callable_environments.clone();
        }
        child
    }

    /// Every `let` of the block `block` that some field read of the design names and that a reader can compute, `requested` among
    /// them.
    fn analog_lets_read_of(&mut self, block: DeclarationId, requested: DeclarationId) -> BTreeSet<DeclarationId> {
        let design = self.state.design;
        let mut wanted = BTreeSet::from([requested]);
        for binding in self.state.structure.blocks.lets_read_by_parents(design, block) {
            let slice = self.state.structure.blocks.slice_of_let(design, block, binding);
            if !self.state.structure.nested_demands.publishes(binding) && self.instance_forms(&slice).is_empty() {
                wanted.insert(binding);
            }
        }
        wanted
    }

    /// What `slice` reads that a reader cannot compute: a branch flow is the reader's own branch there, and a module, a noise
    /// source or an `ac_stim` would be placed a second time. The body `let`s the slice reads and the functions it calls are
    /// walked too; a `bound_step` a function reaches is not repeated, the child's own block places it.
    pub(super) fn instance_forms(&mut self, slice: &AnalogSlice) -> BTreeSet<InstanceForm> {
        let mut found = BTreeSet::new();
        let mut pending: Vec<BodyExpressionId> = slice.kept_expressions().to_vec();
        let mut walked = BTreeSet::new();
        while let Some(root) = pending.pop() {
            // a stimulus behind a call a trait dispatches, which the walk below has no body of
            if self.expression_reach(root).holds_stimulus {
                found.insert(InstanceForm::Source);
            }
            let mut inside = Vec::new();
            BodyWalk::new(self.state.design).descendants_depth_first(root, &mut inside);
            for expression in inside {
                if self.state.types.builtin(expression) == Some(Builtin::Inflow) {
                    found.insert(InstanceForm::Flow);
                }
                match self.state.types.callee(expression) {
                    Some(Callee::Module(_)) => {
                        found.insert(InstanceForm::Module);
                    }
                    Some(Callee::Core(LanguageItem::Noise | LanguageItem::AcStim)) => {
                        found.insert(InstanceForm::Source);
                    }
                    Some(Callee::Function(function) | Callee::Method(function) | Callee::Bound { item: function }) => self.walk_function(function, &mut walked, &mut pending),
                    _ => {}
                }
                match &self.state.design.expression_node(expression).kind {
                    BodyExpressionKind::Call { callee, class, .. } if !matches!(class, CallClass::Instance { .. }) => {
                        if self.names_flow_probe(*callee) {
                            found.insert(InstanceForm::Flow);
                        }
                    }
                    BodyExpressionKind::Path(path) => {
                        let Some(PomResolution::Declaration(binding)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { continue };
                        self.walk_function(binding, &mut walked, &mut pending);
                        if let Some(value) = self.body_let_source(binding).filter(|_| !self.is_placement_binding(binding))
                            && walked.insert(binding)
                        {
                            pending.push(value);
                        }
                    }
                    _ => {}
                }
            }
        }
        found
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
}
