//! `delay(x, td, max)` (Part IV §14.6, design mechanism 2): one site per
//! call per frame, whose output is the private pin `delay<k>.value`; every read of the call is
//! `Expr::Delay(k)`, so `0.5 * delay(v(src), 1u)` needs no rule of its own.
//!
//! `x`, `td` and `max` are lowered *standalone*, as a derivative state is (§14 rule 9): a core
//! module's inputs are evaluated at every accepted solution whatever control flow surrounds the
//! call. Without `max`, `td` must be constant during an analysis (`E0452`, §14.6.2), which the checker judges as row 15 of
//! T1 (`types/stage/rows/delay_row.rs`), and this lowering judges once a value input is substituted; with `max`, `td` is free.
//! A `max` is fixed once per analysis too (row 15): any expression the checker let through is lowered, and one that a value
//! input makes vary is `E0452` (`analysis_inputs.rs`).

use super::analysis_inputs::VaryingInput;
use super::AnalogLowering;
use piperine_ir::{DelaySite, Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::BodyExpressionId;

impl AnalogLowering<'_, '_, '_> {
    /// A `delay` call read as a value: `Expr::Delay(k)`. The site is made the first time the call
    /// is read in the frame; `None` after a diagnostic.
    pub(super) fn lower_delay(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.structure.frames[scope.values.frame].delays.get(&call).copied() {
            return Some(self.emit(Expression::Delay(site), ValueType::F64, origin));
        }
        let [input, time, rest @ ..] = args else { return None };
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.value_input = true;
        let input = self.values().lower_expression(&mut standalone, *input)?;
        let time = self.values().lower_expression(&mut standalone, *time)?;
        let maximum = self.analysis_input(&mut standalone, rest.first().copied(), VaryingInput::DELAY_MAX)?;
        if maximum.is_none() && !self.constant_but_its_own(time) {
            self.refuse_varying(scope, args[1], VaryingInput::DELAY_TD);
            return None;
        }
        scope.adopt_standalone(&mut standalone);
        // what the three bind is kept with the site: a `Local` read in them indexes its table
        let locals = std::mem::take(&mut standalone.values.locals);
        let site = self.state.digital.structure.delays.len() as u32;
        self.state.digital.structure.delays.push(DelaySite { name: format!("delay{site}"), input, time, maximum, locals, origin: origin.clone() });
        self.state.structure.frames[scope.values.frame].delays.insert(call, site);
        Some(self.emit(Expression::Delay(site), ValueType::F64, origin))
    }
}
