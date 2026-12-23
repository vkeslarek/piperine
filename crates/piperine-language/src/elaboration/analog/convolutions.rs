//! `convolve(a, second_integral, steady, response, reltol, abstol, b)` (Part IV §14.14): one site per
//! call and branch, as a `delay` is, whose output is the private pin `convolution<k>.value`; every read of the call is
//! `Expr::Convolution(k)`, as a `delay`'s is `Expr::Delay(k)`.
//!
//! The potential of the branch, `steady` and the two closures are lowered *standalone*, as a delay's input is (§14 rule 9), their
//! parameters, `let`s and bindings locals of the site's own table, as a reaction's are; the backends call them with the lag and the frequency. What `steady` and the closures read besides
//! their own parameters and `let`s must be constant during an analysis (§14.14.1), and `reltol` and `abstol` are pins of the
//! analysis, as a `delay`'s `max` is (§14.14.2): the checker judges all five as row 19 of T1 by their content stage, through a
//! value input at the caller's argument (`types/stage/input_positions.rs`), so what it let stand is lowered here.

use std::collections::BTreeSet;

use super::AnalogLowering;
use super::histories::HistoryBranch;
use crate::elaboration::value::optional_inputs::OptionalInputRead;
use piperine_ir::{ConvolutionSite, Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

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

impl AnalogLowering<'_, '_, '_> {
    /// A `convolve` call over the branch `branch` read as a value: `Expr::Convolution(k)`. The site is made the first time the
    /// call is read in the frame; `None` after a diagnostic.
    pub(super) fn lower_convolve(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, branch: HistoryBranch, args: &ConvolveArguments, origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.structure.frames[scope.values.frame].convolutions.get(&(call, branch)).copied() {
            return Some(self.emit(Expression::Convolution(site), ValueType::F64, origin));
        }
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.value_input = true;
        let input = self.carrier_potential(&mut standalone, call, branch, origin.clone())?;
        let steady = self.values().lower_expression(&mut standalone, args.steady)?;
        let relative_tolerance = self.values().optional_input(&mut standalone, args.relative_tolerance, OptionalInputRead::Expression)?;
        let absolute_tolerance = self.values().optional_input(&mut standalone, args.absolute_tolerance, OptionalInputRead::Expression)?;
        // the closures are lowered in the same standalone scope: what the input, the `steady` and the closures bind is kept
        // with the site in one table, wherever the call is read (a `ddx`, a delay's input), and a `Local` indexes it
        let second_integral = self.values().lower_expression(&mut standalone, args.second_integral)?;
        let response = self.values().lower_expression(&mut standalone, args.response)?;
        scope.adopt_standalone(&mut standalone);
        let locals = std::mem::take(&mut standalone.values.locals);
        let site = self.state.digital.structure.convolutions.len() as u32;
        let name = format!("convolution{site}");
        self.state.digital.structure.convolutions.push(ConvolutionSite { name, input, second_integral, steady, response, relative_tolerance, absolute_tolerance, locals, origin: origin.clone() });
        if !self.is_written_in_a_function(call) {
            self.state.structure.frames[scope.values.frame].convolutions.insert((call, branch), site);
        }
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
