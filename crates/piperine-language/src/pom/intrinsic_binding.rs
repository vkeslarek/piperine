//! The rows an intrinsic method of `std` records and the one table from the path of such a method to its row: what a call of
//! the method lowers to, which the elaborator reads. The methods are the `extern "intrinsic"` methods of `std/numbers.msl`
//! (Appendix H.1 to H.3) and of the sequences and `Option` (H.4 to H.7); a call of one is found by the ordinary method lookup
//! and records the row the table gives.

/// What a `Deferred` method call of the reachable set resolves to: a row of the Appendix H
/// catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalleeMethod {
    /// `x.exp()` on a float.
    Exp,
    /// `x.ln()` on a float.
    Ln,
    /// `x.sqrt()` on a float.
    Sqrt,
    /// `x.abs()` on a float.
    Abs,
    /// `a.min(b)` on an integer or `f64`.
    Min,
    /// `a.max(b)` on an integer or `f64`.
    Max,
    /// `x.clamp(lo, hi)` on an integer or `f64`.
    Clamp,
    /// `x.floor()` on `f64`.
    Floor,
    /// `x.sin()` on a float.
    Sin,
    /// `x.cos()` on a float.
    Cos,
    /// `x.tan()` on a float.
    Tan,
    /// `x.asin()` on a float.
    Asin,
    /// `x.acos()` on a float.
    Acos,
    /// `x.atan()` on a float.
    Atan,
    /// `y.atan2(x)` on floats.
    Atan2,
    /// `x.sinh()` on a float.
    Sinh,
    /// `x.cosh()` on a float.
    Cosh,
    /// `x.tanh()` on a float.
    Tanh,
    /// `x.powf(e)` on floats.
    Powf,
    /// `x.powi(e: i32)` on `f64`.
    Powi,
    /// `x.log10()` on a float.
    Log10,
    /// `x.log2()` on a float.
    Log2,
    /// `x.ceil()` on a float.
    Ceil,
    /// `x.round()` on a float.
    Round,
    /// `x.trunc()` on a float.
    Trunc,
    /// `x.fract()` on a float.
    Fract,
    /// `x.signum()` on `f64` or a signed integer.
    Signum,
    /// `x.rem_euclid(d)` on `f64` or an integer.
    RemEuclid,
    /// `x.hypot(y)` on floats.
    Hypot,
    /// `x.is_nan()` on a float.
    IsNan,
    /// `x.is_finite()` on a float.
    IsFinite,
    /// `x.is_infinite()` on a float.
    IsInfinite,
    /// `x.abs()` on a signed integer.
    IntegerAbs,
    /// `x.pow(e: u32)` on an integer.
    Pow,
    /// `a.saturating_add(b)` on integers.
    SaturatingAdd,
    /// `a.saturating_sub(b)` on integers.
    SaturatingSub,
    /// `a.saturating_mul(b)` on integers.
    SaturatingMul,
    /// `a.checked_add(b)`: an `Option` of the wrapping sum.
    CheckedAdd,
    /// `a.checked_sub(b)` on integers.
    CheckedSub,
    /// `a.checked_mul(b)` on integers.
    CheckedMul,
    /// `a.abs_diff(b)` on integers: the distance as the unsigned type of the width.
    AbsDiff,
    /// `a.wrapping_add(b)` on integers.
    WrappingAdd,
    /// `a.wrapping_sub(b)` on integers.
    WrappingSub,
    /// `a.wrapping_mul(b)` on integers.
    WrappingMul,
    /// `x.leading_zeros()` on an integer: a `u32`.
    LeadingZeros,
    /// `x.trailing_zeros()` on an integer: a `u32`.
    TrailingZeros,
    /// `x.count_ones()` on an integer: a `u32`.
    CountOnes,
    /// `x.rotate_left(n: u32)` on an integer.
    RotateLeft,
    /// `x.rotate_right(n: u32)` on an integer.
    RotateRight,
    /// `x.div_euclid(d)` on an integer or a float.
    DivEuclid,
    /// `x.copysign(s)` on floats.
    Copysign,
    /// `x.mul_add(a, b)` on floats.
    MulAdd,
    /// `x.to_degrees()` on a float.
    ToDegrees,
    /// `x.to_radians()` on a float.
    ToRadians,
    /// `x.cbrt()` on a float.
    Cbrt,
    /// `x.exp_m1()` on a float.
    ExpM1,
    /// `x.ln_1p()` on a float.
    Ln1p,
    /// `o.unwrap()`: a fault on `None`.
    Unwrap,
    /// `c.then(|| v)` on a `bool`.
    Then,
    /// `c.then_some(v)` on a `bool`.
    ThenSome,
    /// `a.len()` on an array (H.5).
    ArrayLen,
    /// `a.is_empty()` on an array.
    ArrayIsEmpty,
    /// `a.iter()`: the elements of an array as an iterator.
    ArrayIter,
    /// `a.contains(x)` on an array of a `PartialEq` type.
    ArrayContains,
    /// `a.first()` on an array: `Some` of element 0.
    ArrayFirst,
    /// `a.last()` on an array: `Some` of the last element.
    ArrayLast,
    /// `a.get(i)` on an array: `None` past the end.
    ArrayGet,
    /// `r.contains(x)` on a range (H.6).
    RangeContains,
    /// `r.is_empty()` on a range.
    RangeIsEmpty,
    /// `it.map(f)` on an iterator (H.7).
    IteratorMap,
    /// `it.filter(f)`.
    IteratorFilter,
    /// `it.expressions().fold(init, f)`.
    IteratorFold,
    /// `it.sum()` of an integer or float element type.
    IteratorSum,
    /// `it.count()`.
    IteratorCount,
    /// `it.expressions().zip(other)`.
    IteratorZip,
    /// `it.enumerate()`.
    IteratorEnumerate,
    /// `it.rev()` on a reversible iterator.
    IteratorRev,
    /// `it.any(f)`.
    IteratorAny,
    /// `it.all(f)`.
    IteratorAll,
}

impl CalleeMethod {
    /// Each intrinsic method of `std` by its path (the namespace of its `impl`, the head of the type the `impl` is written
    /// for, the method) with the row a call of it records.
    pub(crate) const PATHS: [(&'static str, CalleeMethod); 116] = [
        ("numbers::Float::abs", CalleeMethod::Abs),
        ("numbers::Float::sqrt", CalleeMethod::Sqrt),
        ("numbers::Float::powf", CalleeMethod::Powf),
        ("numbers::Float::powi", CalleeMethod::Powi),
        ("numbers::Float::exp", CalleeMethod::Exp),
        ("numbers::Float::ln", CalleeMethod::Ln),
        ("numbers::Float::log10", CalleeMethod::Log10),
        ("numbers::Float::log2", CalleeMethod::Log2),
        ("numbers::Float::sin", CalleeMethod::Sin),
        ("numbers::Float::cos", CalleeMethod::Cos),
        ("numbers::Float::tan", CalleeMethod::Tan),
        ("numbers::Float::asin", CalleeMethod::Asin),
        ("numbers::Float::acos", CalleeMethod::Acos),
        ("numbers::Float::atan", CalleeMethod::Atan),
        ("numbers::Float::atan2", CalleeMethod::Atan2),
        ("numbers::Float::sinh", CalleeMethod::Sinh),
        ("numbers::Float::cosh", CalleeMethod::Cosh),
        ("numbers::Float::tanh", CalleeMethod::Tanh),
        ("numbers::Float::floor", CalleeMethod::Floor),
        ("numbers::Float::ceil", CalleeMethod::Ceil),
        ("numbers::Float::round", CalleeMethod::Round),
        ("numbers::Float::trunc", CalleeMethod::Trunc),
        ("numbers::Float::fract", CalleeMethod::Fract),
        ("numbers::Float::min", CalleeMethod::Min),
        ("numbers::Float::max", CalleeMethod::Max),
        ("numbers::Float::clamp", CalleeMethod::Clamp),
        ("numbers::Float::signum", CalleeMethod::Signum),
        ("numbers::Float::rem_euclid", CalleeMethod::RemEuclid),
        ("numbers::Float::hypot", CalleeMethod::Hypot),
        ("numbers::Float::is_nan", CalleeMethod::IsNan),
        ("numbers::Float::is_finite", CalleeMethod::IsFinite),
        ("numbers::Float::is_infinite", CalleeMethod::IsInfinite),
        ("numbers::Float::copysign", CalleeMethod::Copysign),
        ("numbers::Float::mul_add", CalleeMethod::MulAdd),
        ("numbers::Float::to_degrees", CalleeMethod::ToDegrees),
        ("numbers::Float::to_radians", CalleeMethod::ToRadians),
        ("numbers::Float::div_euclid", CalleeMethod::DivEuclid),
        ("numbers::Float::cbrt", CalleeMethod::Cbrt),
        ("numbers::Float::exp_m1", CalleeMethod::ExpM1),
        ("numbers::Float::ln_1p", CalleeMethod::Ln1p),
        ("numbers::UInt::min", CalleeMethod::Min),
        ("numbers::UInt::max", CalleeMethod::Max),
        ("numbers::UInt::clamp", CalleeMethod::Clamp),
        ("numbers::UInt::pow", CalleeMethod::Pow),
        ("numbers::UInt::rem_euclid", CalleeMethod::RemEuclid),
        ("numbers::UInt::checked_add", CalleeMethod::CheckedAdd),
        ("numbers::UInt::checked_sub", CalleeMethod::CheckedSub),
        ("numbers::UInt::checked_mul", CalleeMethod::CheckedMul),
        ("numbers::UInt::saturating_add", CalleeMethod::SaturatingAdd),
        ("numbers::UInt::saturating_sub", CalleeMethod::SaturatingSub),
        ("numbers::UInt::saturating_mul", CalleeMethod::SaturatingMul),
        ("numbers::UInt::abs_diff", CalleeMethod::AbsDiff),
        ("numbers::UInt::wrapping_add", CalleeMethod::WrappingAdd),
        ("numbers::UInt::wrapping_sub", CalleeMethod::WrappingSub),
        ("numbers::UInt::wrapping_mul", CalleeMethod::WrappingMul),
        ("numbers::UInt::leading_zeros", CalleeMethod::LeadingZeros),
        ("numbers::UInt::trailing_zeros", CalleeMethod::TrailingZeros),
        ("numbers::UInt::count_ones", CalleeMethod::CountOnes),
        ("numbers::UInt::rotate_left", CalleeMethod::RotateLeft),
        ("numbers::UInt::rotate_right", CalleeMethod::RotateRight),
        ("numbers::UInt::div_euclid", CalleeMethod::DivEuclid),
        ("numbers::Int::abs", CalleeMethod::IntegerAbs),
        ("numbers::Int::signum", CalleeMethod::Signum),
        ("numbers::Int::min", CalleeMethod::Min),
        ("numbers::Int::max", CalleeMethod::Max),
        ("numbers::Int::clamp", CalleeMethod::Clamp),
        ("numbers::Int::pow", CalleeMethod::Pow),
        ("numbers::Int::rem_euclid", CalleeMethod::RemEuclid),
        ("numbers::Int::checked_add", CalleeMethod::CheckedAdd),
        ("numbers::Int::checked_sub", CalleeMethod::CheckedSub),
        ("numbers::Int::checked_mul", CalleeMethod::CheckedMul),
        ("numbers::Int::saturating_add", CalleeMethod::SaturatingAdd),
        ("numbers::Int::saturating_sub", CalleeMethod::SaturatingSub),
        ("numbers::Int::saturating_mul", CalleeMethod::SaturatingMul),
        ("numbers::Int::abs_diff", CalleeMethod::AbsDiff),
        ("numbers::Int::wrapping_add", CalleeMethod::WrappingAdd),
        ("numbers::Int::wrapping_sub", CalleeMethod::WrappingSub),
        ("numbers::Int::wrapping_mul", CalleeMethod::WrappingMul),
        ("numbers::Int::leading_zeros", CalleeMethod::LeadingZeros),
        ("numbers::Int::trailing_zeros", CalleeMethod::TrailingZeros),
        ("numbers::Int::count_ones", CalleeMethod::CountOnes),
        ("numbers::Int::rotate_left", CalleeMethod::RotateLeft),
        ("numbers::Int::rotate_right", CalleeMethod::RotateRight),
        ("numbers::Int::div_euclid", CalleeMethod::DivEuclid),
        ("numbers::bool::then", CalleeMethod::Then),
        ("numbers::bool::then_some", CalleeMethod::ThenSome),
        ("option::Option::unwrap", CalleeMethod::Unwrap),
        ("sequences::[T; N]::len", CalleeMethod::ArrayLen),
        ("sequences::[T; N]::is_empty", CalleeMethod::ArrayIsEmpty),
        ("sequences::[T; N]::iter", CalleeMethod::ArrayIter),
        ("sequences::[T; N]::contains", CalleeMethod::ArrayContains),
        ("sequences::[T; N]::first", CalleeMethod::ArrayFirst),
        ("sequences::[T; N]::last", CalleeMethod::ArrayLast),
        ("sequences::[T; N]::get", CalleeMethod::ArrayGet),
        ("sequences::Range::contains", CalleeMethod::RangeContains),
        ("sequences::Range::is_empty", CalleeMethod::RangeIsEmpty),
        ("sequences::Range::rev", CalleeMethod::IteratorRev),
        ("sequences::Range::map", CalleeMethod::IteratorMap),
        ("sequences::Range::enumerate", CalleeMethod::IteratorEnumerate),
        ("sequences::Range::zip", CalleeMethod::IteratorZip),
        ("sequences::Range::filter", CalleeMethod::IteratorFilter),
        ("sequences::Range::fold", CalleeMethod::IteratorFold),
        ("sequences::Range::count", CalleeMethod::IteratorCount),
        ("sequences::Range::any", CalleeMethod::IteratorAny),
        ("sequences::Range::all", CalleeMethod::IteratorAll),
        ("sequences::Range::sum", CalleeMethod::IteratorSum),
        ("sequences::Iterator::map", CalleeMethod::IteratorMap),
        ("sequences::Iterator::filter", CalleeMethod::IteratorFilter),
        ("sequences::Iterator::fold", CalleeMethod::IteratorFold),
        ("sequences::Iterator::sum", CalleeMethod::IteratorSum),
        ("sequences::Iterator::count", CalleeMethod::IteratorCount),
        ("sequences::Iterator::zip", CalleeMethod::IteratorZip),
        ("sequences::Iterator::enumerate", CalleeMethod::IteratorEnumerate),
        ("sequences::Iterator::rev", CalleeMethod::IteratorRev),
        ("sequences::Iterator::any", CalleeMethod::IteratorAny),
        ("sequences::Iterator::all", CalleeMethod::IteratorAll),
    ];

    /// Whether the row is a method of an iterator (H.7): the ones a range with both bounds has through its own rows (`rev`,
    /// `map`, `enumerate`, `zip`, `filter`, `fold`, `count`, `any`, `all`, `sum`), which a range without a bound is not an iterator
    /// for (H.6 rule 3).
    pub fn is_iterator_row(self) -> bool {
        matches!(
            self,
            CalleeMethod::IteratorRev | CalleeMethod::IteratorMap | CalleeMethod::IteratorEnumerate | CalleeMethod::IteratorZip | CalleeMethod::IteratorFilter | CalleeMethod::IteratorFold | CalleeMethod::IteratorCount | CalleeMethod::IteratorAny | CalleeMethod::IteratorAll | CalleeMethod::IteratorSum
        )
    }

    /// Whether the row is one of H.5 to H.7 the elaborator lowers as a loop over a sequence and
    /// reads as a value (`first`, `last` and `get` give an `Option`).
    pub fn is_sequence_row(self) -> bool {
        matches!(
            self,
            CalleeMethod::ArrayLen | CalleeMethod::ArrayIsEmpty | CalleeMethod::ArrayContains | CalleeMethod::RangeContains | CalleeMethod::RangeIsEmpty | CalleeMethod::IteratorSum | CalleeMethod::IteratorCount | CalleeMethod::IteratorFold | CalleeMethod::IteratorAny | CalleeMethod::IteratorAll
        )
    }
}
