//! [`MethodFacts`]: what the IR says of each value method, one row per method: its name, what it takes, what it gives and
//! whether it can fault. Its derivative stays with the tangent pass.

use super::ValueMethod;

/// The types a method asks of its receiver and arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MethodOperands {
    /// A number, and arguments of its type.
    Numbers,
    /// A float; the method takes no argument.
    Float,
    /// A float, and arguments of its type.
    Floats,
    /// A float, and `i32` arguments.
    FloatToInteger,
    /// A float or a signed integer.
    Sign,
    /// A signed integer.
    Signed,
    /// An integer; the method takes no argument.
    Integer,
    /// An integer, and arguments of its type.
    Integers,
    /// An integer, and `u32` arguments.
    IntegerByCount,
}

/// The type a method gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MethodResult {
    /// The receiver's type.
    Receiver,
    /// A `u32`.
    Count,
    /// The unsigned integer of a signed receiver's width, else the receiver's type.
    Distance,
    /// A `bool`.
    Test,
}

/// The row of one value method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MethodFacts {
    /// The MSL name: `sin` for `x.sin()`, `abs` for an integer's `x.abs()`.
    pub(crate) name: &'static str,
    /// The number of arguments besides the receiver.
    pub(crate) arity: usize,
    /// The types of the receiver and arguments.
    pub(crate) operands: MethodOperands,
    /// The type of the value.
    pub(crate) result: MethodResult,
    /// Whether a run of it can fault for some receiver: a real's method, or an integer's that wraps or saturates, cannot.
    pub(crate) can_fault: bool,
    /// Whether the printed IR writes it as a call of its name, `exp(x)`, and not as a method, `x.sin()`.
    pub(crate) called: bool,
}

impl MethodFacts {
    /// A method that cannot fault and gives a value of the receiver's type.
    const fn total(name: &'static str, arity: usize, operands: MethodOperands) -> MethodFacts {
        MethodFacts { name, arity, operands, result: MethodResult::Receiver, can_fault: false, called: false }
    }

    /// The same method, printed as a call of its name.
    const fn as_a_call(self) -> MethodFacts {
        MethodFacts { called: true, ..self }
    }

    /// The same method, one that can fault.
    const fn faulting(self) -> MethodFacts {
        MethodFacts { can_fault: true, ..self }
    }

    /// The same method, giving `result`.
    const fn giving(self, result: MethodResult) -> MethodFacts {
        MethodFacts { result, ..self }
    }
}

impl ValueMethod {
    /// The row of the method. `clamp` (crossed bounds), `rem_euclid` and `div_euclid` (by zero), `pow` and an integer's
    /// `abs` can fault.
    pub(crate) const fn facts(self) -> MethodFacts {
        use MethodOperands::{Float, FloatToInteger, Floats, Integer, IntegerByCount, Integers, Numbers, Sign, Signed};
        use MethodResult::{Count, Distance, Test};
        use MethodFacts as Row;
        match self {
            ValueMethod::Min => Row::total("min", 1, Numbers),
            ValueMethod::Max => Row::total("max", 1, Numbers),
            ValueMethod::Clamp => Row::total("clamp", 2, Numbers).faulting(),
            ValueMethod::Exp => Row::total("exp", 0, Float).as_a_call(),
            ValueMethod::Ln => Row::total("ln", 0, Float).as_a_call(),
            ValueMethod::Sqrt => Row::total("sqrt", 0, Float).as_a_call(),
            ValueMethod::Abs => Row::total("abs", 0, Float).as_a_call(),
            ValueMethod::Floor => Row::total("floor", 0, Float),
            ValueMethod::Sin => Row::total("sin", 0, Float),
            ValueMethod::Cos => Row::total("cos", 0, Float),
            ValueMethod::Tan => Row::total("tan", 0, Float),
            ValueMethod::Asin => Row::total("asin", 0, Float),
            ValueMethod::Acos => Row::total("acos", 0, Float),
            ValueMethod::Atan => Row::total("atan", 0, Float),
            ValueMethod::Atan2 => Row::total("atan2", 1, Floats),
            ValueMethod::Sinh => Row::total("sinh", 0, Float),
            ValueMethod::Cosh => Row::total("cosh", 0, Float),
            ValueMethod::Tanh => Row::total("tanh", 0, Float),
            ValueMethod::Powf => Row::total("powf", 1, Floats),
            ValueMethod::Powi => Row::total("powi", 1, FloatToInteger),
            ValueMethod::Log10 => Row::total("log10", 0, Float),
            ValueMethod::Log2 => Row::total("log2", 0, Float),
            ValueMethod::Ceil => Row::total("ceil", 0, Float),
            ValueMethod::Round => Row::total("round", 0, Float),
            ValueMethod::Trunc => Row::total("trunc", 0, Float),
            ValueMethod::Fract => Row::total("fract", 0, Float),
            ValueMethod::Signum => Row::total("signum", 0, Sign),
            ValueMethod::RemEuclid => Row::total("rem_euclid", 1, Numbers).faulting(),
            ValueMethod::Hypot => Row::total("hypot", 1, Floats),
            ValueMethod::IsNan => Row::total("is_nan", 0, Float).giving(Test),
            ValueMethod::IsFinite => Row::total("is_finite", 0, Float).giving(Test),
            ValueMethod::IsInfinite => Row::total("is_infinite", 0, Float).giving(Test),
            ValueMethod::IntegerAbs => Row::total("abs", 0, Signed).faulting(),
            ValueMethod::Pow => Row::total("pow", 1, IntegerByCount).faulting(),
            ValueMethod::SaturatingAdd => Row::total("saturating_add", 1, Integers),
            ValueMethod::SaturatingSub => Row::total("saturating_sub", 1, Integers),
            ValueMethod::SaturatingMul => Row::total("saturating_mul", 1, Integers),
            ValueMethod::AddOverflows => Row::total("add_overflows", 1, Integers).giving(Test),
            ValueMethod::SubOverflows => Row::total("sub_overflows", 1, Integers).giving(Test),
            ValueMethod::MulOverflows => Row::total("mul_overflows", 1, Integers).giving(Test),
            ValueMethod::AbsDiff => Row::total("abs_diff", 1, Integers).giving(Distance),
            ValueMethod::LeadingZeros => Row::total("leading_zeros", 0, Integer).giving(Count),
            ValueMethod::TrailingZeros => Row::total("trailing_zeros", 0, Integer).giving(Count),
            ValueMethod::CountOnes => Row::total("count_ones", 0, Integer).giving(Count),
            ValueMethod::RotateLeft => Row::total("rotate_left", 1, IntegerByCount),
            ValueMethod::RotateRight => Row::total("rotate_right", 1, IntegerByCount),
            ValueMethod::DivEuclid => Row::total("div_euclid", 1, Numbers).faulting(),
            ValueMethod::Copysign => Row::total("copysign", 1, Floats),
            ValueMethod::MulAdd => Row::total("mul_add", 2, Floats),
            ValueMethod::ToDegrees => Row::total("to_degrees", 0, Float),
            ValueMethod::ToRadians => Row::total("to_radians", 0, Float),
            ValueMethod::Cbrt => Row::total("cbrt", 0, Float),
            ValueMethod::ExpM1 => Row::total("exp_m1", 0, Float),
            ValueMethod::Ln1p => Row::total("ln_1p", 0, Float),
            ValueMethod::FiniteOrZero => Row::total("finite_or_zero", 0, Float),
        }
    }
}
