//! `ddx(e, probe)` (Part IV §14.2): the partial derivative of `e` with
//! respect to one potential or flow probe of a branch of the module.
//!
//! The derivative is symbolic (§14.2.3). `e` is lowered *standalone* (a core primitive's inputs
//! are evaluated at every accepted solution whatever control flow surrounds the call, §14 rule 9:
//! a scope with no locals, a block-local `let` it reads inlined from its source expression), then
//! `piperine_ir::Differentiation` builds `∂e/∂probe` as ordinary expressions next to it, so the
//! transpiler learns no new form. A type the rule does not cover is refused by the checker (`E0180`) and a form with no rule is
//! an internal error (`P0004`). The tangent statements of a loop bind locals, which the body declares after its own (a `ddx` that
//! stands in the input of a core module has no local to hold, and that input is refused by its own check). A `ddx` is also recorded on the body
//! (`BodyData::partial_derivatives`), so a reader sees where one was.
//! A call of a `fn` inside `e` is expanded where it stands (`expansion.rs`).

use super::AnalogLowering;
use piperine_ir::{BodyId, Differentiation, Expression, ExpressionId as LoweredExpr, IrOrigin, PartialDerivative, Terminal, ValueType, Variable};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::refusal::forms::AnalogForm;
use crate::pom::{BodyExpressionId, BodyExpressionKind, ProbeRole};

impl AnalogLowering<'_, '_, '_> {
    /// A `ddx(e, probe)` read as a value: the derivative expression; `None` after a diagnostic.
    pub(super) fn lower_ddx(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(call).span;
        let [value, probe] = args else { return None };
        let nodes = self.probe_nodes(*probe)?;
        self.ddx_of(scope, *value, *probe, &nodes, span, origin)
    }

    /// The node arguments of the probe call `probe`, as written.
    pub(super) fn probe_nodes(&self, probe: BodyExpressionId) -> Option<Vec<BodyExpressionId>> {
        let BodyExpressionKind::Call { arguments, .. } = &self.state.design.expression_node(probe).kind else { return None };
        Some(arguments.iter().map(|argument| argument.value).collect())
    }

    /// `ddx` of `value` against the probe `probe` of the nodes `nodes`. Against a node chosen at run time it is the choice of
    /// the derivatives against its arms (§1.4.7): only the arm taken evaluates `value`.
    fn ddx_of(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId, probe: BodyExpressionId, nodes: &[BodyExpressionId], span: crate::msl::Span, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(choice) = self.run_choice(scope, nodes) {
            let condition = self.values().lower_expression(scope, choice.condition)?;
            let then = self.ddx_of(scope, value, probe, &choice.then, span, origin.clone())?;
            let otherwise = self.ddx_of(scope, value, probe, &choice.otherwise, span, origin.clone())?;
            return Some(self.emit(Expression::If { condition, then, otherwise }, ValueType::F64, origin));
        }
        let (unknown, reversed) = self.ddx_variable_of(scope, probe, nodes)?;
        // inside a loop that stays a loop the value is read over the loop's own locals, each with its tangent twin
        // (`loop_tangents.rs`)
        let twins = if scope.digital.no_locals { None } else { self.twins_of(scope, unknown) };
        let derivative = match twins {
            Some(twins) => self.ddx_in_loop(scope, value, unknown, &twins, span, &origin)?,
            None => {
            let mut standalone = Self::standalone_scope(scope);
            standalone.analog.differentiated = true;
            standalone.analog.value_input = true;
            // the block holds locals the value may bind (a loop that stays a loop it reads, a `loop` that yields a value), where
            // the argument of a core module's input holds none; a `ddx` nested in the argument of a `ddx` binds where that one does
            standalone.values.may_bind_locals = !scope.digital.no_locals || scope.values.may_bind_locals;
            // a local the derivative would read is refused by the pass, naming it; the locals of the
            // closure a `limit` takes are never read, `limit` being transparent
            // the locals the argument binds (a closure's parameter, a `let` of a block) take the ids after the table's own: one table is the
            // body's (or the site's, inside the input of a `delay` or a `convolve`), and the tangent statements bind theirs after these
            standalone.values.locals = scope.values.locals.clone();
            // an argument that assigns a local binds its locals as written (§14.2.3): its `let`s are real locals, and the `let`s outside
            // it are read as their values, as the replay of a loop reads them (`replays.rs`)
            if standalone.values.may_bind_locals && self.assigns_a_local(value) {
                standalone.digital.no_locals = false;
                standalone.values.in_replay = true;
                standalone.values.inline_lets = false;
            }
            let expr = self.values().lower_expression(&mut standalone, value)?;
            scope.adopt_standalone(&mut standalone);
            scope.values.locals = standalone.values.locals.clone();
                self.differentiated(scope, expr, unknown, None, span, &origin)?
            }
        };
        let derivative = if reversed { self.emit(Expression::Unary { operator: piperine_ir::UnaryOp::Neg, expression: derivative }, ValueType::F64, origin.clone()) } else { derivative };
        let probe_span = self.state.design.expression_node(probe).span;
        let name = self.state.design.file_data(scope.values.file).text.get(probe_span.range()).unwrap_or("probe").to_string();
        self.state.digital.structure.partial_derivatives.push(PartialDerivative { name, origin });
        Some(derivative)
    }

    /// The derivative of the lowered `expr` against `unknown`, as an expression of the body: the differentiator over the locals of
    /// the scope, with `held` the local that holds the tangent of each local of a loop that stays a loop. `None` after a diagnostic.
    pub(in crate::elaboration) fn differentiated(&mut self, scope: &mut ElaboratorScope, expr: LoweredExpr, unknown: Variable, held: Option<&std::collections::BTreeMap<u32, u32>>, span: crate::msl::Span, origin: &IrOrigin) -> Option<LoweredExpr> {
        // the body of the derivative is the one being lowered: it has no id yet and the pass reads none of it
        let limit_arguments = self.state.analog.limit_tangents.clone();
        // a function the expansion left to the differentiator is a call: its body is in the builder before the pass reads it,
        // and the tangent functions the pass makes take the ids after the variants lowered so far
        self.functions().flush_functions();
        let mut differentiation = Differentiation::new(&mut self.state.builder, BodyId(0), unknown).with_locals(scope.values.locals.clone()).with_limit_arguments(limit_arguments);
        let derived = match held {
            Some(held) => differentiation.of_held(held, expr),
            None => differentiation.of(expr),
        };
        // the tangent statements of a loop bind locals of their own: the body declares them after its own (a core module's
        // input, which holds none, is refused by the check of that input)
        let added = differentiation.added_locals().to_vec();
        scope.values.locals.extend(added);
        // what the pass built before it refused is in the builder, and the run learns it before it reads anything else
        self.functions().skip_builder_functions();
        self.adopt_built_expressions();
        let derivative = match derived {
            Ok(derivative) => derivative,
            Err(refused) if refused.form == Differentiation::FN_POINTER_CALL => {
                let message = "the first argument of `ddx` depends on the probe through a call of a `fn` pointer, which has no tangent function to call (§14.2.3)".to_string();
                self.report(scope.values.file, Diagnostic::new("E0459", message, span, "a call through a `fn` pointer"));
                return None;
            }
            // every form the argument can hold has a rule: a type the rule does not cover is refused by the checker (`E0180`), a
            // `table_model` and a value the lowering reads are differentiated, and a closure whose `return` sits in a loop is
            // called as one, so its `return` leaves it from any loop
            Err(refused) => {
                self.internal_error(&format!("the differentiator has no rule for {} in the first argument of `ddx`", refused.form));
                return None;
            }
        };
        self.with_leaf_values(scope, derivative, span, origin)
    }

    /// Whether the expression `value` holds an assignment.
    fn assigns_a_local(&self, value: BodyExpressionId) -> bool {
        let mut inside = vec![value];
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(value, &mut inside);
        inside.into_iter().any(|expression| matches!(self.state.design.expression_node(expression).kind, BodyExpressionKind::Assign { .. }))
    }

    /// The variable of `ddx` and whether the probe names its branch the other way round: the potential of the
    /// probe's nodes, or the flow of the branch between them (the type checker accepted a probe call only). A
    /// branch the module gives no potential contribution is a leaf like any other (`flow_leaf_branch`), so a probe
    /// of the same flow contributes 1 and any other quantity is held constant (§14.2.3). `None` is a diagnostic.
    pub(in crate::elaboration) fn ddx_variable(&mut self, scope: &mut ElaboratorScope, probe: BodyExpressionId) -> Option<(Variable, bool)> {
        let nodes = self.probe_nodes(probe)?;
        self.ddx_variable_of(scope, probe, &nodes)
    }

    /// [`AnalogLowering::ddx_variable`] of the probe `probe` over the nodes `nodes`.
    pub(super) fn ddx_variable_of(&mut self, scope: &mut ElaboratorScope, probe: BodyExpressionId, nodes: &[BodyExpressionId]) -> Option<(Variable, bool)> {
        let node = self.state.design.expression_node(probe).clone();
        let BodyExpressionKind::Call { callee, .. } = &node.kind else { return None };
        let mut terminals = Vec::new();
        for operand in nodes {
            terminals.push(self.lower_terminal(scope, *operand)?);
        }
        let (plus, minus) = match terminals[..] {
            [plus] => (plus, Terminal::Ground),
            [plus, minus] => (plus, minus),
            _ => {
                self.refuse(scope.values.file, node.span, AnalogForm::ProbeOfMoreThanTwoNodes);
                return None;
            }
        };
        match self.quantity_role(*callee) {
            Some(ProbeRole::Flow) => {
                let (branch, reversed) = match self.potential_branch(scope, plus, minus) {
                    Some(found) => found,
                    None => self.flow_leaf_branch(scope, plus, minus),
                };
                Some((Variable::Flow { branch }, reversed))
            }
            _ => Some((Variable::Potential { plus, minus }, false)),
        }
    }

    /// Catches the metadata of the expressions a pass built straight in the IR (`Differentiation`)
    /// up with the builder: the type, the continuity and the origin of each, in id order, which
    /// `emit` keeps parallel to the builder's arena.
    pub(super) fn adopt_built_expressions(&mut self) {
        for index in self.state.values.expression_types.len()..self.state.builder.expression_count() {
            let id = piperine_ir::ExpressionId(index as u32);
            let (Some(kind), Some(ty), Some(origin)) = (self.state.builder.expression_kind(id).cloned(), self.state.builder.expression_type(id).cloned(), self.state.builder.expression_origin(id).cloned()) else { continue };
            let continuous = self.continuous_kind(&kind);
            self.state.values.expression_types.push(ty);
            self.state.values.expression_continuous.push(continuous);
            self.state.values.expression_origins.push(origin);
        }
    }
}
