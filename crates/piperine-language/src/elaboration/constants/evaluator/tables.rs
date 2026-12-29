//! `table_model` in a const expression (§22.2.15): the control string and the table are checked as the lowering of a body checks
//! them (`E0703`, `E0704`), and the interpolant read at the folded `x` is the one `TableInterpolant` generated code reads, so an
//! `x` outside a table under extrapolation `E` is the panic `E0705` here too.

use piperine_ir::{IrReal, TypeConstant};
use piperine_numbers::interpolant::TableInterpolant;

use super::{Bindings, ConstEval, ConstFault};
use crate::elaboration::value::table_model::{ControlText, Samples};
use crate::pom::BodyExpressionId;

impl ConstEval<'_, '_> {
    /// `table_model(x, table, control)` at `expr`: the interpolant of the table under the control, read at the value of `x`.
    pub(super) fn table_model_value(&mut self, expr: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let [x, table, control] = args else {
            return Err(ConstFault::internal(expr, "a `table_model` called with other than three arguments reached lowering"));
        };
        let (_, text) = self.text_of_expression(*control, bindings)?;
        let parsed = ControlText(&text).parse().map_err(|why| ConstFault::Coded { expression: *control, code: "E0703", message: format!("the control string of `table_model` is not of the form of §22.2.15: {why}"), label: "the text parsed here" })?;
        let tree = self.tree(*table, bindings)?;
        let samples = Samples::of_tree(&tree).ok_or(ConstFault::internal(*table, "a `table_model` table that is not an array of `(f64, f64)` pairs known at elaboration reached lowering"))?;
        if let Some(why) = Samples(&samples).refusal(parsed.degree) {
            return Err(ConstFault::Coded { expression: *table, code: "E0704", message: format!("the table of `table_model` is refused: {why}"), label: "the text parsed here" });
        }
        let abscissa = match self.fold(*x, bindings)? {
            TypeConstant::Real(abscissa) => abscissa.get(),
            _ => return Err(ConstFault::mistyped(*x, "a form with no value where a value is needed")),
        };
        let value = TableInterpolant::new(&samples, &parsed.text()).value(abscissa).map_err(|outside| ConstFault::Panic { expression: expr, what: outside.message() })?;
        Ok(TypeConstant::Real(IrReal::new(value)))
    }
}
