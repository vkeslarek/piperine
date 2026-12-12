//! `delay(x, td, max)` (Part IV §14.6, design mechanism 2): one site per
//! call per frame, whose output is the private pin `delay<k>.value`; every read of the call is
//! `Expr::Delay(k)`, so `0.5 * delay(v(src), 1u)` needs no rule of its own.
//!
//! `x`, `td` and `max` are lowered *standalone*, as a derivative state is (§14 rule 9): a core
//! module's inputs are evaluated at every accepted solution whatever control flow surrounds the
//! call. Without `max`, `td` must be constant during an analysis (`E0452`, §14.6.2), judged on the
//! lowered `td` of each frame, after the value inputs are substituted; with `max`, `td` is free.
//! A `max` is a discrete pin written on the parameter cone: one that reads anything else is
//! `P0001` naming it (D6).

use super::AnalogLowering;
use piperine_ir::{DelaySite, ValueEnvironment, Expression, ExpressionId as LoweredExpr, IrOrigin, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::AnalogForm;
use crate::msl::Diagnostic;
use crate::pom::BodyExpressionId;

impl AnalogLowering<'_, '_, '_> {
    /// A `delay` call read as a value: `Expr::Delay(k)`. The site is made the first time the call
    /// is read in the frame; `None` after a diagnostic.
    pub(super) fn lower_delay(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(site) = self.state.structure.frames[scope.values.frame].delays.get(&call).copied() {
            return Some(self.emit(Expression::Delay(site), ValueType::F64, origin));
        }
        let span = self.state.design.expression_node(call).span;
        let [input, time, rest @ ..] = args else { return None };
        let mut standalone = Self::standalone_scope(scope);
        standalone.analog.at_solution = true;
        standalone.analog.value_input = true;
        let input = self.values().lower_expression(&mut standalone, *input)?;
        let time_span = self.state.design.expression_node(*time).span;
        let time = self.values().lower_expression(&mut standalone, *time)?;
        let maximum = self.digital().optional_constant(&mut standalone, rest.first().copied(), "a `delay` max")?;
        scope.adopt_standalone(&mut standalone);
        if !standalone.values.locals.is_empty() {
            self.refuse(scope.values.file, span, AnalogForm::ClosureOrOptionBindingInsideDelayInput);
            return None;
        }
        if maximum.is_none() && !self.constant_during_an_analysis(time) {
            let module = self.state.design.declaration_data(self.state.structure.frames[scope.values.frame].module).name.as_ref().map_or_else(String::new, |n| n.text.clone());
            let message = format!("`delay` in module `{module}` has no `max` and its `td` is not constant during an analysis (§14.6.2): give it a `max`, or write `td` over params and constants");
            self.report(scope.values.file, Diagnostic::new("E0452", message, time_span, "a `td` that varies, with no `max`"));
            return None;
        }
        let site = self.state.digital.structure.delays.len() as u32;
        self.state.digital.structure.delays.push(DelaySite { name: format!("delay{site}"), input, time, maximum, origin: origin.clone() });
        self.state.structure.frames[scope.values.frame].delays.insert(call, site);
        Some(self.emit(Expression::Delay(site), ValueType::F64, origin))
    }

    /// Whether the lowered expression `expr` is constant during an analysis (§14.4.1): it reads
    /// only literals, params, the temperature (and whether the run set it), the kind of analysis and session parameters.
    pub(super) fn constant_during_an_analysis(&self, expr: LoweredExpr) -> bool {
        let mut open = vec![expr];
        let mut seen = std::collections::HashSet::new();
        while let Some(e) = open.pop() {
            if !seen.insert(e) {
                continue;
            }
            let Some(kind) = self.state.builder.expression_kind(e) else { return false };
            match kind {
                Expression::Real(_) | Expression::Bool(_) | Expression::Integer(_) | Expression::Unit | Expression::Param(_) | Expression::SessionParameter { .. } | Expression::Environment(ValueEnvironment::Temperature | ValueEnvironment::TemperatureGiven | ValueEnvironment::Analysis(_)) => {}
                Expression::Probe { .. } | Expression::Flow { .. } | Expression::Environment(_) | Expression::Carrier(_) | Expression::Previous(_) | Expression::Fired(_) | Expression::Derivative(_) | Expression::Delay(_) | Expression::LastAccepted(_) | Expression::Noise(_) | Expression::Stimulus { .. } | Expression::Limit { .. } | Expression::Local(_) => return false,
                _ => {}
            }
            open.extend(kind.operands());
        }
        true
    }
}
