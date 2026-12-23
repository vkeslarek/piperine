//! The placements a module writes: each one a `Child` of its body, the tree the device author
//! wrote. A child names its module's body, the terminals and carriers of the parent it connects,
//! and the param values the placement gives: a constant where the value folds alone, else the
//! expression over the parent's params (`ChildValue::Expression`, beside the child, contract D4), which
//! placement evaluates per instance into the flat table.

use super::StructureLowering;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{Child, ChildValue, TypeConstant, NodeRole, Terminal};

use super::bundles::PortBindings;
use super::frame_params::FrameParams;
use super::hoist::PlacementKey;
use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::constants::{Bindings, ConstFault};
use super::generation::Iteration;
use crate::elaboration::functions::instances::FunctionInstance;
use crate::elaboration::elaborator::ElaboratorScope;
use super::templates::TemplateValue;
use crate::refusal::forms::StructureForm;
use crate::msl::Diagnostic;
use crate::pom::{BehaviorKind, CallClass, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, BodyPatternKind, BodyStatementKind, FileId, PatternId, PomResolution, StructClass};
use crate::types::CheckedType;

/// A placement, as instance placement needs it.
#[derive(Clone)]
pub(in crate::elaboration) struct ChildPlan {
    pub(in crate::elaboration) name: String,
    pub(in crate::elaboration) module: DeclarationId,
    /// The arguments of the instance of a generic module the child places.
    pub(in crate::elaboration) instance: Option<FunctionInstance>,
    /// The body the child places: the variant of the module its key params select.
    pub(in crate::elaboration) body: piperine_ir::BodyId,
    pub(in crate::elaboration) terminals: Vec<Terminal>,
    /// What each carrier port of the child's body is bound to, in port order: a carrier of the
    /// parent's body.
    pub(in crate::elaboration) carriers: Vec<Option<u32>>,
    /// The param values written, as (index in the child's params, the value when it folds alone,
    /// the value's expression): one that reads the parent's params is evaluated per instance.
    pub(in crate::elaboration) given: Vec<(u32, Option<TypeConstant>, BodyExpressionId)>,
    /// The call expression of the placement.
    pub(in crate::elaboration) call: BodyExpressionId,
    /// The loop variables of the generation the placement is written in, each the iteration's constant: what a value of `given`
    /// that reads the parent's params reads besides them (`k: m + (j as f64)`).
    pub(in crate::elaboration) unrolled: Bindings,
    /// The params of the operators the child is placed in, outermost first (`frame_params.rs`): what a value of `given` reads in
    /// place of the parent's params; empty for a child the parent's own module places.
    pub(in crate::elaboration) frames: Vec<FrameParams>,
}

impl StructureLowering<'_, '_, '_> {
    /// Gives every authored child the node slots of its body that are no port, now that every body is
    /// built (`Ir::check` asks for one slot per node of the child's body): each names the child's own
    /// node, `Terminal::Own(k)` with `k` the node's index in the child's body, so the authored tree
    /// shows the child's signals and never ground where a node exists (S4). A node the child
    /// reaches into a grandchild (`NodeRole::Reached`) is the child's own view of it, so its slot
    /// names it too.
    pub(in crate::elaboration) fn pad_child_nodes(&mut self) {
        let nodes: std::collections::BTreeMap<piperine_ir::BodyId, Vec<NodeRole>> = self.state.structure.plans.values().map(|plan| (plan.body, plan.nodes.iter().map(|n| n.role).collect())).collect();
        let slots: Vec<(piperine_ir::BodyId, u32, Vec<Terminal>)> = self
            .state.structure.plans
            .values()
            .flat_map(|plan| {
                plan.children.iter().enumerate().filter_map(|(index, child)| {
                    let roles = nodes.get(&child.body)?;
                    let mut slots = child.terminals.clone();
                    for (slot, role) in roles.iter().enumerate().skip(slots.len()) {
                        slots.push(if *role == NodeRole::Port { Terminal::Ground } else { Terminal::Own(slot as u32) });
                    }
                    Some((plan.body, index as u32, slots))
                })
            })
            .collect();
        for (body, child, nodes) in slots {
            let built = self.state.builder.set_child_nodes(body, child, nodes);
            self.built(built);
        }
    }

    /// Clears the children of the body lowered before, for the body of `module` about to be lowered, and numbers those `module`
    /// itself places (`index_frame_children`).
    pub(super) fn index_children(&mut self, module: DeclarationId) {
        self.state.structure.child_indices.clear();
        self.state.structure.placed_children.clear();
        self.state.structure.next_child = 0;
        self.state.structure.reach_frames.clear();
        self.index_frame_children(0, module);
    }

    /// Gives each instance of a module with no result that `module`, the module of the frame `frame`, places in its body the next
    /// index among the children of the body being lowered, one iteration of a generation each: a read of `c.x` names the child
    /// by it before the child is lowered. The generation and the params of the frame are the active ones. A placement written in
    /// an `analog` block takes its index where its statement is lowered (`place_in_block`).
    pub(super) fn index_frame_children(&mut self, frame: usize, module: DeclarationId) {
        let keys = self.frame_bindings(frame);
        for call in self.children_written_by(module, &keys) {
            let owner = self.state.design.expression_node(call).owner;
            for iteration in self.iterations_around(call) {
                let mut bindings = keys.clone();
                for (variable, value) in &iteration.values {
                    bindings.bind(*variable, TypeConstant::Integer(*value));
                }
                // a placement in an arm a `const` condition does not take places nothing (`conditional_arms.rs`)
                if !self.is_pruned(module, call, &bindings) {
                    let key = PlacementKey { call, iteration: self.iteration_ordinals(owner, &iteration) };
                    let index = self.next_child_index();
                    self.state.structure.child_indices.insert((frame, key), index);
                }
            }
        }
    }

    /// The index the next child of the body being lowered takes.
    fn next_child_index(&mut self) -> u32 {
        let index = self.state.structure.next_child;
        self.state.structure.next_child += 1;
        index
    }

    /// The placements `module` writes that are children of the body, in source order, its template params holding `keys`: those of a
    /// module with no result, outside its `analog` blocks. One of a module with a result is an operator, lowered in the body
    /// (`hoist.rs`); one of a module the type checker did not reach was refused already.
    fn children_written_by(&self, module: DeclarationId, keys: &Bindings) -> Vec<BodyExpressionId> {
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return Vec::new() };
        data.instances.iter().copied().filter(|call| self.placed_module(*call, keys).is_some() && self.hoisted_callee(*call).is_none() && !self.is_written_in_analog(*call)).collect()
    }

    /// The iterations of the generation around the placement `call`, in the generation unrolled now: one with no loop outside
    /// generation, none for an arm that is not elaborated.
    fn iterations_around(&self, call: BodyExpressionId) -> Vec<Iteration> {
        self.state.structure.generated.of(self.state.design.expression_node(call).owner).cloned().unwrap_or_else(|| vec![Iteration::default()])
    }

    /// The behavior block `call` is written in; `None` for a placement of a module body.
    fn block_around(&self, call: BodyExpressionId) -> Option<DeclarationId> {
        let mut at = Some(self.state.design.expression_node(call).owner);
        while let Some(declaration) = at {
            match self.state.design.declaration_data(declaration).kind {
                DeclarationKind::Behavior(_) => return Some(declaration),
                DeclarationKind::Module(_) => return None,
                _ => at = self.state.design.declaration_data(declaration).parent,
            }
        }
        None
    }

    /// Whether the placement `call` is written in an `analog` block: a statement of the block, lowered with it, so a loop around
    /// it places one instance for each iteration it is unrolled into.
    fn is_written_in_analog(&self, call: BodyExpressionId) -> bool {
        self.block_around(call).is_some_and(|block| matches!(&self.state.design.declaration_data(block).kind, DeclarationKind::Behavior(behavior) if behavior.kind == BehaviorKind::Analog))
    }

    /// Lowers the placements of `module`, the module of the frame `scope.frame`, that are children of the body, in source order:
    /// each a `Child` of the body under the index `index_frame_children` gave it, and the plan placement reads. The children
    /// of an operator are named under it (`x.r1`).
    pub(super) fn lower_children(&mut self, scope: &ElaboratorScope, module: DeclarationId) {
        let frame = scope.values.frame;
        let mut ordinals: Vec<(DeclarationId, u32)> = Vec::new();
        let mut placing = self.placing_scope(ElaboratorScope::sub_scope(scope));
        for call in self.children_written_by(module, &placing.values.keys) {
            let Some(child_module) = self.placed_module(call, &placing.values.keys) else { continue };
            let owner = self.state.design.expression_node(call).owner;
            // a placement in generation is one child per iteration, named by its ordinals (`sec[1]`); an arm not elaborated has none
            for iteration in self.iterations_around(call) {
                let ordinal = match ordinals.iter_mut().find(|(m, _)| *m == child_module) {
                    Some((_, k)) => {
                        *k += 1;
                        *k
                    }
                    None => {
                        ordinals.push((child_module, 0));
                        0
                    }
                };
                // a placement in an arm a `const` condition does not take has no index, and keeps its ordinal
                let key = PlacementKey { call, iteration: self.iteration_ordinals(owner, &iteration) };
                let Some(index) = self.state.structure.child_indices.get(&(frame, key)).copied() else { continue };
                for (variable, value) in &iteration.values {
                    placing.values.unrolled.bind(*variable, TypeConstant::Integer(*value));
                }
                placing.digital.ordinals = iteration.ordinals.clone();
                let name = format!("{}{}", self.placement_name(call, child_module, ordinal), iteration.subscripts());
                self.place_child_at(&placing, (call, child_module), &name, index);
                placing.digital.ordinals.clear();
                for (variable, _) in &iteration.values {
                    placing.values.unrolled.unbind(*variable);
                }
            }
        }
    }

    /// `placing`, a scope that holds no local, as the one the arguments and the param values of a child its frame places are lowered
    /// in: the names of the frame, over the params its placement bound to constants.
    fn placing_scope(&self, mut placing: ElaboratorScope) -> ElaboratorScope {
        let frame = placing.values.frame;
        if frame != 0 {
            placing.values.keys = self.frame_bindings(frame);
            placing.values.file = self.state.design.declaration_data(self.state.structure.frames[frame].module).file;
        }
        placing
    }

    /// Lowers the placement `call` of `module` as the child `index` of the body, named `name` in the frame `scope.frame`. A failure
    /// reported why, and leaves the index to no child (`take_children`).
    fn place_child_at(&mut self, scope: &ElaboratorScope, (call, module): (BodyExpressionId, DeclarationId), name: &str, index: u32) {
        let name = format!("{}{name}", self.state.structure.frames[scope.values.frame].prefix);
        if let Some(lowered) = self.lower_child(scope, (call, module), name, index) {
            self.state.structure.placed_children.insert(index, lowered);
        }
    }

    /// Whether `expression`, a statement of an `analog` block or the value a `let` of one binds, places a module with no result
    /// (§8.3.4, §10 rule 9): an instance, not a value.
    pub(in crate::elaboration) fn places_in_block(&self, scope: &ElaboratorScope, expression: BodyExpressionId) -> bool {
        let peeled = self.peel_parentheses(expression);
        scope.analog.in_analog_block
            && matches!(self.state.design.expression_node(peeled).kind, BodyExpressionKind::Call { .. })
            && self.placed_module(peeled, self.state.constants.frame_params()).is_some()
            && self.hoisted_callee(peeled).is_none()
    }

    /// The placement `expression`, a statement of an `analog` block (`places_in_block`), as a child of the body: one instance for
    /// each iteration of the loops unrolled around it, however many times its statement is lowered in one. An `analog` block a
    /// parent reads a `let` of (`reach/analog_reads.rs`) places nothing there: the child's own body did. `false` after a diagnostic.
    pub(in crate::elaboration) fn place_in_block(&mut self, scope: &ElaboratorScope, expression: BodyExpressionId) -> bool {
        let call = self.peel_parentheses(expression);
        let frame = scope.values.frame;
        if self.state.structure.frames[frame].is_reached() || !self.state.structure.frames[frame].block_placements.insert(call) {
            return true;
        }
        // a node a `let` of the block names is the node, and a constant one names its value (`standalone_scope`)
        let placing = self.placing_scope(AnalogLowering::standalone_scope(scope));
        let Some(module) = self.placed_module(call, self.state.constants.frame_params()) else { return false };
        let index = self.next_child_index();
        let subscripts: String = scope.values.loop_ordinals.iter().map(|ordinal| format!("[{ordinal}]")).collect();
        let name = format!("{}{subscripts}", self.placement_name(call, module, self.block_ordinal(frame, call, module)));
        self.place_child_at(&placing, (call, module), &name, index);
        self.state.structure.placed_children.contains_key(&index)
    }

    /// The position of the placement `call` of `module` among those of it that the module of the frame `frame` writes.
    fn block_ordinal(&self, frame: usize, call: BodyExpressionId, module: DeclarationId) -> u32 {
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(self.state.structure.frames[frame].module).kind else { return 0 };
        let keys = self.state.constants.frame_params();
        data.instances.iter().take_while(|written| **written != call).filter(|written| self.placed_module(**written, keys) == Some(module)).count() as u32
    }

    /// The children of the body, in order of index, and their plans. An index whose placement failed (a diagnostic was reported)
    /// is no child: the indices after it move down, in every table that names a child by index.
    pub(super) fn take_children(&mut self) -> (Vec<Child>, Vec<ChildPlan>) {
        let placed = std::mem::take(&mut self.state.structure.placed_children);
        let kept: BTreeMap<u32, u32> = placed.keys().enumerate().map(|(position, index)| (*index, position as u32)).collect();
        let moved = |child: &mut u32| match kept.get(child) {
            Some(position) => {
                *child = *position;
                true
            }
            None => false,
        };
        let structure = &mut self.state.digital.structure;
        structure.child_carriers.retain_mut(|(child, _)| moved(child));
        structure.child_windows.retain_mut(|(child, _)| moved(child));
        structure.child_params.retain_mut(|(child, _, _)| moved(child));
        structure.reaches.retain_mut(|reach| moved(&mut reach.child));
        placed.into_values().unzip()
    }

    /// The `{ name: value }` fields the placement `call` of `module` binds, in source order: the
    /// fields of the struct template it calls, else the block after the call; through an alias, the bindings of its chain
    /// first, each replaced by a later binding of its name (§8.6.6).
    pub(super) fn placement_fields(&self, call: BodyExpressionId, module: DeclarationId) -> Vec<BodyFieldInitializer> {
        let BodyExpressionKind::Call { callee, params, .. } = &self.state.design.expression_node(call).kind else { return Vec::new() };
        // `(Cell { cs: 2.0 })(x)`: the template written in place, through parentheses
        let head = self.peel_parentheses(*callee);
        let written = match &self.state.design.expression_node(head).kind {
            BodyExpressionKind::Struct { fields, class: StructClass::Template(m), .. } if *m == module => fields.clone(),
            _ => params.clone().unwrap_or_default(),
        };
        self.state.design.fields_through_alias(self.state.design.alias_named_by(head), &written)
    }

    /// The values the key params of `module` take at the placement written with `fields`: the value
    /// written, evaluated over the key params of the placing body (`scope.keys`), else the default.
    /// `None` after a diagnostic (`E0319` for a key param with neither).
    pub(super) fn child_key_values(&mut self, scope: &ElaboratorScope, (module, instance): (DeclarationId, Option<&FunctionInstance>), (fields, arguments): (&[BodyFieldInitializer], &[crate::pom::BodyArgument]), file: FileId, span: crate::msl::Span) -> Option<Bindings> {
        let mut values = Bindings::new();
        let ports: Vec<DeclarationId> = self.state.design.declaration_data(module).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_))).collect();
        for key in self.state.structure.keys.of(module).to_vec() {
            // a value input that fixes structure is given by the argument at its port (`hoist.rs`)
            let given = match ports.iter().position(|port| *port == key) {
                Some(position) => arguments.get(position).map(|argument| argument.value),
                None => fields.iter().find(|f| f.resolution == PomResolution::Declaration(key)).map(|field| field.value),
            };
            let written = match given {
                Some(value) => match self.fold_param_value(value, &scope.values.keys.overlaid(&scope.values.unrolled)) {
                    Ok(value) => Some(value),
                    Err(fault) => {
                        self.const_fault(&fault, "the value of a param that fixes structure");
                        return None;
                    }
                },
                None => None,
            };
            let value = self.key_value((module, instance), key, written, &values, (file, span))?;
            self.bind_param(&mut values, key, value);
        }
        Some(values)
    }

    /// The value key param `key` of `module` takes at a placement: `written`, else the default, folded over the key params
    /// before it (`earlier`) when it reads them (§8.1.16). `None` after `E0319` for a key param with neither, or after the
    /// diagnostic of a default that does not fold.
    fn key_value(&mut self, (module, instance): (DeclarationId, Option<&FunctionInstance>), key: DeclarationId, written: Option<TypeConstant>, earlier: &Bindings, (file, span): (FileId, crate::msl::Span)) -> Option<TypeConstant> {
        // an instance of a generic module has the plans of its own arguments (`generic_bodies.rs`)
        if let Some(instance) = instance {
            self.plan_instance_params(module, instance);
        }
        let plan = self.plans_of(module, instance).and_then(|plans| plans.iter().find(|p| p.declaration == key)).cloned();
        let default = match (written, plan) {
            (None, Some(plan)) => match self.default_at(&plan, earlier) {
                Ok(default) => default,
                Err(fault) => {
                    self.const_fault(&fault, "a param default");
                    return None;
                }
            },
            _ => None,
        };
        match written.or(default) {
            Some(value) => Some(value),
            None => {
                let name = self.state.design.declaration_data(key).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
                self.report(file, Diagnostic::new("E0319", format!("the placement leaves the required param `{name}` unbound"), span, "required param not bound"));
                None
            }
        }
    }

    /// Whether the placement `call` is written through an expression that is no name (`(if c { .. } else { .. })(x)`): a choice of
    /// templates, whose head folds at elaboration (§8.4.6).
    pub(super) fn has_an_expression_head(&self, call: BodyExpressionId) -> bool {
        let BodyExpressionKind::Call { callee, class: CallClass::Instance { module: Some(_), via: None }, .. } = &self.state.design.expression_node(call).kind else { return false };
        matches!(self.state.design.expression_node(self.peel_parentheses(*callee)).kind, BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Index { .. })
    }

    /// The template a placement through a template value places (§8.4.4, §8.4.9): the value the param of module type holds in the
    /// body being lowered (`cell(c)`, : the default or the parent's binding), or the value the head of the placement folds to
    /// over the key params (`C1(c)`, `nch(l, w)(d, g, s, b)`). `Ok(None)` when `class` is a placement of a module by name or of a
    /// template written in place; `Err` after the diagnostic of a head that does not fold.
    pub(super) fn template_through(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, class: &CallClass) -> Result<Option<TemplateValue>, ()> {
        let CallClass::Instance { module: placed, via } = class else { return Ok(None) };
        // a placement in the body of a hoisted module reads the params its own placement bound, not the keys of the body that holds it
        let keys = if scope.values.frame == 0 { scope.values.keys.clone() } else { self.frame_bindings(scope.values.frame) };
        match via {
            Some(via) if placed.is_some_and(|placed| *via == placed) => return Ok(None),
            Some(via) if self.is_module_param(*via) => return Ok(keys.get(*via).and_then(|number| self.state.constants.templates().get(number)).cloned()),
            Some(_) => {}
            // a choice of templates written as the head folds as any head does; a module named by its path places by name
            None if !self.has_an_expression_head(call) => return Ok(None),
            None => {}
        }
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(call).kind else { return Ok(None) };
        let folded = self.fold_param_value(*callee, &keys.overlaid(&scope.values.unrolled));
        match folded {
            Ok(number) => Ok(self.state.constants.templates().get(number).cloned()),
            Err(fault) => {
                self.const_fault(&fault, "the head of a placement through a template");
                Err(())
            }
        }
    }

    /// The values the key params of `module` take at the placement `call`: the template's when the placement goes through one,
    /// else the ones its block writes (`child_key_values`). `None` after a diagnostic.
    pub(super) fn placement_key_values(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, module: DeclarationId, span: crate::msl::Span) -> Option<Bindings> {
        let BodyExpressionKind::Call { class, .. } = self.state.design.expression_node(call).kind.clone() else { return None };
        let instance = if self.is_generic_module(module) { Some(self.placement_instance(scope, call, module)?) } else { None };
        match self.template_through(scope, call, &class) {
            Err(()) => None,
            Ok(Some(template)) => self.template_values(&template, instance.as_ref(), scope.values.file, span).map(|(_, keys)| keys),
            Ok(None) => {
                let fields = self.placement_fields(call, module);
                let BodyExpressionKind::Call { arguments, .. } = self.state.design.expression_node(call).kind.clone() else { return None };
                self.child_key_values(scope, (module, instance.as_ref()), (&fields, &arguments), scope.values.file, span)
            }
        }
    }

    /// What a placement through a template gives its module: the constant of each param the block
    /// binds, as `lower_child` keeps them, and the values of the module's key params.
    fn template_values(&mut self, template: &TemplateValue, instance: Option<&FunctionInstance>, file: FileId, span: crate::msl::Span) -> Option<(Vec<(u32, Option<TypeConstant>, BodyExpressionId)>, Bindings)> {
        let params: Vec<DeclarationId> = self.state.design.declaration_data(template.module).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Param(_))).collect();
        let constants = match self.template_constants(template) {
            Ok(constants) => constants,
            Err(fault) => {
                self.const_fault(&fault, "a param value of a template");
                return None;
            }
        };
        let given: Vec<(u32, Option<TypeConstant>, BodyExpressionId)> = constants.iter().filter_map(|(param, value, expr)| Some((params.iter().position(|p| p == param)? as u32, Some(*value), *expr))).collect();
        let mut keys = Bindings::new();
        for key in self.state.structure.keys.of(template.module).to_vec() {
            let written = constants.iter().find(|(param, _, _)| *param == key).map(|(_, value, _)| *value);
            let value = self.key_value((template.module, instance), key, written, &keys, (file, span))?;
            self.bind_param(&mut keys, key, value);
        }
        Some((given, keys))
    }

    /// Lowers a module placement to a child named `name` in the body and its plan, recording carrier bindings and windows.
    /// Returns `None` when the placement or its bindings cannot be lowered.
    fn lower_child(&mut self, scope: &ElaboratorScope, (call, module): (BodyExpressionId, DeclarationId), name: String, index: u32) -> Option<(Child, ChildPlan)> {
        let node = self.state.design.expression_node(call).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        let BodyExpressionKind::Call { arguments: args, class, .. } = &node.kind else { return None };
        if !self.is_placement_of(class, module) {
            self.refuse(file, node.span, StructureForm::PlacementThroughTemplateValue);
            return None;
        }
        let Ok(through) = self.template_through(scope, call, class) else { return None };
        let fields = if through.is_some() { Vec::new() } else { self.placement_fields(call, module) };
        let ports: Vec<DeclarationId> = self.state.design.declaration_data(module).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_))).collect();
        let (bound, ok) = self.bind_child_ports(scope, &name, &ports, args);
        let PortBindings { terminals, carriers, windows } = bound;
        let instance = if self.is_generic_module(module) { Some(self.placement_instance(scope, call, module)?) } else { None };
        let (mut given, key_values) = self.child_given_and_keys(scope, (module, instance.as_ref()), (through, (&fields, args), ok), index, (file, node.span))?;
        given.extend(self.lower_given_inputs(scope, file, module, index, args)?);
        if !self.port_shapes_agree(scope, &ports, args, &key_values) {
            return None;
        }
        let (_, body) = self.request_body(module, instance.as_ref(), &key_values)?;
        let params = given.iter().filter_map(|(index, value, _)| value.map(|v| (*index, v))).collect();
        let origin = self.state.locator.origin(file, node.span);
        // The slots of the child's own nodes are added once every body is built (`pad_child_nodes`).
        let child = Child { name: name.clone(), body, nodes: terminals.clone(), params, origin };
        // The authored child shows the carriers it connects (ir-rust "Left for msl-digital").
        if !carriers.is_empty() {
            self.state.digital.structure.child_carriers.push((index, carriers.clone()));
        }
        // the part of an array of carriers each port is given (`elements.rs`)
        if windows.iter().any(Option::is_some) {
            self.state.digital.structure.child_windows.push((index, windows));
        }
        Some((child, ChildPlan { name, module, instance, body, terminals, carriers, given, call, unrolled: scope.values.unrolled.clone(), frames: self.operator_params(scope.values.frame) }))
    }

    /// Whether the call class `class` places `module` itself, or a module-valued parameter (a placement through a template value).
    fn is_placement_of(&self, class: &CallClass, module: DeclarationId) -> bool {
        match class {
            CallClass::Instance { module: Some(m), .. } => *m == module,
            CallClass::Instance { module: None, via: Some(via) } => self.is_module_param(*via),
            _ => false,
        }
    }

    /// The terminals the argument `arg` at an array port of nodes connects, element by element: `[a, b]` written in place binds
    /// each element as one node at a node port (§8.1.10), an array of nodes or a sub-array of one its nodes in order. Read in the
    /// frame of `scope`, the placer's. `None` after a diagnostic, every element reported.
    pub(in crate::elaboration) fn array_port_terminals(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Vec<Terminal>> {
        let peeled = self.peel_parentheses(arg);
        let BodyExpressionKind::Array(items) = self.state.design.expression_node(peeled).kind.clone() else { return self.digital().node_array_terminals(scope, arg) };
        let lowered: Vec<Option<Terminal>> = items.iter().map(|item| self.analog().lower_terminal(scope, *item)).collect();
        lowered.into_iter().collect()
    }

    /// The bindings of the child `name`'s `ports` to the placement's arguments, and whether every port bound (`false` after a diagnostic).
    fn bind_child_ports(&mut self, scope: &ElaboratorScope, name: &str, ports: &[DeclarationId], args: &[crate::pom::BodyArgument]) -> (PortBindings, bool) {
        let mut ok = true;
        let mut bound = PortBindings { terminals: Vec::new(), carriers: Vec::new(), windows: Vec::new() };
        for (port, arg) in ports.iter().zip(args) {
            // a value input is a param of the instance, given by `lower_given_inputs`
            if self.is_value_input(*port) {
                continue;
            }
            // a bundle port is given each field in turn (`bundles.rs`)
            if self.state.design.is_bundle_owner(*port) {
                ok &= self.bind_bundle_port(scope, name, *port, arg.value, &mut bound);
                continue;
            }
            let (terminals, carriers, windows) = (&mut bound.terminals, &mut bound.carriers, &mut bound.windows);
            if self.state.types.node_array(*port).is_some() {
                match self.array_port_terminals(scope, arg.value) {
                    Some(nodes) => terminals.extend(nodes),
                    None => ok = false,
                }
                continue;
            }
            // a port of an array of length 0 has no carrier in the child, so it binds nothing (§1.2.3)
            if self.state.types.carrier_array(*port).is_some_and(CheckedType::has_fixed_zero_length) {
                continue;
            }
            if self.state.types.carrier(*port).is_some() {
                match self.lower_carrier_argument(scope, name, *port, arg.value) {
                    Some((carrier, window)) => {
                        if matches!(&self.state.design.declaration_data(*port).kind, DeclarationKind::Port(data) if data.direction == Some(crate::pom::Direction::Out)) {
                            self.state.digital.structure.handed.push((carrier, window));
                            let span = self.state.design.expression_node(arg.value).span;
                            let reach = crate::elaboration::digital::drive_overlaps::ElementReach::of_window(window);
                            self.state.digital.structure.drive_sites.push(crate::elaboration::digital::drive_overlaps::DriveSite { carrier, reach, fields: Vec::new(), way: crate::elaboration::digital::drive_overlaps::DriveWay::Handed, file: scope.values.file, span });
                        }
                        carriers.push(Some(carrier));
                        windows.push(window);
                    }
                    None => ok = false,
                }
                continue;
            }
            // a reached node (`c0.sn`) is bound once its child is placed; placement places that child first (`place.rs`)
            match self.analog().lower_terminal(scope, arg.value) {
                Some(terminal) => terminals.push(terminal),
                None => ok = false,
            }
        }
        (bound, ok)
    }

    /// The given parameters and the key values of the child at `index`: from its template value when it is placed through one, from
    /// its fields otherwise. `ports_bound` is the verdict of the port bindings, checked once the given parameters are lowered.
    /// `None` after a diagnostic.
    fn child_given_and_keys(&mut self, scope: &ElaboratorScope, (module, instance): (DeclarationId, Option<&FunctionInstance>), (through, (fields, arguments), ports_bound): (Option<TemplateValue>, (&[BodyFieldInitializer], &[crate::pom::BodyArgument]), bool), index: u32, (file, span): (FileId, crate::msl::Span)) -> Option<(Vec<(u32, Option<TypeConstant>, BodyExpressionId)>, Bindings)> {
        let mut ok = ports_bound;
        let templated = match &through {
            Some(template) => match self.template_values(template, instance, file, span) {
                Some(values) => Some(values),
                None => return None,
            },
            None => None,
        };
        let given = match &templated {
            Some((given, _)) => Some(given.clone()),
            None => self.lower_given(scope, file, module, index, fields),
        };
        let given = match given {
            Some(given) => given,
            None => {
                ok = false;
                Vec::new()
            }
        };
        if !ok {
            return None;
        }
        let key_values = match templated {
            Some((_, keys)) => keys,
            None => self.child_key_values(scope, (module, instance), (fields, arguments), file, span)?,
        };
        Some((given, key_values))
    }

    /// Whether every array argument of the placement agrees in shape with its port, under the key values.
    fn port_shapes_agree(&mut self, scope: &ElaboratorScope, ports: &[DeclarationId], args: &[crate::pom::BodyArgument], key_values: &Bindings) -> bool {
        let mut shapes_agree = true;
        for (port, arg) in ports.iter().zip(args) {
            shapes_agree &= self.digital().check_array_argument(scope, *port, arg.value, key_values);
        }
        shapes_agree
    }

    /// The carrier of the parent an argument at the carrier port `port` of the placement
    /// `instance` is bound to: the carrier it names, or for an expression at an `in` port the
    /// carrier of its anonymous definition (§8.2.9). `None` after a diagnostic.
    pub(super) fn lower_carrier_argument(&mut self, scope: &ElaboratorScope, instance: &str, port: DeclarationId, arg: BodyExpressionId) -> Option<(u32, Option<piperine_ir::CarrierWindow>)> {
        let node = self.state.design.expression_node(arg).clone();
        // a carrier declared inside generation, named inside its loops, is the iteration's element (§8.2.23)
        let generated = !self.digital().generated_carrier_levels(scope, arg).is_empty();
        // a field of a bundle of this module (`column.wl`) is a carrier of its own (`pom/bundles.rs`); a field of an element of an
        // array of bundles (`lanes[k].a`) is the window of that element of its leaf
        if let Some(place) = self.bundle_leaf(scope, arg)
            && let Some(index) = self.state.structure.frames.get(scope.values.frame).and_then(|f| f.carriers.get(&place.declaration)).copied()
        {
            if place.elements.is_empty() {
                return Some((index, None));
            }
            return self.digital().carrier_window(scope, arg).flatten();
        }
        if !generated
            && let BodyExpressionKind::Path(path) = &node.kind
            && let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution)
            && let Some(index) = self.state.structure.frames.get(scope.values.frame).and_then(|f| f.carriers.get(&decl))
        {
            return Some((*index, None));
        }
        // an element `x[k]` or a sub-array `g[r]` of an array of carriers: the carrier and its window
        if (generated || matches!(node.kind, BodyExpressionKind::Index { .. }))
            && let Some(found) = self.digital().carrier_window(scope, arg)
        {
            return found;
        }
        match &self.state.design.declaration_data(port).kind {
            DeclarationKind::Port(p) if p.direction == Some(crate::pom::Direction::In) => self.digital().anonymous_definition(scope, instance, port, arg).map(|carrier| (carrier, None)),
            // The checker refuses an expression at an `out` port first (`E0314`).
            _ => {
                self.refuse(scope.values.file, node.span, StructureForm::ExpressionAtOutCarrierPort);
                None
            }
        }
    }

    /// The name of the `let` that binds the placement, in the body of its module or in a block, else `<module>#<k>` (§21 rule 3).
    fn placement_name(&self, call: BodyExpressionId, module: DeclarationId, ordinal: u32) -> String {
        if let Some(name) = self.let_name(call) {
            return name;
        }
        format!("{}#{ordinal}", self.state.design.declaration_data(module).name.as_ref().map_or("", |n| n.text.as_str()))
    }

    /// The name of the `let` whose whole value is the placement `call`, parentheses aside; `None` for a placement no `let` names.
    pub(super) fn let_name(&self, call: BodyExpressionId) -> Option<String> {
        let owner = self.state.design.expression_node(call).owner;
        let pattern = match &self.state.design.declaration_data(owner).kind {
            DeclarationKind::Let(written) if self.peel_parentheses(written.value) == call => written.pattern,
            _ => self.block_let(call)?,
        };
        match &self.state.design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { name, sub: None, .. } => Some(name.text.clone()),
            _ => None,
        }
    }

    /// The pattern of the `let` statement of a behavior block whose whole value is `call`.
    fn block_let(&self, call: BodyExpressionId) -> Option<PatternId> {
        let DeclarationKind::Behavior(behavior) = &self.state.design.declaration_data(self.block_around(call)?).kind else { return None };
        crate::pom::BodyWalk::new(self.state.design).nested_statements(&behavior.body).into_iter().find_map(|statement| match &self.state.design.statement_node(statement).kind {
            BodyStatementKind::Let { pattern, initial_value: Some(value), .. } if self.peel_parentheses(*value) == call => Some(*pattern),
            _ => None,
        })
    }

    /// The param values the placement `child` writes, each folded when it reads no param of the
    /// parent; one that does is lowered over the parent's params and kept beside the child as a
    /// `ChildValue::Expression`. `None` after a diagnostic.
    fn lower_given(&mut self, scope: &ElaboratorScope, file: FileId, module: DeclarationId, child: u32, fields: &[BodyFieldInitializer]) -> Option<Vec<(u32, Option<TypeConstant>, BodyExpressionId)>> {
        let params: Vec<DeclarationId> = self.state.design.declaration_data(module).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Param(_))).collect();
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        let mut ok = true;
        for field in fields {
            let index = match field.resolution {
                PomResolution::Declaration(d) => params.iter().position(|p| *p == d),
                _ => None,
            };
            let Some(index) = index else {
                self.refuse_with(file, field.span, StructureForm::PlacementThatSets, [field.name.text.to_string()]);
                ok = false;
                continue;
            };
            if !seen.insert(index) {
                self.report(file, Diagnostic::new("E0320", format!("the param `{}` is given twice", field.name.text), field.span, "param given twice"));
                ok = false;
                continue;
            }
            // the params of an operator the child is placed in are the constants its own placement bound
            let bindings = if scope.values.frame != 0 || self.is_template_param(params[index]) { scope.values.keys.clone() } else { Bindings::new() }.overlaid(&scope.values.unrolled);
            match self.lower_given_value(scope, file, child, (index as u32, field.value), &bindings) {
                Some(given) => out.push(given),
                None => ok = false,
            }
        }
        ok.then_some(out)
    }

    /// The values the placement `child` of `module` gives its value inputs, each a param of the instance after the module's own
    /// (`hoist.rs`), lowered as [`lower_given`](Self::lower_given) lowers a param value. An input left out takes its default.
    /// `None` after a diagnostic.
    fn lower_given_inputs(&mut self, scope: &ElaboratorScope, file: FileId, module: DeclarationId, child: u32, args: &[crate::pom::BodyArgument]) -> Option<Vec<(u32, Option<TypeConstant>, BodyExpressionId)>> {
        let first = self.state.design.declaration_data(module).children.iter().filter(|c| matches!(self.state.design.declaration_data(**c).kind, DeclarationKind::Param(_))).count();
        let inputs = self.value_inputs_of(module);
        let ports: Vec<DeclarationId> = self.state.design.declaration_data(module).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_))).collect();
        let mut out = Vec::new();
        let mut ok = true;
        for (offset, input) in inputs.iter().enumerate() {
            let Some(arg) = ports.iter().position(|p| p == input).and_then(|position| args.get(position)) else { continue };
            let bindings = Bindings::new().overlaid(&scope.values.unrolled);
            match self.lower_given_value(scope, file, child, ((first + offset) as u32, arg.value), &bindings) {
                Some(given) => out.push(given),
                None => ok = false,
            }
        }
        ok.then_some(out)
    }

    /// The value `expr` gives the param at `index` of the placement `child`: folded over `bindings` when it reads no param of the
    /// parent; one that does is lowered over the parent's params and kept beside the child as a `ChildValue::Expression`.
    /// `None` after a diagnostic.
    fn lower_given_value(&mut self, scope: &ElaboratorScope, file: FileId, child: u32, (index, expr): (u32, BodyExpressionId), bindings: &Bindings) -> Option<(u32, Option<TypeConstant>, BodyExpressionId)> {
        match self.fold_param_value(expr, bindings) {
            Ok(value) => Some((index, Some(value), expr)),
            // A value over the parent's params (`{ r: r_top }`, `{ l }`): the authored child
            // shows the expression, the instance table the constant of each instance.
            Err(ConstFault::UnboundParam { .. }) => {
                let mut sub = ElaboratorScope::sub_scope(scope);
                match self.values().lower_expression(&mut sub, expr) {
                    Some(value) if sub.values.locals.is_empty() => {
                        self.state.digital.structure.child_params.push((child, index, ChildValue::Expression(value)));
                        Some((index, None, expr))
                    }
                    Some(_) => {
                        self.elaboration.refuse(file, self.state.design.expression_node(expr).span, StructureForm::LetInParamValue);
                        None
                    }
                    None => None,
                }
            }
            Err(fault) => {
                self.const_fault(&fault, "a param value");
                None
            }
        }
    }

}
