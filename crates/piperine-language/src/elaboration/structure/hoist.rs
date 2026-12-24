//! The code of an instance of a module with a result (part III §8.3.12, Appendix C.1.1), an **operator** of the body that places it.
//! The rules of an instance are the language's, one for every placement (§8.3): its path, its params and its branches are its own
//! (`operators.rs`). This file says only where its code goes: a module with a result has a value its placer reads during the solve,
//! which no device hands another, so its carriers, drives, events, reactions, nodes and `analog` blocks join the body of its placer
//! under the instance's name (`gate.x` for `let gate = transition(..)`, `transition#[0].x` for one no `let` names, `anonymous.rs`),
//! and each read of it lowers the callee's result expression where the read stands. A module with no result that an
//! operator places is a child of the same body, under the operator's name (`children.rs`). Which bodies run as one unit is the choice
//! of the plan (`FusionPlan`). The POM keeps the placement as written: the frame is a view of the IR, never a rewrite of the tree.
//! Each placement is a [`CarrierFrame`]: the callee module, the frame of its caller, its params bound
//! to constants, and its operands bound to the caller's expressions (`value_inputs.rs`). A name read in a frame
//! resolves there: a carrier to the frame's carrier, a param to its constant, an operand to the
//! caller's expression lowered in the caller's frame (§8.3.8, §8.3.13), a node port to the
//! caller's terminal for its argument, a node `signal` to a node the body gained, a module-body
//! `let` to its value lowered in place. The `analog` blocks of every frame are lowered after the
//! body's own, in frame order (§8.3.16: the callee's rows read what its inputs probe in the
//! caller). A discrete `in` port given an expression (`in x: Bit<f64>`) is a carrier of the
//! frame driven by the caller's expression, an anonymous definition. `cross` and `at` are core:
//! a placement of one is an event of the enclosing body, not a frame.

use super::StructureLowering;
use super::bundles::PlacedModule;
use piperine_ir::{CarrierWindow, Drive, Expression, ExpressionId as LoweredExpr, NodeRole, StatementId as LoweredStmt, TypeConstant, ValueType};

use crate::elaboration::digital::carriers::CarrierFrame;
use crate::elaboration::digital::drive_overlaps::{DriveSite, DriveWay, ElementReach};
use crate::elaboration::constants::Bindings;
use super::generation::Iteration;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::state::CallerFile;
use super::reach::placement_params::PlacementSite;
use crate::msl::Diagnostic;
use crate::stack::Stack;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind};

/// A hoisted placement as the frame that writes it knows it: the call, and the ordinals of the iteration of the generation
/// `for`s around it, outermost first (§8.2.23): each iteration of a placement written in generation is a frame of its own.
/// Empty outside generation.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) struct PlacementKey {
    /// The placement as written.
    pub(in crate::elaboration) call: BodyExpressionId,
    /// The ordinals of its iteration.
    pub(in crate::elaboration) iteration: Vec<u64>,
}

impl PlacementKey {
    /// The subscripts of the iteration, appended to the name of the `let` that binds the placement: `[1]`, `[0][2]`; empty outside generation.
    pub(in crate::elaboration) fn subscripts(&self) -> String {
        self.iteration.iter().map(|ordinal| format!("[{ordinal}]")).collect()
    }
}

/// The frame a hoisted placement opens, as its contents are lowered: the frame's index, the module it places, the ports of the module and the arguments the placement binds to them.
struct OpenedFrame<'a> {
    /// The index of the frame it opens.
    index: usize,
    /// The module the placement places.
    module: DeclarationId,
    /// The ports of `module`.
    ports: &'a [DeclarationId],
    /// The argument of the placement in the slot of each port, by the checker's one binder (§3.2); `None` where none binds it.
    bound: &'a [Option<BodyExpressionId>],
    /// The `out` ports given part of an array of carriers of the caller.
    windows: &'a [HandedWindow],
    /// Each resolved port with the carriers of the caller's that stand for it.
    resolved_ports: &'a [(DeclarationId, std::ops::Range<u32>)],
}

/// An `out` port of a hoisted placement given an element or a sub-array of an array of carriers of the caller.
struct HandedWindow {
    /// The port.
    port: DeclarationId,
    /// The argument as written.
    argument: BodyExpressionId,
    /// The caller's array, a carrier of the body.
    carrier: u32,
    /// The elements the port is given.
    window: CarrierWindow,
}

impl StructureLowering<'_, '_, '_> {
    /// The argument in the slot of each port of the placement `call` written with `args`: the binding the checker's one binder
    /// recorded (§3.2), or, for a placement through an `Fn` bound, whose connections are positional only (§3.2.16), the
    /// arguments in their order.
    pub(in crate::elaboration) fn placement_slots(&self, call: BodyExpressionId, args: &[crate::pom::BodyArgument]) -> Vec<Option<BodyExpressionId>> {
        match self.state.types.binding(call) {
            Some(slots) => slots.to_vec(),
            None => args.iter().map(|arg| Some(arg.value)).collect(),
        }
    }

    /// The key of the placement `call` read or hoisted in `scope`: the iteration of the generation `for`s around it that the
    /// code being lowered sits in.
    pub(super) fn placement_key(&self, scope: &ElaboratorScope, call: BodyExpressionId) -> PlacementKey {
        let iteration = self.implicit_ordinals(self.state.design.expression_node(call).owner, &scope.digital.ordinals);
        PlacementKey { call, iteration }
    }

    /// The module with a result that `call` places, if it places one. A call through a callable param reads the template the param
    /// holds in the frame being lowered (a hoisted module's own `s: C` holds what its placement bound).
    pub(in crate::elaboration) fn result_callee(&self, call: BodyExpressionId) -> Option<DeclarationId> {
        self.placed_module(call, self.state.constants.frame_params()).filter(|m| matches!(&self.state.design.declaration_data(*m).kind, DeclarationKind::Module(d) if d.return_type.is_some()))
    }

    /// Whether `decl` is a carrier port declared `out`.
    fn is_out_port(&self, decl: DeclarationId) -> bool {
        matches!(&self.state.design.declaration_data(decl).kind, DeclarationKind::Port(p) if self.state.types.carrier(decl).is_some() && p.direction == Some(crate::pom::Direction::Out))
    }

    /// The placements, outermost first, that open the frame `frame`: the calls that lead from the
    /// body's own module to it. Empty for the body's own module.
    pub(in crate::elaboration) fn placement_chain(&self, frame: usize) -> Vec<BodyExpressionId> {
        let mut chain = Vec::new();
        let mut at = frame;
        while let Some(call) = self.state.structure.frames[at].call {
            chain.push(call);
            match self.state.structure.frames[at].parent {
                Some(parent) => at = parent,
                None => break,
            }
        }
        chain.reverse();
        chain
    }

    /// Hoist every placement of a hoisted module that the module of the frame `scope.frame`
    /// writes, in source order.
    pub(super) fn hoist_placements(&mut self, scope: &mut ElaboratorScope) {
        let module = self.state.structure.frames[scope.values.frame].module;
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return };
        // A placement in a loop is hoisted by the unrolling of the loop, once per iteration.
        let looped = self.analog().looped_placements(module);
        for call in data.instances.clone() {
            if self.hoisted_callee(call).is_none() || looped.contains(&call) {
                continue;
            }
            // a placement written in generation is hoisted once for each iteration that elaborates it (§8.2.23)
            let owner = self.state.design.expression_node(call).owner;
            let iterations = match self.state.structure.generated.of(owner) {
                Some(iterations) => iterations.clone(),
                None => vec![Iteration::default()],
            };
            for iteration in &iterations {
                let mut inner = ElaboratorScope::sub_scope(scope);
                self.enter_iteration(&mut inner, iteration);
                // a placement in an arm a `const` condition does not take places nothing (`choices.rs`)
                let bindings = self.frame_bindings(scope.values.frame).overlaid(&inner.values.unrolled);
                let reduced = self.reduced_choices(module, &bindings);
                if !reduced.pruned.contains(&call) {
                    // the names the patterns of the arms around it bind are constants of it
                    inner.values.unrolled = inner.values.unrolled.overlaid(&reduced.names);
                    self.frame_of(&mut inner, call);
                }
            }
        }
    }

    /// The frame of the placement `call`, written in the frame `scope.frame`; hoisted the first
    /// time it is asked for. `None` after a diagnostic.
    pub(in crate::elaboration) fn frame_of(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<usize> {
        let key = self.placement_key(scope, call);
        if let Some(frame) = self.state.structure.frames[scope.values.frame].placements.get(&key) {
            return Some(*frame);
        }
        // A placement that failed has said why once; its reads stay silent.
        if self.state.structure.frames[scope.values.frame].failed.contains(&key) {
            return None;
        }
        // `let h = HN(h.n)`: the operator is connected to what it makes only once it is placed
        if !self.state.structure.operators_opening.insert((scope.values.frame, key.clone())) {
            let node = self.state.design.expression_node(call).clone();
            let file = self.state.design.declaration_data(node.owner).file;
            self.report(file, Diagnostic::new("E0332", "an argument of this placement reads an item of the instance it places (§8.2.16)".to_string(), node.span, "a `let` that reads itself"));
            return None;
        }
        // a chain of operators may be as deep as the instance depth
        let frame = Stack::wide(|| self.hoist(scope, &key));
        self.state.structure.operators_opening.remove(&(scope.values.frame, key.clone()));
        if frame.is_none() {
            self.state.structure.frames[scope.values.frame].failed.insert(key);
        }
        frame
    }

    /// `call`'s result, lowered where it is read: the callee's result expression in its frame.
    pub(in crate::elaboration) fn lower_result(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<LoweredExpr> {
        // the result of a chain of operators is one lowering inside another
        Stack::wide(|| self.lower_result_in_frame(scope, call))
    }

    /// [`Self::lower_result`] on the stack it runs on.
    fn lower_result_in_frame(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<LoweredExpr> {
        let frame = self.result_frame(scope, call)?;
        let module = self.state.structure.frames[frame].module;
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return None };
        let result = data.result?;
        self.analog().bind_placed_inputs(scope, frame)?;
        let entry = self.enter_frame(scope, frame);
        let lowered = self.values().lower_expression(scope, result);
        self.leave_frame(scope, entry);
        lowered
    }

    /// The frame the result of the placement `call` is read in. `None` after a diagnostic.
    pub(in crate::elaboration) fn result_frame(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<usize> {
        let placer = &self.state.structure.frames[scope.values.frame];
        let (is_reached, module) = (placer.is_reached(), placer.module);
        // an operator a placed child writes, named by a `let` or inside an expression, is the child's own: it is read through its reach
        // frame (`reach/fields.rs`) and never placed again. One in a loop of a block is made by the unrolling of the loop
        if is_reached && !self.analog().looped_placements(module).contains(&call) {
            let key = self.placement_key(scope, call);
            return self.placement_frame(scope, key);
        }
        self.frame_of(scope, call)
    }

    /// A read of a module-body `let`: the result of the placement it binds, else its value
    /// lowered where the read stands (Appendix C.1.1: inlined at each read).
    pub(in crate::elaboration) fn lower_body_let(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId) -> Option<LoweredExpr> {
        let value = self.state.design.inside_parentheses(value);
        if matches!(self.state.design.expression_node(value).kind, BodyExpressionKind::Call { .. }) && self.result_callee(value).is_some() {
            return self.lower_result(scope, value);
        }
        self.values().lower_expression(scope, value)
    }

    /// The frame `frame` and the ones around it, innermost first.
    fn enclosing_frames(&self, frame: usize) -> Vec<usize> {
        std::iter::successors(Some(frame), |at| self.state.structure.frames[*at].parent).collect()
    }

    /// Why the operator whose frame is `placed`, in the frame `parent`, never ends; `None` when it may. It never ends when it is placed
    /// inside itself with the generic arguments and the constants (params, and operands that fold) it was placed with, or deeper than
    /// the instance depth. With others it is a recursion they bring to an end (§8.2.7), as for an instance that keeps its own body
    /// (`place_instance`).
    fn endless_recursion(&self, parent: usize, placed: &CarrierFrame) -> Option<String> {
        let around = self.enclosing_frames(parent);
        let name = || self.state.design.declaration_data(placed.module).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let is_the_same = |frame: &CarrierFrame| frame.module == placed.module && frame.substitution == placed.substitution && frame.params == placed.params;
        if around.iter().any(|k| is_the_same(&self.state.structure.frames[*k])) {
            return Some(format!("module `{}` places itself with the arguments it was placed with", name()));
        }
        let placer = self.state.structure.lowering.as_ref().and_then(|body| self.state.structure.body_depths.get(body)).copied().unwrap_or(0);
        let limits = self.state.constants.limits();
        limits.passed_by_instance_depth(placer + around.len()).then(|| format!("placing module `{}` never ends: the chain of instances is deeper than {} (Appendix C.2)", name(), limits.instance_depth))
    }

    /// Whether the operator `module`, placed inside itself in the frame `parent`, was refused as endless: it is refused once, not at every
    /// level it reached.
    fn is_refused_recursion(&self, parent: usize, module: DeclarationId) -> bool {
        self.state.structure.refused_modules.contains(&module) && self.enclosing_frames(parent).iter().any(|k| self.state.structure.frames[*k].module == module)
    }

    /// `None` after `E0341` when the operator the placement `call` makes in the frame `parent`, whose frame is `placed`, never ends.
    pub(super) fn refuse_endless_recursion(&mut self, parent: usize, placed: &CarrierFrame, call: BodyExpressionId) -> Option<()> {
        if self.is_refused_recursion(parent, placed.module) {
            return None;
        }
        let Some(message) = self.endless_recursion(parent, placed) else { return Some(()) };
        self.state.structure.refused_modules.insert(placed.module);
        let node = self.state.design.expression_node(call);
        let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
        self.report(file, Diagnostic::new("E0341", message, span, "recursive placement"));
        None
    }

    /// Open the frame of `call`, placed in the frame `scope.frame`, and hoist what the callee
    /// holds into the body: its carriers, the drives of its discrete inputs and its definitions,
    /// its own placements, its reactions. `None` after a diagnostic.
    fn hoist(&mut self, scope: &mut ElaboratorScope, key: &PlacementKey) -> Option<usize> {
        let call = key.call;
        let module = self.hoisted_callee(call)?;
        let parent = scope.values.frame;
        let node = self.state.design.expression_node(call).clone();
        let file = self.state.design.declaration_data(node.owner).file;
        if self.is_refused_recursion(parent, module) {
            return None;
        }
        let BodyExpressionKind::Call { arguments: args, class, .. } = &node.kind else { return None };
        let fields = self.placement_fields(call, module);
        // a generic module places an instance: its arguments those of the template the call goes through (`waveform()` of a
        // `piecewise_linear::<3> { .. }`, §8.4.3), else folded under the caller's; its `where` discharged
        let instance = if self.is_generic_module(module) { Some(self.placement_instance(scope, call, module)?) } else { None };
        let substitution = instance.as_ref().map_or_else(|| self.state.constants.substitution().clone(), |instance| self.instance_substitution(instance.item, &instance.arguments));
        let outer = self.state.constants.set_substitution(substitution.clone());
        let caller_values = self.frame_bindings(parent).overlaid(&scope.values.unrolled);
        // a placement written through a template value (`t(x)`, `fs[k](x)`) takes the params the template folds to (§8.4.4)
        let through = match self.template_through(scope, call, class) {
            Ok(through) => through,
            Err(()) => {
                self.state.constants.set_substitution(outer);
                return None;
            }
        };
        // what the placement gives is read as the caller reads it
        let placed = self.state.constants.set_substitution(outer.clone());
        let wanted = self.hold_wanted_lengths((&fields, args), through.as_ref(), &substitution, &caller_values);
        self.keep_wanted_lengths(parent, wanted);
        self.state.constants.set_substitution(placed);
        let site = PlacementSite { fields: &fields, template: through.as_ref(), caller: &caller_values, caller_substitution: &outer, host: None };
        let folded = self.hoisted_placement_params(module, &site, file, node.span);
        self.state.constants.set_substitution(outer);
        let folded = folded?;
        let (bound, deferred_conditions) = (folded.values, folded.deferred_conditions);
        // a placement in a loop is named by its iteration too: `y[1]`, `idt#[0][1]`
        let loops = key.iteration.iter().chain(&scope.values.loop_ordinals).copied().collect();
        let name = self.instance_name(self.state.structure.frames[parent].module, call, loops);
        let prefix = format!("{}{name}.", self.state.structure.frames[parent].prefix);
        let ports: Vec<DeclarationId> = self.state.design.declaration_data(module).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_))).collect();
        let mut frame = CarrierFrame::root(module);
        frame.parent = Some(parent);
        frame.call = Some(call);
        frame.prefix = prefix;
        frame.params = bound;
        frame.deferred_params = folded.deferred;
        frame.unrolled = scope.values.unrolled.clone();
        frame.loop_ordinals = scope.values.loop_ordinals.clone();
        frame.ordinals = scope.digital.ordinals.clone();
        frame.substitution = substitution.clone();
        let mut node_ports = Vec::new();
        let mut out_ports = Vec::new();
        let mut resolved_arguments = Vec::new();
        let bound = self.placement_slots(call, args);
        for (k, port) in ports.iter().enumerate() {
            let argument = bound.get(k).copied().flatten();
            if self.is_operand(*port) {
                frame.inputs.insert(*port, argument);
                // an argument that folds over the caller's params is the value the input holds in the frame too, so what the frame
                // folds that reads the input (the initial value of a signal or a carrier) reads that value, never "a node"
                if let Some(constant) = argument.and_then(|argument| self.state.constants.value(argument, &caller_values).ok()) {
                    frame.params.insert(*port, constant);
                }
            } else if self.state.types.carrier(*port).is_none() || self.state.types.node_array(*port).is_some() {
                node_ports.push((*port, argument));
            } else if self.is_out_port(*port) {
                out_ports.push((*port, argument));
            } else if self.state.types.carrier(*port).is_some_and(|ty| self.state.types.resolved_nature(ty).is_some()) {
                resolved_arguments.push((*port, argument));
            }
        }
        self.refuse_endless_recursion(parent, &frame, call)?;
        // An `out` carrier port is the caller's own carrier for its argument: what the callee commits, the caller's carrier holds. One given
        // an element or a sub-array of an array of carriers is a carrier of the frame, which drives those elements (`drive_window`).
        let placed = PlacedModule { name: &name, substitution: &substitution };
        let mut windows = Vec::new();
        for (port, arg) in out_ports {
            let argument = arg?;
            match self.lower_carrier_argument(scope, placed, port, argument)? {
                (carrier, None) => {
                    frame.carriers.insert(port, carrier);
                }
                (carrier, Some(window)) => windows.push(HandedWindow { port, argument, carrier, window }),
            }
        }
        // A resolved port is the caller's own carriers too: the drive the callee writes is the body's drive of the net.
        let mut resolved_ports: Vec<(DeclarationId, std::ops::Range<u32>)> = Vec::new();
        for (port, arg) in resolved_arguments {
            let argument = arg?;
            let carriers = match self.digital().separate_argument(scope, argument) {
                Some(run) => {
                    let run = run?;
                    if run.shape.dims.is_empty() {
                        frame.carriers.insert(port, run.first);
                    } else {
                        frame.resolved_arrays.insert(port, (run.first, run.shape.clone()));
                    }
                    run.carriers()
                }
                None => {
                    let (carrier, _) = self.lower_carrier_argument(scope, placed, port, argument)?;
                    frame.carriers.insert(port, carrier);
                    carrier..carrier + 1
                }
            };
            resolved_ports.push((port, carriers));
        }
        // A node port is the caller's terminal for its argument, read in the caller's frame; an array port of nodes the caller's
        // terminal for each element (§8.1.10).
        let mut array_ports = Vec::new();
        for (port, arg) in node_ports {
            if self.state.types.node_array(port).is_some() {
                array_ports.push((port, self.array_port_terminals(scope, arg?)?));
                continue;
            }
            let terminal = self.analog().lower_terminal(scope, arg?)?;
            frame.nodes.insert(port, terminal);
        }
        self.state.structure.frames.push(frame);
        let index = self.state.structure.frames.len() - 1;
        self.state.structure.deferred_conditions.extend(deferred_conditions.into_iter().map(|condition| (index, condition)));
        self.state.structure.frames[parent].placements.insert(key.clone(), index);
        let outer = self.state.constants.set_substitution(substitution);
        for (port, terminals) in array_ports {
            if self.connect_array_port(index, port, terminals).is_none() {
                self.state.constants.set_substitution(outer);
                return None;
            }
        }
        let values: Vec<BodyExpressionId> = fields.iter().map(|field| field.value).chain(args.iter().map(|argument| argument.value)).collect();
        let params = self.frame_bindings(index);
        // what the placement gives is read as the caller reads it
        let placed = self.state.constants.set_substitution(outer.clone());
        let mut given = self.state.constants.given_lengths(&values, &caller_values);
        // a template fixed the lengths of its values where it was folded
        given.extend(through.iter().flat_map(|template| template.lengths_beside(&fields)));
        let lengths_agree = self.functions().given_lengths_agree((module, instance.as_ref()), &params, &given);
        self.state.constants.set_substitution(placed);
        if !lengths_agree {
            self.state.constants.set_substitution(outer);
            return None;
        }
        let hoisted = self.hoist_frame(scope, OpenedFrame { index, module, ports: &ports, bound: &bound, windows: &windows, resolved_ports: &resolved_ports });
        self.state.constants.set_substitution(outer);
        hoisted
    }

    /// The array port of nodes `port` of the frame `index`, connected element by element to `terminals`, the caller's: its shape is
    /// the port's, under the frame's params and generic arguments. Another count is `E0313`. `None` after a diagnostic.
    pub(super) fn connect_array_port(&mut self, index: usize, port: DeclarationId, terminals: Vec<piperine_ir::Terminal>) -> Option<()> {
        let array = self.state.constants.typed_node_array(port)?;
        let shape = self.digital().declared_shape(&array, index, port, "nodes")?;
        if shape.count() != terminals.len() as u64 {
            let data = self.state.design.declaration_data(port);
            let name = data.name.as_ref().map_or("", |n| n.text.as_str());
            let message = format!("the array port `{name}` has {} nodes, and the placement connects {} (§8.1.10)", shape.count(), terminals.len());
            let (file, span) = (data.file, data.span);
            self.report(file, Diagnostic::new("E0313", message, span, "another length"));
            return None;
        }
        self.state.structure.frames[index].node_shapes.insert(port, shape);
        self.state.structure.frames[index].node_elements.insert(port, terminals);
        Some(())
    }

    /// The contents of the frame `index` of the placement `call`, lowered under the substitution of its instance.
    fn hoist_frame(&mut self, scope: &mut ElaboratorScope, opened: OpenedFrame) -> Option<usize> {
        let OpenedFrame { index, module, .. } = opened;
        let caller = self.state.structure.frames[self.state.structure.frames[index].parent.unwrap_or(0)].substitution.clone();
        // the generation of the callee's body unrolls under the frame's params; the caller's is parked while the frame is lowered
        let parent = self.state.structure.frames[index].parent.unwrap_or(0);
        self.state.structure.frames[parent].generated = std::mem::take(&mut self.state.structure.generated);
        let keys = self.frame_bindings(index);
        let outer_keys = std::mem::replace(&mut self.state.structure.body_keys, keys.clone());
        let outer_params = self.state.constants.set_frame_params(keys);
        self.expand_generation_of(module, index);
        self.hold_instance_items(index, module);
        self.hold_placed_lengths(index, module);
        let keys_with_lengths = self.frame_bindings(index);
        self.state.structure.body_keys = keys_with_lengths.clone();
        self.state.constants.set_frame_params(keys_with_lengths);
        self.functions().discharge_body(module);
        self.state.constants.set_frame_params(outer_params);
        // the contents are lowered in scopes of their own, and a site one of them reads first is a site of this body
        let parked = self.park_body_locals(scope);
        let lowered = self.hoist_contents(scope, &opened, &caller);
        self.unpark_body_locals(scope, parked);
        self.state.structure.body_keys = outer_keys;
        self.state.structure.frames[index].generated = std::mem::take(&mut self.state.structure.generated);
        self.state.structure.generated = std::mem::take(&mut self.state.structure.frames[parent].generated);
        lowered
    }

    /// What the frame `index` holds: its nodes, carriers, drives, definitions, placements and reactions.
    fn hoist_contents(&mut self, scope: &mut ElaboratorScope, opened: &OpenedFrame, caller: &crate::types::Substitution) -> Option<usize> {
        let OpenedFrame { index, module, ports, bound, windows, resolved_ports } = *opened;
        let caller = caller.clone();
        self.hoist_nodes(index, module);
        let mut metered = ElaboratorScope::sub_scope(scope);
        metered.values.frame = index;
        self.analog().place_ammeters(&metered, module);
        for (port, carriers) in resolved_ports {
            self.digital().adopt_drives(index, *port, carriers.clone());
        }
        self.digital().lower_carriers(index, module);
        for handed in windows {
            self.drive_window(scope, index, handed);
        }
        // A discrete `in` value input: the hoisted carrier, driven by the caller's expression.
        for (position, port) in ports.iter().enumerate() {
            let Some(arg) = bound.get(position).copied().flatten() else { continue };
            // an `out` port is the caller's carrier itself, driven by the callee alone
            if self.is_out_port(*port) {
                continue;
            }
            // a resolved port is the caller's carriers themselves, which both drive
            if resolved_ports.iter().any(|(resolved, _)| resolved == port) {
                continue;
            }
            let Some(carrier) = self.state.structure.frames[index].carriers.get(port).copied() else { continue };
            let origin = self.expression_origin(arg);
            // the caller's expression reads the caller's generic names, not the callee's
            let callee = self.state.constants.set_substitution(caller.clone());
            let value = self.digital().lower_drive_value(scope, arg, None);
            self.state.constants.set_substitution(callee);
            if let Some((value, _)) = value {
                self.state.digital.structure.drives.push(Drive { carrier, value, after: None, origin, element: None, path: vec![] });
            }
        }
        let mut inner = ElaboratorScope::sub_scope(scope);
        inner.values.frame = index;
        // the loops around the placement are the caller's
        inner.values.loop_ordinals.clear();
        let outer_params = self.elaboration.state.constants.set_frame_params(self.frame_bindings(index));
        self.index_frame_children(index, module);
        self.digital().lower_definitions(&inner);
        self.hoist_placements(&mut inner);
        self.lower_children(&inner, module);
        self.digital().lower_digital(&mut inner, module);
        self.state.constants.set_frame_params(outer_params);
        Some(index)
    }

    /// The elements of the caller's array the `out` port of `handed` is given, each defined as what the port's own carrier in the frame
    /// `frame` holds: the instance holds their drive, and they start at the port's initial value (§5.2.6).
    fn drive_window(&mut self, scope: &ElaboratorScope, frame: usize, handed: &HandedWindow) {
        // a port of length 0 holds no element
        let Some(own) = self.state.structure.frames[frame].carriers.get(&handed.port).copied() else { return };
        let HandedWindow { argument, carrier, window, .. } = *handed;
        let span = self.state.design.expression_node(argument).span;
        self.state.digital.structure.handed.push((carrier, Some(window)));
        let reach = ElementReach::of_window(Some(window));
        self.state.digital.structure.drive_sites.push(DriveSite { carrier, reach, fields: Vec::new(), way: DriveWay::Handed, file: scope.values.file, span });
        let origin = self.expression_origin(argument);
        let value_type = self.state.digital.structure.carriers[own as usize].value_type.clone();
        for at in 0..window.length.unwrap_or(1) {
            let value = match window.length {
                None => Expression::Carrier(own),
                Some(_) => {
                    let index = self.emit(Expression::Integer(i128::from(at)), ValueType::UnsignedInteger(64), origin.clone());
                    Expression::CarrierElement { carrier: own, index }
                }
            };
            let value = self.emit(value, value_type.clone(), origin.clone());
            self.state.digital.structure.drives.push(Drive { carrier, value, after: None, origin: origin.clone(), element: Some(window.first + at), path: vec![] });
        }
    }

    /// The node `signal`s of `module` as nodes of the body, named under the frame `frame`: its
    /// terminals are the frame's own.
    fn hoist_nodes(&mut self, frame: usize, module: DeclarationId) {
        let mut children = self.state.design.declaration_data(module).children.clone();
        // the nodes declared in generation are arrays, one element per iteration (`generation.rs`)
        children.extend(self.state.structure.generated.elaborated().filter(|item| matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Signal(_))));
        // a bundle signal stands for its fields (`bundles.rs`)
        let signals: Vec<DeclarationId> = self.state.design.module_items(&children).into_iter().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Signal(_)) && !self.state.design.is_bundle_owner(*c) && (self.state.types.carrier(*c).is_none() || self.state.types.node_array(*c).is_some())).collect();
        let prefix = self.state.structure.frames[frame].prefix.clone();
        self.analog().open_explicit_nodes(frame, module);
        for signal in signals {
            // an explicit node is its expression: the body gains no node for it (`explicit_nodes.rs`)
            if self.state.structure.frames[frame].nodes.contains_key(&signal) {
                continue;
            }
            if self.state.types.node_array(signal).is_some() {
                // an array of nodes: one node of the body per element, its shape kept for `w[k]` (`carrier_arrays.rs`)
                self.digital().open_node_array(signal, NodeRole::Signal, &prefix, frame);
            } else if let Some(terminal) = self.add_node(signal, NodeRole::Signal, &prefix, frame) {
                self.state.structure.frames[frame].nodes.insert(signal, terminal);
            }
        }
        self.open_published_lets(frame);
    }

    /// The `analog` blocks of every hoisted frame, lowered in frame order after the body's own
    /// (§8.3.16); `None` when no frame has a statement.
    pub(super) fn lower_hoisted_analog(&mut self, scope: &mut ElaboratorScope) -> Option<Vec<LoweredStmt>> {
        let mut stmts: Option<Vec<LoweredStmt>> = None;
        // A frame the lowering of an earlier frame hoists lazily joins the walk.
        let mut frame = 1;
        while frame < self.state.structure.frames.len() {
            // A reach frame (`reach/fields.rs`) names a placed child, whose `analog` block is its own body's.
            if self.state.structure.frames[frame].is_reached() {
                frame += 1;
                continue;
            }
            let module = self.state.structure.frames[frame].module;
            self.analog().open_ammeters(scope);
            let entry = self.enter_frame(scope, frame);
            // the block is read in the module's own file; a fault in a `std` one is labelled with the placement
            let file = self.state.design.declaration_data(module).file;
            let caller = self.enter_placement(scope, frame, file);
            let (before, site) = (self.state.diagnostics.len(), scope.values.called_from);
            let lowered = self.analog().lower_analog(scope, module);
            if let Some(caller) = caller {
                scope.values.leave_callee(caller);
            }
            self.label_call(before, file, site);
            self.leave_frame(scope, entry);
            // the contribution that defines an explicit node leaves no statement (`explicit_nodes.rs`)
            if let Some(lowered) = lowered.filter(|lowered| !lowered.is_empty()) {
                stmts.get_or_insert_with(Vec::new).extend(lowered);
            }
            frame += 1;
        }
        stmts
    }

    /// Reads from now on the file `file` of the module of the frame `frame`, reached by the outermost placement of its
    /// chain, the one the body's own module writes.
    fn enter_placement(&mut self, scope: &mut ElaboratorScope, frame: usize, file: crate::pom::FileId) -> Option<CallerFile> {
        let call = *self.placement_chain(frame).first()?;
        let node = self.state.design.expression_node(call);
        Some(scope.values.enter_callee(file, node.span))
    }

    /// The `where` of every param a hoisted placement deferred, judged at elaboration over the defaults (`deferred_where.rs`) and
    /// lowered in the frame of its placement (it reads the deferred values in place, over the placer's params): once for each placer
    /// param it reads, whose check holds it, with the index of that param and the name of the param it judges. The run makes the
    /// check when it starts (`E0317`, §8.1.1).
    pub(super) fn lower_deferred_conditions(&mut self, scope: &mut ElaboratorScope) -> Vec<(u32, LoweredExpr, String)> {
        let conditions = std::mem::take(&mut self.state.structure.deferred_conditions);
        let mut lowered_conditions = Vec::new();
        for (frame, deferred) in conditions {
            self.judge_deferred_condition(frame, &deferred);
            let Some(first) = self.lower_in_frame(scope, frame, deferred.condition) else { continue };
            // the check belongs to every placer param that makes the condition true or false: each one it reads
            let mut blamed: Vec<u32> = self.body_params_read(first).into_iter().collect();
            if blamed.is_empty() {
                blamed.push(0);
            }
            let label = self.deferred_label(frame, &deferred);
            lowered_conditions.push((blamed[0], first, label.clone()));
            for index in &blamed[1..] {
                // each check is code of its own: an expression has one parent
                let Some(again) = self.lower_in_frame(scope, frame, deferred.condition) else { continue };
                lowered_conditions.push((*index, again, label.clone()));
            }
        }
        lowered_conditions
    }

    /// `expression` lowered in the frame `frame`.
    fn lower_in_frame(&mut self, scope: &mut ElaboratorScope, frame: usize, expression: BodyExpressionId) -> Option<LoweredExpr> {
        let entry = self.enter_frame(scope, frame);
        let lowered = self.values().lower_expression(scope, expression);
        self.leave_frame(scope, entry);
        lowered
    }

    /// The constant a param value `expr` folds to over `read`, as for a placement that keeps its body: a composite (an array of
    /// coefficients, a table) is a constant of the IR's arena, bound taken apart by `bind_param` (`frame_bindings`); an array of
    /// templates is the aggregate of their numbers, held as a key of the frame (§8.4.6).
    /// A value the placement gives is written in the caller, so it folds under the caller's generic arguments (`caller`).
    pub(super) fn param_constant(&mut self, expr: BodyExpressionId, read: &Bindings, caller: Option<&crate::types::Substitution>) -> Result<TypeConstant, crate::elaboration::constants::ConstFault> {
        let callee = caller.map(|substitution| self.state.constants.set_substitution(substitution.clone()));
        // the fold of a placement that keeps its body (`fold_param_value`): a template or an array of them is the number(s) it interns
        let folded = self.fold_param_value(expr, read);
        if let Some(callee) = callee {
            self.state.constants.set_substitution(callee);
        }
        folded
    }
}
