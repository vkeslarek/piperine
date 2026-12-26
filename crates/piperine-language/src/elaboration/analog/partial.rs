//! `ddx(e, probe)` (Part IV §14.2): the partial derivative of `e` with
//! respect to one potential or flow probe of a branch of the module.
//!
//! The elaborator differentiates nothing: `e` is lowered where the call stands, over the locals of the code around it, and the call
//! is an `Expression::Ddx` over it. Once a body's `analog` statements are complete one pass of the IR
//! (`piperine_ir::Differentiation::of_block`) replaces every `Ddx` by the derivative it is, each statement a derivative depends on
//! with its tangent beside it (§14.2.3), so the transpiler learns no new form. A value outside the block that holds a `ddx` (the
//! operating-point variable of a body `let`, a drive, a reaction) is a root the pass runs over alone. A type the rule does not
//! cover is refused by the checker (`E0180`). A `ddx` is also recorded on the body (`BodyData::partial_derivatives`), so a reader
//! sees where one was.
//!
//! The flow of a branch the module gives no potential contribution is held by a local, the sum of the contributions to it
//! (`branch_flows.rs`), and is a quantity of its own to a derivative: 1 against itself, constant against any other probe
//! (§14.2.3). So the pass reads each such sum as the leaf it is, and what it leaves reads the local again.

use super::AnalogLowering;
use super::node_choice::{NodeOperand, NodeProbe, ProbePurpose};
use piperine_ir::{Differentiation, Expression, ExpressionId as LoweredExpr, IrOrigin, NotDifferentiable, PartialDerivative, StatementId as LoweredStmt, Terminal, Variable};

use super::site_uses::SiteUses;
use super::state::UndifferentiatedCall;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::{BodyExpressionId, BodyExpressionKind, ProbeRole};

impl AnalogLowering<'_, '_, '_> {
    /// A `ddx(e, probe)` read as a value: the derivative the pass over the body computes; `None` after a diagnostic.
    pub(super) fn lower_ddx(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(call).span;
        let [value, probe] = args else { return None };
        let operands = self.probe_nodes(*probe)?.into_iter().map(NodeOperand::Written).collect();
        self.lower_node_probe(scope, NodeProbe { probe: *probe, operands, purpose: ProbePurpose::Derivative { value: *value, span }, value_type: piperine_ir::ValueType::F64, origin })
    }

    /// The node arguments of the probe call `probe`, as written.
    pub(super) fn probe_nodes(&self, probe: BodyExpressionId) -> Option<Vec<BodyExpressionId>> {
        let BodyExpressionKind::Call { arguments, .. } = &self.state.design.expression_node(probe).kind else { return None };
        let written: Vec<BodyExpressionId> = arguments.iter().map(|argument| argument.value).collect();
        Some(self.bound_arguments(probe, &written))
    }

    /// `ddx` of `value` against the branch `terminals` name in the probe `probe`.
    pub(super) fn derivative_of(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId, probe: BodyExpressionId, terminals: &[Terminal], span: crate::msl::Span, origin: IrOrigin) -> Option<LoweredExpr> {
        let (variable, reversed) = self.ddx_variable_of(scope, probe, terminals)?;
        let value = self.values().lower_expression(scope, value)?;
        let value_type = self.type_of(value);
        // a `limit` or an `ac_stim` runs in a statement of the block, whether the derivative reads its value or not
        let mut statements = Vec::new();
        let value = if SiteUses::holds_a_solver_input(&self.state.builder, value) { self.values().read_once(scope, &mut statements, "ddx_value", value, &origin) } else { value };
        let derivative = self.emit(Expression::Ddx { value, variable }, value_type.clone(), origin.clone());
        self.state.analog.derivatives.insert(derivative);
        self.state.analog.undifferentiated.push(UndifferentiatedCall { derivative, file: scope.values.file, span });
        let derivative = match variable {
            Variable::Flow { branch } if scope.analog.branches.get(branch).is_some() => self.against_the_flow_of_one_copy(scope, derivative)?,
            _ => derivative,
        };
        let derivative = if reversed { self.emit(Expression::Unary { operator: piperine_ir::UnaryOp::Neg, expression: derivative }, value_type, origin.clone()) } else { derivative };
        let probe_span = self.state.design.expression_node(probe).span;
        let name = self.state.design.file_data(scope.values.file).text.get(probe_span.range()).unwrap_or("probe").to_string();
        self.state.digital.structure.partial_derivatives.push(PartialDerivative { name, origin: origin.clone() });
        Some(self.values().after(statements, derivative, &origin))
    }

    /// `statements`, the code of an `analog` block or of a reaction over the locals of `scope`, with every `ddx` in them replaced by
    /// the derivative it is; `None` after a diagnostic. Every function they call is in the builder when the pass reads them.
    pub(in crate::elaboration) fn differentiate_statements(&mut self, scope: &mut ElaboratorScope, statements: Vec<LoweredStmt>) -> Option<Vec<LoweredStmt>> {
        let calls = std::mem::take(&mut self.state.analog.undifferentiated);
        if calls.is_empty() || !self.state.diagnostics.is_empty() {
            return Some(statements);
        }
        // a reaction holds none of the code that contributes to a signal
        let in_block = !scope.digital.in_reaction;
        let (statements, signals) = self.bind_signal_values(scope, statements, &calls, in_block)?;
        self.functions().flush_functions();
        let results = signals.results.clone();
        let reached = self.expressions_of_statements(&statements);
        self.read_flow_sums_as_leaves(scope, &reached);
        let locals = std::mem::take(&mut scope.values.locals);
        let code = Differentiation::of_block(&mut self.state.builder, locals.clone(), &statements, signals);
        self.learn_what_the_pass_built();
        let code = match code {
            Ok(code) => code,
            Err(refused) => {
                scope.values.locals = locals;
                self.refuse_derivative(&calls, &refused);
                return None;
            }
        };
        scope.values.locals = code.locals;
        self.state.statistics.tangent_statements += code.tangent_statements;
        let reached = self.expressions_of_statements(&code.statements);
        self.read_leaves_as_flow_sums(scope, &reached);
        self.read_results_as_nodes(&reached, &results);
        Some(code.statements)
    }

    /// The `analog` statements of a body and those run after them for its observables, each `ddx` differentiated by one pass over both:
    /// an observable that differentiates a value the block computed reads the tangents the pass writes in the block.
    pub(in crate::elaboration) fn differentiate_body(&mut self, scope: &mut ElaboratorScope, analog: Option<Vec<LoweredStmt>>, observation: Vec<LoweredStmt>) -> (Option<Vec<LoweredStmt>>, Vec<LoweredStmt>) {
        let first = self.state.analog.undifferentiated.first().and_then(|call| self.state.builder.expression_origin(call.derivative)).cloned();
        let Some(origin) = first else { return (analog, observation) };
        let has_block = analog.is_some();
        let mut statements = analog.unwrap_or_default();
        // a statement keeps its id through the pass, so an empty one tells where the block ends
        let nothing = self.emit(Expression::Unit, piperine_ir::ValueType::Unit, origin);
        let end = self.statement(piperine_ir::Statement::Expression(nothing));
        statements.push(end);
        statements.extend(observation);
        let mut statements = self.differentiate_statements(scope, statements).unwrap_or_default();
        let at = statements.iter().position(|statement| *statement == end).unwrap_or(statements.len());
        let observation = statements.split_off(at).into_iter().skip(1).collect();
        (has_block.then_some(statements), observation)
    }

    /// The value `lower` lowers outside every `analog` block, as a root of its own (`bound_lets.rs`), with every `ddx` in it
    /// replaced by the derivative it is; `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_differentiated_root(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut crate::elaboration::value::ValueLowering<'_, '_, '_>, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        self.lower_differentiated(scope, |values, scope| values.lower_from_root(scope, lower))
    }

    /// The value `lower` lowers outside every `analog` block, with every `ddx` in it replaced by the derivative it is; `None` after a
    /// diagnostic.
    pub(in crate::elaboration) fn lower_differentiated(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut crate::elaboration::value::ValueLowering<'_, '_, '_>, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        let outer = std::mem::take(&mut self.state.analog.undifferentiated);
        let lowered = lower(&mut self.values(), scope);
        let calls = std::mem::replace(&mut self.state.analog.undifferentiated, outer);
        let lowered = lowered?;
        if calls.is_empty() {
            return Some(lowered);
        }
        self.differentiate_value(scope, lowered, &calls)
    }

    /// The tests `lower` lowers for the guard of an event, each with every `ddx` in it replaced by the derivative it is; `None` after a
    /// diagnostic. A guard reaches a `ddx` through the definition of a node it probes, or through a name of the function that gives the
    /// event, whose value was lowered before the test and is read by others: so each test is differentiated over a copy of its own, and
    /// the `ddx` calls recorded before it are among those it may hold.
    pub(in crate::elaboration) fn lower_guard_tests(&mut self, scope: &mut ElaboratorScope, lower: impl FnOnce(&mut crate::elaboration::value::ValueLowering<'_, '_, '_>, &mut ElaboratorScope) -> Option<Vec<LoweredExpr>>) -> Option<Vec<LoweredExpr>> {
        let lowered = lower(&mut self.values(), scope)?;
        let calls = self.state.analog.undifferentiated.clone();
        if calls.is_empty() {
            return Some(lowered);
        }
        lowered.into_iter().map(|test| {
            if !SiteUses::expressions_in(&self.state.builder, test).into_iter().any(|at| matches!(self.state.builder.expression_kind(at), Some(Expression::Ddx { .. }))) {
                return Some(test);
            }
            let own = self.read_again(test);
            self.differentiate_value(scope, own, &calls)
        }).collect()
    }

    /// The body of a closure of the IR, whose parameters are `parameters`, as a root of its own. A `ddx` in it is differentiated in it
    /// alone, so it reads no local of the code around the closure: one that does is held as a number, and its body is written out where
    /// it is called (`value/numbered_functions.rs`). `None` after a diagnostic.
    pub(in crate::elaboration) fn lower_closure_root(&mut self, scope: &mut ElaboratorScope, parameters: &[u32], lower: impl FnOnce(&mut crate::elaboration::value::ValueLowering<'_, '_, '_>, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        let outer = std::mem::take(&mut self.state.analog.undifferentiated);
        let lowered = self.values().lower_from_root(scope, lower);
        let calls = std::mem::replace(&mut self.state.analog.undifferentiated, outer);
        let lowered = lowered?;
        if calls.is_empty() {
            return Some(lowered);
        }
        if self.values().free_locals(lowered).iter().any(|local| !parameters.contains(local)) {
            self.internal_error("a closure of the IR that differentiates reads a local of the code around it");
            return None;
        }
        self.differentiate_value(scope, lowered, &calls)
    }

    /// `value` with the `ddx` calls `calls` in it replaced by the derivatives they are; `None` after a diagnostic.
    fn differentiate_value(&mut self, scope: &mut ElaboratorScope, value: LoweredExpr, calls: &[UndifferentiatedCall]) -> Option<LoweredExpr> {
        let last = self.statement(piperine_ir::Statement::Expression(value));
        let (mut statements, signals) = self.bind_signal_values(scope, vec![last], calls, false)?;
        let at = statements.iter().position(|statement| *statement == last).unwrap_or(statements.len());
        statements.truncate(at);
        let value = self.values().after_statements(statements, value);
        self.functions().flush_functions();
        let results = signals.results.clone();
        let reached = SiteUses::expressions_in(&self.state.builder, value);
        self.read_flow_sums_as_leaves(scope, &reached);
        let locals = std::mem::take(&mut scope.values.locals);
        let code = Differentiation::of_value(&mut self.state.builder, locals.clone(), value, signals);
        self.learn_what_the_pass_built();
        let (code, value) = match code {
            Ok(mut code) => {
                let value = code.value.take().unwrap_or(value);
                (code, value)
            }
            Err(refused) => {
                scope.values.locals = locals;
                self.refuse_derivative(calls, &refused);
                return None;
            }
        };
        scope.values.locals = code.locals;
        self.state.statistics.tangent_statements += code.tangent_statements;
        let value = self.values().after_statements(code.statements, value);
        let reached = SiteUses::expressions_in(&self.state.builder, value);
        self.read_leaves_as_flow_sums(scope, &reached);
        self.read_results_as_nodes(&reached, &results);
        Some(value)
    }

    /// Every expression under `statements`.
    pub(super) fn expressions_of_statements(&self, statements: &[LoweredStmt]) -> Vec<LoweredExpr> {
        let roots = statements.iter().filter_map(|statement| self.state.builder.statement_kind(*statement)).flat_map(piperine_ir::Statement::operands);
        roots.flat_map(|root| SiteUses::expressions_in(&self.state.builder, root)).collect()
    }

    /// Catches the run up with what a pass added to the builder: the functions, then the expressions and the statements.
    fn learn_what_the_pass_built(&mut self) {
        self.functions().skip_builder_functions();
        self.adopt_built_expressions();
    }

    /// The diagnostic of a form of `calls` that has no derivative: `E0459` for a call through a `fn` pointer and for the
    /// `ddt` of a value that depends on the probe (§14.2.3), `E0416` for a
    /// derivative of its own result through what a loop carries (§14.2.3, "The loop rule"), an internal error for any other, since
    /// every form the argument can hold has a rule.
    fn refuse_derivative(&mut self, calls: &[UndifferentiatedCall], refused: &NotDifferentiable) {
        let Some(call) = self.call_that_holds(calls, &refused.origin) else { return };
        let (code, message, label) = match refused.form {
            Differentiation::FN_POINTER_CALL => ("E0459", "the first argument of `ddx` depends on the probe through a call of a `fn` pointer, which has no tangent function to call (§14.2.3)", "a call through a `fn` pointer"),
            Differentiation::RATE_OF_A_MOVING_VALUE => ("E0459", "the first argument of `ddx` depends on the probe through a `ddt`: a time derivative has no derivative against the present value of the probe alone (§14.2.3)", "a `ddt` of a value that depends on the probe"),
            Differentiation::UNBOUNDED_ORDER => ("E0416", "a `ddx` in a loop reads, through a local the loop assigns, a value made from its own result: its order grows with the iterations (§14.2.3, \"The loop rule\")", "a derivative of its own result"),
            Differentiation::ORDER_ABOVE_HIGHEST => return self.refuse_order(&call, refused.pass),
            form => return self.internal_error(&format!("the differentiator has no rule for {form} in the first argument of `ddx`")),
        };
        self.report(call.file, Diagnostic::new(code, message.to_string(), call.span, label));
    }

    /// The diagnostic of a `ddx` whose order is above the highest (§14.2.3): `E0459`, with the order and, for a `ddx` a loop
    /// repeats on its own result, the pass it reaches that order in.
    fn refuse_order(&mut self, call: &UndifferentiatedCall, pass: Option<u32>) {
        let (highest, order) = (Differentiation::HIGHEST_ORDER, Differentiation::HIGHEST_ORDER + 1);
        let place = pass.map_or_else(String::new, |pass| format!(", in pass {pass} of its loop"));
        let message = format!("this `ddx` is a derivative of order {order}{place}; the highest order is {highest} (§14.2.3, \"The highest order\")");
        self.report(call.file, Diagnostic::new("E0459", message, call.span, format!("a derivative of order {order}")));
    }

    /// The call of `calls` whose argument holds the code at `origin`; the first one when none does (the code stands in a `let` the
    /// argument reads).
    fn call_that_holds(&self, calls: &[UndifferentiatedCall], origin: &IrOrigin) -> Option<UndifferentiatedCall> {
        let holds = |call: &UndifferentiatedCall| SiteUses::expressions_in(&self.state.builder, call.derivative).into_iter().any(|at| self.state.builder.expression_origin(at) == Some(origin));
        calls.iter().copied().find(holds).or_else(|| calls.first().copied())
    }

    /// The variable of `ddx` and whether the probe names its branch the other way round: the potential of the
    /// probe's nodes, or the flow of the branch between them (the type checker accepted a probe call only). A
    /// branch the module gives no potential contribution is a leaf like any other (`leaf_flow`), so a probe
    /// of the same flow contributes 1 and any other quantity is held constant (§14.2.3). `None` is a diagnostic.
    pub(super) fn ddx_variable_of(&mut self, scope: &mut ElaboratorScope, probe: BodyExpressionId, terminals: &[Terminal]) -> Option<(Variable, bool)> {
        let node = self.state.design.expression_node(probe).clone();
        let BodyExpressionKind::Call { callee, .. } = &node.kind else { return None };
        let (plus, minus) = match *terminals {
            [plus] => (plus, Terminal::Ground),
            [plus, minus] => (plus, minus),
            _ => {
                self.broken_invariant(scope.values.file, node.span, "a probe of more than two nodes reached lowering");
                return None;
            }
        };
        match self.quantity_role(*callee) {
            Some(ProbeRole::Flow) => {
                let (branch, reversed) = match self.potential_branch(scope, plus, minus) {
                    Some(found) => found,
                    None => self.leaf_flow(scope, plus, minus, &self.expression_origin(probe)),
                };
                Some((Variable::Flow { branch }, reversed))
            }
            _ => Some((Variable::Potential { plus, minus }, false)),
        }
    }

    /// Catches the metadata of the expressions a pass built straight in the IR (`Differentiation`, `HostSources`)
    /// up with the builder: the type, the continuity and the origin of each, in id order, which
    /// `emit` keeps parallel to the builder's arena; then the continuity of each statement, which `statement` keeps so.
    pub(in crate::elaboration) fn adopt_built_expressions(&mut self) {
        for index in self.state.values.expression_types.len()..self.state.builder.expression_count() {
            let id = piperine_ir::ExpressionId(index as u32);
            let (Some(kind), Some(ty), Some(origin)) = (self.state.builder.expression_kind(id).cloned(), self.state.builder.expression_type(id).cloned(), self.state.builder.expression_origin(id).cloned()) else { continue };
            let continuous = self.continuous_kind(&kind);
            self.state.values.expression_types.push(ty);
            self.state.values.placed.push(true);
            self.state.values.expression_continuous.push(continuous);
            self.state.values.expression_origins.push(origin);
        }
        for index in self.state.values.statement_continuous.len()..self.state.builder.statement_count() {
            let operands = self.state.builder.statement_kind(piperine_ir::StatementId(index as u32)).map(piperine_ir::Statement::operands).unwrap_or_default();
            let continuous = operands.iter().any(|operand| self.continuous(*operand));
            self.state.values.statement_continuous.push(continuous);
        }
    }
}
