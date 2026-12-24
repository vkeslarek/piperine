//! `inst.name` (part III §8.2.8): what a body reads of a `pub` item of one of its children.
//!
//! A child that is no operator has a body of its own, so the parent names the child's
//! item through a *reach frame*: a [`Frame`] of the child's module whose names resolve to items
//! of the parent body that stand for the child's own (§8.2.25: a `pub let` is evaluated in the
//! reader's context, so its names are read through that frame).
//!
//! * A reached node is a node of the parent's body (`NodeRole::Reached`), a reached carrier a
//!   carrier of it (`CarrierRole::Reached`), an array of either the same array (§8.2.23: `c.q[1]`); each is listed in
//!   `BodyData::reaches` under the name the child's body gives it (`slots.rs`) and bound by placement to the child instance's
//!   own once the child is placed (`placement.rs`).
//! * A `pub` param reads the value the placement gives it: the param is a key param
//!   (`structural.rs`), so the body variant fixes it, and the frame holds that constant.
//! * A `pub let` is lowered in the reach frame, and so is the result of an operator the child places: the operator is the child's,
//!   with the state it has there, never a second one of the reader's.
//!
//! An operator (a module with a result) is lowered in the body that places it: its frame already holds
//! the body's own nodes and carriers, and is used as it is. A child the operator places is a child of the same body, named under
//! the operator (`x.r1`), and is reached through the operator's frame.

use std::collections::BTreeSet;

use crate::elaboration::structure::StructureLowering;
use piperine_ir::{BodyNode, Carrier, CarrierRole, ExpressionId as LoweredExpr, NodeRole, IrOrigin, Terminal, ValueType};

use crate::elaboration::structure::body::NodePlan;
use crate::elaboration::constants::Bindings;
use crate::elaboration::digital::carriers::CarrierFrame;
use crate::elaboration::structure::hoist::PlacementKey;
use crate::elaboration::digital::element_commits::PlaceTarget;
use crate::elaboration::elaborator::ElaboratorScope;
use super::placement_params::{PlacementParams, PlacementSite};
use super::demands::ReachedKind;
use super::slots::ReachedSlot;
use crate::elaboration::structure::generation::Iteration;
use crate::msl::{Diagnostic, Span};
use super::analog_reads::AnalogLetSite;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution};
use crate::types::{Callee, CheckedType};

impl StructureLowering<'_, '_, '_> {
    /// The node a field read `c.mid` names, as a terminal of the body.
    pub(in crate::elaboration) fn reached_terminal(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Terminal> {
        let (frame, item) = self.reached_item(scope, expr)?;
        let terminal = self.frame_node(frame, item);
        if terminal.is_none() {
            let span = self.state.design.expression_node(expr).span;
            // an item of a child placed through a template is known here only (`Cell` of `cell: C`)
            let module = self.state.structure.frames[frame].module;
            let name = |decl: DeclarationId| self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |name| name.text.clone());
            let message = format!("mismatched types: the item `{}` of module `{}` is no node, and a node is wanted here (§8.4.8)", name(item), name(module));
            self.report(scope.values.file, Diagnostic::new("E0180", message, span, "not a node"));
        }
        terminal
    }

    /// The carrier a field read `c.state` names, as a carrier of the body.
    pub(in crate::elaboration) fn reached_carrier(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<u32> {
        let (frame, item) = self.reached_item(scope, expr)?;
        let span = self.state.design.expression_node(expr).span;
        let carrier = self.frame_carrier(frame, item)?;
        self.digital().whole_array(frame, item, scope.values.file, span).map(|()| carrier)
    }

    /// A field read `c.x` as a value: the carrier, the param or the `let` of the child it names.
    pub(in crate::elaboration) fn lower_field(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        let (frame, item) = self.reached_item(scope, expr)?;
        let substitution = self.state.structure.frames[frame].substitution.clone();
        self.read_has_its_type(scope, expr, self.state.structure.frames[frame].module, item, &substitution)?;
        match self.state.design.declaration_data(item).kind.clone() {
            DeclarationKind::Param(_) => match self.state.structure.frames[frame].params.get(&item).copied() {
                Some(value) => Some(self.values().constant_expression(value, ty, origin)),
                // a param whose given value does not fold is read in place (`reach/placement_params.rs`)
                None if self.state.structure.frames[frame].deferred_params.contains_key(&item) => self.in_child(scope, frame, |this, scope| this.lower_deferred_param(scope, item)),
                None => {
                    self.report_unbound_param(scope, frame, item, span);
                    None
                }
            },
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) if self.reached_kind(item) == Some(ReachedKind::Node) => {
                self.broken_invariant(scope.values.file, span, "a node of a child read as a value reached lowering");
                None
            }
            // the child reads its own carrier or operand by the same rule (`lower_carrier_path`)
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => self.in_child(scope, frame, |this, scope| this.values().lower_carrier_path(scope, item, expr, ty, origin)),
            DeclarationKind::Binding(_) if let Some(block) = self.state.design.analog_let_block(item) => self.lower_analog_let(scope, frame, AnalogLetSite { expression: expr, block, binding: item }, ty, origin),
            _ => {
                let written = self.state.design.declaration_data(item).parent;
                let generated = written.is_some_and(|written| self.generation_of_frame(frame).of(written).is_some());
                self.in_child(scope, frame, |this, scope| match (generated, this.body_let_value(item)) {
                    // a `let` written in generation is the array of its values (§8.2.23)
                    (true, _) => this.lower_generated_let(scope, expr, item, ty, origin),
                    (false, value) => this.read_body_let(scope, (item, 0), (&ty, &origin), |this, scope| match value {
                        Some(value) => this.lower_body_let(scope, value),
                        None => this.values().lower_body_binding(scope, item, origin.clone()),
                    }),
                })
            }
        }
    }

    /// `read`, over the names of the placed child whose frame is `frame`: the loops around the reader are none of the child's.
    pub(in crate::elaboration) fn in_child<T>(&mut self, scope: &mut ElaboratorScope, frame: usize, read: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<T>) -> Option<T> {
        let entry = self.enter_frame(scope, frame);
        let ordinals = std::mem::take(&mut scope.digital.ordinals);
        let read = read(self, scope);
        scope.digital.ordinals = ordinals;
        self.leave_frame(scope, entry);
        read
    }

    /// `E0319` for a read of the param `param` of the placed child whose frame is `frame`, which its placement leaves unbound.
    pub(in crate::elaboration) fn report_unbound_param(&mut self, scope: &ElaboratorScope, frame: usize, param: DeclarationId, span: Span) {
        let name = self.state.design.declaration_data(param).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let instance = self.state.structure.frames[frame].prefix.trim_end_matches('.').to_string();
        self.report(scope.values.file, Diagnostic::new("E0319", format!("`{instance}` leaves the required param `{name}` unbound"), span, "required param not bound"));
    }

    /// A read through a template (`c0.cs`, §8.4.8) was given its type by its context (`Types::template_item`): the concrete item
    /// `item` of `module`, its type under `substitution`, has it, or the read is `E0180` naming both, an error of this
    /// instantiation (§3 rule 9).
    pub(in crate::elaboration) fn read_has_its_type(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId, module: DeclarationId, item: DeclarationId, substitution: &crate::types::Substitution) -> Option<()> {
        let Some(wanted) = self.state.types.template_item(expr).cloned() else { return Some(()) };
        let declared = match &self.state.design.declaration_data(item).kind {
            DeclarationKind::Param(param) => self.typed_written(param.value_type),
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => match self.state.types.carrier(item) {
                Some(crate::types::CheckedType::Carrier { value, .. }) => Some((**value).clone()),
                _ => None,
            },
            _ => self.typed_local(item),
        };
        let found = declared.map(|ty| substitution.apply(&ty));
        if found.as_ref() == Some(&wanted) {
            return Some(());
        }
        let name = self.state.design.declaration_data(item).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let module_name = self.state.design.declaration_data(module).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let found_name = found.map_or_else(|| "a node".to_string(), |ty| format!("`{}`", ty.name(self.state.design)));
        let message = format!("mismatched types: the item `{name}` of module `{module_name}` is {found_name}, and the read wants `{}` (§8.4.8)", wanted.name(self.state.design));
        let span = self.state.design.expression_node(expr).span;
        self.report(scope.values.file, crate::msl::Diagnostic::new("E0180", message, span, "the concrete item has another type"));
        None
    }

    /// The frame of the child a field read `c.x` names and the item `x` of it. `None` after a
    /// diagnostic.
    pub(in crate::elaboration) fn reached_item(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<(usize, DeclarationId)> {
        let (frame, item, elements) = self.reached_place(scope, expr)?;
        // a field of an element of an array of bundles is one element of its leaf: the element forms read it (`elements.rs`)
        if !elements.is_empty() {
            self.internal_error("a field of an element of an array of bundles was read as a whole carrier");
            return None;
        }
        Some((frame, item))
    }

    /// [`reached_item`](Self::reached_item), with the indexes of the element of an array of bundles the read names
    /// (`c.lanes[1].a`): those of the leaf's array.
    pub(in crate::elaboration) fn reached_place(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<(usize, DeclarationId, Vec<BodyExpressionId>)> {
        // a field of a bundle port or signal is the carrier or node its leaf stands for, in this module's own frame (§7 rule 12)
        if let Some(place) = self.bundle_leaf(scope, expr) {
            self.elaborated_item(scope.values.frame, place.declaration, scope.values.file, self.state.design.expression_node(expr).span)?;
            return Some((scope.values.frame, place.declaration, place.elements));
        }
        // a field of a bundle of a placed child is its leaf there
        if let Some((bundle, place)) = self.state.design.child_bundle_place(expr) {
            let (frame, _) = self.reached_item(scope, bundle)?;
            return Some((frame, place.declaration, place.elements));
        }
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Field { expression: receiver, name, resolution: res } = &node.kind else {
            self.internal_error("an item of a child was asked of an expression that is no field access");
            return None;
        };
        // `inst.analog.name` names its instance before the `analog` component
        let component = self.state.design.analog_component_of(*receiver).filter(|_| !matches!(res, PomResolution::Declaration(item) if self.state.design.analog_let_block(*item).is_none()));
        let frame = self.child_frame(scope, component.unwrap_or(*receiver))?;
        let item = match res {
            PomResolution::Declaration(item) => *item,
            _ if component.is_some() => self.analog_let_of(scope, self.state.structure.frames[frame].module, &name.text, node.span)?,
            // a child placed through a callable param (`let c0 = cell(a)`, `cell: C`): the module is the folded template's (§8.4.8)
            _ => self.visible_item_of(scope, self.state.structure.frames[frame].module, &name.text, node.span)?,
        };
        self.is_elaborated(scope.values.file, node.span, frame, item)?;
        self.record_frozen_params(frame, item);
        Some((frame, item, Vec::new()))
    }

    /// `None` after `E0342` when the item `item` of the frame `frame` is written in a generation `if` whose arm the child does not
    /// elaborate (§8.2.24). An element of an array a generation `for` makes is judged where it is named.
    fn is_elaborated(&mut self, file: crate::pom::FileId, span: Span, frame: usize, item: DeclarationId) -> Option<()> {
        let written = match self.state.design.declaration_data(item).kind {
            DeclarationKind::Binding(_) => self.state.design.declaration_data(item).parent?,
            _ => self.state.design.leaf_owner(item).unwrap_or(item),
        };
        if self.generation_of_frame(frame).of(written).is_some_and(Vec::is_empty) && self.state.design.generation_loops(written).is_empty() {
            self.refer_outside_generation(file, span, item, None);
            return None;
        }
        Some(())
    }

    /// Whether `expr` reads an item of a placed child (`c.x`, `b.c0.x`), not a field of a value.
    pub(in crate::elaboration) fn names_child_item(&self, expr: BodyExpressionId) -> bool {
        let BodyExpressionKind::Field { expression: receiver, .. } = &self.state.design.expression_node(self.state.design.inside_parentheses(expr)).kind else { return false };
        if self.state.design.child_bundle_place(expr).is_some() {
            return true;
        }
        let mut at = self.state.design.inside_parentheses(*receiver);
        while let BodyExpressionKind::Index { expression: inner, .. } = &self.state.design.expression_node(at).kind {
            at = self.state.design.inside_parentheses(*inner);
        }
        match &self.state.design.expression_node(at).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                Some(PomResolution::Declaration(binding)) => self.is_placement_binding(binding),
                _ => false,
            },
            BodyExpressionKind::Field { resolution: PomResolution::Declaration(binding), .. } => self.is_placement_binding(*binding),
            BodyExpressionKind::Field { .. } => self.names_child_item(at),
            _ => false,
        }
    }

    /// The frame that holds the names of the child `receiver` is: a name bound by a body `let` to a placement, or an item of a
    /// child that is one, at any depth (`p.mid.c0`, §8.2.8). A hoisted placement has its frame already; any other gets a reach frame,
    /// made the first time it is read.
    fn child_frame(&mut self, scope: &ElaboratorScope, receiver: BodyExpressionId) -> Option<usize> {
        let span = self.state.design.expression_node(receiver).span;
        let mut at = self.state.design.inside_parentheses(receiver);
        let mut indexes = Vec::new();
        while let BodyExpressionKind::Index { expression: expr, index } = self.state.design.expression_node(at).kind.clone() {
            indexes.push(index);
            at = self.state.design.inside_parentheses(expr);
        }
        indexes.reverse();
        let BodyExpressionKind::Field { expression: inner, name, resolution: res } = self.state.design.expression_node(at).kind.clone() else {
            let (binding, key) = self.receiver_placement(scope, receiver)?;
            // a child of the body placed in generation is made as a child of a child is (`frame_of_iteration`): its placement's
            // values read the loop variables of the iteration it names
            let owner = self.state.design.expression_node(key.call).owner;
            let iteration = match self.state.structure.generated.of(owner) {
                Some(iterations) => iterations.get(self.iteration_position(owner, &key.iteration)?).cloned(),
                None => None,
            };
            return self.child_frame_of(scope.values.frame, (binding, key), iteration.as_ref(), (scope.values.file, span));
        };
        let parent = self.child_frame(scope, inner)?;
        let binding = match res {
            PomResolution::Declaration(binding) => binding,
            _ => self.visible_item_of(scope, self.state.structure.frames[parent].module, &name.text, span)?,
        };
        self.nested_child_frame(scope, parent, binding, &indexes, span)
    }

    /// The frame of the placement `key`, bound by `binding` in the module of the frame `frame`, read at `(file, span)`. A placement in
    /// an arm a `const` condition does not take places nothing (`choices.rs`): `E0342`. `None` after a diagnostic.
    fn child_frame_of(&mut self, frame: usize, (binding, key): (DeclarationId, PlacementKey), iteration: Option<&Iteration>, (file, span): (crate::pom::FileId, Span)) -> Option<usize> {
        let mut bindings = self.frame_bindings(frame);
        if let Some(iteration) = iteration {
            self.bind_iteration(&mut bindings, iteration);
        }
        let module = self.state.structure.frames[frame].module;
        if self.reduced_choices(module, &bindings).pruned.contains(&key.call) {
            self.refer_outside_generation(file, span, binding, None);
            return None;
        }
        self.frame_of_iteration(frame, key.call, iteration)
    }

    /// `E0161` for an item read of `written` indexes of the array of instances `binding` is, which has one level for each generation
    /// `for` around the placement (§8.2.23): an array of instances has no item of its own, and an instance is no array.
    fn refer_to_instances(&mut self, file: crate::pom::FileId, span: Span, binding: DeclarationId, (written, loops): (usize, usize)) {
        let name = self.state.design.declaration_data(binding).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let message = format!("no item is read of `{name}` at {written} indexes: it is an array of instances of {loops} levels, and an item is one instance's (§8.2.23)");
        self.report(file, Diagnostic::new("E0161", message, span, "no such item"));
    }

    /// `E0161` for an item read of an expression that is no name a module-body `let` binds to a placement (§8.2.8).
    fn refer_to_unnamed_instance(&mut self, file: crate::pom::FileId, span: Span) {
        let message = "an item of an instance is read through the name a `let` of the module body binds to its placement (§8.2.8)".to_string();
        self.report(file, Diagnostic::new("E0161", message, span, "no such item"));
    }

    /// The reach frame of the placement the `let` binding `binding` of the module of the reach frame `parent` is, the iteration of its
    /// generation named by `indexes` (one for each `for` around it). `None` after a diagnostic.
    fn nested_child_frame(&mut self, scope: &ElaboratorScope, parent: usize, binding: DeclarationId, indexes: &[BodyExpressionId], span: crate::msl::Span) -> Option<usize> {
        let Some(call) = self.body_let_value(binding).map(|value| self.state.design.inside_parentheses(value)) else {
            self.refer_to_unnamed_instance(scope.values.file, span);
            return None;
        };
        let owner = self.state.design.expression_node(call).owner;
        let loops = self.state.design.generation_loops(owner).len();
        if indexes.len() != loops {
            self.refer_to_instances(scope.values.file, span, binding, (indexes.len(), loops));
            return None;
        }
        let ordinals = self.fold_ordinals(scope, indexes)?;
        let file = scope.values.file;
        let written = self.generation_of_frame(parent).of(owner).cloned();
        let Some(iterations) = written else {
            return self.child_frame_of(parent, (binding, PlacementKey { call, iteration: Vec::new() }), None, (file, span));
        };
        if loops == 0 && iterations.is_empty() {
            self.refer_outside_generation(file, span, binding, None);
            return None;
        }
        let held: Vec<Vec<u64>> = iterations.iter().map(|iteration| self.iteration_ordinals(owner, iteration)).collect();
        let Some(at) = held.iter().position(|each| *each == ordinals) else {
            self.refer_outside_generation(scope.values.file, span, binding, Some(Self::outermost_missing_ordinal(&held, &ordinals)));
            return None;
        };
        self.child_frame_of(parent, (binding, PlacementKey { call, iteration: ordinals }), Some(&iterations[at]), (file, span))
    }

    /// The reach frame of the placement `key`, made the first time: a child of the body when the
    /// frame `scope` reads is the body's own (frame 0), else a child of the child that frame is, below it.
    pub(in crate::elaboration) fn placement_frame(&mut self, scope: &ElaboratorScope, key: PlacementKey) -> Option<usize> {
        if let Some(frame) = self.state.structure.frames[scope.values.frame].placements.get(&key) {
            return Some(*frame);
        }
        if let Some(frame) = self.state.structure.reach_frames.get(&(scope.values.frame, key.clone())) {
            return Some(*frame);
        }
        if !self.state.structure.frames[scope.values.frame].is_reached() && self.placed_module(key.call, &self.frame_bindings(scope.values.frame)).is_some_and(|module| self.state.design.declares_result(module)) {
            return self.operator_read_early(scope, key.call);
        }
        if scope.values.frame == 0 {
            return self.make_placement_frame(scope, key);
        }
        // a placement of a reach frame is folded under that frame's params and generic arguments, not the body's (`GBlock<C>` placing
        // `GBank<C>`)
        let (params, substitution) = (self.frame_bindings(scope.values.frame), self.state.structure.frames[scope.values.frame].substitution.clone());
        let outer = (self.state.constants.set_frame_params(params), self.state.constants.set_substitution(substitution));
        let made = self.make_placement_frame(scope, key);
        self.state.constants.set_frame_params(outer.0);
        self.state.constants.set_substitution(outer.1);
        made
    }

    /// The frame of the operator `call`, placed in the frame `scope` reads, asked for before the placements of that frame are lowered
    /// (a definition that reads `x.q`): it is lowered now, over the state of its own placer.
    fn operator_read_early(&mut self, scope: &ElaboratorScope, call: BodyExpressionId) -> Option<usize> {
        let mut within = ElaboratorScope::sub_scope(scope);
        within.values.frame = self.state.structure.generated.frame;
        let entry = self.enter_frame(&mut within, scope.values.frame);
        // the names the patterns of the arms around the placement bind are constants of it (`choices.rs`)
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&within.values.unrolled);
        let names = self.reduced_choices(self.state.structure.frames[scope.values.frame].module, &bindings).names;
        within.values.unrolled = within.values.unrolled.overlaid(&names);
        let frame = self.frame_of(&mut within, call);
        self.leave_frame(&mut within, entry);
        frame
    }

    /// The reach frame [`placement_frame`](Self::placement_frame) makes for the placement `key`, folded under the substitution of the
    /// frame `scope` reads.
    fn make_placement_frame(&mut self, scope: &ElaboratorScope, key: PlacementKey) -> Option<usize> {
        let call = key.call;
        // a frame other than the body's own reads the params its placement bound to it. The body's own module and an operator in it
        // place children of the body; what a child places is a child of a child
        let reached = self.state.structure.frames[scope.values.frame].is_reached();
        let keys = if scope.values.frame == 0 { scope.values.keys.clone() } else { self.frame_bindings(scope.values.frame) };
        let child = if reached { None } else { self.state.structure.child_indices.get(&(scope.values.frame, key.clone())).copied() };
        // a placement of the body that made no child failed, and said why; one of a template that does not fold is refused where the
        // template is
        let module = self.placed_module(call, &keys)?;
        if !reached && child.is_none() {
            return None;
        }
        let name = self.instance_name(self.state.structure.frames[scope.values.frame].module, call, key.iteration.clone());
        let nested = (scope.values.frame != 0).then(|| self.reading_scope(scope, &keys));
        let within = nested.as_ref().unwrap_or(scope);
        let values = self.placement_key_values(within, call, module, self.state.design.expression_node(call).span)?;
        let mut frame = CarrierFrame::root(module);
        frame.parent = Some(scope.values.frame);
        frame.prefix = format!("{}{name}.", self.state.structure.frames[scope.values.frame].prefix);
        frame.child = child;
        frame.connection = Some(call);
        if child.is_none() {
            frame.placement = Some((call, key.iteration.clone()));
        }
        // a host's run param reaches the read where the path of the reader is known (`frozen_params.rs`)
        let host = self.host_path(&frame.prefix);
        // an instance of a generic module reads its names under its own arguments
        if self.is_generic_module(module) {
            let instance = self.placement_instance(within, call, module)?;
            frame.substitution = self.instance_substitution(instance.item, &instance.arguments);
        }
        // every param of the module is the value the placement (or its template) gives, else its default: what a `let` of the
        // child read in the parent's context reads (§8.2.25); one that does not fold is read in place, and what is wrong with the
        // placement is the placement's own diagnostic, not the frame's. A key param is the value that selects the child's body variant
        let folded = self.reach_frame_params(within, call, module, &frame.substitution, host.as_deref())?;
        let from_host = folded.from_host;
        frame.params = folded.values;
        frame.deferred_params = folded.deferred;
        // a value deferred to the caller reads the loop variables and the iteration the placement sits in
        frame.unrolled = within.values.unrolled.clone();
        frame.ordinals = within.digital.ordinals.clone();
        self.hold_key_values(&mut frame, &values, &from_host);
        self.hold_operands(&mut frame, within, call);
        // the result of an operator is read through the operators in it: one that places itself without end is refused here too
        if reached && self.state.design.declares_result(module) {
            self.refuse_endless_recursion(scope.values.frame, &frame, call)?;
        }
        self.state.structure.frames.push(frame);
        let index = self.state.structure.frames.len() - 1;
        self.state.structure.reach_frames.insert((scope.values.frame, key), index);
        // what the `let`s of the child read through its own instances
        self.hold_reached_lengths(index, module);
        Some(index)
    }

    /// Holds in `frame`, the frame of an operator a child places, the expression its placement `call` gives each operand: read in the
    /// frame of the child, as the operator's own frame reads its placer's (`value_inputs.rs`).
    fn hold_operands(&mut self, frame: &mut CarrierFrame, scope: &ElaboratorScope, call: BodyExpressionId) {
        let BodyExpressionKind::Call { arguments, .. } = self.state.design.expression_node(call).kind.clone() else { return };
        let bound = self.placement_slots(call, &arguments);
        let caller = scope.values.keys.overlaid(&scope.values.unrolled);
        let ports: Vec<DeclarationId> = self.state.design.declaration_data(frame.module).children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::Port(_))).collect();
        let operands: Vec<(usize, DeclarationId)> = ports.into_iter().enumerate().filter(|(_, port)| self.is_operand(*port)).collect();
        for (slot, port) in operands {
            let argument = bound.get(slot).copied().flatten();
            frame.inputs.insert(port, argument);
            if let Some(constant) = argument.and_then(|argument| self.state.constants.value(argument, &caller).ok()) {
                frame.params.insert(port, constant);
            }
        }
    }

    /// Holds in `frame` each key param's value as the source gives it (`values`), except one a host's run param bound.
    fn hold_key_values(&self, frame: &mut CarrierFrame, values: &Bindings, from_host: &std::collections::BTreeSet<DeclarationId>) {
        for key in self.state.structure.keys.of(frame.module) {
            if let Some(value) = values.get(*key).filter(|_| !from_host.contains(key)) {
                frame.params.insert(*key, value);
            }
        }
    }

    /// A scope that reads the names of the frame `scope` reads, with its params `keys`: where the arguments of a placement below that
    /// frame are folded.
    fn reading_scope(&self, scope: &ElaboratorScope, keys: &Bindings) -> ElaboratorScope {
        let mut within = ElaboratorScope::new(scope.values.file);
        within.values.frame = scope.values.frame;
        within.values.keys = keys.clone();
        within.values.unrolled = scope.values.unrolled.clone();
        within.digital.ordinals = scope.digital.ordinals.clone();
        within
    }

    /// The params of `module` as the placement `call`, read from `scope`, binds them (`reach/placement_params.rs`), reporting nothing: a
    /// given value folds over the caller's constants (every param of the reading frame that folds, its loop variables) and generic
    /// arguments, a default over the params before it under the instance's own (`substitution`). `None` when the placement is
    /// written through a template that does not fold.
    pub(super) fn reach_frame_params(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, module: DeclarationId, substitution: &crate::types::Substitution, host: Option<&str>) -> Option<PlacementParams> {
        let BodyExpressionKind::Call { class, .. } = self.state.design.expression_node(call).kind.clone() else { return None };
        let Ok(through) = self.template_through(scope, call, &class) else { return None };
        let fields = self.placement_fields(call, module);
        let caller = scope.values.keys.overlaid(&scope.values.unrolled);
        self.hold_wanted_lengths((&fields, &[]), through.as_ref(), substitution, &caller);
        let outer = self.state.constants.set_substitution(substitution.clone());
        let site = PlacementSite { fields: &fields, template: through.as_ref(), caller: &caller, caller_substitution: &outer, host };
        let folded = self.fold_placement_params(module, &site);
        self.state.constants.set_substitution(outer);
        Some(folded)
    }

    /// The nodes of the array of nodes `decl` of the reach frame `frame`, made the first time: one node of the body for each
    /// element, named by the child's path, each bound to the child's own once it is placed. `false` when `decl` is no array
    /// of nodes of a child (a diagnostic was reported when its length does not fold). An array port is the terminals its placement connects.
    pub(in crate::elaboration) fn reach_node_array(&mut self, frame: usize, decl: DeclarationId) -> bool {
        if self.state.structure.frames[frame].node_shapes.contains_key(&decl) {
            return true;
        }
        let Some((child, below)) = self.place_in_child(frame) else { return false };
        let outer = self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone());
        let found = self.state.constants.typed_node_array(decl).map(|array| (self.digital().declared_shape(&array, frame, decl, "nodes"), array));
        self.state.constants.set_substitution(outer);
        let Some((Some(shape), array)) = found else { return false };
        let crate::types::CheckedType::Node(nature) = array.innermost().clone() else { return false };
        let Some(nature) = self.analog().nature(nature) else { return false };
        if let Some(connected) = self.connected_terminals(frame, decl) {
            let outer = self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone());
            let held = connected.and_then(|terminals| self.connect_array_port(frame, decl, terminals));
            self.state.constants.set_substitution(outer);
            return held.is_some();
        }
        let name = self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let prefix = self.state.structure.frames[frame].prefix.clone();
        let first = self.state.digital.structure.nodes.len() as u32;
        let Some(count) = self.digital().node_slots(decl, &shape, first) else { return false };
        self.ask_for_item(frame, decl);
        for flat in 0..count {
            let element = format!("{name}{}", shape.subscripts(u64::from(flat)));
            let origin = self.state.locator.declaration(decl);
            let spec = BodyNode { name: format!("{prefix}{element}"), nature, role: NodeRole::Reached, initial_value: None, origin: origin.clone() };
            let plan = NodePlan { name: format!("{prefix}{element}"), role: NodeRole::Reached, nature, initial_value: None, origin };
            self.state.digital.structure.nodes.push((spec, plan));
            self.state.digital.structure.reaches.push(ReachedSlot { child, kind: ReachedKind::Node, slot: first + flat, name: format!("{below}{element}") });
        }
        self.state.structure.frames[frame].nodes.insert(decl, Terminal::Node(first));
        self.state.structure.frames[frame].node_shapes.insert(decl, shape);
        true
    }

    /// The `let` binding a receiver `c` or `c[k]` names and the placement it reads, with its iteration: inside the loops of
    /// a placement written in generation the name is the iteration's instance, and each index outside them names one by
    /// its ordinal (§8.2.23). `None` after a diagnostic: a receiver that is no such name, an index that does not fold
    /// (`E0188`), an instance the generation never made (`E0342`), or a part of a nested array of instances.
    pub(in crate::elaboration) fn receiver_placement(&mut self, scope: &ElaboratorScope, receiver: BodyExpressionId) -> Option<(DeclarationId, PlacementKey)> {
        let span = self.state.design.expression_node(receiver).span;
        let mut at = self.state.design.inside_parentheses(receiver);
        let mut indexes = Vec::new();
        while let BodyExpressionKind::Index { expression: expr, index } = self.state.design.expression_node(at).kind.clone() {
            indexes.push(index);
            at = self.state.design.inside_parentheses(expr);
        }
        indexes.reverse();
        let Some((binding, call)) = self.placement_bound_to(scope.values.frame, at) else {
            self.refer_to_unnamed_instance(scope.values.file, span);
            return None;
        };
        let mut key = self.placement_key(scope, call);
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        for index in indexes {
            match self.folded_index(index, &bindings).and_then(|ordinal| u64::try_from(ordinal).ok()) {
                Some(ordinal) => key.iteration.push(ordinal),
                None => {
                    let span = self.state.design.expression_node(index).span;
                    self.digital().not_folded(scope, span, "the index of a generated instance");
                    return None;
                }
            }
        }
        let owner = self.state.design.expression_node(call).owner;
        let loops = self.state.design.generation_loops(owner).len();
        // a placement under a generation `if` whose arm was not elaborated is no item
        if self.state.structure.generated.of(owner).is_some_and(Vec::is_empty) && loops == 0 {
            self.refer_outside_generation(scope.values.file, span, binding, None);
            return None;
        }
        if key.iteration.len() != loops {
            self.refer_to_instances(scope.values.file, span, binding, (key.iteration.len(), loops));
            return None;
        }
        if loops > 0 && self.iteration_position(owner, &key.iteration).is_none() {
            let held: Vec<Vec<u64>> = self.state.structure.generated.of(owner).map_or_else(Vec::new, |iterations| iterations.iter().map(|iteration| self.iteration_ordinals(owner, iteration)).collect());
            self.refer_outside_generation(scope.values.file, span, binding, Some(Self::outermost_missing_ordinal(&held, &key.iteration)));
            return None;
        }
        Some((binding, key))
    }

    /// The `let` binding `receiver`, written in the frame `frame`, names and the placement call that is its whole value.
    fn placement_bound_to(&self, frame: usize, receiver: BodyExpressionId) -> Option<(DeclarationId, BodyExpressionId)> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.state.design.inside_parentheses(receiver)).kind else { return None };
        let Some(PomResolution::Declaration(binding)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { return None };
        let value = self.body_let_value(binding)?;
        let call = self.state.design.inside_parentheses(value);
        self.placed_module(call, &self.frame_bindings(frame)).map(|_| (binding, call))
    }

    /// The terminal of the body that the node `decl` of the frame `frame` is: the frame's own, or,
    /// in a reach frame, what the placement connects to a port, and the node of the body that stands for the child's signal (made the
    /// first time).
    pub(in crate::elaboration) fn frame_node(&mut self, frame: usize, decl: DeclarationId) -> Option<Terminal> {
        if let Some(terminal) = self.state.structure.frames.get(frame)?.nodes.get(&decl) {
            return Some(*terminal);
        }
        let data = self.state.design.declaration_data(decl).clone();
        let ty = match &data.kind {
            DeclarationKind::Port(p) => p.value_type,
            DeclarationKind::Signal(s) => s.value_type,
            _ => return None,
        };
        if self.state.types.carrier(decl).is_some() {
            return None;
        }
        let nature = self.nature_declaration_of(ty).and_then(|n| self.analog().nature(n))?;
        if let Some(connected) = self.connected_terminals(frame, decl) {
            let terminal = connected?.first().copied()?;
            self.state.structure.frames[frame].nodes.insert(decl, terminal);
            return Some(terminal);
        }
        let (child, below) = self.place_in_child(frame)?;
        self.ask_for_item(frame, decl);
        let declared = data.name.as_ref().map_or("", |n| n.text.as_str());
        let name = format!("{}{declared}", self.state.structure.frames[frame].prefix);
        let origin = self.state.locator.declaration(decl);
        let spec = BodyNode { name: name.clone(), nature, role: NodeRole::Reached, initial_value: None, origin: origin.clone() };
        let plan = NodePlan { name, role: NodeRole::Reached, nature, initial_value: None, origin };
        self.state.digital.structure.nodes.push((spec, plan));
        let node = self.state.digital.structure.nodes.len() as u32 - 1;
        self.state.digital.structure.reaches.push(ReachedSlot { child, kind: ReachedKind::Node, slot: node, name: format!("{below}{declared}") });
        let terminal = Terminal::Node(node);
        self.state.structure.frames[frame].nodes.insert(decl, terminal);
        Some(terminal)
    }

    /// The carrier of the body that the carrier `decl` of the frame `frame` is: the frame's own,
    /// or, in a reach frame, the carrier of the body that stands for the child's (made the first
    /// time).
    pub(in crate::elaboration) fn frame_carrier(&mut self, frame: usize, decl: DeclarationId) -> Option<u32> {
        if let Some(index) = self.state.structure.frames.get(frame)?.carriers.get(&decl) {
            return Some(*index);
        }
        self.state.types.carrier(decl)?;
        if self.state.types.node_array(decl).is_some() {
            return None;
        }
        let (child, below) = self.place_in_child(frame)?;
        // the child's own types are under its own generic arguments
        let outer = self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone());
        // an array of resolved carriers is no one carrier (`separate_array`)
        let held = if self.digital().is_resolved_array(decl) { None } else { self.digital().reached_carrier_type(frame, decl) };
        self.state.constants.set_substitution(outer);
        let (value_type, count) = held?;
        if count == Some(0) {
            // an array of no carrier is no carrier of the child's body (§1.2.3)
            self.state.structure.frames[frame].empty_arrays.insert(decl);
            return None;
        }
        self.ask_for_item(frame, decl);
        let declared = self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let name = format!("{}{declared}", self.state.structure.frames[frame].prefix);
        let carrier = Carrier { name, value_type, role: CarrierRole::Reached, initial_value: None, origin: self.state.locator.declaration(decl), count };
        let index = self.digital().add_carrier(carrier);
        self.state.digital.structure.reaches.push(ReachedSlot { child, kind: ReachedKind::Carrier, slot: index, name: format!("{below}{declared}") });
        self.state.structure.frames[frame].carriers.insert(decl, index);
        Some(index)
    }

    /// The carrier of the body a drive `c.line = v` or a commit `c.line <- v` of the child's `pub` resolved signal `decl` writes:
    /// the reached carrier of `frame`, made a resolved carrier of the body (`CarrierRole::Resolved`) so the body holds a drive of
    /// the child's net, bound to it once the child is placed (`place.rs`). `None` after a diagnostic.
    pub(in crate::elaboration) fn drivable_reached_carrier(&mut self, frame: usize, decl: DeclarationId) -> Option<u32> {
        let index = self.frame_carrier(frame, decl)?;
        self.make_drivable(frame, index, decl)?;
        Some(index)
    }

    /// Makes the reached carrier `index`, which stands for the child's `pub` resolved signal `decl` or an element of its array, a
    /// resolved carrier of the body, of the nature it has in the instance of the reach frame `frame`. `None` after a diagnostic.
    pub(in crate::elaboration) fn make_drivable(&mut self, frame: usize, index: u32, decl: DeclarationId) -> Option<()> {
        if matches!(self.state.digital.structure.carriers[index as usize].role, CarrierRole::Resolved { .. }) {
            return Some(());
        }
        let outer = self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone());
        let made = self.make_drivable_of_instance(index, decl);
        self.state.constants.set_substitution(outer);
        made
    }

    /// [`make_drivable`](Self::make_drivable) under the generic arguments of the instance that declares `decl`.
    fn make_drivable_of_instance(&mut self, index: u32, decl: DeclarationId) -> Option<()> {
        let data = self.state.design.declaration_data(decl).clone();
        let Some(CheckedType::Carrier { nature, .. }) = self.state.constants.typed_carrier(decl).map(|ty| ty.innermost().clone()) else {
            self.internal_error("a drive of a child's item that is no carrier");
            return None;
        };
        // the drive this reach serves picked the `impl` (§5.2.15): a drive with none is a broken invariant
        let Some(chosen) = self.digital().chosen_resolve_implementation(decl, nature) else {
            self.internal_error("a drive of a reached resolved carrier picked no `impl Resolve`");
            return None;
        };
        let Some(driven) = self.values().value_type(&chosen.driven) else {
            self.broken_invariant(data.file, data.span, "a resolved carrier whose drive type has no value in the IR reached lowering");
            return None;
        };
        self.state.digital.structure.carriers[index as usize].role = CarrierRole::Resolved { driven: Some(driven), port: false };
        self.digital().record_resolved_carrier(index, decl, nature);
        Some(())
    }

    /// The place `place` when it is `inst.name`, a resolved carrier of a placed child, lowered as a target of a drive: `None`
    /// when it is any other place, `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn reached_place_target(&mut self, scope: &ElaboratorScope, place: BodyExpressionId) -> Option<Option<PlaceTarget>> {
        let node = self.state.design.expression_node(self.state.design.inside_parentheses(place)).clone();
        let BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } = &node.kind else { return None };
        if !matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) || self.state.types.carrier(*item).is_none() {
            return None;
        }
        // an array of resolved carriers of the child is written element by element (`separate_elements.rs`)
        if self.state.types.carrier_array(*item).is_some() {
            return None;
        }
        let target = self.reached_item(scope, self.state.design.inside_parentheses(place)).and_then(|(frame, item)| {
            let carrier = self.drivable_reached_carrier(frame, item)?;
            let CarrierRole::Resolved { driven: Some(_), .. } = self.state.digital.structure.carriers[carrier as usize].role.clone() else { return None };
            Some(PlaceTarget::of_carrier(carrier))
        });
        Some(target)
    }

    /// The params of other modules that a field read `c.e` of a `pub let` makes key params: the
    /// ones the `let`'s value reads, which the reach frame must hold as constants. A `count` the simulator alone calls reads the
    /// params of its own instance, where the body holds them (`multipliers.rs`): it reaches through no instance.
    pub(in crate::elaboration) fn params_read_through_reaches(&self) -> Vec<(DeclarationId, DeclarationId)> {
        let counts = self.counts_of_the_simulator();
        let mut found = Vec::new();
        for index in 0..self.state.design.expression_count() {
            let expr = BodyExpressionId(index as u32);
            if self.typed(expr).is_none() || counts.contains(&self.state.design.expression_node(expr).owner) {
                continue;
            }
            let BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } = &self.state.design.expression_node(expr).kind else { continue };
            let Some(module) = self.state.design.declaration_data(*item).parent.and_then(|p| self.module_around(p)) else { continue };
            match &self.state.design.declaration_data(*item).kind {
                DeclarationKind::Param(_) => found.push((module, *item)),
                DeclarationKind::Binding(_) => {
                    if let Some(params) = self.body_let_source(*item).or_else(|| self.state.design.analog_let_initializer(*item)).and_then(|value| crate::elaboration::structure::structural::StructuralParamReads::new(self.state.design, self.state.types).of(value)) {
                        found.extend(params.into_iter().map(|p| (module, p)));
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// The `count` of every written `impl InstanceMultiplicity` (§8.5.6) that no expression of the design calls.
    fn counts_of_the_simulator(&self) -> BTreeSet<DeclarationId> {
        let design = self.state.design;
        let Some(count) = design.language_items().declaration(LanguageItem::InstanceMultiplicityCount) else { return BTreeSet::new() };
        let multiplicity = design.declaration_data(count).parent;
        let written = self.state.impls.impls().iter().filter(|entry| entry.trait_declaration == multiplicity);
        let mut counts: BTreeSet<DeclarationId> = written.flat_map(|entry| design.declaration_data(entry.declaration).children.iter().copied()).collect();
        for index in 0..design.expression_count() {
            match self.state.types.callee(BodyExpressionId(index as u32)) {
                Some(Callee::Function(called) | Callee::Method(called)) => {
                    counts.remove(&called);
                }
                Some(Callee::Bound { item }) if item == count => return BTreeSet::new(),
                _ => {}
            }
        }
        counts
    }

    /// The module that `decl` is in, or is.
    fn module_around(&self, mut decl: DeclarationId) -> Option<DeclarationId> {
        loop {
            match &self.state.design.declaration_data(decl).kind {
                DeclarationKind::Module(_) => return Some(decl),
                // an `analog` `let` is in its behavior block, which names its module
                DeclarationKind::Behavior(behavior) => return behavior.module,
                _ => decl = self.state.design.declaration_data(decl).parent?,
            }
        }
    }
}
