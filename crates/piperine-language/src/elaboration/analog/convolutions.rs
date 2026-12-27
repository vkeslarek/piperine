//! `convolve(a, second_integral, steady, response, reltol, abstol, b)` (Part IV §14.14): one site per
//! call and branch, as a `delay` is, whose output is the private pin `convolution<k>.value`; every read of the call is
//! `Expression::History`, as a `delay`'s is.
//!
//! The potential of the branch is computed at the top of the block (`histories.rs`), `steady` and the two closures are lowered where
//! the call stands, as a delay's `td` is (§14 rule 9), their
//! parameters, `let`s and bindings locals of the body; the backends call the closures with the lag and the frequency. What `steady` and the closures read besides
//! their own parameters and `let`s must be constant during an analysis (§14.14.1), and `reltol` and `abstol` are pins of the
//! analysis, as a `delay`'s `max` is (§14.14.2): the checker judges all five as row 5 of T1 by their content stage, through a
//! value input at the caller's argument (`types/stage/input_positions.rs`), so what it let stand is lowered here.

use super::AnalogLowering;
use super::histories::HistoryBranch;
use super::site_shadow::MarkedSite;
use crate::elaboration::value::optional_inputs::OptionalInputRead;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, HistoryOperator, HistoryRole, HistorySite, IrOrigin, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::BodyExpressionId;

/// The arguments of one `convolve` call besides its carriers, in the order of its parameters; `None` for an optional one left out.
pub(super) struct ConvolveArguments {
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
    /// The arguments of a call from the checker's slots (an optional parameter left out is `None`); `None` when a
    /// required one is missing, which the checker has reported.
    pub(super) fn of(slots: &[Option<BodyExpressionId>]) -> Option<ConvolveArguments> {
        let slot = |k: usize| slots.get(k).copied().flatten();
        Some(ConvolveArguments {
            second_integral: slot(1)?,
            steady: slot(2)?,
            response: slot(3)?,
            relative_tolerance: slot(4),
            absolute_tolerance: slot(5),
        })
    }
}

/// The lowered inputs of one `convolve` call.
struct ConvolutionInputs {
    /// The convolved quantity.
    input: LoweredExpr,
    /// The kernel's integral.
    steady: LoweredExpr,
    /// The kernel's second integral, a closure.
    second_integral: LoweredExpr,
    /// The kernel's frequency response, a closure.
    response: LoweredExpr,
    /// The relative compaction tolerance, where one is given.
    relative: Option<LoweredExpr>,
    /// The absolute compaction tolerance, where one is given.
    absolute: Option<LoweredExpr>,
}

impl ConvolutionInputs {
    /// The inputs in the order the mark of the call holds them (`MarkedSite::Convolution`).
    fn in_order(&self) -> Vec<LoweredExpr> {
        [self.input, self.steady, self.second_integral, self.response].into_iter().chain(self.relative).chain(self.absolute).collect()
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// A `convolve` call over the branch `branch` read as a value: `Expression::History`. The site is made the first time the
    /// call is read in the frame; `None` after a diagnostic.
    pub(super) fn lower_convolve(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, branch: HistoryBranch, args: &ConvolveArguments, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.structure.frames[scope.values.frame].convolutions.get(&(call, branch)).copied() {
            self.note_site_read(scope, HistoryOperator::Convolution, site);
            return Some(self.emit(Expression::History(HistoryOperator::Convolution.site(site)), ValueType::F64, origin));
        }
        let inputs = self.lower_site_inputs(scope, |this, scope| {
            let input = this.carrier_potential(scope, call, branch, origin.clone())?;
            let steady = this.lower_site_value(scope, args.steady)?;
            let relative = this.values().optional_input(scope, args.relative_tolerance, OptionalInputRead::Expression)?;
            let absolute = this.values().optional_input(scope, args.absolute_tolerance, OptionalInputRead::Expression)?;
            let second_integral = this.values().lower_expression(scope, args.second_integral)?;
            let response = this.values().lower_expression(scope, args.response)?;
            Some(ConvolutionInputs { input, steady, second_integral, response, relative, absolute })
        })?;
        let given = HistorySite::new(HistoryOperator::Convolution, "", inputs.input, origin.clone())
            .with(HistoryRole::SecondIntegral, inputs.second_integral)
            .with(HistoryRole::Steady, inputs.steady)
            .with(HistoryRole::Response, inputs.response)
            .with(HistoryRole::RelativeTolerance, inputs.relative)
            .with(HistoryRole::AbsoluteTolerance, inputs.absolute);
        let id = self.add_history_site(given);
        let site = id.index;
        self.note_site_read(scope, HistoryOperator::Convolution, site);
        if !self.is_written_in_a_function(call) {
            self.state.structure.frames[scope.values.frame].convolutions.insert((call, branch), site);
        }
        Some(self.site_call(scope, (call, MarkedSite::Convolution(site)), inputs.in_order(), Expression::History(id), origin))
    }
}
