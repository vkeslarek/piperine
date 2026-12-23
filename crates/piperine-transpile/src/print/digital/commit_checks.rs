//! The text of a fault that shows a value: the `where` of a signal refused at a commit or a definition (part II §5.1.11).
//! The guard itself is IR (`if !where { panic }`), printed as any code is; on a commit that passes it costs the
//! condition and one branch, and the text is built only on the fault.

use piperine_ir::{ExpressionId, ValueType};

use crate::TranspileError;
use crate::print::ExpressionPrinter;
use crate::print::expression::Precedence;

/// The text of a fault that shows the value refused, written through the printer of its function.
pub(crate) struct FaultText<'p, 'a> {
    /// The printer of the function that raises the fault.
    pub(crate) printer: &'p ExpressionPrinter<'a>,
}

impl FaultText<'_, '_> {
    /// The Rust of the message `text`, a `String`, followed by the value of `shown`: a `bool`, an integer or an `f64`.
    pub(crate) fn followed_by(&self, text: String, shown: ExpressionId) -> Result<String, TranspileError> {
        let value = self.printer.piece(shown)?.at(Precedence::Atom);
        let ty = self.printer.ir.expression_type(shown);
        let written = match ty {
            ValueType::Bool | ValueType::F64 => format!("{value}.to_string()"),
            ValueType::UnsignedInteger(n) | ValueType::Integer(n) if (1..=64).contains(n) => format!("{value}.get().to_string()"),
            ValueType::UnsignedInteger(_) | ValueType::Integer(_) => format!("{value}.to_decimal_string()"),
            _ => return Err(self.printer.unsupported(shown, "a fault that shows a value that is no `bool`, integer or `f64`")),
        };
        Ok(format!("{text} + &{written}"))
    }
}
