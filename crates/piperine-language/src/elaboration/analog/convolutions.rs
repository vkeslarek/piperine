//! `convolve(x, second_integral, steady, response, reltol, abstol)` (Part IV §14.14): one site per
//! call per frame, whose output is the private pin `convolution<k>.value`; every read of the call is
//! `Expr::Convolution(k)`, as a `delay`'s is `Expr::Delay(k)`.
//!
//! `x`, `steady` and the two closures are lowered *standalone*, as a delay's input is (§14 rule 9), their
//! parameters, `let`s and bindings locals of the site's own table, as a reaction's are; the backends call them with the lag and the frequency. What `steady` and the closures read besides
//! their own parameters and `let`s must be constant during an analysis (§14.14.1): judged on the
//! lowered forms of each frame, after the value inputs are substituted, else `E0458` at the call.
//! `reltol` and `abstol` are pins of the analysis, as a `delay`'s `max` is (§14.14.2): any expression the checker judged
//! constant during the analysis (row 19 of T1), lowered as `analysis_inputs.rs` reads one.

use std::collections::BTreeSet;

use super::analysis_inputs::VaryingInput;
use super::AnalogLowering;
use piperine_ir::{ConvolutionSite, Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::BodyExpressionId;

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
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.value_input = true;
        let input = self.values().lower_expression(&mut standalone, args.input)?;
        let steady = self.values().lower_expression(&mut standalone, args.steady)?;
        let relative_tolerance = self.analysis_input(&mut standalone, args.relative_tolerance, VaryingInput::CONVOLVE_RELTOL)?;
        let absolute_tolerance = self.analysis_input(&mut standalone, args.absolute_tolerance, VaryingInput::CONVOLVE_ABSTOL)?;
        // the closures are lowered in the same standalone scope: what the input, the `steady` and the closures bind is kept
        // with the site in one table, wherever the call is read (a `ddx`, a delay's input), and a `Local` indexes it
        let second_integral = self.values().lower_expression(&mut standalone, args.second_integral)?;
        let response = self.values().lower_expression(&mut standalone, args.response)?;
        scope.adopt_standalone(&mut standalone);
        let locals = std::mem::take(&mut standalone.values.locals);
        for (argument, lowered, input) in [
            (args.steady, steady, VaryingInput::CONVOLVE_STEADY),
            (args.second_integral, second_integral, VaryingInput::CONVOLVE_SECOND_INTEGRAL),
            (args.response, response, VaryingInput::CONVOLVE_RESPONSE),
        ] {
            if !self.constant_but_its_own(lowered) {
                self.refuse_varying(scope, argument, input);
                return None;
            }
        }
        let site = self.state.digital.structure.convolutions.len() as u32;
        let name = format!("convolution{site}");
        self.state.digital.structure.convolutions.push(ConvolutionSite { name, input, second_integral, steady, response, relative_tolerance, absolute_tolerance, locals, origin: origin.clone() });
        self.state.structure.frames[scope.values.frame].convolutions.insert(call, site);
        Some(self.emit(Expression::Convolution(site), ValueType::F64, origin))
    }

    /// Every expression and statement `expr` reaches through operands and the statements of its blocks and loops.
    pub(super) fn reached(&self, expr: LoweredExpr) -> (Vec<LoweredExpr>, Vec<piperine_ir::StatementId>) {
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
