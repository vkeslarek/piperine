//! One IR body per module the top reaches: its params (type, folded default, `where` lowered
//! over the body's own params), its nodes (ports first, then signals, with nature and initial
//! potential). A body is a function of its module alone: one variant per module in M1.

use super::StructureLowering;
use piperine_ir::{BodyId, BodyNode, BodySpec, Carrier, Child, TypeConstant, NatureId, NodeRole, IrOrigin, Merge, BodyParam, IrReal, Terminal, ValueType, ExpressionId as LoweredExpr};

use crate::elaboration::digital::carriers::{CarrierFrame, Structure};
use super::children::ChildPlan;
use crate::elaboration::constants::{Bindings, ConstFault};
use crate::elaboration::functions::instances::FunctionInstance;
use super::structural::BodyKey;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::StructureForm;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId};
use crate::types::CheckedType;

/// A param of a module, as placement needs it.
#[derive(Clone)]
pub(super) struct ParamPlan {
    pub(in crate::elaboration) declaration: DeclarationId,
    pub(in crate::elaboration) name: String,
    pub(in crate::elaboration) default: Option<TypeConstant>,
    /// A default that reads earlier params (`g: f64 = 1.0 / r`, §8.1.16): folded at each placement over the values the
    /// params before it take there, so `default` is `None`. Every param it reads is structural (`structural.rs`).
    pub(super) default_over_params: Option<BodyExpressionId>,
    /// The `where` condition as written, evaluated at each placement over the bound values.
    pub(super) where_: Option<BodyExpressionId>,
}

/// A node of a module: a port or a signal.
#[derive(Clone)]
pub(in crate::elaboration) struct NodePlan {
    pub(in crate::elaboration) name: String,
    pub(in crate::elaboration) role: NodeRole,
    pub(in crate::elaboration) nature: NatureId,
    pub(in crate::elaboration) initial_value: Option<IrReal>,
    pub(in crate::elaboration) origin: IrOrigin,
}

/// What placement reads of a lowered module: its nodes and carriers in body order, and
/// the placements it writes.
#[derive(Clone)]
pub(in crate::elaboration) struct ModulePlan {
    pub(in crate::elaboration) body: piperine_ir::BodyId,
    pub(in crate::elaboration) nodes: Vec<NodePlan>,
    /// The branches the body merges: in every instance their two ends are one node.
    pub(in crate::elaboration) merges: Vec<(Terminal, Terminal)>,
    /// Every carrier of the body, in its order: each is bound to one net per instance.
    pub(in crate::elaboration) carriers: Vec<Carrier>,
    /// How many of the leading carriers are ports of the module itself.
    pub(in crate::elaboration) port_carriers: usize,
    /// What the body says of each of its resolved carriers (`resolvers.rs`).
    pub(in crate::elaboration) resolved: Vec<crate::elaboration::digital::resolvers::ResolvedPlan>,
    pub(in crate::elaboration) children: Vec<ChildPlan>,
    /// The nodes and carriers of children the body reads: placement binds each once the child is placed.
    pub(in crate::elaboration) reaches: Vec<piperine_ir::Reach>,
}

impl ModulePlan {
    /// Whether carrier `carrier` of the body stands for a carrier of a child (`inst.name`): a resolved one is a drive of the
    /// child's net, with no net of its own.
    pub(in crate::elaboration) fn is_reached(&self, carrier: u32) -> bool {
        self.reaches.iter().any(|reach| matches!(reach.item, piperine_ir::ReachedItem::Carrier { carrier: reached, .. } if reached == carrier))
    }
}

impl StructureLowering<'_, '_, '_> {
    /// What the body being lowered says of each resolved carrier: its nature, the `impl` its drives picked, whether it
    /// holds a drive of the net and whether it reads `others()`.
    fn resolved_plans(&self) -> Vec<crate::elaboration::digital::resolvers::ResolvedPlan> {
        self.state.digital.structure
            .resolved_carriers
            .iter()
            .map(|(carrier, decl, nature)| crate::elaboration::digital::resolvers::ResolvedPlan {
                carrier: *carrier,
                declaration: *decl,
                nature: *nature,
                implementation: self.concrete_implementation(*decl, *nature),
                drives: self.state.digital.structure.committed.contains(carrier) || self.state.digital.structure.drives.iter().any(|drive| drive.carrier == *carrier) || self.state.digital.structure.carriers[*carrier as usize].initial_value.is_some(),
                reads_others: self.state.digital.structure.others_read.contains(carrier),
            })
            .collect()
    }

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
    pub(super) fn plan_module_params(&mut self, module: DeclarationId) -> Vec<ParamPlan> {
        let mut plans = Vec::new();
        for param in self.state.design.declaration_data(module).children.clone() {
            let data = self.state.design.declaration_data(param).clone();
            let DeclarationKind::Param(p) = &data.kind else { continue };
            let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
            let (default, default_over_params) = match p.default {
                Some(expr) => match self.fold_param_value(expr, &Bindings::new()) {
                    Ok(value) => (Some(value), None),
                    Err(ConstFault::UnboundParam { .. }) if self.reads_earlier_params_only(module, param, expr) => (None, Some(expr)),
                    Err(ConstFault::UnboundParam { .. }) => continue,
                    Err(fault) => {
                        self.const_fault(&fault, "a param default");
                        continue;
                    }
                },
                None => (self.absent_option(p), None),
            };
            plans.push(ParamPlan { declaration: param, name, default, default_over_params, where_: p.where_ });
        }
        // a value input of an instance that keeps its own body is a param of it, after the module's own (`hoist.rs`)
        for input in self.value_inputs_of(module) {
            plans.extend(self.value_input_plan(input));
        }
        plans
    }

    /// The plan of the value input `input` as a param of an instance that keeps its own body (`hoist.rs`): named as the port,
    /// with no `where`; an `Option` input left out holds `None`, any other has no default.
    fn value_input_plan(&mut self, input: DeclarationId) -> Option<ParamPlan> {
        let data = self.state.design.declaration_data(input).clone();
        let DeclarationKind::Port(port) = &data.kind else { return None };
        let written = self.typed_written(port.value_type)?;
        let default = if written.is_optional(self.state.design) {
            let stored = self.values().value_type(&written)?;
            self.digital().default_constant(&written, &stored)
        } else {
            None
        };
        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        Some(ParamPlan { declaration: input, name, default, default_over_params: None, where_: None })
    }

    /// Whether the default `expr` of the param `param` of `module` reads only params declared before `param` (§8.1.16); a
    /// read of `param` itself or of a later param is `E0321`, reported here.
    fn reads_earlier_params_only(&mut self, module: DeclarationId, param: DeclarationId, expr: BodyExpressionId) -> bool {
        let order = self.params_of(module);
        let own = order.iter().position(|p| *p == param);
        let mut read = Vec::new();
        self.collect_params(expr, &mut read);
        let Some(later) = read.into_iter().find(|p| order.iter().position(|q| q == p) >= own) else { return true };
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
    pub(super) fn plans_of(&self, module: DeclarationId, instance: Option<&FunctionInstance>) -> Option<&Vec<ParamPlan>> {
        match instance {
            Some(instance) => self.state.structure.instance_param_plans.get(instance),
            None => self.state.structure.param_plans.get(&module),
        }
    }

    /// The default of a param `declared` with none written: `None` for an `Option` param (§3.2.10), so an instance that binds nothing reads the absent case. A required param (§8.1.17, `ParamRequirement`, the
    /// rule the checker's templates follow) has no default to give (explicit-unknowns D4: no numeric, `bool` or enum `Default`).
    pub(super) fn absent_option(&mut self, declared: &crate::pom::ParamData) -> Option<TypeConstant> {
        let written = self.typed_written(declared.value_type)?;
        if crate::types::ParamRequirement::new(declared, self.is_omittable(&written)).is_required() {
            return None;
        }
        let stored = self.values().value_type(&written)?;
        self.digital().default_constant(&written, &stored)
    }

    /// Whether `ty` implements `Omittable` (§3.2.2): a param of it may be left out.
    fn is_omittable(&self, ty: &crate::types::CheckedType) -> bool {
        let Some(omitted) = self.state.design.language_items().declaration(crate::pom::LanguageItem::OmittableOmitted) else { return false };
        self.state.impls.implementation(omitted, ty, &mut |_, _| true).is_some()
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
        self.state.structure.frames = vec![CarrierFrame::root(module)];
        self.state.structure.deferred_conditions.clear();
        self.state.structure.frames[0].substitution = self.state.constants.substitution().clone();
        self.state.structure.body_keys = keys.clone();
        self.state.constants.set_frame_params(keys.clone());
        self.expand_generation(module);
        self.index_children(module);
        let params: Vec<DeclarationId> = data.children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Param(_))).collect();
        for (index, param) in params.iter().enumerate() {
            scope.values.params.insert(*param, index as u32);
        }
        let mut param_specs = Vec::new();
        for param in &params {
            if let Some(spec) = self.lower_param(&mut scope, module, *param) {
                param_specs.push(spec);
            }
        }
        // a value input of an instance that keeps its own body is a param of the instance, after the module's own (`hoist.rs`)
        for (offset, input) in self.value_inputs_of(module).into_iter().enumerate() {
            scope.values.params.insert(input, (params.len() + offset) as u32);
            if let Some(spec) = self.lower_value_input_param(module, input) {
                param_specs.push(spec);
            }
        }
        self.values().reserve_let_slots(&mut scope, module);
        self.lower_nodes(module);
        self.lower_nested_demands(&scope, module);
        let ammeters = self.analog().lower_ammeters(&mut scope, module);
        scope.analog.merged = self.merged_branches(&scope, module);
        self.digital().lower_carriers(0, module);
        self.lower_nested_carrier_demands(&scope, module);
        self.digital().lower_definitions(&scope);
        self.hoist_placements(&scope);
        scope.analog.addend_lets = self.analog().addend_only_ddt_lets(&scope, module);
        let mut analog = self.analog().lower_analog(&mut scope, module);
        if !ammeters.is_empty() {
            analog.get_or_insert_with(Vec::new).splice(0..0, ammeters);
        }
        if let Some(hoisted) = self.lower_hoisted_analog(&mut scope) {
            analog.get_or_insert_with(Vec::new).extend(hoisted);
        }
        self.join_deferred_conditions(&mut scope, module, &mut param_specs);
        self.analog().decide_branch_kinds(&mut scope);
        self.analog().check_selector_rule(&scope);
        let (children, child_plans): (Vec<Child>, Vec<ChildPlan>) = self.lower_children(&mut scope, module).into_iter().unzip();
        self.digital().lower_digital(&mut scope, module);
        self.digital().judge_element_coverage(module, &name);
        self.digital().judge_drive_overlaps(&name);
        self.digital().judge_drive_loops(&name);
        let carriers = self.state.digital.structure.carriers.clone();
        let port_carriers = self.state.digital.structure.port_carriers;
        let resolved = self.resolved_plans();
        let reaches = self.state.digital.structure.reaches.clone();
        let merged = scope.analog.merged.clone();
        let (node_specs, node_plans): (Vec<BodyNode>, Vec<NodePlan>) = std::mem::take(&mut self.state.digital.structure.nodes).into_iter().unzip();
        let (mut observables, unlisted) = self.analog().body_observables(&mut scope, module);
        observables.append(&mut scope.analog.observables);
        self.values().type_let_slots(&mut scope);
        let body = self.elaboration.state.builder.body(BodySpec {
            name,
            origin: self.state.locator.declaration(module),
            params: param_specs,
            nodes: node_specs,
            branches: scope.analog.branches,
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
        self.digital().finish_structure(body);
        for (plus, minus) in &merged {
            let built = self.state.builder.merge(body, Merge { plus: *plus, minus: *minus });
            self.built(built);
        }
        self.state.structure.plans.insert(key, ModulePlan { body, nodes: node_plans, merges: merged, carriers, port_carriers, resolved, children: child_plans, reaches });
    }

    /// The `where` of `module` lowered over the body's params, with the indices of those it reads, which hold the check, so
    /// that a `set` that makes it false is refused (§23.1 rule 6) and the run judges it when it starts; `None` for a
    /// module with no `where` or one that reads no param, which the check and the elaboration judge whole.
    fn lower_module_condition(&mut self, scope: &mut ElaboratorScope, module: DeclarationId) -> Option<(Vec<u32>, LoweredExpr, String)> {
        let data = self.state.design.declaration_data(module);
        let DeclarationKind::Module(declared) = &data.kind else { return None };
        let condition = declared.where_?;
        // the label is owned before the condition is lowered, which borrows the elaborator whole
        let label = format!("module {}", data.name.as_ref().map_or("", |name| name.text.as_str()));
        let lowered = self.values().lower_expression(scope, condition)?;
        let read: Vec<u32> = self.body_params_read(lowered).into_iter().collect();
        (!read.is_empty()).then_some((read, lowered, label))
    }

    /// The `where` of the params the body's hoisted placements defer (`lower_deferred_conditions`) joined into the check of
    /// each body param it reads, so a check that fails names a param it reads: a deferred value reads the placer's params, so the check
    /// runs when any of them is set and when the run starts. A placer with no param holds no deferred value, so none is left to judge.
    fn join_deferred_conditions(&mut self, scope: &mut ElaboratorScope, module: DeclarationId, params: &mut [BodyParam]) {
        let mut conditions = self.lower_deferred_conditions(scope);
        conditions.extend(self.lower_module_condition(scope, module));
        for (blamed, condition, label) in conditions {
            for index in blamed {
                let Some(param) = params.get_mut(index as usize) else { continue };
                // the check judges the param's own `where` first, then each placed param's: its name says which
                let judged = param.check_label.take().or_else(|| param.check.map(|_| param.name.clone()));
                param.check_label = Some(judged.map_or_else(|| label.clone(), |earlier| format!("{earlier}, {label}")));
                param.check = Some(match param.check {
                    None => condition,
                    Some(own) => {
                        let origin = param.origin.clone();
                        self.emit(piperine_ir::Expression::Binary { operator: piperine_ir::BinaryOp::And, left: own, right: condition }, ValueType::Bool, origin)
                    }
                });
            }
        }
    }

    /// The param `param` of `module` as the body has it: its type, its `where` lowered over the
    /// body's own params, and whether it fixes the body's structure.
    fn lower_param(&mut self, scope: &mut ElaboratorScope, module: DeclarationId, param: DeclarationId) -> Option<BodyParam> {
        let data = self.state.design.declaration_data(param).clone();
        let DeclarationKind::Param(p) = &data.kind else { return None };
        let plan = self.plans_of(module, self.state.structure.lowering.as_ref().and_then(|key| key.instance.as_ref()))?.iter().find(|plan| plan.declaration == param)?.clone();
        // A param of module type holds its template's number (`templates.rs`).
        let ty = if self.is_module_param(param) {
            ValueType::UnsignedInteger(32)
        } else if let Some(length) = self.template_array_length(param) {
            ValueType::Array(Box::new(ValueType::UnsignedInteger(32)), length as u64)
        } else { self.lower_param_type(data.file, p.value_type)? };
        let check = match p.where_ {
            Some(cond) => Some(self.values().lower_expression(scope, cond)?),
            None => None,
        };
        // a `str` param is fixed at elaboration (§8.1.19), so no host writes it, a key of its body or not
        let structural = ty == ValueType::Text || self.state.structure.keys.is_key(module, param);
        // a default that reads earlier params reads key params only, which the body fixes (§8.1.16)
        let default = match self.default_at(&plan, &self.state.structure.body_keys.clone()) {
            Ok(default) => default,
            Err(fault) => {
                self.const_fault(&fault, "a param default");
                return None;
            }
        };
        Some(BodyParam { name: plan.name, value_type: ty, default, check, check_label: None, structural, origin: self.state.locator.declaration(param) })
    }

    /// The value inputs of `module`, in the order of its ports.
    pub(super) fn value_inputs_of(&self, module: DeclarationId) -> Vec<DeclarationId> {
        self.state.design.declaration_data(module).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_)) && self.is_value_input(*c)).collect()
    }

    /// The value input `input` of `module` as a param of the body of an instance that keeps its own (`hoist.rs`): typed as the
    /// port, its default the one its plan holds, with no `where`.
    fn lower_value_input_param(&mut self, module: DeclarationId, input: DeclarationId) -> Option<BodyParam> {
        let plan = self.plans_of(module, self.state.structure.lowering.as_ref().and_then(|key| key.instance.as_ref()))?.iter().find(|plan| plan.declaration == input)?.clone();
        let data = self.state.design.declaration_data(input).clone();
        let DeclarationKind::Port(port) = &data.kind else { return None };
        let value_type = self.lower_param_type(data.file, port.value_type)?;
        let structural = self.state.structure.keys.is_key(module, input);
        Some(BodyParam { name: plan.name, value_type, default: plan.default, check: None, check_label: None, structural, origin: self.state.locator.declaration(input) })
    }

    /// The type a param of the declared type `ty` holds: one value, an `Option` being the arena enum like any other.
    fn lower_param_type(&mut self, file: crate::pom::FileId, ty: crate::pom::BodyTypeId) -> Option<ValueType> {
        // a `str` param holds the index of its text in the design's table (`ValueType::Text`)
        let stored = self.typed_written(ty).and_then(|t| if matches!(t, CheckedType::Str) { Some(ValueType::Text) } else { self.values().value_type(&t) });
        if stored.is_none() {
            let span = self.state.design.type_node(ty).span;
            self.refuse(file, span, StructureForm::ParamOfTypeThatHasNoValue);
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
    }

    /// Lowers code of `frame` from here on: `scope` reads its names and the types read its params. The state of the
    /// frame left comes back with `leave_frame`.
    pub(in crate::elaboration) fn enter_frame(&mut self, scope: &mut ElaboratorScope, frame: usize) -> FrameEntry {
        let params = self.frame_bindings(frame);
        let substitution = self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone());
        let outer = std::mem::replace(&mut scope.values.frame, frame);
        self.switch_generation(outer, frame);
        FrameEntry { outer, params: self.state.constants.set_frame_params(params), substitution }
    }

    /// Back to the frame `entry` left.
    pub(in crate::elaboration) fn leave_frame(&mut self, scope: &mut ElaboratorScope, entry: FrameEntry) {
        self.switch_generation(scope.values.frame, entry.outer);
        scope.values.frame = entry.outer;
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
        // a value input is a param of the body, not a node (`hoist.rs`)
        let node = |c: &DeclarationId| (self.state.types.carrier(*c).is_none() || self.state.types.node_array(*c).is_some()) && !self.state.design.is_bundle_owner(*c) && !self.is_value_input(*c);
        let ports = children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_)) && node(c));
        let signals = children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Signal(_)) && node(c));
        for (decl, role) in ports.map(|d| (d, NodeRole::Port)).chain(signals.map(|d| (d, NodeRole::Signal))).collect::<Vec<_>>() {
            if self.state.types.node_array(decl).is_some() {
                self.generated_items_complete(decl);
                if let Some((shape, first)) = self.digital().add_node_array(decl, role, "", 0) {
                    self.state.structure.frames[0].nodes.insert(decl, first);
                    self.state.structure.frames[0].node_shapes.insert(decl, shape);
                }
            } else if let Some(terminal) = self.add_node(decl, role, "", 0) {
                self.state.structure.frames[0].nodes.insert(decl, terminal);
            }
        }
    }

    /// The node `decl` as a node of the body being lowered, named `prefix` and its own name (`lag.y`
    /// for a signal of a hoisted frame): added to the structure; its terminal. `None` after a diagnostic.
    pub(super) fn add_node(&mut self, decl: DeclarationId, role: NodeRole, prefix: &str, frame: usize) -> Option<Terminal> {
        let (spec, plan) = self.lower_node(decl, role, prefix, frame)?;
        self.state.digital.structure.nodes.push((spec, plan));
        Some(Terminal::Node(self.state.digital.structure.nodes.len() as u32 - 1))
    }

    /// Builds the body node and its plan with the frame's prefix, or returns `None` if lowering fails.
    fn lower_node(&mut self, decl: DeclarationId, role: NodeRole, prefix: &str, frame: usize) -> Option<(BodyNode, NodePlan)> {
        let data = self.state.design.declaration_data(decl).clone();
        let name = format!("{prefix}{}", data.name.as_ref().map_or("", |n| n.text.as_str()));
        self.lower_node_named(decl, role, &name, frame)
    }

    /// The node `decl` named `name` in the body: one node, or one element of an array of nodes (`carrier_arrays.rs`).
    pub(in crate::elaboration) fn lower_node_named(&mut self, decl: DeclarationId, role: NodeRole, name: &str, frame: usize) -> Option<(BodyNode, NodePlan)> {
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
            Some(expr) => match self.elaboration.state.constants.value(expr, &self.frame_bindings(frame)) {
                Ok(TypeConstant::Real(value)) => Some(value),
                Ok(TypeConstant::Bool(_)) => {
                    self.elaboration.refuse(data.file, self.state.design.expression_node(expr).span, StructureForm::BoolInitialValue);
                    return None;
                }
                Ok(TypeConstant::Integer(_) | TypeConstant::FloatBits(_) | TypeConstant::Wide(_)) => {
                    self.elaboration.refuse(data.file, self.state.design.expression_node(expr).span, StructureForm::IntegerOrNumberWidthInitialValue);
                    return None;
                }
                Ok(TypeConstant::Aggregate(_)) => {
                    self.elaboration.refuse(data.file, self.state.design.expression_node(expr).span, StructureForm::CompositeInitialValue);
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
        let node = BodyNode { name: name.clone(), nature, role, initial_value: init, origin: origin.clone() };
        Some((node, NodePlan { name, role, nature, initial_value: init, origin }))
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
}
