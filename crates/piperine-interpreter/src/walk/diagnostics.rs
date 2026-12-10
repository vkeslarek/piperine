//! Faults: how a form is named in a fault, and where it stood.

use piperine_abi::device::Fault;
use piperine_ir::{ValueEnvironment, Expression, ExpressionId, IrOrigin};

use super::{WalkValue, InterpreterWalk};

impl<'a> InterpreterWalk<'a> {
    /// The `file:line:col` text of an origin.
    pub(super) fn origin(origin: &IrOrigin) -> String {
        format!("{}:{}:{}", origin.file, origin.line, origin.column)
    }

    /// A fault naming `what` and the origin of expression `id`.
    pub(super) fn fault(&self, id: ExpressionId, what: &str) -> Fault {
        Fault::new(Self::UNEXECUTED, format!("{what} (at {})", Self::origin(self.ir.expression_origin(id))))
    }

    /// The name of an expression form, for diagnostics.
    pub(super) fn form(expr: &Expression) -> String {
        match expr {
            // The forms msl-fixes added are named as the source spells them.
            Expression::Method { method, .. } => format!("method `{}`", method.name()),
            Expression::Environment(ValueEnvironment::Frequency) => "form `freq()`".to_string(),
            Expression::Environment(ValueEnvironment::Analysis(kind)) => format!("form `analysis({kind:?})`"),
            Expression::Fired(_) => "form `fired`".to_string(),
            Expression::Unwrap { message: Some(_), .. } => "form `expect`".to_string(),
            Expression::Unwrap { message: None, .. } => "form `unwrap`".to_string(),
            Expression::Same { .. } => "form `same`".to_string(),
            Expression::LevelCast { .. } => "form `cast`".to_string(),
            other => format!("form `{}`", Self::form_name(other)),
        }
    }

    /// The variant name of an expression form.
    pub(super) fn form_name(expr: &Expression) -> &'static str {
        match expr {
            Expression::Real(_) => "Real",
            Expression::Bool(_) => "Bool",
            Expression::Unit => "Unit",
            Expression::Local(_) => "Local",
            Expression::Param(_) => "Param",
            Expression::Unary { .. } => "Unary",
            Expression::Binary { .. } => "Binary",
            Expression::If { .. } => "If",
            Expression::Block { .. } => "Block",
            Expression::Call { .. } => "Call",
            Expression::Math { .. } => "Math",
            Expression::Closure { .. } => "Closure",
            Expression::Probe { .. } => "Probe",
            Expression::Environment(_) => "Env",
            Expression::Limit { .. } => "Limit",
            Expression::Stimulus { .. } => "Stim",
            Expression::Integer(_) => "Int",
            Expression::FloatBits(_) => "FloatBits",
            Expression::Wide(_) => "Wide",
            Expression::Cast { .. } => "Cast",
            Expression::Method { .. } => "Method",
            Expression::Carrier(_) => "Carrier",
            Expression::Flow { .. } => "Flow",
            Expression::Derivative(_) => "Derivative",
            Expression::Delay(_) => "Delay",
            Expression::Convolution(_) => "Convolution",
            Expression::Noise(_) => "Noise",
            Expression::SessionParameter { .. } => "SessionParameter",
            Expression::ParamPrevious(_) => "ParamPrevious",
            Expression::Previous(_) => "Previous",
            Expression::CarrierElement { .. } => "CarrierElement",
            Expression::ElementPrevious { .. } => "ElementPrevious",
            Expression::ElementChanged { .. } => "ElementChanged",
            Expression::Others(_) => "Others",
            Expression::Resolve { .. } => "Resolve",
            Expression::Fired(_) => "Fired",
            Expression::Unwrap { .. } => "Unwrap",
            Expression::Same { .. } => "Same",
            Expression::LevelCast { .. } => "LevelCast",
            Expression::Loop { .. } => "Loop",
            Expression::While { .. } => "While",
            Expression::ForRange { .. } => "ForRange",
            Expression::Break(_) => "Break",
            Expression::Continue => "Continue",
            Expression::Return(_) => "Return",
            Expression::FunctionRef(_) => "FunctionRef",
            Expression::CallValue { .. } => "CallValue",
            Expression::Tuple(_) => "Tuple",
            Expression::Array(_) => "Array",
            Expression::ArrayRepeat { .. } => "ArrayRepeat",
            Expression::StructOf { .. } => "StructOf",
            Expression::VariantOf { .. } => "VariantOf",
            Expression::Field { .. } => "Field",
            Expression::Index { .. } => "Index",
            Expression::Length(_) => "Length",
            Expression::IsVariant { .. } => "IsVariant",
            Expression::VariantField { .. } => "VariantField",
            Expression::OptionPack { .. } => "OptionPack",
            Expression::OptionPart { .. } => "OptionPart",
            Expression::Default(_) => "Default",
            Expression::Table { .. } => "Table",
            Expression::TableSlope { .. } => "TableSlope",
        }
    }

    /// The fault of a read of a cell the running function does not declare.
    pub(super) fn undeclared(&self, id: ExpressionId) -> Fault {
        let origin = Self::origin(self.ir.expression_origin(id));
        Fault::new(
            Self::UNDECLARED,
            format!("a value is taken from a cell the function does not read (a wrong dependency set, at {origin})"),
        )
    }

    /// The name of the kind of a value, for a fault.
    pub(super) fn kind(value: &WalkValue) -> &'static str {
        match value {
            WalkValue::Real(_) => "a real",
            WalkValue::Bool(_) => "a bool",
            WalkValue::Unit => "a unit",
            WalkValue::Unread => "a cell the function does not read",
            WalkValue::Closure(_) => "a closure (only `limit` calls one)",
        }
    }
}
