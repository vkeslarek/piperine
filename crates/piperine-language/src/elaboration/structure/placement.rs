//! Placement: the instance tree, the node table and the net table. An instance is one placement
//! of a module, bound to the parent's nodes and nets and to param values; the tree is walked in
//! pre-order, children in source order. Every signal of every instance is one node of the design,
//! named by path; a port is not a node, it is bound to the parent's node or to ground (§21 rules 1
//! and 3), except a node port of the top, which is a node of the design for the host to drive
//! (§8.1.14, `host_sources.rs`). The discrete twin: every signal carrier of every instance is one net, named by path,
//! a carrier port is bound to the parent's net, and a discrete port of the top is a net of the
//! top.

use super::StructureLowering;
use std::collections::BTreeMap;
use piperine_ir::{CarrierRole, TypeConstant, InstanceId, ReachedItem, InstanceSpec, IrNetId, BuildNetSpec, NodeRef, NodeSpec, IrOrigin, ParamOrigin, Terminal};

use super::body::{ModulePlan, ParamPlan};
use crate::elaboration::constants::{Bindings, ConstFault};
use crate::elaboration::functions::instances::FunctionInstance;
use super::multipliers::Multiplier;
use super::structural::BodyKey;
use crate::elaboration::analog::host_sources::{HostPort, HostSources};
use crate::elaboration::digital::resolvers::{DeclaredNet, ResolvedUse};
use crate::msl::{Diagnostic, Span};
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, FileId};
use crate::types::Substitution;
use piperine_ir::NodeRole;

/// One placement about to become an instance.
struct Placing {
    module: DeclarationId,
    /// The arguments of the instance of a generic module this placement makes.
    instance: Option<FunctionInstance>,
    /// `Top.r1`: the path of the instance.
    path: String,
    name: String,
    parent: Option<InstanceId>,
    /// What each port of the module is bound to, in port order.
    ports: Vec<NodeRef>,
    /// The net each carrier port of the module is bound to, in port order; empty for the top.
    carrier_ports: Vec<Option<IrNetId>>,
    /// The values the placement writes: (index in the module's params, value, the expression).
    given: Vec<(u32, TypeConstant, BodyExpressionId)>,
    /// The instances above that stand for more than one copy, the outermost first (`multipliers.rs`).
    multipliers: Vec<Multiplier>,
    /// The values of their params, which the body takes after its own.
    inherited: Vec<TypeConstant>,
    /// Where diagnostics of the placement sit.
    file: FileId,
    span: Span,
    origin: IrOrigin,
    /// The alias the placement is written through (§8.6.6): it names the alias in `E0319` and has the instance record where each
    /// param's value came from.
    alias: Option<DeclarationId>,
    /// Whether the body of the parent reads a node or a carrier of the instance by its place in the body.
    read_by_parent: bool,
}

/// An instance placed: its own nodes and nets, which a parent that reaches into it binds to.
struct Placed {
    instance: InstanceId,
    nodes: Vec<NodeRef>,
    nets: Vec<IrNetId>,
    /// The node the top's placement made for each of its node ports (§8.1.14); empty below the top.
    host_ports: Vec<HostPort>,
}

/// What the params of an instance are bound to.
struct BoundParams {
    /// The value of each param, in order.
    values: Vec<TypeConstant>,
    /// The same values by name, which the param values of its children read.
    bindings: Bindings,
    /// The params nothing bound, by index and ascending: each is at its default.
    defaulted: Vec<u32>,
}

/// The instance whose children are being placed: what they bind to.
struct Parent<'a> {
    instance: InstanceId,
    path: &'a str,
    nodes: &'a [NodeRef],
    nets: &'a [IrNetId],
    /// The values of its params, which its children's param values may read.
    bindings: &'a Bindings,
    /// The values it took from the instances above it that stand for more than one copy.
    inherited: &'a [TypeConstant],
    /// The value of each param of its body, in order: what a function value it passes on to a child captured is among them.
    params: &'a [TypeConstant],
    /// Whether its body reads a node or a carrier of the child being placed.
    reads_child: bool,
}

impl Placing {
    /// The values of what the function values the instance is given captured, its params from the index `first` on (`callables.rs`).
    fn environment(&self, first: usize) -> Vec<TypeConstant> {
        let mut captured: Vec<(u32, TypeConstant)> = self.given.iter().filter(|(index, _, _)| *index as usize >= first).map(|(index, value, _)| (*index, *value)).collect();
        captured.sort_by_key(|(index, _)| *index);
        captured.into_iter().map(|(_, value)| value).collect()
    }

    /// The first value the placement writes for each param, with its expression, by the index of the param.
    fn given_by_param(&self) -> BTreeMap<usize, (TypeConstant, BodyExpressionId)> {
        self.given.iter().rev().map(|(index, value, expr)| (*index as usize, (*value, *expr))).collect()
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The top instance and, below it, the whole tree. `None` after a diagnostic.
    pub(in crate::elaboration) fn place_top(&mut self, top: DeclarationId) -> Option<InstanceId> {
        let data = self.state.design.declaration_data(top).clone();
        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let span = data.name.as_ref().map_or(data.span, |n| n.span);
        let placing = Placing { module: top, instance: None, path: name.clone(), name, parent: None, ports: Vec::new(), carrier_ports: Vec::new(), given: Vec::new(), multipliers: Vec::new(), inherited: Vec::new(), file: data.file, span, origin: self.state.locator.declaration(top), alias: None, read_by_parent: false };
        let path = placing.path.clone();
        let placed = self.place(placing, &mut Vec::new())?;
        HostSources::new(&mut self.state.builder).place(placed.instance, &path, &placed.host_ports);
        self.analog().adopt_built_expressions();
        Some(placed.instance)
    }

    /// Place `placing`, then its children. `stack` holds the modules being placed above it; a chain of generic module
    /// instances may be a thousand deep, so each level runs on a stack segment of its own when the stack runs low. What is
    /// written in the module (a default, a `where`, a param value of a child) reads the generic arguments of the instance.
    fn place(&mut self, placing: Placing, stack: &mut Vec<BodyKey>) -> Option<Placed> {
        let own = placing.instance.as_ref().map_or_else(Substitution::new, |instance| self.instance_substitution(instance.item, &instance.arguments));
        let outer = self.elaboration.state.constants.set_substitution(own);
        let placed = crate::stack::Stack::wide(|| self.place_instance(placing, stack));
        self.state.constants.set_substitution(outer);
        placed
    }

    /// [`StructureLowering::place`] on the stack it runs on.
    fn place_instance(&mut self, placing: Placing, stack: &mut Vec<BodyKey>) -> Option<Placed> {
        let param_plans = self.plans_of(placing.module, placing.instance.as_ref())?.ordered().to_vec();
        let BoundParams { values: mut params, bindings, defaulted } = self.bind_params(&placing, &param_plans)?;
        // the params of the body: its own, those of the instances above it, then what its function values captured
        let first_captured = param_plans.len() + placing.inherited.len();
        params.extend(placing.inherited.iter().copied());
        params.extend(placing.environment(first_captured));
        // a module that places itself with the params it was placed with never ends; with others it is a recursion by
        // generation that the params bring to an end (§8.2.7), bounded by the depth of D7
        let key = self.body_key(placing.module, placing.instance.as_ref(), &bindings, &placing.multipliers)?;
        if stack.contains(&key) {
            let module = self.state.design.declaration_data(placing.module).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
            let message = format!("module `{module}` places itself (through `{}`)", placing.path);
            self.report(placing.file, Diagnostic::new("E0341", message, placing.span, "recursive placement"));
            return None;
        }
        let plan = self.instance_plan(&placing, &bindings)?;
        for (index, expression, items) in &plan.sibling_defaults {
            if defaulted.contains(index) {
                params[*index as usize] = self.value_in_frames(*expression, &bindings, &[], items)?;
            }
        }
        self.judge_initial_values(&plan.initial_conditions, &bindings, &placing.path);
        self.judge_placed_conditions(&plan.placed_conditions, &bindings);
        let declared_by = self.state.builder.next_instance_id();
        let mut ports = placing.ports.iter().copied();
        let mut nodes = Vec::new();
        let mut host_ports = Vec::new();
        for node in &plan.nodes {
            match node.role {
                // The top has no parent to bind a port: its node is the design's own, driven by
                // the host (§8.1.14). An open port of a child is ground.
                NodeRole::Port => match ports.next() {
                    Some(bound) => nodes.push(bound),
                    None if placing.parent.is_none() => {
                        let id = self.state.builder.node(NodeSpec { path: format!("{}.{}", placing.path, node.name), nature: node.nature, declared_by, initial_value: node.initial_value, origin: node.origin.clone() });
                        host_ports.push(HostPort { name: node.name.clone(), node: id, nature: node.nature, origin: node.origin.clone() });
                        nodes.push(NodeRef::Node(id));
                    }
                    None => nodes.push(NodeRef::Ground),
                },
                NodeRole::Signal => {
                    let id = self.state.builder.node(NodeSpec { path: format!("{}.{}", placing.path, node.name), nature: node.nature, declared_by, initial_value: node.initial_value, origin: node.origin.clone() });
                    nodes.push(NodeRef::Node(id));
                }
                // The child's node as this body names it (`p.sn`): made before any child is placed, so a placement connects to
                // it whatever the order of the two (§8.2), and made one node with the child's own once the child is placed.
                NodeRole::Reached => {
                    let id = self.state.builder.node(NodeSpec { path: format!("{}.{}", placing.path, node.name), nature: node.nature, declared_by, initial_value: node.initial_value, origin: node.origin.clone() });
                    nodes.push(NodeRef::Node(id));
                }
            }
        }
        self.merge_instance_nodes(&plan, &nodes);
        let nets = self.nets(&placing, &plan, declared_by);
        let mut origins = self.param_origins(&placing, params.len());
        origins[param_plans.len()..first_captured].fill(ParamOrigin::Placement);
        let alias_path = placing.alias.map(|alias| crate::pom::Reflect::qualified_name(crate::pom::Declaration::new(self.state.design, alias)));
        let instance = self.state.builder.instance(InstanceSpec { path: placing.path.clone(), name: placing.name, body: plan.body, parent: placing.parent, nodes: nodes.clone(), params: params.clone(), origin: placing.origin });
        if let Err(error) = self.state.builder.set_param_origins(instance, origins) {
            self.internal_error(&error.to_string());
        }
        // the body says which defaults the host recomputes, the placement which params of this instance hold theirs (§8.1.16)
        let live_defaults: Vec<u32> = plan.live_defaults.iter().copied().filter(|param| defaulted.contains(param)).collect();
        if let Err(error) = self.state.builder.set_live_defaults(instance, live_defaults) {
            self.internal_error(&error.to_string());
        }
        if let Some(alias) = alias_path
            && let Err(error) = self.state.builder.set_alias(instance, alias)
        {
            self.internal_error(&error.to_string());
        }
        if !nets.is_empty() {
            if let Err(error) = self.state.builder.bind_nets(instance, nets.clone()) {
                self.internal_error(&error.to_string());
            }
        }
        for resolved in &plan.resolved {
            let carrier = &plan.carriers[resolved.of.carrier as usize];
            let CarrierRole::Resolved { driven, .. } = &carrier.role else { continue };
            // a reached one is recorded once the child is placed and its net is known (`bind_reaches`)
            if plan.is_reached(resolved.of.carrier) {
                continue;
            }
            let host_port = placing.parent.is_none() && (resolved.of.carrier as usize) < plan.port_carriers;
            self.state.digital.resolvers.record(ResolvedUse { instance, path: placing.path.clone(), net: nets[resolved.of.carrier as usize], plan: resolved.clone(), value: carrier.value_type.clone(), driven: driven.clone(), host_port });
        }
        stack.push(key);
        let reached = self.place_children(&plan, instance, &placing.path, (&params, &bindings, placing.inherited.as_slice()), (&nodes, &nets), stack);
        stack.pop();
        // a carrier this instance reaches into a child is that child's net: the parent that reaches it in turn binds to it (§8.2.8)
        let mut nets = nets;
        for (carrier, net) in reached {
            nets[carrier as usize] = net;
        }
        Some(Placed { instance, nodes, nets, host_ports })
    }

    /// The plan of the body of the instance `placing`, whose params hold `bindings`: the one the instances of its module share, or one of its
    /// own when it holds as a constant a param of an instance below it and the host gives a value there (§8.2.8).
    fn instance_plan(&mut self, placing: &Placing, bindings: &Bindings) -> Option<ModulePlan> {
        let shared = self.body_plan(placing.module, placing.instance.as_ref(), bindings, &placing.multipliers, None)?;
        // the body of the top is lowered with what the host gives: it has one instance
        if placing.parent.is_none() || !shared.freezes_params || !self.state.overrides.gives_below(&placing.path) {
            return Some(shared);
        }
        let own = self.body_plan(placing.module, placing.instance.as_ref(), bindings, &placing.multipliers, Some(placing.path.as_str()))?;
        if placing.read_by_parent && !own.lists_the_items_of(&shared) {
            let message = format!("a value the host gives below `{}` changes the nodes or the carriers that instance has, and its parent reads one of them: give the value in the source", placing.path);
            self.report(placing.file, Diagnostic::new("E0803", message, placing.span, "an instance whose structure the parent reads"));
            return None;
        }
        Some(own)
    }

    /// Places the children of `plan` under `instance`, in source order. A node connection is hardware, not a value (§8.2.14):
    /// every node this body reaches into a child (`Th(c0.sn)`, `bank.c0.sn`) is a node already, made with the body's own, so a
    /// child connects to it whether the child that owns it is placed before or after, or is the child itself (§8.3.5: a cycle of
    /// node connections holds an unknown, the node).
    fn place_children(&mut self, plan: &ModulePlan, instance: InstanceId, path: &str, (params, bindings, inherited): (&[TypeConstant], &Bindings, &[TypeConstant]), (nodes, nets): (&[NodeRef], &[IrNetId]), stack: &mut Vec<BodyKey>) -> Vec<(u32, IrNetId)> {
        let mut reached = Vec::new();
        for (index, child) in plan.children.iter().enumerate() {
            let reads_child = plan.reaches.iter().any(|reach| reach.child == index as u32);
            let parent = Parent { instance, path, nodes, nets, bindings, params, inherited, reads_child };
            if let Some(placed) = self.place_child(child, &parent, stack) {
                reached.extend(self.bind_reaches(plan, path, index as u32, instance, &placed, nodes));
            }
        }
        reached
    }

    /// Binds each node and carrier `instance` (at `path`) reads of its child number `child` (`inst.name`, a
    /// `Reach` of the body) to the child instance's own, now that the child is placed. The node `nodes` made for a reached slot
    /// becomes one node with the child's (`IrBuilder::merge_nodes`), so a sibling placed before is connected to it too. A
    /// reached carrier the body drives is a holder of the child's net: it is recorded with the net it is bound to. The reached
    /// carriers bound are returned with their nets.
    fn bind_reaches(&mut self, plan: &ModulePlan, path: &str, child: u32, instance: InstanceId, placed: &Placed, nodes: &[NodeRef]) -> Vec<(u32, IrNetId)> {
        let mut reached = Vec::new();
        for reach in plan.reaches.iter().filter(|r| r.child == child) {
            match reach.item {
                ReachedItem::Node { node, child_node } => {
                    if let Some(own) = placed.nodes.get(child_node as usize) {
                        if let Err(error) = self.state.builder.bind_reached_node(instance, node, *own) {
                            self.internal_error(&error.to_string());
                        }
                        if let Some(NodeRef::Node(standing)) = nodes.get(node as usize) {
                            self.state.builder.merge_nodes(*own, *standing);
                        }
                    }
                }
                ReachedItem::Carrier { carrier, child_carrier } => {
                    if let Some(own) = placed.nets.get(child_carrier as usize) {
                        if let Err(error) = self.state.builder.bind_reached_net(instance, carrier, *own) {
                            self.internal_error(&error.to_string());
                        }
                        self.record_reached_drive(plan, path, instance, carrier, *own);
                        reached.push((carrier, *own));
                    }
                }
            }
        }
        reached
    }

    /// Remembers the reached carrier `carrier` of `instance` when the body drives it: it is a resolved carrier bound to `net`.
    fn record_reached_drive(&mut self, plan: &ModulePlan, path: &str, instance: InstanceId, carrier: u32, net: IrNetId) {
        let Some(resolved) = plan.resolved.iter().find(|resolved| resolved.of.carrier == carrier) else { return };
        let carried = &plan.carriers[carrier as usize];
        let CarrierRole::Resolved { driven, .. } = &carried.role else { return };
        self.state.digital.resolvers.record(ResolvedUse { instance, path: path.to_string(), net, plan: resolved.clone(), value: carried.value_type.clone(), driven: driven.clone(), host_port: false });
    }

    /// Makes the two ends of each branch the body merges one node in the instance whose nodes are
    /// `nodes` (`IrBuilder::merge_nodes`): ground absorbs the node it meets.
    fn merge_instance_nodes(&mut self, plan: &ModulePlan, nodes: &[NodeRef]) {
        let end = |terminal: &Terminal| match terminal {
            Terminal::Node(i) => nodes.get(*i as usize).copied().unwrap_or(NodeRef::Ground),
            _ => NodeRef::Ground,
        };
        for (plus, minus) in &plan.merges {
            match (end(plus), end(minus)) {
                (kept, NodeRef::Node(merged)) => self.state.builder.merge_nodes(kept, merged),
                (NodeRef::Node(merged), kept @ NodeRef::Ground) => self.state.builder.merge_nodes(kept, merged),
                _ => {}
            }
        }
    }

    /// The net of each carrier of the instance being placed, in the body's carrier order: a carrier
    /// port the parent binds takes the parent's net; any other carrier (a signal, a port of the
    /// top) declares its own, named by its path, with the carrier's initial value as the net's
    /// (§5.2.3: the declaring module gives it).
    fn nets(&mut self, placing: &Placing, plan: &ModulePlan, declared_by: InstanceId) -> Vec<IrNetId> {
        let (carriers, port_carriers) = (&plan.carriers, plan.port_carriers);
        let mut bound = placing.carrier_ports.iter().copied();
        let mut nets = Vec::new();
        for (position, carrier) in carriers.iter().enumerate() {
            let reached = plan.is_reached(position as u32);
            let given = match carrier.role {
                CarrierRole::In | CarrierRole::Out => bound.next().flatten(),
                // a resolved port is bound to the parent's net, a resolved signal makes its own
                CarrierRole::Resolved { .. } if reached => None,
                CarrierRole::Resolved { .. } if position < port_carriers => bound.next().flatten(),
                CarrierRole::Signal | CarrierRole::Reached | CarrierRole::Internal | CarrierRole::Resolved { .. } => None,
            };
            // A reached carrier has no net of its own: this one is a placeholder `bind_reaches`
            // replaces with the child's, so its path cannot be the child's (`Top.c.state`).
            let at = if reached { format!("{}.reach.{}", placing.path, carrier.name) } else { format!("{}.{}", placing.path, carrier.name) };
            let net = match given {
                Some(net) => net,
                None => {
                    let made = self.state.builder.net(BuildNetSpec { path: at.clone(), value_type: carrier.value_type.clone(), declared_by, initial_value: carrier.initial_value, origin: carrier.origin.clone() });
                    if matches!(carrier.role, CarrierRole::Resolved { .. }) && !reached {
                        self.state.digital.resolvers.declare(made, DeclaredNet { declared_by, path: at, origin: carrier.origin.clone() });
                    }
                    made
                }
            };
            nets.push(net);
        }
        nets
    }

    /// One child of the instance `parent`: its ports bound to the parent's nodes and nets, each
    /// param value that reads the parent's params evaluated over the parent's bound values
    /// `bindings`.
    fn place_child(&mut self, child: &super::children::ChildPlan, parent: &Parent, stack: &mut Vec<BodyKey>) -> Option<Placed> {
        let node = self.state.design.expression_node(child.call).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        let ports = child
            .terminals
            .iter()
            .map(|t| match t {
                Terminal::Node(i) => parent.nodes.get(*i as usize).copied().unwrap_or(NodeRef::Ground),
                Terminal::Ground => NodeRef::Ground,
                Terminal::Own(_) => panic!("Ir::check: an own terminal belongs in a child's node slot only"),
            })
            .collect();
        let carrier_ports = child.carriers.iter().map(|c| c.and_then(|i| parent.nets.get(i as usize).copied())).collect();
        let mut given = Vec::new();
        for (index, value, expr) in &child.given {
            let value = match value {
                Some(value) => *value,
                // a value written in generation reads the iteration's loop variables beside the parent's params, one written in an
                // operator the params of that operator (`frame_params.rs`)
                None => self.value_in_frames(*expr, parent.bindings, &child.frames, &child.unrolled)?,
            };
            given.push((*index, value, *expr));
        }
        for (index, own, read) in &child.passed {
            given.push((*index, *parent.params.get(*own as usize)?, *read));
        }
        let inherited = self.multiplier_values(child, parent.bindings, parent.inherited)?;
        let placing = Placing {
            module: child.module,
            instance: child.instance.clone(),
            path: format!("{}.{}", parent.path, child.name),
            name: child.name.clone(),
            parent: Some(parent.instance),
            ports,
            carrier_ports,
            given,
            multipliers: child.multipliers.iter().map(|(multiplier, _)| multiplier.clone()).collect(),
            inherited,
            file,
            span: node.span,
            origin: self.state.locator.origin(file, node.span),
            alias: self.state.design.alias_named_by(child.call),
            read_by_parent: parent.reads_child,
        };
        self.place(placing, stack)
    }

    /// The name `decl` is declared with; empty for a declaration without one.
    pub(super) fn written_name(&self, decl: DeclarationId) -> String {
        self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone())
    }

    /// Where the value of each of the `count` params of an instance came from (§21 rule 11): the block of the alias of the
    /// chain (when the placement is written through one) that wrote the value given, the placement's block, else the default. A value the host bound before
    /// the run is the host's, which the host records; here it is the placement's or the default.
    fn param_origins(&self, placing: &Placing, count: usize) -> Vec<ParamOrigin> {
        let given = placing.given_by_param();
        (0..count).map(|index| self.value_origin(placing.alias, given.get(&index).map(|(_, expr)| *expr))).collect()
    }

    /// Where the value `given` of a param came from, for a placement written through `alias` when it is through one: the block of the
    /// alias of its chain that wrote it, the placement's block, or the default when none is given.
    pub(super) fn value_origin(&self, alias: Option<DeclarationId>, given: Option<BodyExpressionId>) -> ParamOrigin {
        let Some(given) = given else { return ParamOrigin::Default };
        let owner = self.state.design.expression_node(given).owner;
        let chain = alias.map(|alias| self.state.design.alias_chain(alias)).unwrap_or_default();
        if chain.contains(&owner) {
            return ParamOrigin::Alias(crate::pom::Reflect::qualified_name(crate::pom::Declaration::new(self.state.design, owner)));
        }
        ParamOrigin::Placement
    }

    /// The default `plan` gives a param of an instance whose earlier params hold `bound`. It reads those and no other: the params of
    /// the body lowered last are not its own.
    fn default_of_placed(&mut self, plan: &ParamPlan, bound: &Bindings) -> Result<Option<TypeConstant>, ConstFault> {
        let outer = self.state.constants.set_frame_params(Bindings::new());
        let default = self.default_at(plan, bound);
        self.state.constants.set_frame_params(outer);
        default
    }

    /// Whether the default of the param of `plan` reads an instance `module` places: no placement folds it.
    fn waits_for_the_body(&self, module: DeclarationId, plan: &ParamPlan) -> bool {
        let DeclarationKind::Param(declared) = &self.state.design.declaration_data(plan.declaration).kind else { return false };
        plan.default.is_none() && plan.default_over_params.is_none() && declared.default.is_some_and(|expression| self.reads_an_instance(module, expression))
    }

    /// The value of each param of the instance, the one the host bound before the run to a key param, else the one given, else
    /// the default (one that reads earlier params folded over their values here, §8.1.16), the bindings its children's param
    /// values read, and which params took their default. A required param left out, by the placement or, for the top, by the host, is `E0319`; a false `where` is `E0317`, naming the param's path.
    fn bind_params(&mut self, placing: &Placing, plans: &[ParamPlan]) -> Option<BoundParams> {
        let given = placing.given_by_param();
        let mut values = Vec::new();
        let mut bindings = Bindings::new();
        let mut defaulted = Vec::new();
        let mut ok = true;
        for (index, param) in plans.iter().enumerate() {
            let written = given.get(&index).map(|(value, _)| *value);
            let bound = match self.host_override(placing.module, &placing.path, plans, index, (placing.file, placing.span)).or(written) {
                Some(value) => Some(value),
                None => match self.default_of_placed(param, &bindings) {
                    Ok(value) => {
                        defaulted.push(index as u32);
                        value
                    }
                    Err(fault) => {
                        self.const_fault(&fault, "a param default");
                        ok = false;
                        continue;
                    }
                },
            };
            // the top has no placement to bind a required param: the host does (§8.1.17)
            // a default over a param of an instance the body places has its value once the body is known
            if bound.is_none() && self.waits_for_the_body(placing.module, param) {
                values.push(TypeConstant::Integer(0));
                continue;
            }
            let chosen = match bound {
                None if placing.parent.is_none() => self.required_by_the_host(&placing.path, param, (placing.file, placing.span)),
                bound => bound,
            };
            match chosen {
                Some(value) => {
                    // the host binds a leaf of a key param as it binds a whole one: the defaults and the children after it read it
                    let Some(value) = self.with_host_leaves(placing.module, &placing.path, param, value, (placing.file, placing.span)) else {
                        ok = false;
                        continue;
                    };
                    self.bind_param(&mut bindings, param.declaration, value);
                    values.push(value);
                }
                None => {
                    let message = match placing.alias {
                        Some(alias) => format!("`{}`, an instance of `{}` through the alias `{}`, leaves the required param `{}` unbound (§8.6.7)", placing.path, self.written_name(placing.module), self.written_name(alias), param.name),
                        None => format!("`{}` leaves the required param `{}` unbound", placing.path, param.name),
                    };
                    self.report(placing.file, Diagnostic::new("E0319", message, placing.span, "required param not bound"));
                    ok = false;
                }
            }
        }
        if !ok {
            return None;
        }
        for (index, param) in plans.iter().enumerate() {
            let Some(cond) = param.where_ else { continue };
            let at = given.get(&index).map(|(_, expr)| self.state.design.expression_node(*expr).span).unwrap_or(placing.span);
            match self.state.constants.value(cond, &bindings) {
                Ok(TypeConstant::Bool(true)) => {}
                Ok(TypeConstant::Bool(false)) => {
                    let message = format!("the `where` of the param `{}.{}` is false for the value {}", placing.path, param.name, values[index]);
                    self.report(placing.file, Diagnostic::new("E0317", message, at, "`where` is false"));
                    ok = false;
                }
                Ok(TypeConstant::Real(_) | TypeConstant::Integer(_) | TypeConstant::Aggregate(_) | TypeConstant::FloatBits(_) | TypeConstant::Wide(_)) => {
                    self.broken_invariant(placing.file, at, "a `where` that is not a `bool` reached lowering");
                    ok = false;
                }
                Err(fault) => {
                    self.const_fault(&fault, "a `where` condition");
                    ok = false;
                }
            }
        }
        // the `where` of an instance of a generic module is discharged when its body is asked for (`generic_bodies.rs`)
        if placing.instance.is_none()
            && let DeclarationKind::Module(m) = &self.state.design.declaration_data(placing.module).kind
            && let Some(cond) = m.where_
        {
            match self.state.constants.value(cond, &bindings) {
                Ok(TypeConstant::Bool(false)) => {
                    let message = format!("the `where` of module `{}` is false for the instance `{}`", self.state.design.declaration_data(placing.module).name.as_ref().map_or("", |n| n.text.as_str()), placing.path);
                    self.report(placing.file, Diagnostic::new("E0317", message, placing.span, "`where` is false"));
                    ok = false;
                }
                Ok(_) => {}
                Err(fault) => {
                    self.const_fault(&fault, "a module `where` condition");
                    ok = false;
                }
            }
        }
        ok.then_some(BoundParams { values, bindings, defaulted })
    }
}
