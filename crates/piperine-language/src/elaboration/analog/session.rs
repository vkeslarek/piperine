//! `simparam(name)` (Part IV §14.4, design mechanism 5): the session
//! parameter `name`, an `Option<f64>` constant during an analysis: `Some` of what the run gave it,
//! else `None` (user decision 2026-11-23: no default argument, no `E0456`; a model writes
//! `simparam("x").unwrap_or(1.0)`). It lowers to `Expr::SessionParameter`, one `SessionParameter`
//! per name per body, wherever a run-time value is read, definitions and selectors included
//! (§14.4.1). `name` is a literal found after inlining; anything else is `P0001` naming it.
//! The `Option` is built from its two reads, whether the run gave the parameter and its value. `temperature()` is the same
//! kind of read over two environment cells (`lower_temperature`).

use super::AnalogLowering;
use piperine_ir::{ValueEnvironment, Expression, ExpressionId as LoweredExpr, IrOrigin, PresencePart, SessionParameter, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::ValueForm;
use crate::pom::BodyExpressionId;

impl AnalogLowering<'_, '_, '_> {
    /// A `simparam` call read as a value: the `Option<f64>` (`ty`) of the session parameter's two reads; `None` after a diagnostic.
    pub(super) fn lower_simparam(&mut self, scope: &mut ElaboratorScope, args: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let [name] = args else { return None };
        let span = self.state.design.expression_node(*name).span;
        let Some(text) = self.digital().text_of(scope, *name) else {
            self.refuse(scope.values.file, span, ValueForm::SimparamNameThatIsNotTextLiteral);
            return None;
        };
        let parameter = match self.state.digital.structure.session_parameters.iter().position(|p| p.name == text) {
            Some(at) => at,
            None => {
                self.state.digital.structure.session_parameters.push(SessionParameter { name: text, origin: origin.clone() });
                self.state.digital.structure.session_parameters.len() - 1
            }
        } as u32;
        let present = self.emit(Expression::SessionParameter { parameter, part: PresencePart::Present }, ValueType::Bool, origin.clone());
        let value = self.emit(Expression::SessionParameter { parameter, part: PresencePart::Value }, ValueType::F64, origin.clone());
        self.values().option_when(&ty, present, value, origin)
    }

    /// `temperature()` read as a value: the `Option<f64>` (`ty`) of the run's temperature, `Some(kelvin)` when the run set it
    /// (`temp`) and `None` otherwise (§8.5.2), built from the two environment reads. `None` after a diagnostic.
    pub(super) fn lower_temperature(&mut self, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let present = self.emit(Expression::Environment(ValueEnvironment::TemperatureGiven), ValueType::Bool, origin.clone());
        let value = self.emit(Expression::Environment(ValueEnvironment::Temperature), ValueType::F64, origin.clone());
        self.values().option_when(&ty, present, value, origin)
    }
}
