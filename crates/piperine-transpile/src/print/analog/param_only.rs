//! [`ParamOnlyLets`]: the top-level `let`s of the `terms` slice whose value reads params and constants alone. Such a
//! value is the same at every evaluation of a load and has no derivative, so `terms` computes it once in `f64`, before
//! the first call of `terms_block`, and hands it to the block as a read of type `R` made as a param is
//! (`RealDual::constant`). The generic block holds no arithmetic of it (design §12.3 of `front-end-scaling`). The
//! value is the value part the dual number computed: the same operations in the same order.

use std::collections::BTreeSet;

use piperine_ir::{BinaryOp, Expression, ExpressionId, Statement, StatementId, ValueMethod, ValueType};
use piperine_plan::PlanMode;

use crate::TranspileError;
use crate::print::ExpressionPrinter;

use super::{AnalogPrinter, Slice};

/// The param-only `let`s of a `terms` slice, in source order.
#[derive(Debug, Default)]
pub struct ParamOnlyLets {
    /// The `let` statements, in source order.
    pub statements: Vec<StatementId>,
    /// The locals they bind, in the same order.
    pub locals: Vec<u32>,
}

impl ParamOnlyLets {
    /// Whether the slice's statement `id` is one of these `let`s.
    pub fn holds(&self, id: StatementId) -> bool {
        self.statements.contains(&id)
    }
}

impl<'a> AnalogPrinter<'a> {
    /// The top-level `let`s of `slice` that bind an immutable real whose value reads params, constants and earlier
    /// such `let`s alone, through forms that cannot fault.
    pub fn param_only_lets(&self, slice: &Slice) -> ParamOnlyLets {
        let mut lets = ParamOnlyLets::default();
        let mut bound: BTreeSet<u32> = BTreeSet::new();
        for id in &slice.statements {
            let Statement::Let { local, initial_value } = self.ir.statement(*id) else { continue };
            let Some(declared) = self.body.locals().get(*local as usize) else { continue };
            if declared.mutable || declared.value_type != ValueType::F64 || !self.reads_params_alone(*initial_value, &bound) {
                continue;
            }
            bound.insert(*local);
            lets.statements.push(*id);
            lets.locals.push(*local);
        }
        lets
    }

    /// The `terms` slice without the param-only `let`s, with the reads its other statements use.
    pub fn without_param_only(&self, slice: &Slice, lets: &ParamOnlyLets) -> Slice {
        let statements: Vec<StatementId> = slice.statements.iter().copied().filter(|id| !lets.holds(*id)).collect();
        let (mut locals, mut sources) = (BTreeSet::new(), BTreeSet::new());
        for id in &statements {
            for operand in self.ir.statement(*id).operands() {
                self.reads(operand, PlanMode::Terms, &mut locals, &mut sources);
            }
        }
        Slice { statements, sources }
    }

    /// The lines of `terms` that compute the param-only `let`s in `f64`, over the decoded reads.
    pub fn param_only_lines(&self, lets: &ParamOnlyLets) -> Result<Vec<String>, TranspileError> {
        let plain = ExpressionPrinter::of_digital(self.ir, self.body);
        lets.statements.iter().map(|id| plain.statement(*id)).collect()
    }

    /// The names of the locals of the param-only `let`s, as the block reads them.
    pub fn param_only_names(&self, lets: &ParamOnlyLets) -> Vec<String> {
        lets.locals.iter().map(|local| self.values.local(*local).map_or_else(String::new, str::to_string)).collect()
    }

    /// Whether `e` reads params, constants and the locals of `bound` alone, through forms that cannot fault. A form
    /// not named here is taken to read something else.
    fn reads_params_alone(&self, e: ExpressionId, bound: &BTreeSet<u32>) -> bool {
        let own = match self.ir.expression(e) {
            Expression::Real(_) | Expression::Bool(_) | Expression::Integer(_) => true,
            Expression::Param(p) => self.body.params().get(*p as usize).is_some_and(|param| Self::is_scalar(&param.value_type)),
            Expression::Local(local) => bound.contains(local),
            Expression::Unary { .. } | Expression::If { .. } | Expression::Math { .. } => true,
            Expression::Cast { .. } => *self.ir.expression_type(e) == ValueType::F64,
            Expression::Binary { operator, left, .. } => !matches!(operator, BinaryOp::Div | BinaryOp::Rem | BinaryOp::Shl | BinaryOp::Shr) || *self.ir.expression_type(*left) == ValueType::F64,
            Expression::Method { method, .. } => Self::method_cannot_fault(*method),
            _ => false,
        };
        own && self.ir.expression(e).operands().into_iter().all(|operand| self.reads_params_alone(operand, bound))
    }

    /// Whether a param of type `ty` is read as a plain value: a real, an integer of 64 bits or fewer, a `bool`.
    fn is_scalar(ty: &ValueType) -> bool {
        matches!(ty, ValueType::F64 | ValueType::Bool) || matches!(ty, ValueType::Integer(n) | ValueType::UnsignedInteger(n) if (1..=64).contains(n))
    }

    /// Whether a method raises no fault for any receiver; `clamp`, `rem_euclid`, `pow` and an integer's `abs` can.
    fn method_cannot_fault(method: ValueMethod) -> bool {
        matches!(
            method,
            ValueMethod::Min | ValueMethod::Max | ValueMethod::Floor | ValueMethod::Ceil | ValueMethod::Round | ValueMethod::Trunc | ValueMethod::Fract | ValueMethod::Signum | ValueMethod::Sin | ValueMethod::Cos | ValueMethod::Tan | ValueMethod::Asin | ValueMethod::Acos | ValueMethod::Atan | ValueMethod::Sinh | ValueMethod::Cosh | ValueMethod::Tanh | ValueMethod::Powf | ValueMethod::Powi | ValueMethod::Hypot | ValueMethod::AbsDiff | ValueMethod::WrappingAdd | ValueMethod::WrappingSub | ValueMethod::WrappingMul | ValueMethod::LeadingZeros | ValueMethod::TrailingZeros | ValueMethod::CountOnes | ValueMethod::RotateLeft | ValueMethod::RotateRight | ValueMethod::Copysign | ValueMethod::MulAdd | ValueMethod::ToDegrees | ValueMethod::ToRadians | ValueMethod::Cbrt | ValueMethod::ExpM1 | ValueMethod::Ln1p
        )
    }
}
