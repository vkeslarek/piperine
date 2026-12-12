//! `convolve(x, second_integral, steady, response, reltol, abstol)` (Part IV §14.14): one site per
//! call per frame, whose output is the private pin `convolution<k>.value`; every read of the call is
//! `Expr::Convolution(k)`, as a `delay`'s is `Expr::Delay(k)`.
//!
//! `x` and `steady` are lowered *standalone*, as a delay's input is (§14 rule 9). The two closures
//! are lowered standalone too, their parameters and `let`s locals of the site's own table, as a
//! reaction's are; the backends call them with the lag and the frequency. What `steady` and the closures read besides
//! their own parameters and `let`s must be constant during an analysis (§14.14.1): judged on the
//! lowered forms of each frame, after the value inputs are substituted, else `E0458` at the call.
//! `reltol` and `abstol` are discrete pins on the parameter cone, as a `delay`'s `max` is (§14.14.2).

use std::collections::BTreeSet;

use super::AnalogLowering;
use piperine_ir::{ConvolutionSite, Expression, ExpressionId as LoweredExpr, IrOrigin, Statement, ValueEnvironment, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::Diagnostic;
use crate::pom::BodyExpressionId;
use crate::refusal::forms::AnalogForm;

/// The arguments of one `convolve` call, in the order of its ports; `None` for an optional one left out.
pub(super) struct ConvolveArguments {
    /// The convolved quantity.
    input: BodyExpressionId,
    /// The kernel's second integral, a function of the lag.
    second_integral: BodyExpressionId,
    /// The kernel's integral.
    steady: BodyExpressionId,
    /// The kernel's frequency response, a function of the frequency.
    response: BodyExpressionId,
    /// The relative compaction tolerance.
    relative_tolerance: Option<BodyExpressionId>,
    /// The absolute compaction tolerance.
    absolute_tolerance: Option<BodyExpressionId>,
}

impl ConvolveArguments {
    /// The arguments of a call from the checker's slots (an optional port left out is `None`); `None` when a
    /// required one is missing, which the checker has reported.
    pub(super) fn of(slots: &[Option<BodyExpressionId>]) -> Option<ConvolveArguments> {
        let slot = |k: usize| slots.get(k).copied().flatten();
        Some(ConvolveArguments {
            input: slot(0)?,
            second_integral: slot(1)?,
            steady: slot(2)?,
            response: slot(3)?,
            relative_tolerance: slot(4),
            absolute_tolerance: slot(5),
        })
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// A `convolve` call read as a value: `Expr::Convolution(k)`. The site is made the first time the
    /// call is read in the frame; `None` after a diagnostic.
    pub(super) fn lower_convolve(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &ConvolveArguments, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.structure.frames[scope.values.frame].convolutions.get(&call).copied() {
            return Some(self.emit(Expression::Convolution(site), ValueType::F64, origin));
        }
        let span = self.state.design.expression_node(call).span;
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.value_input = true;
        let input = self.values().lower_expression(&mut standalone, args.input)?;
        let steady = self.values().lower_expression(&mut standalone, args.steady)?;
        let relative_tolerance = self.digital().optional_constant(&mut standalone, args.relative_tolerance, "a `convolve` reltol")?;
        let absolute_tolerance = self.digital().optional_constant(&mut standalone, args.absolute_tolerance, "a `convolve` abstol")?;
        scope.adopt_standalone(&mut standalone);
        if !standalone.values.locals.is_empty() {
            self.refuse(scope.values.file, span, AnalogForm::ClosureOrOptionBindingInsideConvolveInput);
            return None;
        }
        // the closures bind locals of their own, kept with the site: lowered standalone wherever the call is read
        // (a `ddx`, a delay's input), their parameters index the site's table
        let mut closures = Self::standalone_scope(scope);
        let second_integral = self.values().lower_expression(&mut closures, args.second_integral)?;
        let response = self.values().lower_expression(&mut closures, args.response)?;
        scope.adopt_standalone(&mut closures);
        let locals = std::mem::take(&mut closures.values.locals);
        for (argument, lowered, what, writing) in [
            (args.steady, steady, "`steady`", "params and constants"),
            (args.second_integral, second_integral, "`second_integral`", "its own argument, params and constants"),
            (args.response, response, "`response`", "its own argument, params and constants"),
        ] {
            if !self.constant_but_its_own(lowered) {
                let module = self.state.design.declaration_data(self.state.structure.frames[scope.values.frame].module).name.as_ref().map_or_else(String::new, |n| n.text.clone());
                let message = format!("the {what} of `convolve` in module `{module}` reads what is not constant during an analysis (§14.14.1): write it over {writing}");
                let at = self.state.design.expression_node(argument).span;
                self.report(scope.values.file, Diagnostic::new("E0458", message, at, "reads what varies during an analysis"));
                return None;
            }
        }
        let site = self.state.digital.structure.convolutions.len() as u32;
        let name = format!("convolution{site}");
        self.state.digital.structure.convolutions.push(ConvolutionSite { name, input, second_integral, steady, response, relative_tolerance, absolute_tolerance, locals, origin: origin.clone() });
        self.state.structure.frames[scope.values.frame].convolutions.insert(call, site);
        Some(self.emit(Expression::Convolution(site), ValueType::F64, origin))
    }

    /// Whether the lowered `expr` is constant during an analysis (§14.4.1) but for the locals it binds itself: a
    /// closure's parameters, the `let`s and loop variables inside it. A local bound outside would be a capture of
    /// the code around the call, which may vary.
    fn constant_but_its_own(&self, expr: LoweredExpr) -> bool {
        let (expressions, statements) = self.reached(expr);
        let mut own = BTreeSet::new();
        for e in &expressions {
            match self.state.builder.expression_kind(*e) {
                Some(Expression::Closure { params, .. }) => own.extend(params.iter().copied()),
                Some(Expression::ForRange { local, .. }) => {
                    own.insert(*local);
                }
                _ => {}
            }
        }
        for s in &statements {
            if let Some(Statement::Let { local, .. }) = self.state.builder.statement_kind(*s) {
                own.insert(*local);
            }
        }
        expressions.iter().all(|e| match self.state.builder.expression_kind(*e) {
            Some(Expression::Local(local)) => own.contains(local),
            Some(Expression::Environment(ValueEnvironment::Temperature | ValueEnvironment::TemperatureGiven | ValueEnvironment::Analysis(_))) => true,
            Some(
                Expression::Probe { .. }
                | Expression::Flow { .. }
                | Expression::Environment(_)
                | Expression::Carrier(_)
                | Expression::Previous(_)
                | Expression::Fired(_)
                | Expression::Derivative(_)
                | Expression::Delay(_)
                | Expression::Convolution(_)
                | Expression::LastAccepted(_)
                | Expression::Noise(_)
                | Expression::Stimulus { .. }
                | Expression::Limit { .. },
            ) => false,
            Some(_) => true,
            None => false,
        })
    }

    /// Whether the lowered `expr` reads no local: it means the same where the code holds no locals.
    pub(in crate::elaboration) fn reads_no_local(&self, expr: LoweredExpr) -> bool {
        let (expressions, statements) = self.reached(expr);
        statements.is_empty() && expressions.iter().all(|e| !matches!(self.state.builder.expression_kind(*e), Some(Expression::Local(_))))
    }

    /// Every expression and statement `expr` reaches through operands and the statements of its blocks and loops.
    fn reached(&self, expr: LoweredExpr) -> (Vec<LoweredExpr>, Vec<piperine_ir::StatementId>) {
        let (mut expressions, mut statements) = (Vec::new(), Vec::new());
        let mut open = vec![expr];
        let mut seen = BTreeSet::new();
        while let Some(e) = open.pop() {
            if !seen.insert(e) {
                continue;
            }
            expressions.push(e);
            let Some(kind) = self.state.builder.expression_kind(e) else { continue };
            open.extend(kind.operands());
            for s in kind.statements() {
                statements.push(*s);
                if let Some(statement) = self.state.builder.statement_kind(*s) {
                    open.extend(statement.operands());
                }
            }
        }
        (expressions, statements)
    }
}
