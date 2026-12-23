//! `inst.name` (part III §8.2.8): what a body reads of a `pub` item of one of its children.
//!
//! A child that is placed (not hoisted) keeps its own body, so the parent names the child's
//! item through a *reach frame*: a [`Frame`] of the child's module whose names resolve to items
//! of the parent body that stand for the child's own (§8.2.25: a `pub let` is evaluated in the
//! reader's context, so its names are read through that frame).
//!
//! * A reached node is a node of the parent's body (`NodeRole::Reached`), a reached carrier a
//!   carrier of it (`CarrierRole::Reached`); each is listed in `BodyData::reaches` and bound by
//!   placement to the child instance's own once the child is placed (`place.rs`).
//! * A `pub` param reads the value the placement gives it: the param is a key param
//!   (`structural.rs`), so the body variant fixes it, and the frame holds that constant.
//! * A `pub let` is lowered in the reach frame.
//!
//! A hoisted child (a module with a value input) has no body of its own: its frame already holds
//! the body's own nodes and carriers, and is used as it is.

use crate::elaboration::structure::StructureLowering;
use piperine_ir::{BodyNode, Carrier, CarrierRole, ExpressionId as LoweredExpr, NodeRole, IrOrigin, Reach, ReachedItem, Terminal, ValueType};

use crate::refusal::forms::ValueForm;
use crate::elaboration::structure::body::NodePlan;
use crate::elaboration::constants::Bindings;
use crate::elaboration::digital::carriers::CarrierFrame;
use crate::elaboration::structure::hoist::PlacementKey;
use crate::elaboration::digital::element_commits::PlaceTarget;
use crate::elaboration::elaborator::ElaboratorScope;
use super::placement_params::{PlacementParams, PlacementSite};
use super::demands::ReachedKind;
use piperine_ir::TypeConstant;
use crate::elaboration::structure::generation::Iteration;
use super::analog_reads::AnalogLetSite;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};
use crate::types::CheckedType;

impl StructureLowering<'_, '_, '_> {
    /// The index each placement that is not hoisted takes in the body's children (`Child` order,
    /// the order `lower_children` follows), and a clean table of reach frames, for the body of
    /// `module` about to be lowered.
    pub(in crate::elaboration) fn index_children(&mut self, module: DeclarationId) {
        self.state.structure.child_indices.clear();
        self.state.structure.reach_frames.clear();
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return };
        let mut next = 0;
        for call in data.instances.clone() {
            if self.placed_module(call, &self.state.structure.body_keys).is_some() && self.hoisted_callee(call).is_none() {
                self.state.structure.child_indices.insert(call, next);
                // a placement in generation is one child per iteration
                let iterations = self.state.structure.generated.of(self.state.design.expression_node(call).owner).cloned().unwrap_or_else(|| vec![Iteration::default()]);
                for iteration in iterations {
                    let mut bindings = self.state.structure.body_keys.clone();
                    for (variable, value) in &iteration.values {
                        bindings.bind(*variable, TypeConstant::Integer(*value));
                    }
                    if !self.is_pruned(module, call, &bindings) {
                        next += 1;
                    }
                }
            }
        }
    }

    /// The node a field read `c.mid` names, as a terminal of the body.
    pub(in crate::elaboration) fn reached_terminal(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Terminal> {
        let (frame, item) = self.reached_item(scope, expr)?;
        let terminal = self.frame_node(frame, item);
        if terminal.is_none() {
            let span = self.state.design.expression_node(expr).span;
            // a module that declares a node in generation was refused by its count (`declares_in_generation`)
            self.refuse_unless_refused(frame, scope.values.file, span, ValueForm::NameOfChildThatIsNotOne);
        }
        terminal
    }

    /// The carrier a field read `c.state` names, as a carrier of the body.
    pub(in crate::elaboration) fn reached_carrier(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<u32> {
        let (frame, item) = self.reached_item(scope, expr)?;
        self.frame_carrier(frame, item)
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
                None if self.state.structure.frames[frame].deferred_params.contains_key(&item) => {
                    let entry = self.enter_frame(scope, frame);
                    let lowered = self.lower_deferred_param(scope, item);
                    self.leave_frame(scope, entry);
                    lowered
                }
                None => {
                    self.refuse(scope.values.file, span, ValueForm::ParamOfChildThatNoPlacementValue);
                    None
                }
            },
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) if let Some((base, shape)) = self.digital().separate_array(frame, item) => Some(self.digital().whole_read(scope, base, shape, &origin)),
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => match self.frame_carrier(frame, item) {
                Some(index) => Some(self.digital().carrier_read(index, origin)),
                None => {
                    self.refuse(scope.values.file, span, ValueForm::NodeOfChildReadAsValue);
                    None
                }
            },
            DeclarationKind::Binding(_) if let Some(block) = self.state.design.analog_let_block(item) => self.lower_analog_let(scope, frame, AnalogLetSite { expression: expr, block, binding: item }, ty, origin),
            _ => {
                let value = self.body_let_value(item)?;
                let entry = self.enter_frame(scope, frame);
                let lowered = self.lower_body_let(scope, value);
                self.leave_frame(scope, entry);
                lowered
            }
        }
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
        // a field of a bundle port or signal is the carrier or node its leaf stands for, in this module's own frame (§7 rule 12)
        if let Some(place) = self.bundle_leaf(scope, expr) {
            // a field of an element of an array of bundles is one element of its leaf: the element forms read it (`elements.rs`)
            if !place.elements.is_empty() {
                self.elaboration.refuse(scope.values.file, self.state.design.expression_node(expr).span, ValueForm::FieldOfElementOfArrayOfBundles);
                return None;
            }
            return Some((scope.values.frame, place.declaration));
        }
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Field { expression: receiver, name, resolution: res } = &node.kind else {
            self.refuse(scope.values.file, node.span, ValueForm::FieldAccessThatIsNotItemOf);
            return None;
        };
        // `inst.analog.name` names its instance before the `analog` component
        let receiver = self.state.design.analog_let_read(expr).map_or(*receiver, |read| read.instance);
        let frame = self.child_frame(scope, receiver)?;
        let item = match res {
            PomResolution::Declaration(item) => *item,
            // a child placed through a callable param (`let c0 = cell(a)`, `cell: C`): the module is the folded template's (§8.4.8)
            _ => self.visible_item_of(scope, self.state.structure.frames[frame].module, &name.text, node.span)?,
        };
        self.record_frozen_params(frame, item);
        Some((frame, item))
    }

    /// The frame that holds the names of the child `receiver` is: a name bound by a body `let` to a placement, or an item of a
    /// child that is one, at any depth (`p.mid.c0`, §8.2.8). A hoisted placement has its frame already; any other gets a reach frame,
    /// made the first time it is read.
    fn child_frame(&mut self, scope: &ElaboratorScope, receiver: BodyExpressionId) -> Option<usize> {
        let span = self.state.design.expression_node(receiver).span;
        let mut at = self.peel_parentheses(receiver);
        let mut indexes = Vec::new();
        while let BodyExpressionKind::Index { expression: expr, index } = self.state.design.expression_node(at).kind.clone() {
            indexes.push(index);
            at = self.peel_parentheses(expr);
        }
        indexes.reverse();
        let BodyExpressionKind::Field { expression: inner, name, resolution: res } = self.state.design.expression_node(at).kind.clone() else {
            let (binding, key) = self.receiver_placement(scope, receiver)?;
            if key.iteration.is_empty() {
                return self.placement_frame(scope, binding, key, span);
            }
            // a child of the body placed in generation is made as a child of a child is (`frame_of_iteration`): its placement's
            // values read the loop variables of the iteration it names
            let owner = self.state.design.expression_node(key.call).owner;
            let position = self.iteration_position(owner, &key.iteration)?;
            let iteration = self.state.structure.generated.of(owner)?.get(position)?.clone();
            return self.frame_of_iteration(scope.values.frame, binding, Some(&iteration), span);
        };
        let parent = self.child_frame(scope, inner)?;
        let binding = match res {
            PomResolution::Declaration(binding) => binding,
            _ => self.visible_item_of(scope, self.state.structure.frames[parent].module, &name.text, span)?,
        };
        self.nested_child_frame(scope, parent, binding, &indexes, span)
    }

    /// The reach frame of the placement the `let` binding `binding` of the module of the reach frame `parent` is, the iteration of its
    /// generation named by `indexes` (one for each `for` around it). `None` after a diagnostic.
    fn nested_child_frame(&mut self, scope: &ElaboratorScope, parent: usize, binding: DeclarationId, indexes: &[BodyExpressionId], span: crate::msl::Span) -> Option<usize> {
        let Some(call) = self.body_let_value(binding).map(|value| self.peel_parentheses(value)) else {
            self.refuse(scope.values.file, span, ValueForm::FieldOfSomethingThatIsNotName);
            return None;
        };
        let owner = self.state.design.expression_node(call).owner;
        let loops = self.generation_loops(owner).len();
        if indexes.len() != loops {
            self.refuse(scope.values.file, span, ValueForm::ItemOfChildPlacedInGenerationRead);
            return None;
        }
        let ordinals = self.fold_ordinals(scope, indexes)?;
        if loops == 0 {
            return self.frame_of_iteration(parent, binding, None, span);
        }
        let iterations = self.iterations_under(parent, owner);
        let held: Vec<Vec<u64>> = iterations.iter().map(|iteration| self.iteration_ordinals(owner, iteration)).collect();
        let Some(at) = held.iter().position(|each| *each == ordinals) else {
            self.refer_outside_generation(scope.values.file, span, binding, Some(Self::outermost_missing_ordinal(&held, &ordinals)));
            return None;
        };
        self.frame_of_iteration(parent, binding, Some(&iterations[at]), span)
    }

    /// The reach frame of the placement `key` bound by the `let` binding `binding`, made the first time: a child of the body when the
    /// frame `scope` reads is the body's own (frame 0), else a child of the child that frame is, below it.
    pub(in crate::elaboration) fn placement_frame(&mut self, scope: &ElaboratorScope, binding: DeclarationId, key: PlacementKey, span: crate::msl::Span) -> Option<usize> {
        if let Some(frame) = self.state.structure.frames[scope.values.frame].placements.get(&key) {
            return Some(*frame);
        }
        if let Some(frame) = self.state.structure.reach_frames.get(&(scope.values.frame, key.clone())) {
            return Some(*frame);
        }
        // a placement of a reach frame is folded under that frame's generic arguments, not the body's (`GBlock<C>` placing `GBank<C>`)
        let outer = (scope.values.frame != 0).then(|| self.elaboration.state.constants.set_substitution(self.state.structure.frames[scope.values.frame].substitution.clone()));
        let made = self.make_placement_frame(scope, binding, key, span);
        if let Some(outer) = outer {
            self.state.constants.set_substitution(outer);
        }
        made
    }

    /// The reach frame [`placement_frame`](Self::placement_frame) makes for the placement `key`, folded under the substitution of the
    /// frame `scope` reads.
    fn make_placement_frame(&mut self, scope: &ElaboratorScope, binding: DeclarationId, key: PlacementKey, span: crate::msl::Span) -> Option<usize> {
        let call = key.call;
        // a frame below a reach frame reads the params the placement bound to it; a hoisted frame has no body of its own to reach into.
        // A hoisted module that holds a placement was refused when it was hoisted (`hoist.rs`), so a read through it adds no second
        // diagnostic for the same cause
        let (keys, child) = if scope.values.frame == 0 {
            (scope.values.keys.clone(), self.child_index(&key))
        } else if self.state.structure.frames[scope.values.frame].is_reached() {
            (self.frame_bindings(scope.values.frame), None)
        } else {
            self.refuse_unless_refused(scope.values.frame, scope.values.file, span, ValueForm::FieldOfChildOfChild);
            return None;
        };
        let Some(module) = self.placed_module(call, &keys) else {
            self.refuse_unless_refused(scope.values.frame, scope.values.file, span, ValueForm::FieldOfChildOfChild);
            return None;
        };
        if scope.values.frame == 0 && child.is_none() {
            // a placement of the body with no child of its own is a hoisted one: refused when it was hoisted, if it holds a placement
            if !self.state.structure.refused_modules.contains(&module) {
                self.refuse_unless_refused(scope.values.frame, scope.values.file, span, ValueForm::FieldOfChildOfChild);
            }
            return None;
        }
        let name = format!("{}{}", self.state.design.declaration_data(binding).name.as_ref().map_or_else(String::new, |n| n.text.clone()), key.subscripts());
        let nested = (scope.values.frame != 0).then(|| self.reading_scope(scope, &keys));
        let within = nested.as_ref().unwrap_or(scope);
        let values = self.placement_key_values(within, call, module, self.state.design.expression_node(call).span)?;
        let mut frame = CarrierFrame::root(module);
        frame.parent = Some(scope.values.frame);
        frame.prefix = format!("{}{name}.", self.state.structure.frames[scope.values.frame].prefix);
        frame.child = child;
        if child.is_none() {
            frame.placement = Some((binding, key.iteration.clone()));
        }
        // a host's run param reaches the read where the reader is the top, whose paths are known (`frozen_params.rs`)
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
        self.state.structure.frames.push(frame);
        let index = self.state.structure.frames.len() - 1;
        self.state.structure.reach_frames.insert((scope.values.frame, key), index);
        Some(index)
    }

    /// Holds in `frame` each key param's value as the source gives it (`values`), except one a host's run param bound.
    fn hold_key_values(&self, frame: &mut CarrierFrame, values: &Bindings, from_host: &std::collections::BTreeSet<DeclarationId>) {
        for key in self.state.structure.keys.of(frame.module) {
            if let Some(value) = values.get(*key).filter(|_| !from_host.contains(key)) {
                frame.params.insert(*key, value);
            }
        }
    }

    /// The index among the body's children of the child the placement `key` makes: the first of its iterations, in generation.
    fn child_index(&self, key: &PlacementKey) -> Option<u32> {
        let first = self.state.structure.child_indices.get(&key.call).copied()?;
        // a placement in generation is one child per iteration, in iteration order (`lower_children`)
        let owner = self.state.design.expression_node(key.call).owner;
        match self.state.structure.generated.of(owner) {
            Some(_) => Some(first + self.iteration_position(owner, &key.iteration)? as u32),
            None => Some(first),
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
    fn reach_frame_params(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, module: DeclarationId, substitution: &crate::types::Substitution, host: Option<&str>) -> Option<PlacementParams> {
        let BodyExpressionKind::Call { class, .. } = self.state.design.expression_node(call).kind.clone() else { return None };
        let Ok(through) = self.template_through(scope, call, &class) else { return None };
        let fields = self.placement_fields(call, module);
        let caller = scope.values.keys.overlaid(&scope.values.unrolled);
        let outer = self.state.constants.set_substitution(substitution.clone());
        let site = PlacementSite { fields: &fields, template: through.as_ref(), caller: &caller, caller_substitution: &outer, host };
        let folded = self.fold_placement_params(module, &site);
        self.state.constants.set_substitution(outer);
        Some(folded)
    }

    /// The nodes of the array of nodes `decl` of the reach frame `frame`, made the first time: one node of the body for each
    /// element, named by the child's path, each bound to the child's own once it is placed. `false` when `decl` is no array
    /// of nodes of a child (a diagnostic was reported when its length does not fold).
    pub(in crate::elaboration) fn reach_node_array(&mut self, frame: usize, decl: DeclarationId) -> bool {
        if self.state.structure.frames[frame].node_shapes.contains_key(&decl) {
            return true;
        }
        let Some(child) = self.state.structure.frames[frame].child else { return false };
        let outer = self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone());
        let found = self.state.constants.typed_node_array(decl).map(|array| (self.digital().declared_shape(&array, frame, decl, "nodes"), self.own_node_offset(frame, decl), array));
        self.state.constants.set_substitution(outer);
        let Some((Some(shape), Some(offset), array)) = found else { return false };
        let crate::types::CheckedType::Node(nature) = array.innermost().clone() else { return false };
        let Some(nature) = self.analog().nature(nature) else { return false };
        let name = self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let first = self.state.digital.structure.nodes.len() as u32;
        for flat in 0..shape.count() {
            let element = format!("{}{name}{}", self.state.structure.frames[frame].prefix, shape.subscripts(flat));
            let origin = self.state.locator.declaration(decl);
            let spec = BodyNode { name: element.clone(), nature, role: NodeRole::Reached, initial_value: None, origin: origin.clone() };
            let plan = NodePlan { name: element, role: NodeRole::Reached, nature, initial_value: None, origin };
            self.state.digital.structure.nodes.push((spec, plan));
            self.state.digital.structure.reaches.push(Reach { child, item: ReachedItem::Node { node: first + flat as u32, child_node: offset + flat as u32 } });
        }
        self.state.structure.frames[frame].nodes.insert(decl, Terminal::Node(first));
        self.state.structure.frames[frame].node_shapes.insert(decl, shape);
        true
    }

    /// The index the first node of `decl`, a node or an array of nodes of the module of the reach frame `frame`, takes among the
    /// nodes of the child's body: the nodes its node ports and node signals have before it, an array counting each element.
    fn own_node_offset(&mut self, frame: usize, decl: DeclarationId) -> Option<u32> {
        let module = self.state.structure.frames[frame].module;
        let children = self.state.design.declaration_data(module).children.clone();
        let is = |this: &Self, c: &DeclarationId, port: bool| match this.state.design.declaration_data(*c).kind {
            DeclarationKind::Port(_) => port && this.state.types.carrier(*c).is_none_or(|_| this.state.types.node_array(*c).is_some()),
            DeclarationKind::Signal(_) => !port && this.state.types.carrier(*c).is_none_or(|_| this.state.types.node_array(*c).is_some()),
            _ => false,
        };
        let ordered: Vec<DeclarationId> = children.iter().filter(|c| is(self, c, true)).chain(children.iter().filter(|c| is(self, c, false))).copied().collect();
        let mut offset = 0u32;
        for earlier in ordered {
            if earlier == decl {
                return Some(offset);
            }
            offset += match self.state.constants.typed_node_array(earlier) {
                Some(array) => self.digital().shape_in(&array, frame)?.count() as u32,
                None => 1,
            };
        }
        None
    }

    /// Whether the module of the reach frame `frame` declares a node or a carrier in generation, which only the module's own
    /// lowering can count: reported, since no parent can name a slot after it.
    fn declares_in_generation(&mut self, frame: usize) -> bool {
        let module = self.state.structure.frames[frame].module;
        let data = self.state.design.declaration_data(module).clone();
        let found = data.children.iter().find(|child| matches!(self.state.design.declaration_data(**child).kind, DeclarationKind::Generation(_)) && self.declares_node(**child));
        if let Some(generation) = found {
            self.state.structure.refused_modules.insert(module);
            self.elaboration.refuse(data.file, self.state.design.declaration_data(*generation).span, ValueForm::NodeDeclaredInGenerationOfModuleParent);
        }
        found.is_some()
    }

    /// How many nodes the body of the module of the reach frame `frame` has of its own, before any reached node: its node ports
    /// and node signals, an array counting each element. `None` after a diagnostic when the module declares a node in generation,
    /// whose count only the module's own lowering knows.
    pub(in crate::elaboration) fn own_node_total(&mut self, frame: usize) -> Option<u32> {
        if self.declares_in_generation(frame) {
            return None;
        }
        let module = self.state.structure.frames[frame].module;
        let mut total = 0u32;
        for child in self.state.design.declaration_data(module).children.clone() {
            match &self.state.design.declaration_data(child).kind {
                DeclarationKind::Port(_) | DeclarationKind::Signal(_) if self.state.types.carrier(child).is_none() => total += 1,
                DeclarationKind::Port(_) | DeclarationKind::Signal(_) if self.state.types.node_array(child).is_some() => {
                    let array = self.state.constants.typed_node_array(child)?;
                    total += self.digital().shape_in(&array, frame)?.count() as u32;
                }
                _ => {}
            }
        }
        Some(total)
    }

    /// How many carriers the body of the module of the reach frame `frame` has of its own, before any reached carrier: its discrete
    /// ports and signals, a bundle counting its fields, an array of carriers one, an array of none no carrier (`lower_carriers`).
    /// `None` after a diagnostic when the module declares one in generation.
    pub(in crate::elaboration) fn own_carrier_total(&mut self, frame: usize) -> Option<u32> {
        if self.declares_in_generation(frame) {
            return None;
        }
        let module = self.state.structure.frames[frame].module;
        let children = self.state.design.module_items(&self.state.design.declaration_data(module).children.clone());
        let mut total = 0u32;
        for child in children {
            let carrier = matches!(self.state.design.declaration_data(child).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) && self.state.types.carrier(child).is_some() && self.state.types.node_array(child).is_none();
            if carrier {
                total += self.carrier_width(frame, child);
            }
        }
        Some(total)
    }

    /// Whether the generation `decl` declares a port or a signal, at any depth.
    fn declares_node(&self, decl: DeclarationId) -> bool {
        self.state.design.declaration_data(decl).children.iter().any(|child| match &self.state.design.declaration_data(*child).kind {
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) => true,
            DeclarationKind::Generation(_) => self.declares_node(*child),
            _ => false,
        })
    }

    /// The `let` binding a receiver `c` or `c[k]` names and the placement it reads, with its iteration: inside the loops of
    /// a placement written in generation the name is the iteration's instance, and each index outside them names one by
    /// its ordinal (§8.2.23). `None` after a diagnostic: a receiver that is no such name, an index that does not fold
    /// (`E0188`), an instance the generation never made (`E0342`), or a part of a nested array of instances.
    pub(in crate::elaboration) fn receiver_placement(&mut self, scope: &ElaboratorScope, receiver: BodyExpressionId) -> Option<(DeclarationId, PlacementKey)> {
        let span = self.state.design.expression_node(receiver).span;
        let mut at = self.peel_parentheses(receiver);
        let mut indexes = Vec::new();
        while let BodyExpressionKind::Index { expression: expr, index } = self.state.design.expression_node(at).kind.clone() {
            indexes.push(index);
            at = self.peel_parentheses(expr);
        }
        indexes.reverse();
        let Some((binding, call)) = self.placement_bound_to(at) else {
            self.refuse(scope.values.file, span, ValueForm::FieldOfSomethingThatIsNotName);
            return None;
        };
        let mut key = self.placement_key(scope, call);
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        for index in indexes {
            match self.state.constants.value(index, &bindings) {
                Ok(piperine_ir::TypeConstant::Integer(ordinal)) if ordinal >= 0 => key.iteration.push(ordinal as u64),
                _ => {
                    let span = self.state.design.expression_node(index).span;
                    self.digital().not_folded(scope, span, "the index of a generated instance");
                    return None;
                }
            }
        }
        let owner = self.state.design.expression_node(call).owner;
        let loops = self.generation_loops(owner).len();
        // a placement under a generation `if` whose arm was not elaborated is no item
        if self.state.structure.generated.of(owner).is_some_and(Vec::is_empty) && loops == 0 {
            self.refer_outside_generation(scope.values.file, span, binding, None);
            return None;
        }
        if key.iteration.len() != loops {
            self.refuse(scope.values.file, span, ValueForm::PartOfArrayOfGeneratedInstancesAs);
            return None;
        }
        if loops > 0 && self.iteration_position(owner, &key.iteration).is_none() {
            let held: Vec<Vec<u64>> = self.state.structure.generated.of(owner).map_or_else(Vec::new, |iterations| iterations.iter().map(|iteration| self.iteration_ordinals(owner, iteration)).collect());
            self.refer_outside_generation(scope.values.file, span, binding, Some(Self::outermost_missing_ordinal(&held, &key.iteration)));
            return None;
        }
        Some((binding, key))
    }

    /// The `let` binding `receiver` names and the placement call that is its whole value.
    fn placement_bound_to(&self, receiver: BodyExpressionId) -> Option<(DeclarationId, BodyExpressionId)> {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.peel_parentheses(receiver)).kind else { return None };
        let Some(PomResolution::Declaration(binding)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { return None };
        let value = self.body_let_value(binding)?;
        let call = self.peel_parentheses(value);
        self.placed_module(call, &self.state.structure.body_keys).map(|_| (binding, call))
    }

    /// The terminal of the body that the node `decl` of the frame `frame` is: the frame's own, or,
    /// in a reach frame, the node of the body that stands for the child's (made the first time).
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
        let name = format!("{}{}", self.state.structure.frames[frame].prefix, data.name.as_ref().map_or("", |n| n.text.as_str()));
        let origin = self.state.locator.declaration(decl);
        let (child, child_node) = match self.state.structure.frames[frame].child {
            Some(child) => (child, self.own_node_slot(self.state.structure.frames[frame].module, decl)?),
            None => self.nested_slot(frame, decl, ReachedKind::Node)?,
        };
        let spec = BodyNode { name: name.clone(), nature, role: NodeRole::Reached, initial_value: None, origin: origin.clone() };
        let plan = NodePlan { name, role: NodeRole::Reached, nature, initial_value: None, origin };
        self.state.digital.structure.nodes.push((spec, plan));
        let node = self.state.digital.structure.nodes.len() as u32 - 1;
        self.state.digital.structure.reaches.push(Reach { child, item: ReachedItem::Node { node, child_node } });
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
        // an array of resolved carriers is no one carrier (`separate_array`)
        if self.digital().is_resolved_array(decl) {
            return None;
        }
        let ty = self.digital().carried_type(decl)?;
        let name = format!("{}{}", self.state.structure.frames[frame].prefix, self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str()));
        let (child, child_carrier) = match self.state.structure.frames[frame].child {
            Some(child) => (child, self.own_carrier_slot(frame, decl)?),
            None => self.nested_slot(frame, decl, ReachedKind::Carrier)?,
        };
        let carrier = Carrier { name, value_type: ty, role: CarrierRole::Reached, initial_value: None, origin: self.state.locator.declaration(decl), count: None };
        let index = self.digital().add_carrier(carrier);
        self.state.digital.structure.reaches.push(Reach { child, item: ReachedItem::Carrier { carrier: index, child_carrier } });
        self.state.structure.frames[frame].carriers.insert(decl, index);
        Some(index)
    }

    /// The carrier of the body a drive `c.line = v` or a commit `c.line <- v` of the child's `pub` resolved signal `decl` writes:
    /// the reached carrier of `frame`, made a resolved carrier of the body (`CarrierRole::Resolved`) so the body holds a drive of
    /// the child's net, bound to it once the child is placed (`place.rs`). `None` after a diagnostic.
    pub(in crate::elaboration) fn drivable_reached_carrier(&mut self, frame: usize, decl: DeclarationId) -> Option<u32> {
        let index = self.frame_carrier(frame, decl)?;
        self.make_drivable(index, decl)?;
        Some(index)
    }

    /// Makes the reached carrier `index`, which stands for the child's `pub` resolved signal `decl` or an element of its array, a
    /// resolved carrier of the body. `None` after a diagnostic.
    pub(in crate::elaboration) fn make_drivable(&mut self, index: u32, decl: DeclarationId) -> Option<()> {
        if matches!(self.state.digital.structure.carriers[index as usize].role, CarrierRole::Resolved { .. }) {
            return Some(());
        }
        let data = self.state.design.declaration_data(decl).clone();
        let Some(CheckedType::Carrier { nature, .. }) = self.state.constants.typed_carrier(decl).map(|ty| ty.innermost().clone()) else {
            self.refuse(data.file, data.span, ValueForm::DriveOfChildCarrierThatIsNot);
            return None;
        };
        // the drive this reach serves picked the `impl` (§5.2.15): a drive with none is a broken invariant
        let Some(chosen) = self.digital().chosen_resolve_implementation(decl, nature) else {
            self.internal_error("a drive of a reached resolved carrier picked no `impl Resolve`");
            return None;
        };
        let Some(driven) = self.values().value_type(&chosen.driven) else {
            self.refuse(data.file, data.span, ValueForm::ResolvedCarrierWhoseDriveTypeHasNo);
            return None;
        };
        self.state.digital.structure.carriers[index as usize].role = CarrierRole::Resolved { driven: Some(driven), port: false };
        self.digital().record_resolved_carrier(index, decl, nature);
        Some(())
    }

    /// The place `place` when it is `inst.name`, a resolved carrier of a placed child, lowered as a target of a drive: `None`
    /// when it is any other place, `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn reached_place_target(&mut self, scope: &ElaboratorScope, place: BodyExpressionId) -> Option<Option<PlaceTarget>> {
        let node = self.state.design.expression_node(self.peel_parentheses(place)).clone();
        let BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } = &node.kind else { return None };
        if !matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) || self.state.types.carrier(*item).is_none() {
            return None;
        }
        // an array of resolved carriers of the child is written element by element (`separate_elements.rs`)
        if self.digital().is_resolved_array(*item) {
            return None;
        }
        let target = self.reached_item(scope, self.peel_parentheses(place)).and_then(|(frame, item)| {
            let carrier = self.drivable_reached_carrier(frame, item)?;
            let CarrierRole::Resolved { driven: Some(_), .. } = self.state.digital.structure.carriers[carrier as usize].role.clone() else { return None };
            Some(PlaceTarget::of_carrier(carrier))
        });
        Some(target)
    }

    /// The index the node `decl` of `module` takes among the nodes of the module's body: its node
    /// ports, then its node signals, in declaration order (`lower_nodes`).
    fn own_node_slot(&self, module: DeclarationId, decl: DeclarationId) -> Option<u32> {
        let children = &self.state.design.declaration_data(module).children;
        let is = |c: &DeclarationId, port: bool| match self.state.design.declaration_data(*c).kind {
            DeclarationKind::Port(_) => port && self.state.types.carrier(*c).is_none(),
            DeclarationKind::Signal(_) => !port && self.state.types.carrier(*c).is_none(),
            _ => false,
        };
        children.iter().filter(|c| is(c, true)).chain(children.iter().filter(|c| is(c, false))).position(|c| *c == decl).map(|p| p as u32)
    }

    /// The number of carriers the port or signal `decl` of the frame `frame` is in its module's body: one, none for an array of
    /// length 0, and one for each element of an array of resolved carriers.
    pub(in crate::elaboration) fn carrier_width(&mut self, frame: usize, decl: DeclarationId) -> u32 {
        let substitution = self.state.structure.frames[frame].substitution.clone();
        let outer = self.state.constants.set_substitution(substitution);
        let width = if self.digital().is_empty_array(frame, decl) {
            0
        } else if self.digital().is_resolved_array(decl) {
            let array = self.state.constants.typed_carrier_array(decl);
            array.and_then(|array| self.digital().shape_in(&array, frame)).map_or(1, |shape| shape.count() as u32)
        } else {
            1
        };
        self.state.constants.set_substitution(outer);
        width
    }

    /// The index the carrier `decl` of the module of `frame` takes among the carriers of the module's body, that of its first
    /// element for an array of resolved carriers: its carrier ports, then its carrier signals (`lower_carriers`).
    pub(in crate::elaboration) fn own_carrier_slot(&mut self, frame: usize, decl: DeclarationId) -> Option<u32> {
        let children = self.state.design.declaration_data(self.state.structure.frames[frame].module).children.clone();
        let is = |c: &DeclarationId, port: bool| match self.state.design.declaration_data(*c).kind {
            DeclarationKind::Port(_) => port && self.state.types.carrier(*c).is_some(),
            DeclarationKind::Signal(_) => !port && self.state.types.carrier(*c).is_some(),
            _ => false,
        };
        let ordered: Vec<DeclarationId> = children.iter().filter(|c| is(c, true)).chain(children.iter().filter(|c| is(c, false))).copied().collect();
        let position = ordered.iter().position(|c| *c == decl)?;
        Some(ordered[..position].iter().map(|before| self.carrier_width(frame, *before)).sum())
    }

    /// The params of other modules that a field read `c.e` of a `pub let` makes key params: the
    /// ones the `let`'s value reads, which the reach frame must hold as constants.
    pub(in crate::elaboration) fn params_read_through_reaches(&self) -> Vec<(DeclarationId, DeclarationId)> {
        let mut found = Vec::new();
        for index in 0..self.state.design.expression_count() {
            let expr = BodyExpressionId(index as u32);
            if self.typed(expr).is_none() {
                continue;
            }
            let BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } = &self.state.design.expression_node(expr).kind else { continue };
            let Some(module) = self.state.design.declaration_data(*item).parent.and_then(|p| self.module_around(p)) else { continue };
            match &self.state.design.declaration_data(*item).kind {
                DeclarationKind::Param(_) => found.push((module, *item)),
                DeclarationKind::Binding(_) => {
                    if let Some(params) = self.body_let_value(*item).or_else(|| self.state.design.analog_let_initializer(*item)).and_then(|value| crate::elaboration::structure::structural::StructuralParamReads::new(self.state.design, self.state.types).of(value)) {
                        found.extend(params.into_iter().map(|p| (module, p)));
                    }
                }
                _ => {}
            }
        }
        found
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
