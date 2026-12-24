//! Function values held as a number (`numbered_types.rs`): a function value of the run whose body belongs to the code that calls it
//! (§14.2.1, §1.5.14, §3 rule 7). Where one is made its number is the value, and what the closure captured is kept in locals declared at
//! the top of the root, which every call reads: a closure captures by value. A call runs, by an `if` over the number, the body of each function
//! the value can be, written out where the call stands, so a site is one of the block and a `ddx` sees the tangents of what the
//! closure captured (§14.2.3).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, Place, Statement, StatementId as LoweredStmt, ValueType};

use super::operand_exits::HeldOperand;
use super::ValueLowering;
use crate::elaboration::analog::site_uses::SiteUses;
use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::digital::emitting_callables::{CapturedNames, EmittingCallable, InlinedArgument};
use crate::elaboration::digital::records::InlinedCall;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyClosureParam, BodyExpressionId, BodyExpressionKind, BodyPatternKind, BodyWalk, DeclarationId, DeclarationKind, PomResolution};
use crate::types::{CheckedType, Substitution};

/// The function values some code holds as a number: the function numbered `n` is the one at `n - 1`, and 0 is a name nothing has
/// assigned yet, which no program calls (`E0183`).
#[derive(Default)]
pub(in crate::elaboration) struct NumberedFunctions {
    /// The functions.
    made: Vec<NumberedFunction>,
    /// How many statements the IR held when the first was made: no statement before them holds a number.
    first_statement: usize,
    /// The functions whose bodies are being written out, outermost first.
    running: Vec<usize>,
    /// The types called in the loops the code sits in that are no unrolled ones.
    called_in_a_loop: Vec<CheckedType>,
}

/// One function value held as a number.
#[derive(Clone)]
struct NumberedFunction {
    /// What a call of it runs.
    callable: EmittingCallable,
    /// Its type.
    value_type: CheckedType,
    /// The frame it was made in, whose param one a param holds is read as.
    frame: usize,
}

/// The arguments of a call of a function value.
#[derive(Clone, Copy)]
pub(in crate::elaboration) enum GivenValues<'a> {
    /// As written where the call stands.
    Written(&'a [BodyExpressionId]),
    /// Computed already.
    Computed(&'a [LoweredExpr]),
}

/// The arguments of a call held for every body it may run.
enum HeldArguments {
    /// The expressions, each that computes a value held (`ValueScope::held`), and those this call held.
    Written {
        /// The arguments.
        arguments: Vec<BodyExpressionId>,
        /// The ones to forget after the call.
        held: Vec<BodyExpressionId>,
    },
    /// The local of each.
    Computed(Vec<u32>),
}

impl NumberedFunctions {
    /// The type of the number.
    pub(in crate::elaboration) fn value_type() -> ValueType {
        ValueType::UnsignedInteger(32)
    }

    /// Whether a value of `value_type` is or may hold such a number.
    fn may_hold(value_type: &ValueType) -> bool {
        match value_type {
            ValueType::UnsignedInteger(32) | ValueType::Struct(_) | ValueType::Enum(_) => true,
            ValueType::Tuple(parts) => parts.iter().any(Self::may_hold),
            ValueType::Array(element, _) => Self::may_hold(element),
            _ => false,
        }
    }

    /// Whether the code of `scope` sits in a loop of the run: the one an inlined body leaves early by runs once.
    fn in_a_loop(scope: &ElaboratorScope) -> bool {
        scope.values.loops.len() > scope.values.inline_exits.len()
    }
}

impl ValueLowering<'_, '_, '_> {
    // ---- where a function value is made --------------------------------------------------------

    /// The closure `site`, whose type is held as a number, as the number of the function it is. `None` after a diagnostic.
    pub(super) fn lower_numbered_closure(&mut self, scope: &mut ElaboratorScope, site: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let names = Rc::new(CapturedNames::of(scope, self.state.constants.substitution().clone()));
        self.number_function(scope, (site, EmittingCallable::Closure { site, names }), origin)
    }

    /// The function `function`, read as a value at `site`, whose type is held as a number, as the number of the function it is. `None`
    /// after a diagnostic.
    pub(super) fn lower_numbered_name(&mut self, scope: &mut ElaboratorScope, (site, function): (BodyExpressionId, DeclarationId), origin: IrOrigin) -> Option<LoweredExpr> {
        let under = self.functions().named_instance(site).filter(|(named, under)| *named == function && !under.is_empty()).map(|(_, under)| under);
        self.number_function(scope, (site, EmittingCallable::Function { function, under }), origin)
    }

    /// The number of the function value `callable`, read as a value at `site`: what it captured is kept first. `None` after a
    /// diagnostic.
    pub(in crate::elaboration) fn number_function(&mut self, scope: &mut ElaboratorScope, (site, callable): (BodyExpressionId, EmittingCallable), origin: IrOrigin) -> Option<LoweredExpr> {
        if !self.is_numbered(site) {
            return self.site_value_without_a_number();
        }
        let value_type = self.typed(site)?;
        let first_statement = self.state.builder.statement_count();
        let mut statements = Vec::new();
        let callable = match callable {
            EmittingCallable::Closure { site, names } => EmittingCallable::Closure { site, names: Rc::new(self.kept_names(scope, &mut statements, site, &names)?) },
            other => other,
        };
        if NumberedFunctions::in_a_loop(scope) && (!statements.is_empty() || scope.values.numbered.called_in_a_loop.contains(&value_type)) {
            let span = self.state.design.expression_node(site).span;
            let message = "a function value whose body belongs to the code that calls it (it takes a node, holds a site, writes a record or differentiates) is made in a loop whose trip count is not a constant, where each pass would make another (§14.2.1)";
            self.report(scope.values.file, Diagnostic::new("E0416", message.to_string(), span, "a function value made in each pass"));
            return None;
        }
        let frame = scope.values.frame;
        let numbered = &mut scope.values.numbered;
        if numbered.made.is_empty() {
            numbered.first_statement = first_statement;
        }
        let number = match numbered.made.iter().position(|made| Self::is_one_function(&made.callable, &callable) && made.value_type == value_type) {
            Some(position) => position + 1,
            None => {
                numbered.made.push(NumberedFunction { callable, value_type, frame });
                numbered.made.len()
            }
        };
        let value = self.emit(Expression::Integer(number as i128), NumberedFunctions::value_type(), origin.clone());
        Some(self.after(statements, value, &origin))
    }

    /// Whether `left` and `right` are one function named twice, with no generic argument.
    fn is_one_function(left: &EmittingCallable, right: &EmittingCallable) -> bool {
        matches!((left, right), (EmittingCallable::Function { function: left, under: None }, EmittingCallable::Function { function: right, under: None }) if left == right)
    }

    /// `names`, what the closure at `site` captured, each local among those it reads copied to one that lives as long as the root, by
    /// statements of `out`: the closure may be called where the local it read is gone. Code of no root holds no local to copy. `None`
    /// after a diagnostic.
    fn kept_names(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, site: BodyExpressionId, names: &CapturedNames) -> Option<CapturedNames> {
        if !scope.values.named.is_open() {
            return Some(names.clone());
        }
        let outer = CapturedNames::of(scope, Substitution::new());
        names.restore(scope);
        let kept = self.names_captured(site).into_iter().try_for_each(|name| self.keep_name(scope, out, name));
        let kept = kept.map(|()| names.renamed(scope));
        outer.restore(scope);
        kept
    }

    /// The names the closure at `site` reads that are bound outside it: those the check recorded, or, for the right operand of `||` or
    /// `&&`, every name it reads.
    fn names_captured(&self, site: BodyExpressionId) -> Vec<DeclarationId> {
        if let Some(captured) = self.state.types.closure_captures(site) {
            return captured.iter().copied().collect();
        }
        let design = self.state.design;
        let mut inside = Vec::new();
        BodyWalk::new(design).descendants_depth_first(site, &mut inside);
        let named = inside.into_iter().filter_map(|expression| match &design.expression_node(expression).kind {
            BodyExpressionKind::Path(path) => match design.path_node(*path).segments.last()?.resolution {
                PomResolution::Declaration(named) => Some(named),
                _ => None,
            },
            _ => None,
        });
        named.collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// Makes `name` stand in `scope` for a copy of what it holds: a local, a value of an expanded body, or what a function value it
    /// stands for captured. Any other name stands for no value of the run. `None` after a diagnostic.
    fn keep_name(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, name: DeclarationId) -> Option<()> {
        if let Some(value) = scope.analog.values.get(&name).copied() {
            let value = self.own_copy(value);
            let kept = self.keep_value(scope, out, value)?;
            scope.analog.values.remove(&name);
            scope.values.local_index.insert(name, kept);
            return Some(());
        }
        if let Some(local) = scope.values.local_index.get(&name).copied() {
            let origin = self.state.locator.declaration(name);
            let value = self.read(scope, local, &origin);
            let kept = self.keep_value(scope, out, value)?;
            scope.values.local_index.insert(name, kept);
            return Some(());
        }
        if let Some(EmittingCallable::Closure { site, names }) = scope.digital.emitting.get(&name).cloned() {
            let names = Rc::new(self.kept_names(scope, out, site, &names)?);
            scope.digital.emitting.insert(name, EmittingCallable::Closure { site, names });
            return Some(());
        }
        if let (Some(source), Some(names)) = (scope.values.let_sources.get(&name).copied(), scope.values.callable_environments.get(&name).cloned()) {
            let names = Rc::new(self.kept_names(scope, out, source, &names)?);
            AnalogLowering::name_callable(scope, name, source, names);
        }
        Some(())
    }

    /// A local declared at the top of the root and given `value` at the end of `out`. `None` after a diagnostic.
    fn keep_value(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, value: LoweredExpr) -> Option<u32> {
        let (value_type, origin) = (self.type_of(value), self.state.values.expression_origins[value.index()].clone());
        let Some(zero) = self.zero(&value_type, origin) else {
            self.internal_error("a value a closure captured has a type with no zero");
            return None;
        };
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("captured{local}"), value_type, mutable: true });
        let declaration = self.statement(Statement::Let { local, initial_value: zero });
        scope.values.named.declare_at_the_top(local, declaration);
        out.push(self.statement(Statement::Assign { place: Place { local, path: Vec::new() }, operator: None, value }));
        Some(local)
    }

    // ---- where a function value is called ------------------------------------------------------

    /// The call of the function value `callee`, held as a number, with `given`: the body of each function it can be, chosen by the number,
    /// the arguments evaluated once. `None` after a diagnostic.
    pub(in crate::elaboration) fn call_numbered_function(&mut self, scope: &mut ElaboratorScope, callee: BodyExpressionId, given: GivenValues<'_>, origin: IrOrigin) -> Option<LoweredExpr> {
        let value_type = self.typed(callee)?;
        let result = match &value_type {
            CheckedType::Fn(_, result, _) => self.computed_value_type(result),
            _ => None,
        };
        let Some(result) = result else {
            self.internal_error("a function value held as a number gives a value the IR has no type of");
            return None;
        };
        let number = self.lower_expression(scope, callee)?;
        if NumberedFunctions::in_a_loop(scope) {
            scope.values.numbered.called_in_a_loop.push(value_type.clone());
        } else {
            scope.values.numbered.called_in_a_loop.clear();
        }
        let candidates = self.functions_reaching(scope, number, &value_type);
        let mut statements = Vec::new();
        let chosen = self.hold(scope, &mut statements, "function", number);
        let arguments = self.hold_arguments(scope, &mut statements, given)?;
        let called = self.run_chosen(scope, (callee, chosen), &candidates, (&arguments, &result), &origin);
        if let HeldArguments::Written { held, .. } = &arguments {
            held.iter().for_each(|argument| {
                scope.values.held.remove(argument);
            });
        }
        let called = called?;
        Some(self.after(statements, called, &origin))
    }

    /// The bodies of `candidates` under an `if` over the number the local `chosen` holds: the last is the `else`, for the number is one of
    /// them. `None` after a diagnostic.
    fn run_chosen(&mut self, scope: &mut ElaboratorScope, (callee, chosen): (BodyExpressionId, u32), candidates: &[usize], (arguments, result): (&HeldArguments, &ValueType), origin: &IrOrigin) -> Option<LoweredExpr> {
        // a closure holds what was made before it, so its body never runs it: a number the statements seem to lead there stops by name
        let is_running_closure = |position: &usize| scope.values.numbered.running.contains(position) && !matches!(scope.values.numbered.made[*position].callable, EmittingCallable::Function { .. });
        let mut others: Vec<usize> = candidates.iter().copied().filter(|position| !is_running_closure(position)).collect();
        let last = if others.len() == candidates.len() { others.pop() } else { None };
        let mut arms = Vec::with_capacity(others.len());
        let mut entered = Vec::with_capacity(others.len());
        scope.values.decisions += u32::from(!others.is_empty());
        for candidate in &others {
            let held = self.read(scope, chosen, origin);
            let number = self.emit(Expression::Integer(*candidate as i128 + 1), NumberedFunctions::value_type(), origin.clone());
            let condition = self.emit(Expression::Binary { operator: BinaryOp::Eq, left: held, right: number }, ValueType::Bool, origin.clone());
            let arm = AnalogLowering::enter_arm(scope, Some(condition), true);
            let body = self.run_numbered_function(scope, *candidate, callee, (arguments, result), origin);
            AnalogLowering::leave_arm(scope, arm);
            entered.push(AnalogLowering::enter_arm(scope, Some(condition), false));
            arms.push((condition, body));
        }
        let otherwise = match last {
            Some(last) => self.run_numbered_function(scope, last, callee, (arguments, result), origin),
            None => Some(self.call_of_no_function(result, origin)),
        };
        entered.into_iter().rev().for_each(|arm| AnalogLowering::leave_arm(scope, arm));
        scope.values.decisions -= u32::from(!others.is_empty());
        let mut whole = otherwise?;
        for (condition, body) in arms.into_iter().rev() {
            whole = self.emit(Expression::If { condition, then: body?, otherwise: whole }, result.clone(), origin.clone());
        }
        Some(whole)
    }

    /// What a call of type `result` gives where no function reaches it, which no program runs: the run stops by name.
    fn call_of_no_function(&mut self, result: &ValueType, origin: &IrOrigin) -> LoweredExpr {
        let text = self.state.builder.text("a function value was called before any assignment, or by itself");
        let message = self.emit(Expression::Integer(i128::from(text)), ValueType::Text, origin.clone());
        self.emit_panic(message, None, result, origin.clone())
    }

    /// The body of the function at `position`, run where the call of `callee` stands, in a block of its own. `None` after a diagnostic.
    fn run_numbered_function(&mut self, scope: &mut ElaboratorScope, position: usize, callee: BodyExpressionId, (arguments, result): (&HeldArguments, &ValueType), origin: &IrOrigin) -> Option<LoweredExpr> {
        if scope.values.numbered.running.contains(&position) {
            let span = self.state.design.expression_node(callee).span;
            let message = "a function value whose body belongs to the code that calls it (it takes a node, holds a site, writes a record or differentiates) calls itself through its value: the recursion cannot be unrolled (§3 rule 12)";
            self.report(scope.values.file, Diagnostic::new("E0126", message.to_string(), span, "recursion does not fold"));
            return None;
        }
        let NumberedFunction { callable, frame, .. } = scope.values.numbered.made[position].clone();
        scope.values.numbered.running.push(position);
        let entry = (matches!(callable, EmittingCallable::Param(_)) && frame != scope.values.frame).then(|| self.structure().enter_frame(scope, frame));
        let body = self.lower_in_block(scope, |values, scope| match arguments {
            HeldArguments::Written { arguments, .. } => values.run_with_written(scope, callable, callee, arguments, origin),
            HeldArguments::Computed(locals) => values.run_with_computed(scope, callable, callee, locals, origin),
        });
        if let Some(entry) = entry {
            self.structure().leave_frame(scope, entry);
        }
        scope.values.numbered.running.pop();
        body.map(|body| self.fit_to(body, result))
    }

    /// The body of `callable` called with `arguments`, those that compute a value held already. `None` after a diagnostic.
    fn run_with_written(&mut self, scope: &mut ElaboratorScope, callable: EmittingCallable, callee: BodyExpressionId, arguments: &[BodyExpressionId], origin: &IrOrigin) -> Option<LoweredExpr> {
        match callable {
            EmittingCallable::Closure { site, names } => self.digital().inline_closure(scope, Vec::new(), (site, names.as_ref()), arguments, origin.clone()),
            EmittingCallable::Param(holder) => self.lower_callable_call(scope, callee, holder, arguments, origin.clone()),
            EmittingCallable::Function { function, under } => {
                let slots: Vec<Option<BodyExpressionId>> = arguments.iter().copied().map(Some).collect();
                if under.is_some() || self.digital().inlines_call(scope, function, None, &slots) {
                    return self.digital().inline_emitting_value(scope, &InlinedCall { call: callee, slots: &slots, function, under }, origin.clone());
                }
                let arguments = arguments.iter().map(|argument| self.lower_expression(scope, *argument)).collect::<Option<Vec<_>>>()?;
                let (id, result) = self.functions().request(function)?;
                Some(self.emit(Expression::Call { function: id, arguments }, result, origin.clone()))
            }
        }
    }

    /// The body of `callable` with its parameters the locals `locals`. `None` after a diagnostic.
    fn run_with_computed(&mut self, scope: &mut ElaboratorScope, callable: EmittingCallable, callee: BodyExpressionId, locals: &[u32], origin: &IrOrigin) -> Option<LoweredExpr> {
        match callable {
            EmittingCallable::Closure { site, names } => {
                let (parameters, _) = self.digital().closure_parts(site);
                let (out, given) = self.parameters_held(scope, site, &parameters, locals)?;
                self.digital().run_closure(scope, out, (site, names.as_ref()), given, origin.clone())
            }
            EmittingCallable::Param(holder) => {
                let callable = self.bound_callable(scope, holder)?.clone();
                let crate::elaboration::structure::callables::CallableBody::Closure { site, .. } = callable.body else {
                    self.internal_error("a param held as a number holds no closure");
                    return None;
                };
                let (parameters, _) = self.digital().closure_parts(site);
                let (out, given) = self.parameters_held(scope, site, &parameters, locals)?;
                self.run_bound_closure(scope, (holder, &callable), site, (out, given), origin.clone())
            }
            EmittingCallable::Function { function, under } => self.run_function_with_computed(scope, (function, under), callee, locals, origin),
        }
    }

    /// The body of `function`, at its generic arguments `under`, with its parameters the locals `locals`: called where it is a function of
    /// the IR, written out elsewhere. `None` after a diagnostic.
    fn run_function_with_computed(&mut self, scope: &mut ElaboratorScope, (function, under): (DeclarationId, Option<Substitution>), callee: BodyExpressionId, locals: &[u32], origin: &IrOrigin) -> Option<LoweredExpr> {
        if under.is_none() && !self.digital().inlines_call(scope, function, None, &[]) {
            let arguments = locals.iter().map(|local| self.read(scope, *local, origin)).collect();
            let (id, result) = self.functions().request(function)?;
            return Some(self.emit(Expression::Call { function: id, arguments }, result, origin.clone()));
        }
        if self.digital().under_instance(under.as_ref(), |digital| digital.functions().is_on_a_cycle(function)) {
            let span = self.state.design.expression_node(callee).span;
            self.analog().unfoldable_recursion(scope, function, span, "one called with the elements of a sequence is not unrolled");
            return None;
        }
        let design = self.state.design;
        let parameters = design.declaration_data(function).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::FnParam(_)));
        let caller = CapturedNames::of(scope, Substitution::new());
        let (_, body) = self.digital().inlined_body(scope, function)?;
        for (parameter, local) in parameters.zip(locals) {
            InlinedArgument::Value { parameter, local: *local }.bind(scope);
        }
        let lowered = self.digital().under_instance(under.as_ref(), |digital| digital.lower_callee(scope, callee, function, &body, origin.clone()));
        caller.restore(scope);
        let (statements, value) = lowered?;
        Some(self.digital().inlined_block(statements, value, origin.clone()))
    }

    /// The names of the parameters `parameters` of the closure at `site`, each argument held by the local of `locals` in its place, with
    /// the statements that take apart one whose pattern is more than a name (§1.5.14). `None` after a diagnostic.
    fn parameters_held(&mut self, scope: &mut ElaboratorScope, site: BodyExpressionId, parameters: &[BodyClosureParam], locals: &[u32]) -> Option<(Vec<LoweredStmt>, Vec<InlinedArgument>)> {
        let (mut out, mut given) = (Vec::new(), Vec::with_capacity(locals.len()));
        for (parameter, local) in parameters.iter().zip(locals) {
            match self.state.design.pattern_node(parameter.pattern).kind {
                BodyPatternKind::Identifier { binding, sub: None, .. } => given.push(InlinedArgument::Value { parameter: binding, local: *local }),
                BodyPatternKind::Wild => {}
                _ => {
                    let origin = self.expression_origin(site);
                    let whole = self.read(scope, *local, &origin);
                    self.digital().take_parameter_apart(scope, &mut out, (site, parameter.pattern), whole, &mut given)?;
                }
            }
        }
        Some((out, given))
    }

    /// The arguments `given` of a call, evaluated once where it stands, by statements of `out`: one that names a node, a carrier, a text
    /// known here or a function the elaboration follows is read by each body as it is written. `None` after a diagnostic.
    fn hold_arguments(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, given: GivenValues<'_>) -> Option<HeldArguments> {
        let written = match given {
            GivenValues::Computed(values) => return Some(HeldArguments::Computed(values.iter().map(|value| self.hold(scope, out, "argument", *value)).collect())),
            GivenValues::Written(written) => written,
        };
        let mut held = Vec::new();
        for argument in written.iter().copied() {
            // one that ran already and is read from its local, or that is read as it is written, runs no more
            let ran = match scope.values.held.get(&argument) {
                Some(HeldOperand::Value(value)) => matches!(self.state.builder.expression_kind(*value), Some(Expression::Local(_))),
                Some(_) => true,
                None => false,
            };
            if ran || !self.is_evaluated_once(scope, argument) {
                continue;
            }
            let value = self.lower_before_its_lift(scope, argument)?;
            let origin = self.expression_origin(argument);
            let continuous = self.continuous(value);
            let local = self.hold(scope, out, "argument", value);
            let read = self.read(scope, local, &origin);
            self.state.values.expression_continuous[read.index()] = continuous;
            scope.values.held.insert(argument, HeldOperand::Value(read));
            held.push(argument);
        }
        Some(HeldArguments::Written { arguments: written.to_vec(), held })
    }

    /// Whether `argument` computes a value of the IR, rather than naming what the body of the function reads in place.
    fn is_evaluated_once(&mut self, scope: &ElaboratorScope, argument: BodyExpressionId) -> bool {
        let Some(given) = self.typed(argument) else { return false };
        let is_text = given == CheckedType::Str && self.digital().is_text_known(scope, argument);
        let is_followed = self.digital().is_emitting_callable(scope, argument) || self.analog().intrinsic_callable(scope, argument).is_some();
        let is_sequence = matches!(given, CheckedType::Range { .. } | CheckedType::Iterator { .. } | CheckedType::Event | CheckedType::Unit | CheckedType::Never | CheckedType::Carrier { .. });
        let is_named = self.analog().is_no_value_of_a_run(&given);
        !is_text && !is_followed && !is_sequence && !is_named && self.computed_value_type(&given).is_some()
    }

    // ---- which functions reach a call ----------------------------------------------------------

    /// The positions of the functions of type `value_type` whose number can reach the lowered `value`: those the statements lowered so
    /// far lead to it. In a loop of the run a later statement may lead one there too, so every function made is one; a function made
    /// later in the loop is refused where it is made.
    fn functions_reaching(&self, scope: &ElaboratorScope, value: LoweredExpr, value_type: &CheckedType) -> Vec<usize> {
        let numbered = &scope.values.numbered;
        let numbers = (!NumberedFunctions::in_a_loop(scope)).then(|| self.numbers_reaching(numbered.first_statement, value));
        let reaches = |position: &usize| numbered.made[*position].value_type == *value_type && numbers.as_ref().is_none_or(|numbers| numbers.contains(&(*position as i128 + 1)));
        (0..numbered.made.len()).filter(reaches).collect()
    }

    /// The integers that can reach `value`, itself or through the locals it reads, each written by the statements from `first` on.
    fn numbers_reaching(&self, first: usize, value: LoweredExpr) -> BTreeSet<i128> {
        let mut writes: BTreeMap<u32, Vec<LoweredExpr>> = BTreeMap::new();
        for index in first..self.state.builder.statement_count() {
            match self.state.builder.statement_kind(piperine_ir::StatementId(index as u32)) {
                Some(Statement::Let { local, initial_value }) => writes.entry(*local).or_default().push(*initial_value),
                Some(Statement::Assign { place, value, .. }) => writes.entry(place.local).or_default().push(*value),
                _ => {}
            }
        }
        let (mut numbers, mut seen, mut pending) = (BTreeSet::new(), BTreeSet::new(), vec![value]);
        while let Some(at) = pending.pop() {
            if !seen.insert(at) || !NumberedFunctions::may_hold(&self.type_of(at)) {
                continue;
            }
            let Some(kind) = self.state.builder.expression_kind(at) else { continue };
            match kind {
                Expression::Integer(number) => {
                    numbers.insert(*number);
                }
                Expression::Local(local) => pending.extend(writes.get(local).into_iter().flatten().copied()),
                Expression::Block { value: Some(value), .. } => pending.push(*value),
                // the value of a `loop` is that of the `break` that left it
                Expression::Loop { .. } => pending.extend(SiteUses::expressions_in(&self.state.builder, at).into_iter().filter_map(|inside| match self.state.builder.expression_kind(inside) {
                    Some(Expression::Break(value)) => *value,
                    _ => None,
                })),
                _ => pending.extend(kind.operands()),
            }
        }
        numbers
    }
}
