//! One IR body per module the top reaches: its params (type, folded default, `where` and a default that reads a param the
//! host may set lowered over the body's own params), its nodes (ports first, then signals, with nature and initial
//! potential). A body is a function of its module alone: one variant per module in M1.

use super::StructureLowering;
use std::rc::Rc;
use std::collections::BTreeMap;
use piperine_ir::{BodyId, BodyNode, BodySpec, Carrier, LiveDefault, TypeConstant, NodeRole, Merge, BodyParam, ParamStructure, Terminal, ValueType, ExpressionId as LoweredExpr};

use crate::elaboration::digital::carriers::{CarrierFrame, Structure};
use super::children::ChildPlan;
use crate::elaboration::analog::observables::BodyLets;
use crate::elaboration::constants::{Bindings, ConstEval, ConstFault};
use crate::elaboration::functions::instances::FunctionInstance;
use super::structural::BodyKey;
use super::templates::HeldTrees;
use super::reach::demands::ReachedKind;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{DeclarationId, DeclarationKind, DeclarationOrder, BodyExpressionId};
use crate::types::CheckedType;

/// A param of a module, as placement needs it.
#[derive(Clone)]
pub(super) struct ParamPlan {
    pub(in crate::elaboration) declaration: DeclarationId,
    pub(in crate::elaboration) name: String,
    pub(in crate::elaboration) default: Option<TypeConstant>,
    /// A default that reads earlier params (`g: f64 = 1.0 / r`, §8.1.16): folded at each placement over the values the
    /// params before it take there, so `default` is `None`. The params it reads are keys only when this one is
    /// (`structural.rs`); one that reads a param the body does not fix is held by the body as an expression as well.
    pub(super) default_over_params: Option<BodyExpressionId>,
    /// The `where` condition as written, evaluated at each placement over the bound values.
    pub(super) where_: Option<BodyExpressionId>,
}

/// The param plans of a module, in the order it declares its params.
pub(super) struct ParamPlans {
    /// The plans.
    ordered: Vec<ParamPlan>,
    /// The index of the plan of each param.
    places: BTreeMap<DeclarationId, usize>,
}

impl ParamPlans {
    /// The plans `ordered`, one for each param at most.
    fn new(ordered: Vec<ParamPlan>) -> ParamPlans {
        let places = ordered.iter().enumerate().map(|(index, plan)| (plan.declaration, index)).collect();
        ParamPlans { ordered, places }
    }

    /// Every plan, in the order of the params.
    pub(super) fn ordered(&self) -> &[ParamPlan] {
        &self.ordered
    }

    /// The plan of `param`.
    pub(super) fn of(&self, param: DeclarationId) -> Option<&ParamPlan> {
        self.places.get(&param).map(|index| &self.ordered[*index])
    }
}

/// What placement reads of a lowered module: its nodes and carriers in body order, and
/// the placements it writes.
#[derive(Clone)]
pub(in crate::elaboration) struct ModulePlan {
    pub(in crate::elaboration) body: piperine_ir::BodyId,
    pub(in crate::elaboration) nodes: Vec<BodyNode>,
    /// The branches the body merges: in every instance their two ends are one node.
    pub(in crate::elaboration) merges: Vec<(Terminal, Terminal)>,
    /// Every carrier of the body, in its order: each is bound to one net per instance.
    pub(in crate::elaboration) carriers: Vec<Carrier>,
    /// How many of the leading carriers are ports of the module itself.
    pub(in crate::elaboration) port_carriers: usize,
    /// The `where` of each signal that starts at a value, judged over the params of each instance (`initial_values.rs`).
    pub(super) initial_conditions: Vec<crate::elaboration::digital::signal_where::InitialCondition>,
    /// The `where`s its hoisted placements defer, judged over the params of each instance (`deferred_where.rs`).
    pub(super) placed_conditions: Vec<super::deferred_where::PlacedCondition>,
    /// What the body says of each of its resolved carriers (`resolvers.rs`).
    pub(in crate::elaboration) resolved: Vec<crate::elaboration::digital::resolved_drives::ResolvedPlan>,
    pub(in crate::elaboration) children: Vec<ChildPlan>,
    /// The nodes and carriers of children the body reads: placement binds each once the child is placed.
    pub(in crate::elaboration) reaches: Vec<piperine_ir::Reach>,
    /// The nodes and carriers of children the body reads whose slot in the child's body is not looked up yet (`reach/slots.rs`).
    pub(in crate::elaboration) reached: Vec<super::reach::slots::ReachedSlot>,
    /// What the ports of the body's operators are, by name (`reach/slots.rs`).
    pub(in crate::elaboration) operator_ports: Vec<(String, super::reach::slots::OwnItem)>,
    /// The params whose default the body holds as an expression (`LiveDefault`), by index and ascending.
    pub(super) live_defaults: Vec<u32>,
    /// Whether the body holds as a constant the value of a param of an instance below it (`reach/frozen_params.rs`).
    pub(in crate::elaboration) freezes_params: bool,
    /// The defaults that follow a param of a placed instance (§8.2.8): the param, the default and what the body knows of
    /// its instances, over which each placement folds the value it starts with.
    pub(in crate::elaboration) sibling_defaults: Vec<(u32, BodyExpressionId, Bindings)>,
}

impl ModulePlan {
    /// Whether carrier `carrier` of the body stands for a carrier of a child (`inst.name`): a resolved one is a drive of the
    /// child's net, with no net of its own.
    pub(in crate::elaboration) fn is_reached(&self, carrier: u32) -> bool {
        self.reaches.iter().any(|reach| matches!(reach.item, piperine_ir::ReachedItem::Carrier { carrier: reached, .. } if reached == carrier))
    }

    /// Whether the body lists the nodes and the carriers of `other`, in its order: what a slot of a reader stands for is one item of both.
    pub(super) fn lists_the_items_of(&self, other: &ModulePlan) -> bool {
        self.nodes.iter().map(|node| &node.name).eq(other.nodes.iter().map(|node| &node.name)) && self.carriers.iter().map(|carrier| &carrier.name).eq(other.carriers.iter().map(|carrier| &carrier.name))
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The plan of every param of the modules in `modules`: its name, its folded default and its
    /// `where`, which placement reads. A default that does not fold is reported once, here.
    pub(in crate::elaboration) fn plan_params(&mut self, modules: &[DeclarationId]) {
        for module in modules {
            let plans = self.plan_module_params(*module);
            self.state.structure.param_plans.insert(*module, plans);
        }
    }

    /// The plan of every param of `module`, its defaults folded under the substitution set now (an instance of a generic
    /// module sets its own, `generic_bodies.rs`).
    pub(super) fn plan_module_params(&mut self, module: DeclarationId) -> ParamPlans {
        let mut plans = Vec::new();
        let mut order = DeclarationOrder::default();
        for param in self.state.design.declaration_data(module).children.clone() {
            let data = self.state.design.declaration_data(param).clone();
            let DeclarationKind::Param(p) = &data.kind else { continue };
            let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
            let (default, default_over_params) = match p.default {
                Some(expr) => match self.fold_default_alone(expr) {
                    Ok(value) => (Some(value), None),
                    Err(ConstFault::UnboundParam { .. }) if self.reads_earlier_params_only(&mut order, (module, param), expr, p.value_type) => (None, Some(expr)),
                    Err(ConstFault::UnboundParam { .. }) => continue,
                    // a default over a param of a placed instance has no value before the body that places it: the body
                    // keeps it as an expression, or refuses it (`lower_param`)
                    Err(_) if self.reads_an_instance(module, expr) => (None, None),
                    Err(fault) => {
                        self.const_fault(&fault, "a param default");
                        continue;
                    }
                },
                None => (self.omitted_param(p), None),
            };
            plans.push(ParamPlan { declaration: param, name, default, default_over_params, where_: p.where_ });
        }
        ParamPlans::new(plans)
    }

    /// The value of the default `expr` where no param of its module has one.
    fn fold_default_alone(&mut self, expr: BodyExpressionId) -> Result<TypeConstant, ConstFault> {
        let outer = self.state.constants.set_frame_params(Bindings::new());
        let folded = self.fold_param_value(expr, &Bindings::new());
        self.state.constants.set_frame_params(outer);
        folded
    }

    /// Whether the default `expr` of the param `param` of `module`, of the type `declared`, reads only params declared before `param`,
    /// the ones a length or a width of the type is over included (§8.1.16); a
    /// read of `param` itself or of a later param is `E0321`, reported here. `order` is that of the declarations of the module.
    fn reads_earlier_params_only(&mut self, order: &mut DeclarationOrder, (module, param): (DeclarationId, DeclarationId), expr: BodyExpressionId, declared: crate::pom::BodyTypeId) -> bool {
        let own = order.place(self.state.design, module, param);
        let mut read = Vec::new();
        self.collect_params(expr, &mut read);
        read.extend(self.state.constants.written_as_declared(declared).map_or_else(Vec::new, |ty| ty.module_params(self.state.design)));
        let Some(later) = read.into_iter().find(|read| order.place(self.state.design, module, *read) >= own) else { return true };
        let name = self.state.design.declaration_data(later).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let file = self.state.design.declaration_data(param).file;
        let span = self.state.design.expression_node(expr).span;
        let message = format!("a param default is not an expression over params and constants declared before it: it reads `{name}`, which is not declared before this param (§8.1.16)");
        self.report(file, crate::msl::Diagnostic::new("E0321", message, span, "reads a param not declared before it"));
        false
    }

    /// The default `plan` gives a param at a placement whose earlier params hold `bound`: the folded constant, or the default
    /// that reads earlier params folded over them (§8.1.16). `Ok(None)` for a param with no default.
    pub(super) fn default_at(&mut self, plan: &ParamPlan, bound: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        match plan.default_over_params {
            Some(expr) => self.fold_param_value(expr, bound).map(Some),
            None => Ok(plan.default),
        }
    }

    /// The param plans of `module` as a placement of it sees them: those of its instance when it is generic.
    pub(super) fn plans_of(&self, module: DeclarationId, instance: Option<&FunctionInstance>) -> Option<&ParamPlans> {
        match instance {
            Some(instance) => self.state.structure.instance_param_plans.get(instance),
            None => self.state.structure.param_plans.get(&module),
        }
    }

    /// Lower the body `key` of the module `module`, whose key params hold `keys`, and remember
    /// its plan. `expected` is the id the body was promised (`body_ids`, `BodyVariants`).
    pub(in crate::elaboration) fn lower_body(&mut self, module: DeclarationId, keys: &Bindings, key: BodyKey, expected: BodyId) {
        // an instance of a generic module is lowered under its own arguments (`generic_bodies.rs`)
        let outer = key.instance.as_ref().map(|instance| self.elaboration.state.constants.set_substitution(self.instance_substitution(instance.item, &instance.arguments)));
        let enclosing = std::mem::replace(&mut self.state.structure.lowering, Some(key.clone()));
        self.lower_body_under_substitution(module, keys, key, expected);
        self.state.structure.lowering = enclosing;
        if let Some(outer) = outer {
            self.state.constants.set_substitution(outer);
        }
    }

    /// [`StructureLowering::lower_body`] with the substitution of the body's instance set.
    fn lower_body_under_substitution(&mut self, module: DeclarationId, keys: &Bindings, key: BodyKey, expected: BodyId) {
        let data = self.state.design.declaration_data(module).clone();
        let name = self.body_name(&key);
        let mut scope = ElaboratorScope::new(data.file);
        scope.values.keys = keys.clone();
        self.state.digital.structure = Structure::default();
        self.state.analog.probe_readers.clear();
        self.state.structure.frames = vec![CarrierFrame::root(module)];
        self.state.structure.deferred_conditions.clear();
        self.state.structure.placed_conditions.clear();
        self.state.structure.frames[0].substitution = self.state.constants.substitution().clone();
        self.state.structure.body_keys = keys.clone();
        self.state.constants.set_frame_params(keys.clone());
        self.expand_generation(module);
        self.hold_instance_items(0, module);
        scope.values.keys = self.state.structure.body_keys.clone();
        self.index_children(module);
        self.hold_placed_lengths(0, module);
        let keys_with_lengths = self.state.structure.body_keys.clone();
        self.state.constants.set_frame_params(keys_with_lengths);
        self.functions().discharge_body(module);
        let params: Vec<DeclarationId> = data.children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Param(_))).collect();
        for (index, param) in params.iter().enumerate() {
            Rc::make_mut(&mut scope.values.params).insert(*param, index as u32);
        }
        self.state.structure.body_defaults = None;
        let mut param_specs = Vec::new();
        for param in &params {
            if let Some(mut spec) = self.lower_param(&mut scope, module, *param) {
                self.hold_variant(&mut spec, param_specs.len() as u32, *param);
                param_specs.push(spec);
            }
        }
        self.analog().open_explicit_nodes(0, module);
        // the params of the instances above that stand for more than one copy (`multipliers.rs`), then what the function values the
        // params hold captured (`callables.rs`): the placement gives both
        param_specs.extend(self.inherited_params());
        param_specs.extend(self.lower_environment_params(&mut scope, module));
        self.lower_nodes(module);
        self.open_published_lets(0);
        self.lower_nested_demands(module, &[ReachedKind::Node], false);
        self.state.analog.ammeters.clear();
        self.analog().place_ammeters(&scope, module);
        self.analog().open_ammeters(&mut scope);
        scope.analog.merged = self.merged_branches(&scope, module);
        self.digital().lower_carriers(0, module);
        self.lower_nested_demands(module, &[ReachedKind::Carrier], false);
        self.digital().judge_placed_events(&mut scope, module);
        let parked = self.park_body_locals(&mut scope);
        self.digital().lower_definitions(&scope);
        self.hoist_placements(&mut scope);
        self.unpark_body_locals(&mut scope, parked);
        self.analog().open_ammeters(&mut scope);
        // the children of the operators have their frames now (`reach/demands.rs`)
        self.lower_nested_demands(module, &ReachedKind::ALL, true);
        scope.analog.addend_lets = self.analog().addend_only_ddt_lets(&scope, module);
        let mut analog = self.analog().lower_analog(&mut scope, module);
        if let Some(hoisted) = self.lower_hoisted_analog(&mut scope) {
            analog.get_or_insert_with(Vec::new).extend(hoisted);
        }
        // a flow a placed module contributes to may be read by the block of its placer, which is lowered first (`flow_order.rs`)
        analog = analog.and_then(|statements| self.analog().order_across_modules(&mut scope, statements, data.span));
        let ammeters = self.analog().take_ammeter_statements();
        if !ammeters.is_empty() {
            analog.get_or_insert_with(Vec::new).splice(0..0, ammeters);
        }
        // a count that is no number of copies ends the run before anything it multiplies is read; a body that multiplies nothing has none
        if analog.is_some() || !self.state.types.instances_of(module).is_empty() {
            let judged = self.analog().judge_counts(&mut scope);
            if !judged.is_empty() {
                analog.get_or_insert_with(Vec::new).splice(0..0, judged);
            }
        }
        let BodyLets { listed: mut observables, unlisted, observation } = self.analog().body_observables(&mut scope, module);
        // every `ddx` of the body's code is differentiated by one pass over the whole of it (`partial.rs`)
        let (analog, observation) = self.analog().differentiate_body(&mut scope, analog, observation);
        self.join_deferred_conditions(&mut scope, module, &mut param_specs);
        self.analog().decide_branch_kinds(&mut scope);
        self.analog().check_selector_rule(&scope, analog.as_deref().unwrap_or_default());
        self.lower_children(&scope, module);
        // a reaction or a guard reads the flow of a branch from its unknown (`branch_flows.rs`)
        self.state.digital.structure.solved_branches = Some(std::mem::take(&mut scope.analog.branches));
        self.digital().lower_digital(&mut scope, module);
        self.digital().judge_initial_values_at_start(&scope);
        self.analog().rest_idle_sites(&scope, analog.as_deref().unwrap_or_default());
        scope.analog.branches = self.state.digital.structure.solved_branches.take().unwrap_or_default();
        self.digital().judge_element_coverage(module, &name);
        self.digital().release_handed_defaults();
        self.digital().judge_drive_overlaps(&name);
        let separate = self.digital().judge_drive_loops(&name);
        self.digital().compose_field_definitions(&name, &separate);
        self.digital().release_idle_drives();
        let carriers = self.state.digital.structure.carriers.clone();
        let port_carriers = self.state.digital.structure.port_carriers;
        let resolved = self.digital().resolved_plans();
        let initial_conditions = self.take_initial_conditions();
        let placed_conditions = std::mem::take(&mut self.state.structure.placed_conditions);
        let (children, child_plans) = self.take_children();
        let reached = std::mem::take(&mut self.state.digital.structure.reaches);
        let operator_ports = self.operator_ports();
        let merged = scope.analog.merged.clone();
        let nodes = std::mem::take(&mut self.state.digital.structure.nodes);
        observables.append(&mut scope.analog.observables);
        self.state.digital.structure.hoisted = self.operator_records(&scope.analog.branches);
        let body = self.elaboration.state.builder.body(BodySpec {
            name,
            origin: self.state.locator.declaration(module),
            params: param_specs,
            nodes: nodes.clone(),
            branches: scope.analog.branches.into_branches(),
            limits: scope.analog.limits,
            stimuli: scope.analog.stimuli,
            locals: scope.values.locals,
            analog,
            children,
        });
        debug_assert_eq!(body, expected, "bodies are built in the order of their ids");
        if let Some(instance) = &key.instance {
            let built = self.elaboration.state.builder.mark_body_instance(body, piperine_ir::GenericInstance { item: instance.item_name(self), arguments: instance.argument_names(self) });
            self.built(built);
        }
        self.analog().list_observables(body, observables);
        self.analog().list_unlisted(body, unlisted);
        let built = self.state.builder.observation(body, observation);
        self.built(built);
        let live_defaults = self.state.digital.structure.live_defaults.iter().map(|default| default.param).collect();
        let structure = &mut self.state.digital.structure;
        structure.live_siblings.settle(&mut structure.frozen_params);
        let freezes_params = !self.state.digital.structure.frozen_params.is_empty();
        let sibling_defaults = self.sibling_defaults(module);
        self.digital().finish_structure(body);
        self.mark_external(module, body);
        for (plus, minus) in &merged {
            let built = self.state.builder.merge(body, Merge { plus: *plus, minus: *minus });
            self.built(built);
        }
        self.state.structure.plans.insert(key, ModulePlan { body, nodes, merges: merged, carriers, port_carriers, initial_conditions, placed_conditions, resolved, children: child_plans, reaches: Vec::new(), reached, operator_ports, live_defaults, freezes_params, sibling_defaults });
    }

    /// The `where` of `module` lowered over the body's params, once for each param it reads, which holds the check, so that a `set`
    /// that makes it false is refused (§23.1 rule 6) and the run judges it when it starts; empty for a module with no `where` or
    /// one that reads no param, which the check and the elaboration judge whole.
    fn lower_module_condition(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) -> Vec<(u32, LoweredExpr, String)> {
        let data = self.state.design.declaration_data(module);
        let DeclarationKind::Module(declared) = &data.kind else { return Vec::new() };
        let Some(condition) = declared.where_ else { return Vec::new() };
        // the label is owned before the condition is lowered, which borrows the elaborator whole
        let label = format!("module {}", data.name.as_ref().map_or("", |name| name.text.as_str()));
        let Some(first) = self.values().lower_expression(scope, condition) else { return Vec::new() };
        let mut checks = Vec::new();
        for index in self.body_params_read(first) {
            // each check is code of its own: an expression has one parent
            let check = if checks.is_empty() { Some(first) } else { self.values().lower_expression(scope, condition) };
            checks.extend(check.map(|check| (index, check, label.clone())));
        }
        checks
    }

    /// The `where` of the params the body's hoisted placements defer (`lower_deferred_conditions`) joined into the check of
    /// each body param it reads, so a check that fails names a param it reads: a deferred value reads the placer's params, so the check
    /// runs when any of them is set and when the run starts. A placer with no param holds no deferred value, so none is left to judge.
    fn join_deferred_conditions(&mut self, scope: &mut ElaboratorScope, module: DeclarationId, params: &mut [BodyParam]) {
        let mut conditions = self.lower_deferred_conditions(scope);
        conditions.extend(self.lower_module_condition(scope, module));
        for (index, condition, label) in conditions {
            let Some(param) = params.get_mut(index as usize) else { continue };
            self.join_condition(param, condition, &label);
        }
    }

    /// `condition` joined into the check of `param`, `label` naming it after what the check judged before.
    fn join_condition(&mut self, param: &mut BodyParam, condition: LoweredExpr, label: &str) {
        // the check judges the param's own `where` first, then each one joined: its name says which
        let judged = param.check_label.take().or_else(|| param.check.map(|_| param.name.clone()));
        param.check_label = Some(judged.map_or_else(|| label.to_string(), |earlier| format!("{earlier}, {label}")));
        param.check = Some(match param.check {
            None => condition,
            Some(own) => {
                let origin = param.origin.clone();
                self.emit(piperine_ir::Expression::Binary { operator: piperine_ir::BinaryOp::And, left: own, right: condition }, ValueType::Bool, origin)
            }
        });
    }

    /// Where the variant of the param `declaration` selects the body, the check that it still holds the variant the body was
    /// built for, so that a write which changes it is refused by the device itself (ABI §9.3).
    fn hold_variant(&mut self, param: &mut BodyParam, index: u32, declaration: DeclarationId) {
        if param.structure != ParamStructure::Variant {
            return;
        }
        let Some(held) = self.state.structure.body_keys.variant(declaration) else { return };
        let origin = param.origin.clone();
        let read = self.emit(piperine_ir::Expression::Param(index), param.value_type.clone(), origin.clone());
        let holds = self.emit(piperine_ir::Expression::IsVariant { expression: read, variant: held.position }, ValueType::Bool, origin);
        let label = format!("variant of {}", param.name);
        self.join_condition(param, holds, &label);
    }

    /// The param `param` of `module` as the body has it: its type, its `where` lowered over the
    /// body's own params, and whether it fixes the body's structure.
    fn lower_param(&mut self, scope: &mut ElaboratorScope, module: DeclarationId, param: DeclarationId) -> Option<BodyParam> {
        let data = self.state.design.declaration_data(param).clone();
        let DeclarationKind::Param(p) = &data.kind else { return None };
        let plan = self.plans_of(module, self.state.structure.lowering.as_ref().and_then(|key| key.instance.as_ref()))?.of(param)?.clone();
        // A param of module type holds its template's number, one whose parts are texts or templates the constant of its tree
        // (`templates.rs`), one of a function type that of its function value.
        let ty = if self.is_held_param(param) {
            HeldTrees::value_type()
        } else if self.is_module_param(param) {
            ValueType::UnsignedInteger(32)
        } else if let Some(length) = self.template_array_length(param) {
            ValueType::Array(Box::new(ValueType::UnsignedInteger(32)), length as u64)
        } else { self.lower_param_type(data.file, p.value_type)? };
        let check = match p.where_ {
            Some(cond) => Some(self.values().lower_expression(scope, cond)?),
            None => None,
        };
        // a `str` param is fixed at elaboration (§8.1.19), so no host writes it, a key of its body or not
        let at = self.state.structure.keys.of(module).iter().position(|key| *key == param);
        let is_key = at.is_some_and(|at| self.state.structure.lowering.as_ref().is_none_or(|key| key.values.get(at).is_none_or(Option::is_some)));
        let is_initial = is_key && self.state.structure.keys.is_initial(param);
        // a key by its variant alone may be one by its value too, for an initial value: a host writes it like any other
        let structure = if is_key && self.state.structure.keys.is_variant(param) {
            ParamStructure::Variant
        } else if ty == ValueType::Text || (is_key && !is_initial) {
            ParamStructure::Whole
        } else {
            ParamStructure::Free
        };
        if is_initial {
            self.state.digital.structure.initial_params.push(plan.name.clone());
        }
        // a default over a param of a sibling follows it, though it folds (§8.2.8)
        if !is_key && structure != ParamStructure::Whole && let Some(expression) = p.default {
            let index = scope.values.params.get(&param).copied()?;
            if let Some(lowered) = self.lower_over_siblings(scope, expression) {
                let lowered = lowered?;
                if self.type_of(lowered) == ty {
                    self.state.digital.structure.live_defaults.push(LiveDefault { param: index, expression: lowered });
                }
            }
        }
        let followed = scope.values.params.get(&param).is_some_and(|index| self.state.digital.structure.live_defaults.iter().any(|default| default.param == *index));
        // one over a sibling that nothing can follow fixes what the body is made from: refused as a default that does not fold
        if !followed
            && plan.default.is_none()
            && let Some(expression) = p.default.filter(|expression| self.reads_an_instance(module, *expression))
            && let Err(fault) = self.fold_default_alone(expression)
        {
            self.const_fault(&fault, "a param default");
            return None;
        }
        let default = match self.default_at(&plan, &self.state.structure.body_keys.clone()) {
            // a default that follows a sibling has the host's value from its first derivation, whether or not it folds
            fault if followed => match p.default.filter(|expression| self.reads_an_instance(module, *expression)) {
                Some(expression) => self.fold_param_value(expression, &self.state.structure.body_keys.clone()).ok(),
                None => fault.ok().flatten(),
            },
            // a constant, or a default over params the body fixes
            Ok(default) => default,
            // a default over a param the host may set is recomputed when it does (§8.1.16)
            Err(ConstFault::UnboundParam { .. }) if structure != ParamStructure::Whole && let Some(expression) = plan.default_over_params => {
                self.lower_live_default(scope, param, &ty, expression)?;
                self.defaults_of_the_body(module).and_then(|bindings| bindings.get(param))
            }
            Err(fault) => {
                self.const_fault(&fault, "a param default");
                return None;
            }
        };
        Some(BodyParam { name: plan.name, value_type: ty, default, check, check_label: None, structure, source: piperine_ir::ParamProvenance::Declared, origin: self.state.locator.declaration(param) })
    }

    /// Keeps the default `expression` of the param `param`, of the type `ty`, as an expression over the body's params, which the
    /// host recomputes. `None` after a diagnostic.
    fn lower_live_default(&mut self, scope: &ElaboratorScope, param: DeclarationId, ty: &ValueType, expression: BodyExpressionId) -> Option<()> {
        let index = scope.values.params.get(&param).copied()?;
        let lowered = self.lower_over_params(scope, expression)?;
        // the default of a param of a type parameter is of the default type of the parameter (§8.4.3): under an argument of another
        // type it is the default of no instance
        let DeclarationKind::Param(declared) = &self.state.design.declaration_data(param).kind else { return None };
        if !ConstEval::writes_a_type_parameter(self.state.types, declared.value_type) || self.type_of(lowered) == *ty {
            self.state.digital.structure.live_defaults.push(LiveDefault { param: index, expression: lowered });
        }
        Some(())
    }

    /// The params of `module`, each at the value the body fixes it at or at its default over the ones before it; one with no
    /// default is not bound. `None` for a module whose params have no plan. The table is kept for the body, so a chain of params
    /// folds each default once.
    fn defaults_of_the_body(&mut self, module: DeclarationId) -> Option<&Bindings> {
        if self.state.structure.body_defaults.is_none() {
            let instance = self.state.structure.lowering.as_ref().and_then(|key| key.instance.clone());
            let plans = self.plans_of(module, instance.as_ref())?.ordered().to_vec();
            let mut bound = self.state.structure.body_keys.clone();
            for plan in &plans {
                // a key holds the value of this body, whatever its default is
                if bound.get(plan.declaration).is_some() {
                    continue;
                }
                if let Some(value) = self.default_at(plan, &bound).ok().flatten() {
                    self.bind_param(&mut bound, plan.declaration, value);
                }
            }
            self.state.structure.body_defaults = Some(bound);
        }
        self.state.structure.body_defaults.as_ref()
    }

    /// The type a param of the declared type `ty` holds: one value, an `Option` being the arena enum like any other.
    fn lower_param_type(&mut self, file: crate::pom::FileId, ty: crate::pom::BodyTypeId) -> Option<ValueType> {
        // a `str` param holds the index of its text in the design's table (`ValueType::Text`)
        let written = self.typed_written(ty);
        let span = self.state.design.type_node(ty).span;
        if let Some(written) = &written
            && self.refuse_array_past_limit(file, span, written)
        {
            return None;
        }
        let stored = written.and_then(|t| if matches!(t, CheckedType::Str) {
            Some(ValueType::Text)
        } else {
            self.values().register_instances(&t);
            self.values().value_type(&t)
        });
        if stored.is_none() {
            // a type argument of a generic module that holds what no param does (`where` the checker met a type parameter)
            let message = "a param of a type that is no value type: a node, a carrier, an event, a range, an iterator or a function value in a part (§8.1.15)".to_string();
            self.report(file, crate::msl::Diagnostic::new("E0180", message, span, "not a param type"));
        }
        stored
    }

    /// What the generation of the frame `from` unrolled into is parked in it, and that of the frame `to` becomes the active one
    /// (`StructureTables::generated`): each hoisted frame unrolls the generation of its own module (`hoist.rs`).
    pub(super) fn switch_generation(&mut self, from: usize, to: usize) {
        if from == to {
            return;
        }
        self.state.structure.frames[from].generated = std::mem::take(&mut self.state.structure.generated);
        self.state.structure.generated = std::mem::take(&mut self.state.structure.frames[to].generated);
        self.state.structure.generated.frame = to;
    }

    /// Lowers code of `frame` from here on: `scope` reads its names and the types read its params. The state of the
    /// frame left comes back with `leave_frame`.
    pub(in crate::elaboration) fn enter_frame(&mut self, scope: &mut ElaboratorScope, frame: usize) -> FrameEntry {
        let params = self.frame_bindings(frame);
        let substitution = self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone());
        self.expand_reached_generation(frame);
        let outer = std::mem::replace(&mut scope.values.frame, frame);
        self.switch_generation(outer, frame);
        // the loops around the code left are not loops of the frame entered
        let loop_ordinals = std::mem::take(&mut scope.values.loop_ordinals);
        FrameEntry { outer, params: self.state.constants.set_frame_params(params), substitution, loop_ordinals }
    }

    /// Back to the frame `entry` left.
    pub(in crate::elaboration) fn leave_frame(&mut self, scope: &mut ElaboratorScope, entry: FrameEntry) {
        self.switch_generation(scope.values.frame, entry.outer);
        scope.values.frame = entry.outer;
        scope.values.loop_ordinals = entry.loop_ordinals;
        self.state.constants.set_frame_params(entry.params);
        self.state.constants.set_substitution(entry.substitution);
    }

    /// The nodes of a module, ports first and then signals, each with its nature and initial value,
    /// added to the structure of the body and named in frame 0. A discrete carrier is not a node
    /// (`carriers.rs`).
    fn lower_nodes(&mut self, module: DeclarationId) {
        let mut children = self.state.design.declaration_data(module).children.clone();
        // the nodes declared in generation are arrays, one element per iteration (`generation.rs`)
        children.extend(self.state.structure.generated.elaborated().filter(|item| matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Signal(_))));
        // a bundle port or signal stands for its fields: each leaf is a node or a carrier, the bundle itself neither (`bundles.rs`)
        let children = self.state.design.module_items(&children);
        let node = |c: &DeclarationId| (self.state.types.carrier(*c).is_none() || self.state.types.node_array(*c).is_some()) && !self.state.design.is_bundle_owner(*c);
        let ports = children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_)) && node(c));
        let signals = children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Signal(_)) && node(c));
        for (decl, role) in ports.map(|d| (d, NodeRole::Port)).chain(signals.map(|d| (d, NodeRole::Signal))).collect::<Vec<_>>() {
            // an explicit node is its expression: the body has no node for it (`explicit_nodes.rs`)
            if self.state.structure.frames[0].nodes.contains_key(&decl) {
                continue;
            }
            if self.state.types.node_array(decl).is_some() {
                self.digital().open_node_array(decl, role, "", 0);
            } else if let Some(terminal) = self.add_node(decl, role, "", 0) {
                self.state.structure.frames[0].nodes.insert(decl, terminal);
            }
        }
    }

    /// The node `decl` as a node of the body being lowered, named `prefix` and its own name (`lag.y`
    /// for a signal of a hoisted frame): added to the structure; its terminal. `None` after a diagnostic.
    pub(super) fn add_node(&mut self, decl: DeclarationId, role: NodeRole, prefix: &str, frame: usize) -> Option<Terminal> {
        let node = self.lower_node(decl, role, prefix, frame)?;
        self.state.digital.structure.nodes.push(node);
        Some(Terminal::Node(self.state.digital.structure.nodes.len() as u32 - 1))
    }

    /// Builds the body node with the frame's prefix, or returns `None` if lowering fails.
    fn lower_node(&mut self, decl: DeclarationId, role: NodeRole, prefix: &str, frame: usize) -> Option<BodyNode> {
        let data = self.state.design.declaration_data(decl).clone();
        let name = format!("{prefix}{}", data.name.as_ref().map_or("", |n| n.text.as_str()));
        self.lower_node_named(decl, role, &name, frame)
    }

    /// The node `decl` named `name` in the body: one node, or one element of an array of nodes (`carrier_arrays.rs`).
    pub(in crate::elaboration) fn lower_node_named(&mut self, decl: DeclarationId, role: NodeRole, name: &str, frame: usize) -> Option<BodyNode> {
        let data = self.state.design.declaration_data(decl).clone();
        let name = name.to_string();
        let (ty, init) = match &data.kind {
            DeclarationKind::Port(p) => (p.value_type, None),
            DeclarationKind::Signal(s) => (s.value_type, s.initial_value),
            _ => return None,
        };
        let nature = match self.state.constants.typed_node_array(decl).map(|t| t.innermost().clone()) {
            Some(CheckedType::Node(nature)) => self.analog().nature(nature)?,
            _ => self.nature_declaration_of(ty).and_then(|n| self.analog().nature(n))?,
        };
        let init = match (init, self.state.types.node_array(decl).is_some()) {
            (_, true) => None,
            (init, false) => init,
        };
        let init = match init {
            Some(expr) => match self.elaboration.state.constants.value(expr, &self.frame_bindings(frame).for_initial_values()) {
                Ok(TypeConstant::Real(value)) => Some(value),
                // the checker holds the initial value of a node to `f64` (`E0210`)
                Ok(_) => {
                    self.internal_error("the initial value of a node that is no `f64`");
                    return None;
                }
                Err(fault) => {
                    self.const_fault(&fault, "a node's initial value");
                    return None;
                }
            },
            None => None,
        };
        let origin = self.state.locator.declaration(decl);
        Some(BodyNode { name, nature, role, initial_value: init, origin })
    }
}

/// The frame a lowering left when it entered another (`StructureLowering::enter_frame`).
pub(in crate::elaboration) struct FrameEntry {
    /// The frame `scope` read before.
    outer: usize,
    /// The module params the types read before.
    params: Bindings,
    /// The substitution the types read before.
    substitution: crate::types::Substitution,
    /// The iterations of the unrolled loops `scope` sat in before.
    loop_ordinals: Vec<u64>,
}
