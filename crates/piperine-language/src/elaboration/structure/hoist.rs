//! Hoisting a module with a result or a value input (part III §8.3.12, Appendix C.1.1).
//! A placement of a module that declares `-> T` or takes a value input gets no body and no
//! instance: its carriers, drives, events, reactions, nodes and `analog` blocks join the body of
//! the module that places it, under the placement's name (`gate.x` for `let gate = transition(..)`, else `<module>$<k>`, `k` counting
//! that module's placements in source order), and each read of it lowers the callee's result
//! expression where the read stands. The POM keeps the placement as written: hoisting is a view
//! of the IR, never a rewrite of the authored tree.
//! Each placement is a [`Frame`]: the callee module, the frame of its caller, its params bound
//! to constants, and its value inputs bound to the caller's expressions. A name read in a frame
//! resolves there: a carrier to its hoisted carrier, a param to its constant, a value input to the
//! caller's expression lowered in the caller's frame (§8.3.8, §8.3.13), a node port to the
//! caller's terminal for its argument, a node `signal` to a node the body gained, a module-body
//! `let` to its value lowered in place. The `analog` blocks of every frame are lowered after the
//! body's own, in frame order (§8.3.16: the callee's rows read what its inputs probe in the
//! caller). A discrete `in` value input (`in x: Bit<f64>`) is a carrier of the
//! frame driven by the caller's expression, an anonymous definition. `cross` and `at` are core:
//! a placement of one is an event of the enclosing body, not a frame.
//! A placement of a module that takes a value input and declares no result keeps an instance of its own, with its own path,
//! params and branches, when it is written in a module that keeps its own body and each value input it gives is a param value
//! (literals, consts, the placer's params, `None` and `Some(..)` of one): the instance's body holds each value input as a param
//! of the instance, after the module's own (Appendix C.1.2, [`PlacementWithInstance`]). Only a placement whose value input reads
//! what the placer computes (a probe, a carrier, a result) is hoisted, since that value cannot cross the device boundary.

use super::StructureLowering;
use piperine_ir::{TypeConstant, Drive, ExpressionId as LoweredExpr, Hoisted, NodeRole, StatementId as LoweredStmt};

use crate::elaboration::digital::carriers::CarrierFrame;
use crate::elaboration::constants::Bindings;
use super::generation::Iteration;
use crate::elaboration::elaborator::ElaboratorScope;
use super::reach::placement_params::PlacementSite;
use crate::refusal::forms::StructureForm;
use crate::msl::Diagnostic;
use crate::pom::{BehaviorKind, BindingOrigin, CallClass, DeclarationId, DeclarationKind, Design, BodyExpressionId, BodyExpressionKind, BodyFieldInitializer, BodyPatternKind, LanguageItem, PomResolution, StructClass, SyntaxUnaryOperator};
use crate::types::{Callee, Types};

/// Whether a placement of a module that takes a value input keeps an instance of its own instead of being hoisted into its
/// placer (§8.3, Appendix C.1.2): the module declares no result, the placement names it directly in a module that keeps its own body,
/// and every value input it gives is a param value, which the instance holds as a param.
pub(in crate::elaboration) struct PlacementWithInstance<'a, 'd> {
    /// The design the placement is written in.
    design: &'d Design,
    /// The checker's tables of the design.
    types: &'a Types<'d>,
}

impl<'a, 'd> PlacementWithInstance<'a, 'd> {
    /// The reader of `design`, checked into `types`.
    pub(in crate::elaboration) fn new(design: &'d Design, types: &'a Types<'d>) -> Self {
        PlacementWithInstance { design, types }
    }

    /// Whether `call`, a placement of `module`, keeps an instance of its own.
    pub(in crate::elaboration) fn keeps_instance(&self, call: BodyExpressionId, module: DeclarationId) -> bool {
        let DeclarationKind::Module(data) = &self.design.declaration_data(module).kind else { return false };
        if data.return_type.is_some() {
            return false;
        }
        let BodyExpressionKind::Call { arguments, class, .. } = &self.design.expression_node(call).kind else { return false };
        if !matches!(class, CallClass::Instance { module: Some(placed), .. } if *placed == module) {
            return false;
        }
        let Some(placer) = self.placing_module(call) else { return false };
        if self.takes_value_input(placer) || matches!(&self.design.declaration_data(placer).kind, DeclarationKind::Module(m) if m.return_type.is_some()) {
            return false;
        }
        let ports = self.design.declaration_data(module).children.iter().filter(|c| matches!(self.design.declaration_data(**c).kind, DeclarationKind::Port(_)));
        ports.zip(arguments).filter(|(port, _)| self.is_value_input(**port)).all(|(_, argument)| self.is_param_value(argument.value))
    }

    /// Whether `module` takes a value input.
    fn takes_value_input(&self, module: DeclarationId) -> bool {
        self.design.declaration_data(module).children.iter().any(|c| self.is_value_input(*c))
    }

    /// Whether `decl` is a port of a value type.
    fn is_value_input(&self, decl: DeclarationId) -> bool {
        super::structural::StructuralParamReads::new(self.design, self.types).is_value_input(decl)
    }

    /// The module whose body `call` is written in; `None` for a call written in a behavior block.
    fn placing_module(&self, call: BodyExpressionId) -> Option<DeclarationId> {
        let mut at = Some(self.design.expression_node(call).owner);
        while let Some(decl) = at {
            match self.design.declaration_data(decl).kind {
                DeclarationKind::Module(_) => return Some(decl),
                DeclarationKind::Behavior(_) => return None,
                _ => at = self.design.declaration_data(decl).parent,
            }
        }
        None
    }

    /// Whether `expr` is a param value: a literal, a const, a variant, a param of the placer, a generation variable, `Some` of
    /// one, and operators and catalogue methods over them.
    fn is_param_value(&self, expr: BodyExpressionId) -> bool {
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Literal(_) => true,
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Cast { expression: inner, .. } | BodyExpressionKind::Unary { op: SyntaxUnaryOperator::Neg | SyntaxUnaryOperator::Not, expression: inner } => self.is_param_value(*inner),
            BodyExpressionKind::Binary { left, right, .. } => self.is_param_value(*left) && self.is_param_value(*right),
            BodyExpressionKind::MethodCall { receiver, arguments, .. } if self.types.method(expr).is_some() => self.is_param_value(*receiver) && arguments.iter().all(|a| self.is_param_value(a.value)),
            BodyExpressionKind::Call { callee, arguments, .. } => self.names(*callee, LanguageItem::OptionSome) && arguments.len() == 1 && arguments.iter().all(|a| self.is_param_value(a.value)),
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) => match &self.design.declaration_data(decl).kind {
                    DeclarationKind::Param(_) | DeclarationKind::Const(_) | DeclarationKind::Variant(_) => true,
                    DeclarationKind::Binding(binding) => binding.origin == BindingOrigin::GenerationFor,
                    _ => false,
                },
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether `callee` is a path to the language item `item`.
    fn names(&self, callee: BodyExpressionId, item: LanguageItem) -> bool {
        matches!(&self.design.expression_node(callee).kind, BodyExpressionKind::Path(path) if self.design.path_node(*path).segments.last().is_some_and(|segment| self.design.language_items().names(segment.resolution, item)))
    }
}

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
    /// The subscripts of the iteration, appended to the placement's name: `[1]`, `[0][2]`; empty outside generation.
    pub(in crate::elaboration) fn subscripts(&self) -> String {
        self.iteration.iter().map(|ordinal| format!("[{ordinal}]")).collect()
    }
}

/// The frame a hoisted placement opens, as its contents are lowered: the call, the frame's index, the module it places and the name
/// of the frame, the ports of the module and the arguments the placement binds to them.
struct OpenedFrame<'a> {
    /// The placement as written.
    call: BodyExpressionId,
    /// The index of the frame it opens.
    index: usize,
    /// The module the placement places.
    module: DeclarationId,
    /// The name of the frame under the caller's.
    name: &'a str,
    /// The ports of `module`.
    ports: &'a [DeclarationId],
    /// The argument of the placement in the slot of each port, by the checker's one binder (§3.2); `None` where none binds it.
    bound: &'a [Option<BodyExpressionId>],
}

impl StructureLowering<'_, '_, '_> {
    /// The argument in the slot of each port of the placement `call` written with `args`: the binding the checker's one binder
    /// recorded (§3.2), or, for a placement through an `Fn` bound, whose connections are positional only (§3.2.16), the
    /// arguments in their order.
    fn placement_slots(&self, call: BodyExpressionId, args: &[crate::pom::BodyArgument]) -> Vec<Option<BodyExpressionId>> {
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
                for (variable, value) in &iteration.values {
                    inner.values.unrolled.bind(*variable, TypeConstant::Integer(*value));
                }
                inner.digital.ordinals = iteration.ordinals.clone();
                // a placement in an arm a `const` condition does not take places nothing (`conditional_arms.rs`)
                let bindings = self.frame_bindings(scope.values.frame).overlaid(&inner.values.unrolled);
                if !self.is_pruned(module, call, &bindings) {
                    // the locals the drives of its inputs bind are the body's
                    inner.values.locals = std::mem::take(&mut scope.values.locals);
                    self.frame_of(&mut inner, call);
                    scope.values.locals = std::mem::take(&mut inner.values.locals);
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
        let frame = self.hoist(scope, &key);
        if frame.is_none() {
            self.state.structure.frames[scope.values.frame].failed.insert(key);
        }
        frame
    }

    /// `call`'s result, lowered where it is read: the callee's result expression in its frame.
    pub(in crate::elaboration) fn lower_result(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId) -> Option<LoweredExpr> {
        let frame = self.frame_of(scope, call)?;
        let module = self.state.structure.frames[frame].module;
        let DeclarationKind::Module(data) = &self.state.design.declaration_data(module).kind else { return None };
        let result = data.result?;
        self.analog().bind_placed_inputs(scope, frame)?;
        let entry = self.enter_frame(scope, frame);
        let lowered = self.values().lower_expression(scope, result);
        self.leave_frame(scope, entry);
        lowered
    }

    /// A read of the value input `decl` of the frame `scope.frame`: the caller's expression,
    /// lowered in the caller's frame. `None` when the frame has no such input (the read is not one).
    pub(in crate::elaboration) fn input_of(&self, scope: &ElaboratorScope, decl: DeclarationId) -> Option<Option<BodyExpressionId>> {
        self.state.structure.frames.get(scope.values.frame).and_then(|f| f.inputs.get(&decl)).copied()
    }

    /// A read of the value input `decl` of the frame `scope.frame` that its placement leaves out: `Omittable::omitted()` of
    /// its type (§3.2.2), lowered in the caller's frame. `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_omitted_input(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId) -> Option<LoweredExpr> {
        let frame = &self.state.structure.frames[scope.values.frame];
        let (call, module) = (frame.call?, frame.module);
        let slot = self.state.design.declaration_data(module).children.iter().filter(|c| matches!(self.state.design.declaration_data(**c).kind, DeclarationKind::Port(_))).position(|port| *port == decl)?;
        self.in_caller(scope, |this, scope| this.values().lower_omitted(scope, call, slot))
    }

    /// Lower `expr`, the caller's expression of an input of the frame `scope.frame`, in the
    /// caller's frame, with `lower`.
    pub(in crate::elaboration) fn in_caller<T>(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<T>) -> Option<T> {
        let parent = self.state.structure.frames[scope.values.frame].parent?;
        // the caller's expression reads the loop variables it was written under (`unroll.rs`)
        let seen = self.state.structure.frames[scope.values.frame].unrolled.clone();
        let iteration = self.state.structure.frames[scope.values.frame].ordinals.clone();
        let entry = self.enter_frame(scope, parent);
        let outer_unrolled = std::mem::replace(&mut scope.values.unrolled, seen);
        let outer_ordinals = std::mem::replace(&mut scope.digital.ordinals, iteration);
        let lowered = lower(self, scope);
        self.leave_frame(scope, entry);
        scope.values.unrolled = outer_unrolled;
        scope.digital.ordinals = outer_ordinals;
        lowered
    }

    /// A read of a module-body `let`: the result of the placement it binds, else its value
    /// lowered where the read stands (Appendix C.1.1: inlined at each read).
    pub(in crate::elaboration) fn lower_body_let(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId) -> Option<LoweredExpr> {
        let value = self.peel_parentheses(value);
        if matches!(self.state.design.expression_node(value).kind, BodyExpressionKind::Call { .. }) && self.result_callee(value).is_some() {
            return self.lower_result(scope, value);
        }
        self.values().lower_expression(scope, value)
    }

    /// The name of the placement `call` of `module` in the frame `parent`: the `let` it
    /// initializes, else `<module>$<k>`.
    fn hoisted_name(&mut self, parent: usize, call: BodyExpressionId, module: DeclarationId) -> String {
        let owner = self.state.design.expression_node(call).owner;
        if let DeclarationKind::Let(l) = &self.state.design.declaration_data(owner).kind
            && self.peel_parentheses(l.value) == call
            && let BodyPatternKind::Identifier { name, sub: None, .. } = &self.state.design.pattern_node(l.pattern).kind
        {
            return name.text.clone();
        }
        let caller = self.state.structure.frames[parent].module;
        let looped = self.analog().looped_placements(caller);
        let same = |c: &BodyExpressionId| self.result_callee(*c) == Some(module);
        let outside: Vec<BodyExpressionId> = match &self.state.design.declaration_data(caller).kind {
            DeclarationKind::Module(m) => m.instances.iter().copied().filter(|c| same(c) && !looped.contains(c)).collect(),
            _ => Vec::new(),
        };
        let name = self.state.design.declaration_data(module).name.as_ref().map_or("", |n| n.text.as_str());
        // A placement in an unrolled loop is numbered after the ones outside any loop, in unrolled
        // order (`unroll.rs`, D16); the others count the placements before them in source order.
        let earlier = if looped.contains(&call) {
            let next = self.state.structure.unrolled_names.entry((parent, module)).or_insert(0);
            *next += 1;
            outside.len() + *next as usize - 1
        } else {
            outside.iter().take_while(|c| **c != call).count()
        };
        format!("{name}${earlier}")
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
        let mut chain = Some(parent);
        while let Some(k) = chain {
            if self.state.structure.frames[k].module == module {
                let name = self.state.design.declaration_data(module).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
                self.report(file, Diagnostic::new("E0341", format!("module `{name}` places itself through a hoisted placement"), node.span, "recursive placement"));
                return None;
            }
            chain = self.state.structure.frames[k].parent;
        }
        let BodyExpressionKind::Call { callee, arguments: args, params, class } = &node.kind else { return None };
        if !self.hoistable(module, file, node.span) {
            return None;
        }
        let written: Vec<BodyFieldInitializer> = match &self.state.design.expression_node(self.state.design.same_value(*callee)).kind {
            BodyExpressionKind::Struct { fields, class: StructClass::Template(m), .. } if *m == module => fields.clone(),
            _ => params.clone().unwrap_or_default(),
        };
        // through an alias, the bindings of its chain come first (§8.6.6)
        let fields = self.state.design.fields_through_alias(self.state.design.alias_named_by(*callee), &written);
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
        let bound = folded.values;
        let deferred_conditions = folded.deferred_conditions;
        // a placement written in generation is named by its iteration too: `y[1]`, `idt$0[1]`
        let name = format!("{}{}", self.hoisted_name(parent, call, module), key.subscripts());
        let prefix = format!("{}{name}.", self.state.structure.frames[parent].prefix);
        let ports: Vec<DeclarationId> = self.state.design.declaration_data(module).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_))).collect();
        let mut frame = CarrierFrame::root(module);
        frame.parent = Some(parent);
        frame.call = Some(call);
        frame.prefix = prefix;
        frame.params = bound;
        frame.deferred_params = folded.deferred;
        frame.unrolled = scope.values.unrolled.clone();
        frame.ordinals = scope.digital.ordinals.clone();
        frame.substitution = substitution.clone();
        let mut node_ports = Vec::new();
        let mut out_ports = Vec::new();
        let bound = self.placement_slots(call, args);
        for (k, port) in ports.iter().enumerate() {
            let argument = bound.get(k).copied().flatten();
            if self.is_value_input(*port) {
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
            }
        }
        // An `out` carrier port is the caller's own carrier for its argument: what the callee commits, the caller's carrier holds.
        for (port, arg) in out_ports {
            let (carrier, window) = self.lower_carrier_argument(scope, &name, port, arg?)?;
            if window.is_some() {
                self.refuse(file, node.span, StructureForm::WindowOfArrayOfCarriersAtOut);
                return None;
            }
            frame.carriers.insert(port, carrier);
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
        // a template fixed the lengths of its values where it was folded
        let written = fields.iter().map(|field| field.value).filter(|_| through.is_none());
        let values: Vec<BodyExpressionId> = written.chain(args.iter().map(|argument| argument.value)).collect();
        let params = self.frame_bindings(index);
        // what the placement gives is read as the caller reads it
        let placed = self.state.constants.set_substitution(outer.clone());
        let mut given = self.state.constants.given_lengths(&values, &caller_values);
        given.extend(through.iter().flat_map(|template| template.lengths()));
        let lengths_agree = self.functions().given_lengths_agree((module, instance.as_ref()), &params, &given);
        self.state.constants.set_substitution(placed);
        if !lengths_agree {
            self.state.constants.set_substitution(outer);
            return None;
        }
        let hoisted = self.hoist_frame(scope, OpenedFrame { call, index, module, name: &name, ports: &ports, bound: &bound });
        self.state.constants.set_substitution(outer);
        hoisted
    }

    /// The array port of nodes `port` of the frame `index`, connected element by element to `terminals`, the caller's: its shape is
    /// the port's, under the frame's params and generic arguments. Another count is `E0313`. `None` after a diagnostic.
    fn connect_array_port(&mut self, index: usize, port: DeclarationId, terminals: Vec<piperine_ir::Terminal>) -> Option<()> {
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
        self.hold_placed_lengths(index, module);
        let keys_with_lengths = self.frame_bindings(index);
        self.state.structure.body_keys = keys_with_lengths.clone();
        self.state.constants.set_frame_params(keys_with_lengths);
        self.functions().discharge_body(module);
        self.state.constants.set_frame_params(outer_params);
        let lowered = self.hoist_contents(scope, &opened, &caller);
        self.state.structure.body_keys = outer_keys;
        self.state.structure.frames[index].generated = std::mem::take(&mut self.state.structure.generated);
        self.state.structure.generated = std::mem::take(&mut self.state.structure.frames[parent].generated);
        lowered
    }

    /// What the frame `index` holds: its nodes, carriers, drives, definitions, placements and reactions.
    fn hoist_contents(&mut self, scope: &mut ElaboratorScope, opened: &OpenedFrame, caller: &crate::types::Substitution) -> Option<usize> {
        let OpenedFrame { call, index, module, name, ports, bound } = *opened;
        let caller = caller.clone();
        let gained = self.hoist_nodes(index, module);
        self.record_hoisted(index, module, name, call, gained);
        self.digital().lower_carriers(index, module);
        // A discrete `in` value input: the hoisted carrier, driven by the caller's expression.
        for (position, port) in ports.iter().enumerate() {
            let Some(arg) = bound.get(position).copied().flatten() else { continue };
            // an `out` port is the caller's carrier itself, driven by the callee alone
            if self.is_out_port(*port) {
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
        let outer_params = self.elaboration.state.constants.set_frame_params(self.frame_bindings(index));
        // a definition's locals are locals of the body that hoists it
        inner.values.locals = std::mem::take(&mut scope.values.locals);
        self.digital().lower_definitions(&mut inner);
        self.hoist_placements(&mut inner);
        scope.values.locals = std::mem::take(&mut inner.values.locals);
        self.digital().lower_digital(&mut inner, module);
        self.state.constants.set_frame_params(outer_params);
        Some(index)
    }

    /// The node `signal`s of `module` as nodes of the body, named under the frame `frame`: its
    /// terminals are the frame's own. How many nodes the body gained.
    fn hoist_nodes(&mut self, frame: usize, module: DeclarationId) -> usize {
        let mut children = self.state.design.declaration_data(module).children.clone();
        // the nodes declared in generation are arrays, one element per iteration (`generation.rs`)
        children.extend(self.state.structure.generated.elaborated().filter(|item| matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Signal(_))));
        let signals: Vec<DeclarationId> = children.into_iter().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Signal(_)) && (self.state.types.carrier(*c).is_none() || self.state.types.node_array(*c).is_some())).collect();
        let prefix = self.state.structure.frames[frame].prefix.clone();
        let mut gained = 0;
        for signal in signals {
            if self.state.types.node_array(signal).is_some() {
                // an array of nodes: one node of the body per element, its shape kept for `w[k]` (`carrier_arrays.rs`)
                if let Some((shape, first)) = self.digital().add_node_array(signal, NodeRole::Signal, &prefix, frame) {
                    self.state.structure.frames[frame].nodes.insert(signal, first);
                    self.state.structure.frames[frame].node_shapes.insert(signal, shape);
                    gained += 1;
                }
            } else if let Some(terminal) = self.add_node(signal, NodeRole::Signal, &prefix, frame) {
                self.state.structure.frames[frame].nodes.insert(signal, terminal);
                gained += 1;
            }
        }
        gained
    }

    /// Records the frame `frame` of `module`, placed by `call` under `name`, in `BodyData::hoisted`
    /// when it adds a node or an `analog` statement to the body (a reader of the IR sees what was placed where).
    fn record_hoisted(&mut self, frame: usize, module: DeclarationId, name: &str, call: BodyExpressionId, gained_nodes: usize) {
        let has_analog = matches!(&self.state.design.declaration_data(module).kind, DeclarationKind::Module(m) if m.behaviors.iter().any(|b| matches!(&self.state.design.declaration_data(*b).kind, DeclarationKind::Behavior(bd) if bd.kind == BehaviorKind::Analog)));
        if gained_nodes == 0 && !has_analog {
            return;
        }
        let node = self.state.design.expression_node(call);
        let origin = self.state.locator.origin(self.state.design.declaration_data(node.owner).file, node.span);
        let module_name = self.state.design.declaration_data(self.state.structure.frames[frame].module).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        self.state.digital.structure.hoisted.push(Hoisted { name: name.to_string(), module: module_name, origin });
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
            let entry = self.enter_frame(scope, frame);
            let lowered = self.analog().lower_analog(scope, module);
            self.leave_frame(scope, entry);
            if let Some(lowered) = lowered {
                stmts.get_or_insert_with(Vec::new).extend(lowered);
            }
            frame += 1;
        }
        stmts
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

    /// Whether `module` holds only what a hoisted module can hold: no placement of a module that is
    /// not hoisted (it would need a body inside a frame). `P0001` naming the first
    /// form that is not, at the placement.
    fn hoistable(&mut self, module: DeclarationId, file: crate::pom::FileId, span: crate::msl::Span) -> bool {
        let data = self.state.design.declaration_data(module).clone();
        let DeclarationKind::Module(m) = &data.kind else { return false };
        let refuse = |this: &mut Self, what: &str| {
            this.state.structure.refused_modules.insert(module);
            this.refuse_with(file, span, StructureForm::HoistedModuleThatHolds, [what.to_string()]);
            false
        };
        if m.instances.iter().any(|c| matches!(self.state.types.callee(*c), Some(Callee::Module(_))) && self.hoisted_callee(*c).is_none()) {
            return refuse(self, "a placement of a module that is not hoisted");
        }
        true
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
