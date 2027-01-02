//! The placements a module writes: each one a `Child` of its body, the tree the device author
//! wrote. A child names its module's body, the terminals and carriers of the parent it connects,
//! and the param values the placement gives: a constant where the value folds alone, else the
//! expression over the parent's params (`ChildValue::Expression`, beside the child, contract D4), which
//! placement evaluates per instance into the flat table.

use super::StructureLowering;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{FrozenParam, BuildFunctionSpec, Child, ChildValue, Expression, ExpressionId, Local, TypeConstant, NodeRole, Terminal};

use super::anonymous::WrittenPlacements;
use super::body::ParamPlan;
use super::bundles::{LeafSource, PlacedModule, PortBindings};
use super::frame_params::FrameParams;
use super::hoist::PlacementKey;
use super::multipliers::{Multiplier, MultiplierSource};
use crate::elaboration::constants::{Bindings, ConstFault, HeldVariant};
use super::generation::Iteration;
use crate::elaboration::functions::instances::FunctionInstance;
use crate::elaboration::elaborator::ElaboratorScope;
use super::templates::TemplateValue;
use crate::msl::Diagnostic;
use crate::pom::{BehaviorKind, CallClass, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, FileId, PomResolution};
use crate::types::{CheckedType, Substitution};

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
    /// What a function value the parent passes on captured (`callables.rs`), as (index in the child's params, index in the parent's,
    /// the read of the captured name): each instance of the child takes the value its parent holds.
    pub(in crate::elaboration) passed: Vec<(u32, u32, BodyExpressionId)>,
    /// The call expression of the placement.
    pub(in crate::elaboration) call: BodyExpressionId,
    /// The loop variables of the generation the placement is written in, each the iteration's constant: what a value of `given`
    /// that reads the parent's params reads besides them (`k: m + (j as f64)`).
    pub(in crate::elaboration) unrolled: Bindings,
    /// The params of the operators the child is placed in, outermost first (`frame_params.rs`): what a value of `given` reads in
    /// place of the parent's params; empty for a child the parent's own module places.
    pub(in crate::elaboration) frames: Vec<FrameParams>,
    /// The instances around the child that stand for more than one copy, the outermost first, each with where the body reads its params
    /// (`multipliers.rs`): the child's body takes them after its own.
    pub(super) multipliers: Vec<(Multiplier, MultiplierSource)>,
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
                self.bind_iteration(&mut bindings, &iteration);
                // a placement in an arm a `const` condition does not take places nothing (`choices.rs`)
                if !self.reduced_choices(module, &bindings).pruned.contains(&call) {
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
        self.state.types.instances_of(module).into_iter().filter(|call| self.placed_module(*call, keys).is_some() && self.hoisted_callee(*call).is_none() && !self.is_written_in_analog(*call)).collect()
    }

    /// The iterations of the generation around the placement `call`, in the generation unrolled now: one with no loop outside
    /// generation, none for an arm that is not elaborated.
    fn iterations_around(&self, call: BodyExpressionId) -> Vec<Iteration> {
        self.state.structure.generated.of(self.state.design.expression_node(call).owner).cloned().unwrap_or_else(|| vec![Iteration::default()])
    }

    /// Whether the placement `call` is written in an `analog` block: a statement of the block, lowered with it, so a loop around
    /// it places one instance for each iteration it is unrolled into.
    fn is_written_in_analog(&self, call: BodyExpressionId) -> bool {
        WrittenPlacements::block_around(self.state.design, call).is_some_and(|block| matches!(&self.state.design.declaration_data(block).kind, DeclarationKind::Behavior(behavior) if behavior.kind == BehaviorKind::Analog))
    }

    /// Lowers the placements of `module`, the module of the frame `scope.frame`, that are children of the body, in source order:
    /// each a `Child` of the body under the index `index_frame_children` gave it, and the plan placement reads. The children
    /// of an operator are named under it (`x.r1`).
    pub(super) fn lower_children(&mut self, scope: &ElaboratorScope, module: DeclarationId) {
        let frame = scope.values.frame;
        let mut placing = self.placing_scope(ElaboratorScope::sub_scope(scope));
        for call in self.children_written_by(module, &placing.values.keys) {
            let Some(child_module) = self.placed_module(call, &placing.values.keys) else { continue };
            let owner = self.state.design.expression_node(call).owner;
            // a placement in generation is one child per iteration, named by its ordinals (`sec[1]`); an arm not elaborated has none
            for iteration in self.iterations_around(call) {
                // a placement in an arm a `const` condition does not take has no index, and keeps its position (`anonymous.rs`)
                let key = PlacementKey { call, iteration: self.iteration_ordinals(owner, &iteration) };
                let Some(index) = self.state.structure.child_indices.get(&(frame, key)).copied() else { continue };
                let outside = placing.values.unrolled.clone();
                self.enter_iteration(&mut placing, &iteration);
                // the names the patterns of the arms around the placement bind are constants of it (`choices.rs`)
                let names = self.reduced_choices(module, &self.frame_bindings(frame).overlaid(&placing.values.unrolled)).names;
                placing.values.unrolled = placing.values.unrolled.overlaid(&names);
                let loops = iteration.ordinals.iter().map(|(_, ordinal)| u64::from(*ordinal)).collect();
                let name = self.instance_name(module, call, loops);
                self.place_child_at(&mut placing, (call, child_module), &name, index);
                placing.digital.ordinals.clear();
                placing.values.unrolled = outside;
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
    fn place_child_at(&mut self, scope: &mut ElaboratorScope, (call, module): (BodyExpressionId, DeclarationId), name: &str, index: u32) {
        let name = format!("{}{name}", self.state.structure.frames[scope.values.frame].prefix);
        if let Some(lowered) = self.lower_child(scope, (call, module), name, index) {
            self.state.structure.placed_children.insert(index, lowered);
        }
    }

    /// Whether `expression`, a statement of an `analog` block or the value a `let` of one binds, places a module with no result
    /// (§8.3.4, §10 rule 9): an instance, not a value.
    pub(in crate::elaboration) fn places_in_block(&self, scope: &ElaboratorScope, expression: BodyExpressionId) -> bool {
        let peeled = self.state.design.inside_parentheses(expression);
        scope.analog.in_analog_block
            && matches!(self.state.design.expression_node(peeled).kind, BodyExpressionKind::Call { .. })
            && self.placed_module(peeled, self.state.constants.frame_params()).is_some()
            && self.hoisted_callee(peeled).is_none()
    }

    /// The placement `expression`, a statement of an `analog` block (`places_in_block`), as a child of the body: one instance for
    /// each iteration of the loops unrolled around it, however many times its statement is lowered in one. An `analog` block a
    /// parent reads a `let` of (`reach/analog_reads.rs`) places nothing there: the child's own body did. `false` after a diagnostic.
    pub(in crate::elaboration) fn place_in_block(&mut self, scope: &ElaboratorScope, expression: BodyExpressionId) -> bool {
        let call = self.state.design.inside_parentheses(expression);
        let frame = scope.values.frame;
        if self.state.structure.frames[frame].is_reached() || !self.state.structure.frames[frame].block_placements.insert(call) {
            return true;
        }
        // the child is no code of the block: it reads no local of it, and a node, a carrier or an iterator a `let` of the block names
        // is what the name stands for
        let mut named = ElaboratorScope::sub_scope(scope);
        named.digital.no_locals = true;
        named.values.let_sources = scope.values.let_sources.clone();
        named.digital.handles = scope.digital.handles.clone();
        named.digital.element_nodes = scope.digital.element_nodes.clone();
        named.digital.references = scope.digital.references.clone();
        named.digital.array_indexes = scope.digital.array_indexes.clone();
        let mut placing = self.placing_scope(named);
        let Some(module) = self.placed_module(call, self.state.constants.frame_params()) else { return false };
        let index = self.next_child_index();
        let name = self.instance_name(self.state.structure.frames[frame].module, call, scope.values.loop_ordinals.clone());
        self.place_child_at(&mut placing, (call, module), &name, index);
        self.state.structure.placed_children.contains_key(&index)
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
        let head = self.state.design.same_value(*callee);
        let written = match &self.state.design.expression_node(head).kind {
            // `T { a } (c) { b }` is `T { a, b } (c)` (P5.5)
            BodyExpressionKind::Struct { .. } if let Some((m, fields)) = self.state.types.template_expression(head) && m == module => self.state.design.rebound_fields(fields, params.as_deref().unwrap_or(&[])),
            // the POM links the block of no placement the type of its head decides
            _ if self.state.types.is_typed_placement(call) => self.state.design.linked_params(module, params.as_deref().unwrap_or(&[]), self.state.design.expression_node(call).owner).0,
            _ => params.clone().unwrap_or_default(),
        };
        self.state.design.fields_through_alias(self.state.design.alias_named_by(head), &written)
    }

    /// The values the key params of `module` take at the placement written with `fields`: the value
    /// written, evaluated over the key params of the placing body (`scope.keys`), else the default.
    /// `None` after a diagnostic (`E0319` for a key param with neither).
    pub(super) fn child_key_values(&mut self, scope: &ElaboratorScope, (module, instance): (DeclarationId, Option<&FunctionInstance>), fields: &[BodyFieldInitializer], file: FileId, span: crate::msl::Span) -> Option<Bindings> {
        let mut values = Bindings::new();
        let substitution = self.placed_substitution(instance);
        self.hold_wanted_lengths((fields, &[]), None, &substitution, &scope.values.keys.overlaid(&scope.values.unrolled));
        let mut given = BTreeMap::new();
        for field in fields {
            if let PomResolution::Declaration(param) = field.resolution {
                given.entry(param).or_insert(field.value);
            }
        }
        for key in self.state.structure.keys.of(module).to_vec() {
            // a key by its variant alone needs no more of what it is given, which may hold what the run gives
            if let Some(value) = given.get(&key).copied()
                && let Some(held) = self.given_variant(key, value, &self.key_bindings(scope, key))
            {
                values.bind_variant(key, held);
                continue;
            }
            let written = match given.get(&key).copied() {
                Some(value) => match self.fold_param_value(value, &self.key_bindings(scope, key)) {
                    Ok(value) => Some(value),
                    Err(fault) => {
                        self.const_fault(&fault, "the value of a param that fixes structure");
                        return None;
                    }
                },
                None => None,
            };
            let value = self.key_value((module, instance), key, written, &values, (file, span))?;
            self.bind_key(&mut values, key, value);
        }
        Some(values)
    }

    /// The variant of `value`, what a placement gives the key param `key` whose variant alone is structural, where the
    /// bindings decide it; `None` for any other key, and where only the whole value tells.
    fn given_variant(&mut self, key: DeclarationId, value: BodyExpressionId, bindings: &Bindings) -> Option<HeldVariant> {
        let keys = &self.state.structure.keys;
        if !keys.is_variant(key) || keys.is_initial(key) {
            return None;
        }
        self.state.constants.held_variant(value, bindings)
    }

    /// The generic arguments of a module placed as `instance`: those of the body that places it when it is not generic.
    fn placed_substitution(&self, instance: Option<&FunctionInstance>) -> Substitution {
        instance.map_or_else(|| self.state.constants.substitution().clone(), |instance| self.instance_substitution(instance.item, &instance.arguments))
    }

    /// The value key param `key` of `module` takes at a placement: `written`, else the default, folded over the key params
    /// before it (`earlier`) when it reads them (§8.1.16). `None` after `E0319` for a key param with neither, or after the
    /// diagnostic of a default that does not fold.
    fn key_value(&mut self, (module, instance): (DeclarationId, Option<&FunctionInstance>), key: DeclarationId, written: Option<TypeConstant>, earlier: &Bindings, (file, span): (FileId, crate::msl::Span)) -> Option<TypeConstant> {
        // an instance of a generic module has the plans of its own arguments (`generic_bodies.rs`)
        if let Some(instance) = instance {
            self.plan_instance_params(module, instance);
        }
        let plan = self.plans_of(module, instance).and_then(|plans| plans.of(key)).cloned();
        let default = match (written, plan) {
            (None, Some(plan)) => match self.default_of_instance(instance, &plan, &self.default_bindings_of_key(key, earlier)) {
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

    /// The default of `plan`, a param of a module placed as `instance`, folded over the params before it (`earlier`) under the
    /// generic arguments of the instance, not those of the body that places it; a length in it is over those params as well.
    fn default_of_instance(&mut self, instance: Option<&FunctionInstance>, plan: &ParamPlan, earlier: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let own = instance.map_or_else(Substitution::new, |instance| self.instance_substitution(instance.item, &instance.arguments));
        let outer = (self.state.constants.set_substitution(own), self.state.constants.set_frame_params(earlier.clone()));
        let folded = self.default_at(plan, earlier);
        self.state.constants.set_substitution(outer.0);
        self.state.constants.set_frame_params(outer.1);
        folded
    }

    /// Whether the placement `call` is written through an expression that is no name (`(if c { .. } else { .. })(x)`, `(kit.cell)(x)`):
    /// a choice of templates or a part that holds one, whose head folds at elaboration (§8.4.6).
    pub(super) fn has_an_expression_head(&self, call: BodyExpressionId) -> bool {
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(call).kind else { return false };
        if !matches!(self.state.types.call_class(call), CallClass::Instance { module: Some(_), via: None }) {
            return false;
        }
        !matches!(self.state.design.expression_node(self.state.design.inside_parentheses(*callee)).kind, BodyExpressionKind::Path(_) | BodyExpressionKind::Struct { .. })
    }

    /// The template a placement through a template value places (§8.4.4, §8.4.9): the value the param of module type holds in the
    /// body being lowered (`cell(c)`, : the default or the parent's binding), or the value the head of the placement folds to
    /// over the key params (`C1(c)`, `nch(l, w)(d, g, s, b)`). `Ok(None)` when `class` is a placement of a module by name or of a
    /// template written in place; `Err` after the diagnostic of a head that does not fold.
    pub(super) fn template_through(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, class: &CallClass) -> Result<Option<TemplateValue>, ()> {
        let CallClass::Instance { module: placed, via } = class else { return Ok(None) };
        // a placement in the body of a hoisted module reads the params its own placement bound, not the keys of the body that holds it
        let keys = if scope.values.frame == 0 { scope.values.keys.clone() } else { self.frame_bindings(scope.values.frame) };
        // `t { p: v } (c)` with `t` holding a template: the params `t` bound stay, the ones the placement writes replace them
        if let Some(base) = self.applied_head(call) {
            let (head, value) = base;
            return match self.state.constants.template_of_declaration(head, value, &keys.overlaid(&scope.values.unrolled)) {
                Ok(number) => Ok(self.state.constants.templates().get(number).cloned()),
                Err(fault) => {
                    self.const_fault(&fault, "the head of a placement through a template");
                    Err(())
                }
            };
        }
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

    /// The head of the placement `call` when it applies a template value again (P5.5), with the declaration of that value.
    fn applied_head(&self, call: BodyExpressionId) -> Option<(BodyExpressionId, DeclarationId)> {
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(call).kind else { return None };
        let head = self.state.design.inside_parentheses(*callee);
        self.state.types.template_base(head).map(|base| (head, base))
    }

    /// The values the key params of `module` take at the placement `call`: the template's when the placement goes through one,
    /// else the ones its block writes (`child_key_values`). `None` after a diagnostic.
    pub(super) fn placement_key_values(&mut self, scope: &ElaboratorScope, call: BodyExpressionId, module: DeclarationId, span: crate::msl::Span) -> Option<Bindings> {
        let class = self.state.types.call_class(call);
        let instance = if self.is_generic_module(module) { Some(self.placement_instance(scope, call, module)?) } else { None };
        match self.template_through(scope, call, &class) {
            Err(()) => None,
            Ok(Some(template)) => {
                let fields = self.placement_fields(call, module);
                self.template_values(scope, (&template, &fields), instance.as_ref(), span).map(|(_, keys)| keys)
            }
            Ok(None) => {
                let fields = self.placement_fields(call, module);
                self.child_key_values(scope, (module, instance.as_ref()), &fields, scope.values.file, span)
            }
        }
    }

    /// What a placement through a template gives its module: the constant of each param the template
    /// binds, as `lower_child` keeps them, and the values of the module's key params, one the placement's own `fields` bind
    /// again taking theirs (P5.5).
    fn template_values(&mut self, scope: &ElaboratorScope, (template, fields): (&TemplateValue, &[BodyFieldInitializer]), instance: Option<&FunctionInstance>, span: crate::msl::Span) -> Option<(Vec<(u32, Option<TypeConstant>, BodyExpressionId)>, Bindings)> {
        let file = scope.values.file;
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
            let written = match fields.iter().find(|field| field.resolution == PomResolution::Declaration(key)) {
                Some(field) => match self.fold_param_value(field.value, &self.key_bindings(scope, key)) {
                    Ok(value) => Some(value),
                    Err(fault) => {
                        self.const_fault(&fault, "the value of a param that fixes structure");
                        return None;
                    }
                },
                None => constants.iter().find(|(param, _, _)| *param == key).map(|(_, value, _)| *value),
            };
            let value = self.key_value((template.module, instance), key, written, &keys, (file, span))?;
            self.bind_key(&mut keys, key, value);
        }
        Some((given, keys))
    }

    /// Lowers a module placement to a child named `name` in the body and its plan, recording carrier bindings and windows.
    /// Returns `None` when the placement or its bindings cannot be lowered.
    fn lower_child(&mut self, scope: &mut ElaboratorScope, (call, module): (BodyExpressionId, DeclarationId), name: String, index: u32) -> Option<(Child, ChildPlan)> {
        let node = self.state.design.expression_node(call).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        let BodyExpressionKind::Call { arguments: args, .. } = &node.kind else { return None };
        let class = &self.state.types.call_class(call);
        if !self.is_placement_of(class, module) {
            self.internal_error("a call that places nothing reached the placement of a child");
            return None;
        }
        let Ok(through) = self.template_through(scope, call, class) else { return None };
        let fields = self.placement_fields(call, module);
        // a template fixed the lengths of its values where it was folded
        let template_lengths = through.as_ref().map_or_else(Vec::new, |template| template.lengths_beside(&fields));
        let ports: Vec<DeclarationId> = self.state.design.declaration_data(module).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_))).collect();
        let instance = if self.is_generic_module(module) { Some(self.placement_instance(scope, call, module)?) } else { None };
        let substitution = self.placed_substitution(instance.as_ref());
        let placed = PlacedModule { name: &name, substitution: &substitution };
        let (bound, ok) = self.bind_child_ports(scope, (placed, through.is_some()), &ports, args);
        let PortBindings { terminals, carriers, windows } = bound;
        let caller = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let wanted_lengths = self.hold_wanted_lengths((&fields, args), through.as_ref(), &substitution, &caller);
        let (mut given, key_values) = self.child_given_and_keys(scope, (module, instance.as_ref()), (through, &fields, ok), index, (file, node.span))?;
        if !self.port_shapes_agree(scope, (&ports, &substitution), args, &key_values) {
            return None;
        }
        let values: Vec<BodyExpressionId> = fields.iter().map(|field| field.value).chain(args.iter().map(|argument| argument.value)).collect();
        let mut lengths = self.state.constants.given_lengths(&values, &caller);
        lengths.extend(template_lengths);
        if !self.functions().given_lengths_agree((module, instance.as_ref()), &key_values, &lengths) {
            return None;
        }
        let multipliers = self.child_multipliers(scope)?;
        let passed = self.lower_given_environment(scope, (module, index), &multipliers, &key_values, &mut given)?;
        let above: Vec<Multiplier> = multipliers.iter().map(|(multiplier, _)| multiplier.clone()).collect();
        let (_, body) = self.request_body(module, instance.as_ref(), &key_values, &above, None)?;
        let mut params: Vec<(u32, TypeConstant)> = given.iter().filter_map(|(index, value, _)| value.map(|v| (*index, v))).collect();
        self.give_multipliers(scope, (index, self.params_of(module).len()), &multipliers, &mut params)?;
        let origin = self.state.locator.origin(file, node.span);
        for (param, _, value) in &given {
            let within = self.expressions_within(*value);
            let param = self.params_of(module).get(*param as usize).and_then(|param| self.state.design.declaration_data(*param).name.as_ref()).map(|name| name.text.clone());
            if let Some(param) = param {
                self.state.digital.structure.live_siblings.given(&FrozenParam { instance: name.clone(), param }, &within);
            }
        }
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
        // a value over the parent's params is folded again for each instance, in the lengths and the widths its placement gives it
        let mut unrolled = scope.values.unrolled.clone().reading_the_instances_of(&caller);
        unrolled.hold_placed(wanted_lengths);
        Some((child, ChildPlan { name, module, instance, body, terminals, carriers, given, passed, call, unrolled, frames: self.operator_params(scope.values.frame), multipliers }))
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
    /// each element as one node at a node port (§8.1.10), or as an array at the elements of a nested one; `[a; K]` binds `a` to
    /// each of `K` elements; a `let` of the body stands for what it is given, a choice for the arm it folds to; an array of nodes
    /// or a sub-array of one gives its nodes in order. Read in the frame of `scope`, the placer's. `None` after a diagnostic, every
    /// element reported.
    pub(in crate::elaboration) fn array_port_terminals(&mut self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Vec<Terminal>> {
        let peeled = self.state.design.inside_parentheses(arg);
        if let Some(chosen) = self.analog().chosen_node(scope, peeled) {
            let (chosen, span) = (chosen?, self.state.design.expression_node(peeled).span);
            return match chosen.place {
                Some(place) => self.leaf_node_run(scope, &place, span),
                None => self.array_port_terminals(scope, chosen.expression),
            };
        }
        match self.state.design.expression_node(peeled).kind.clone() {
            BodyExpressionKind::Array(items) => {
                let lowered: Vec<Option<Vec<Terminal>>> = items.iter().map(|item| self.array_element_terminals(scope, *item)).collect();
                Some(lowered.into_iter().collect::<Option<Vec<_>>>()?.concat())
            }
            BodyExpressionKind::ArrayRepeat { element, .. } => {
                let repeated = self.array_element_terminals(scope, element)?;
                let bindings = self.frame_bindings(scope.values.frame);
                let shape = self.typed(peeled).and_then(|array| self.digital().shape_over(&array, &bindings).ok());
                let Some(count) = shape.and_then(|shape| shape.dims.first().copied()) else {
                    let span = self.state.design.expression_node(peeled).span;
                    self.digital().not_folded(scope, span, "the length of an array of nodes");
                    return None;
                };
                Some(repeated.repeat(count as usize))
            }
            BodyExpressionKind::Path(path)
                if let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(path).segments.last().map(|segment| segment.resolution)
                    && let Some(value) = self.body_let_value(decl) =>
            {
                self.array_port_terminals(scope, value)
            }
            _ => self.digital().node_array_terminals(scope, arg),
        }
    }

    /// The terminals the element `item` of an array written at an array port of nodes connects: those of an array at a nested one,
    /// else one node. `None` after a diagnostic.
    fn array_element_terminals(&mut self, scope: &ElaboratorScope, item: BodyExpressionId) -> Option<Vec<Terminal>> {
        if matches!(self.typed(item), Some(CheckedType::Array(..))) {
            return self.array_port_terminals(scope, item);
        }
        self.analog().lower_terminal(scope, item).map(|terminal| vec![terminal])
    }

    /// The bindings of the `ports` of the child `placed` to the placement's arguments, and whether every port bound (`false` after a
    /// diagnostic). `through_a_template` tells a child whose module only this elaboration knows.
    fn bind_child_ports(&mut self, scope: &mut ElaboratorScope, (placed, through_a_template): (PlacedModule<'_>, bool), ports: &[DeclarationId], args: &[crate::pom::BodyArgument]) -> (PortBindings, bool) {
        let mut ok = true;
        let mut bound = PortBindings { terminals: Vec::new(), carriers: Vec::new(), windows: Vec::new() };
        for (port, arg) in ports.iter().zip(args) {
            // a bundle port is given each field in turn (`bundles.rs`)
            if self.state.design.is_bundle_owner(*port) {
                ok &= self.bind_bundle_port(scope, placed, *port, arg.value, &mut bound);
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
            if self.state.types.carrier_array(*port).is_some_and(|array| array.has_fixed_zero_length() || self.gives_no_element(scope, &LeafSource::Expression(arg.value))) {
                continue;
            }
            // each element of an array of resolved carriers is a carrier of the child and of this body
            if let Some(run) = self.digital().separate_argument(scope, arg.value) {
                match run {
                    Some(run) => {
                        windows.extend(run.carriers().map(|_| None));
                        carriers.extend(run.carriers().map(Some));
                    }
                    None => ok = false,
                }
                continue;
            }
            if self.state.types.carrier(*port).is_some() {
                match self.lower_carrier_argument(scope, placed, *port, arg.value) {
                    Some((carrier, window)) => {
                        let out = matches!(&self.state.design.declaration_data(*port).kind, DeclarationKind::Port(data) if data.direction == Some(crate::pom::Direction::Out));
                        if out && through_a_template && !self.may_hand_over(scope, carrier, arg.value) {
                            ok = false;
                            continue;
                        }
                        if out {
                            self.hand_to_child(scope, (carrier, window), arg.value);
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

    /// Records the drive of the carrier `carrier`, or of the elements of it in `window`, as the one of a child that has it at an `out`
    /// port, given by the argument `arg` of its placement (§5.2.6).
    fn hand_to_child(&mut self, scope: &ElaboratorScope, (carrier, window): (u32, Option<piperine_ir::CarrierWindow>), arg: BodyExpressionId) {
        use crate::elaboration::digital::drive_overlaps::{DriveSite, DriveWay, ElementReach};
        let span = self.state.design.expression_node(arg).span;
        let site = DriveSite { carrier, reach: ElementReach::of_window(window), fields: Vec::new(), way: DriveWay::Handed, file: scope.values.file, span };
        self.state.digital.structure.handed.push((carrier, window));
        self.state.digital.structure.drive_sites.push(site);
    }

    /// Whether this body may hand the carrier `carrier`, the argument `arg`, to an `out` port of a child placed through a template: the
    /// port's direction is known here only, so the rules the checker holds a named module to are held here. An `in` port is the
    /// placer's to drive (`E0314`, §8.1.11), a signal with a `where` is its own module's (`E0318`, §5.1.11), and a field named by a handle
    /// of its bundle is read-only (`E0133`, §7 rule 13).
    pub(super) fn may_hand_over(&mut self, scope: &ElaboratorScope, carrier: u32, arg: BodyExpressionId) -> bool {
        let span = self.state.design.expression_node(arg).span;
        if self.state.types.is_given_through_a_bundle_handle(arg) {
            let message = "a field of a bundle handle is connected to an `out` port of the module the template names: every field is read-only through a handle, whatever the view (§7 rule 13)";
            self.report(scope.values.file, Diagnostic::new("E0133", message, span, "a handle written through"));
            return false;
        }
        let frame = self.state.structure.frames.get(scope.values.frame);
        let Some(declaration) = frame.and_then(|frame| frame.carriers.declared_as(carrier).first().copied()) else { return true };
        let (code, message, label) = match &self.state.design.declaration_data(declaration).kind {
            DeclarationKind::Port(port) if port.direction == Some(crate::pom::Direction::In) => {
                ("E0314", "an `in` port of the parent is connected to an `out` port of the module the template names: the parent may not hand over what it does not drive (§8.1.11)", "an `in` port at an `out` port")
            }
            DeclarationKind::Signal(signal) if signal.where_.is_some() => {
                ("E0318", "a signal with a `where` is connected to an `out` port of the module the template names: its `where` is checked at the commits of the module that declares it, so that module drives it (§5.1.11)", "a signal with a `where` at an `out` port")
            }
            _ => return true,
        };
        self.report(scope.values.file, Diagnostic::new(code, message, span, label));
        false
    }

    /// The given parameters and the key values of the child at `index`: from its template value when it is placed through one, from
    /// its fields otherwise. `ports_bound` is the verdict of the port bindings, checked once the given parameters are lowered.
    /// `None` after a diagnostic.
    fn child_given_and_keys(&mut self, scope: &ElaboratorScope, (module, instance): (DeclarationId, Option<&FunctionInstance>), (through, fields, ports_bound): (Option<TemplateValue>, &[BodyFieldInitializer], bool), index: u32, (file, span): (FileId, crate::msl::Span)) -> Option<(Vec<(u32, Option<TypeConstant>, BodyExpressionId)>, Bindings)> {
        let mut ok = ports_bound;
        let templated = match &through {
            Some(template) => match self.template_values(scope, (template, fields), instance, span) {
                Some(values) => Some(values),
                None => return None,
            },
            None => None,
        };
        let given = match &templated {
            // the params the placement binds again replace the template's (P5.5)
            Some((given, _)) => self.lower_given(scope, file, module, index, fields).map(|again| given.iter().filter(|(param, _, _)| !again.iter().any(|(over, _, _)| over == param)).cloned().chain(again.iter().cloned()).collect()),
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
            None => self.child_key_values(scope, (module, instance), fields, file, span)?,
        };
        Some((given, key_values))
    }

    /// Whether every array argument of the placement agrees in shape with its port, read under the generic arguments of the instance,
    /// `substitution`, and the key values.
    fn port_shapes_agree(&mut self, scope: &ElaboratorScope, (ports, substitution): (&[DeclarationId], &Substitution), args: &[crate::pom::BodyArgument], key_values: &Bindings) -> bool {
        let mut shapes_agree = true;
        for (port, arg) in ports.iter().zip(args) {
            shapes_agree &= self.argument_shape_agrees(scope, (*port, substitution), arg.value, key_values);
        }
        shapes_agree
    }

    /// The carrier of the parent an argument at the carrier port `port` of the module
    /// `placed` is bound to: the carrier it names, or for an expression at an `in` port the
    /// carrier of its anonymous definition (§8.2.9). `None` after a diagnostic.
    pub(super) fn lower_carrier_argument(&mut self, scope: &mut ElaboratorScope, placed: PlacedModule<'_>, port: DeclarationId, arg: BodyExpressionId) -> Option<(u32, Option<piperine_ir::CarrierWindow>)> {
        let node = self.state.design.expression_node(arg).clone();
        let (root, _) = self.digital().indexed_name(scope, arg);
        self.elaborated_name(scope, root)?;
        // a carrier declared inside generation, named inside its loops, is the iteration's element (§8.2.23)
        let generated = !self.digital().generated_carrier_levels(scope, arg).is_empty();
        // a field of a bundle of this module (`column.wl`) is a carrier of its own (`pom/bundles.rs`); a field of an element of an
        // array of bundles (`lanes[k].a`) is the window of that element of its leaf
        if let Some(place) = self.bundle_leaf(scope, arg)
            && let Some(index) = self.state.structure.frames.get(scope.values.frame).and_then(|f| f.carriers.get(&place.declaration)).copied()
        {
            if place.elements.is_empty() && !generated {
                return self.digital().whole_array(scope.values.frame, place.declaration, scope.values.file, node.span).map(|()| (index, None));
            }
            // an index into the value of the element (`lanes[k].a[0]`, `a` a carrier of an array) is an expression, below
            if let Some(found) = self.digital().carrier_window(scope, arg) {
                return found;
            }
        }
        if !generated
            && let BodyExpressionKind::Path(path) = &node.kind
            && let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution)
            && let Some(index) = self.state.structure.frames.get(scope.values.frame).and_then(|f| f.carriers.get(&decl)).copied()
        {
            return self.digital().whole_array(scope.values.frame, decl, scope.values.file, node.span).map(|()| (index, None));
        }
        // an element `x[k]` or a sub-array `g[r]` of an array of carriers: the carrier and its window
        if (generated || matches!(node.kind, BodyExpressionKind::Index { .. }))
            && let Some(found) = self.digital().carrier_window(scope, arg)
        {
            return found;
        }
        match &self.state.design.declaration_data(port).kind {
            DeclarationKind::Port(p) if p.direction == Some(crate::pom::Direction::In) => self.digital().anonymous_definition(scope, placed, port, arg).map(|carrier| (carrier, None)),
            // the checker refuses an expression at an `out` port of a named module; one a template names is known here (§8.1.11)
            DeclarationKind::Port(p) if p.direction == Some(crate::pom::Direction::Out) => {
                let message = "an expression is connected to an `out` port: it takes only a carrier the parent may hand to one driver (§8.1.11)";
                self.report(scope.values.file, Diagnostic::new("E0314", message, node.span, "expression at an `out` port"));
                None
            }
            _ => {
                self.internal_error("an expression at a carrier port with no direction reached elaboration");
                None
            }
        }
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
                self.report(file, Diagnostic::new("E0320", format!("the placed module has no param `{}`", field.name.text), field.span, "no such param"));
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
            // a value over a sibling's param follows it, unless the param it gives makes the child's body
            if !self.state.structure.keys.is_key(module, params[index])
                && let Some(lowered) = self.lower_over_siblings(scope, field.value)
            {
                match lowered {
                    Some(value) => {
                        self.state.digital.structure.child_params.push((child, index as u32, ChildValue::Expression(value)));
                        out.push((index as u32, None, field.value));
                    }
                    None => ok = false,
                }
                continue;
            }
            match self.lower_given_value(scope, child, (index as u32, field.value), &bindings) {
                Some(given) => out.push(given),
                None => ok = false,
            }
        }
        ok.then_some(out)
    }

    /// The value `expr` gives the param at `index` of the placement `child`: folded over `bindings` when it reads no param of the
    /// parent; one that does is lowered over the parent's params and kept beside the child as a `ChildValue::Expression`.
    /// `None` after a diagnostic.
    pub(super) fn lower_given_value(&mut self, scope: &ElaboratorScope, child: u32, (index, expr): (u32, BodyExpressionId), bindings: &Bindings) -> Option<(u32, Option<TypeConstant>, BodyExpressionId)> {
        match self.fold_param_value(expr, bindings) {
            Ok(value) => Some((index, Some(value), expr)),
            // A value over the parent's params (`{ r: r_top }`, `{ l }`): the authored child
            // shows the expression, the instance table the constant of each instance.
            Err(ConstFault::UnboundParam { .. }) => {
                let value = self.lower_over_params(scope, expr)?;
                self.state.digital.structure.child_params.push((child, index, ChildValue::Expression(value)));
                Some((index, None, expr))
            }
            Err(fault) => {
                self.const_fault(&fault, "a param value");
                None
            }
        }
    }

    /// `expr`, what gives a param its value, lowered over the params of the body. No code of the body computes it, so it has no
    /// local of its own: one that binds a local or runs a statement (a `match` over a computed value, a block with a `let`, a loop)
    /// is computed by a function of the params it reads. `None` after a diagnostic.
    pub(super) fn lower_over_params(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<ExpressionId> {
        let mut sub = ElaboratorScope::sub_scope(scope);
        let value = self.values().lower_expression(&mut sub, expr)?;
        if sub.values.locals.is_empty() && !self.runs_code(value) {
            return Some(value);
        }
        self.lower_given_function(scope, expr, value)
    }

    /// Whether the lowered `value` holds a block, a closure or a read of a local, which only code of a body or a function may.
    pub(in crate::elaboration) fn runs_code(&self, value: ExpressionId) -> bool {
        let mut pending = vec![value];
        while let Some(at) = pending.pop() {
            let Some(kind) = self.state.builder.expression_kind(at) else { continue };
            if matches!(kind, Expression::Block { .. } | Expression::Closure { .. } | Expression::Local(_)) {
                return true;
            }
            pending.extend(kind.operands());
        }
        false
    }

    /// The value `expr` of a param as a call of a function whose parameters are the params of the body that `value`, the
    /// expression as lowered in place, reads: its `let`s, loops and patterns are the locals of that function. `None` after a
    /// diagnostic.
    fn lower_given_function(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId, value: ExpressionId) -> Option<ExpressionId> {
        let read = self.body_param_types(value);
        let origin = self.expression_origin(expr);
        let mut inside = ElaboratorScope::sub_scope(scope);
        let params: Vec<Local> = read.iter().map(|(index, ty)| Local { name: format!("param{index}"), value_type: ty.clone(), mutable: false }).collect();
        inside.values.locals = params.clone();
        inside.values.param_locals = read.keys().enumerate().map(|(local, index)| (*index, local as u32)).collect();
        let body = self.values().lower_expression(&mut inside, expr)?;
        if !self.body_params_read(body).is_empty() {
            self.internal_error("a param value computed by a function reads a param of the body in a scope of its own");
            return None;
        }
        let result = self.type_of(body);
        let function = self.state.functions.variants.reserve_synthetic(result.clone());
        let spec = BuildFunctionSpec { name: format!("given$fn{}", function.index()), origin: origin.clone(), params, return_type: result.clone(), locals: inside.values.locals, body };
        self.state.functions.variants.fill_synthetic(function, spec);
        let arguments = read.into_iter().map(|(index, ty)| self.emit(Expression::Param(index), ty, origin.clone())).collect();
        Some(self.emit(Expression::Call { function, arguments }, result, origin))
    }
}
