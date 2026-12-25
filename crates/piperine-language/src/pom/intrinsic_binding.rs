//! The rows an intrinsic method of `std` records and the one table from the path of such a method to its row: what a call of
//! the method lowers to, which the elaborator reads. The methods are the `extern "intrinsic"` methods of `std/numbers.msl`
//! (Appendix H.1 to H.3) and of the sequences and `Option` (H.4 to H.7); a call of one is found by the ordinary method lookup
//! and records the row the table gives.

use piperine_ir::ValueMethod;

/// What a `Deferred` method call of the reachable set resolves to: a row of the Appendix H
/// catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalleeMethod {
    /// A numeric method the IR has as it is (H.1, H.2).
    Numeric(ValueMethod),
    /// `a.checked_add(b)`: an `Option` of the wrapping sum.
    CheckedAdd,
    /// `a.checked_sub(b)` on integers.
    CheckedSub,
    /// `a.checked_mul(b)` on integers.
    CheckedMul,
    /// `a.wrapping_add(b)` on integers.
    WrappingAdd,
    /// `a.wrapping_sub(b)` on integers.
    WrappingSub,
    /// `a.wrapping_mul(b)` on integers.
    WrappingMul,
    /// `o.unwrap()`: a fault on `None`.
    Unwrap,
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
    pub(crate) const PATHS: [(&'static str, CalleeMethod); 114] = [
        ("numbers::Float::abs", CalleeMethod::Numeric(ValueMethod::Abs)),
        ("numbers::Float::sqrt", CalleeMethod::Numeric(ValueMethod::Sqrt)),
        ("numbers::Float::powf", CalleeMethod::Numeric(ValueMethod::Powf)),
        ("numbers::Float::powi", CalleeMethod::Numeric(ValueMethod::Powi)),
        ("numbers::Float::exp", CalleeMethod::Numeric(ValueMethod::Exp)),
        ("numbers::Float::ln", CalleeMethod::Numeric(ValueMethod::Ln)),
        ("numbers::Float::log10", CalleeMethod::Numeric(ValueMethod::Log10)),
        ("numbers::Float::log2", CalleeMethod::Numeric(ValueMethod::Log2)),
        ("numbers::Float::sin", CalleeMethod::Numeric(ValueMethod::Sin)),
        ("numbers::Float::cos", CalleeMethod::Numeric(ValueMethod::Cos)),
        ("numbers::Float::tan", CalleeMethod::Numeric(ValueMethod::Tan)),
        ("numbers::Float::asin", CalleeMethod::Numeric(ValueMethod::Asin)),
        ("numbers::Float::acos", CalleeMethod::Numeric(ValueMethod::Acos)),
        ("numbers::Float::atan", CalleeMethod::Numeric(ValueMethod::Atan)),
        ("numbers::Float::atan2", CalleeMethod::Numeric(ValueMethod::Atan2)),
        ("numbers::Float::sinh", CalleeMethod::Numeric(ValueMethod::Sinh)),
        ("numbers::Float::cosh", CalleeMethod::Numeric(ValueMethod::Cosh)),
        ("numbers::Float::tanh", CalleeMethod::Numeric(ValueMethod::Tanh)),
        ("numbers::Float::floor", CalleeMethod::Numeric(ValueMethod::Floor)),
        ("numbers::Float::ceil", CalleeMethod::Numeric(ValueMethod::Ceil)),
        ("numbers::Float::round", CalleeMethod::Numeric(ValueMethod::Round)),
        ("numbers::Float::trunc", CalleeMethod::Numeric(ValueMethod::Trunc)),
        ("numbers::Float::fract", CalleeMethod::Numeric(ValueMethod::Fract)),
        ("numbers::Float::min", CalleeMethod::Numeric(ValueMethod::Min)),
        ("numbers::Float::max", CalleeMethod::Numeric(ValueMethod::Max)),
        ("numbers::Float::clamp", CalleeMethod::Numeric(ValueMethod::Clamp)),
        ("numbers::Float::signum", CalleeMethod::Numeric(ValueMethod::Signum)),
        ("numbers::Float::rem_euclid", CalleeMethod::Numeric(ValueMethod::RemEuclid)),
        ("numbers::Float::hypot", CalleeMethod::Numeric(ValueMethod::Hypot)),
        ("numbers::Float::is_nan", CalleeMethod::Numeric(ValueMethod::IsNan)),
        ("numbers::Float::is_finite", CalleeMethod::Numeric(ValueMethod::IsFinite)),
        ("numbers::Float::is_infinite", CalleeMethod::Numeric(ValueMethod::IsInfinite)),
        ("numbers::Float::copysign", CalleeMethod::Numeric(ValueMethod::Copysign)),
        ("numbers::Float::mul_add", CalleeMethod::Numeric(ValueMethod::MulAdd)),
        ("numbers::Float::to_degrees", CalleeMethod::Numeric(ValueMethod::ToDegrees)),
        ("numbers::Float::to_radians", CalleeMethod::Numeric(ValueMethod::ToRadians)),
        ("numbers::Float::div_euclid", CalleeMethod::Numeric(ValueMethod::DivEuclid)),
        ("numbers::Float::cbrt", CalleeMethod::Numeric(ValueMethod::Cbrt)),
        ("numbers::Float::exp_m1", CalleeMethod::Numeric(ValueMethod::ExpM1)),
        ("numbers::Float::ln_1p", CalleeMethod::Numeric(ValueMethod::Ln1p)),
        ("numbers::UInt::min", CalleeMethod::Numeric(ValueMethod::Min)),
        ("numbers::UInt::max", CalleeMethod::Numeric(ValueMethod::Max)),
        ("numbers::UInt::clamp", CalleeMethod::Numeric(ValueMethod::Clamp)),
        ("numbers::UInt::pow", CalleeMethod::Numeric(ValueMethod::Pow)),
        ("numbers::UInt::rem_euclid", CalleeMethod::Numeric(ValueMethod::RemEuclid)),
        ("numbers::UInt::checked_add", CalleeMethod::CheckedAdd),
        ("numbers::UInt::checked_sub", CalleeMethod::CheckedSub),
        ("numbers::UInt::checked_mul", CalleeMethod::CheckedMul),
        ("numbers::UInt::saturating_add", CalleeMethod::Numeric(ValueMethod::SaturatingAdd)),
        ("numbers::UInt::saturating_sub", CalleeMethod::Numeric(ValueMethod::SaturatingSub)),
        ("numbers::UInt::saturating_mul", CalleeMethod::Numeric(ValueMethod::SaturatingMul)),
        ("numbers::UInt::abs_diff", CalleeMethod::Numeric(ValueMethod::AbsDiff)),
        ("numbers::UInt::wrapping_add", CalleeMethod::WrappingAdd),
        ("numbers::UInt::wrapping_sub", CalleeMethod::WrappingSub),
        ("numbers::UInt::wrapping_mul", CalleeMethod::WrappingMul),
        ("numbers::UInt::leading_zeros", CalleeMethod::Numeric(ValueMethod::LeadingZeros)),
        ("numbers::UInt::trailing_zeros", CalleeMethod::Numeric(ValueMethod::TrailingZeros)),
        ("numbers::UInt::count_ones", CalleeMethod::Numeric(ValueMethod::CountOnes)),
        ("numbers::UInt::rotate_left", CalleeMethod::Numeric(ValueMethod::RotateLeft)),
        ("numbers::UInt::rotate_right", CalleeMethod::Numeric(ValueMethod::RotateRight)),
        ("numbers::UInt::div_euclid", CalleeMethod::Numeric(ValueMethod::DivEuclid)),
        ("numbers::Int::abs", CalleeMethod::Numeric(ValueMethod::Abs)),
        ("numbers::Int::signum", CalleeMethod::Numeric(ValueMethod::Signum)),
        ("numbers::Int::min", CalleeMethod::Numeric(ValueMethod::Min)),
        ("numbers::Int::max", CalleeMethod::Numeric(ValueMethod::Max)),
        ("numbers::Int::clamp", CalleeMethod::Numeric(ValueMethod::Clamp)),
        ("numbers::Int::pow", CalleeMethod::Numeric(ValueMethod::Pow)),
        ("numbers::Int::rem_euclid", CalleeMethod::Numeric(ValueMethod::RemEuclid)),
        ("numbers::Int::checked_add", CalleeMethod::CheckedAdd),
        ("numbers::Int::checked_sub", CalleeMethod::CheckedSub),
        ("numbers::Int::checked_mul", CalleeMethod::CheckedMul),
        ("numbers::Int::saturating_add", CalleeMethod::Numeric(ValueMethod::SaturatingAdd)),
        ("numbers::Int::saturating_sub", CalleeMethod::Numeric(ValueMethod::SaturatingSub)),
        ("numbers::Int::saturating_mul", CalleeMethod::Numeric(ValueMethod::SaturatingMul)),
        ("numbers::Int::abs_diff", CalleeMethod::Numeric(ValueMethod::AbsDiff)),
        ("numbers::Int::wrapping_add", CalleeMethod::WrappingAdd),
        ("numbers::Int::wrapping_sub", CalleeMethod::WrappingSub),
        ("numbers::Int::wrapping_mul", CalleeMethod::WrappingMul),
        ("numbers::Int::leading_zeros", CalleeMethod::Numeric(ValueMethod::LeadingZeros)),
        ("numbers::Int::trailing_zeros", CalleeMethod::Numeric(ValueMethod::TrailingZeros)),
        ("numbers::Int::count_ones", CalleeMethod::Numeric(ValueMethod::CountOnes)),
        ("numbers::Int::rotate_left", CalleeMethod::Numeric(ValueMethod::RotateLeft)),
        ("numbers::Int::rotate_right", CalleeMethod::Numeric(ValueMethod::RotateRight)),
        ("numbers::Int::div_euclid", CalleeMethod::Numeric(ValueMethod::DivEuclid)),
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
