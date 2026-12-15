//! What a call or a placement of the reachable set refers to: the row of a method, a built-in, a callee.

use crate::pom::{DeclarationId, LanguageItem};

use super::{Intrinsic, CheckedType};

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
    /// `o.is_some()` on an `Option`.
    IsSome,
    /// `o.is_none()` on an `Option`.
    IsNone,
    /// `o.unwrap_or(d)` on an `Option`.
    UnwrapOr,
    /// `o.unwrap()`: a fault on `None`.
    Unwrap,
    /// `o.expect("msg")`: a fault with `msg` on `None`.
    Expect,
    /// `o.unwrap_or_else(|| d)`.
    UnwrapOrElse,
    /// `o.map(|x| e)`.
    Map,
    /// `o.and_then(|x| p)`.
    AndThen,
    /// `a.or(b)` on `Option`s.
    Or,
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
    /// Whether the row is typed by its contract rather than by the signature its declaration writes (§3 rule 10): `sum`,
    /// whose element must be an integer or a float; `fold`, whose accumulator is an integer literal's of the element's type; and
    /// `zip`, whose argument is an iterator or an integer range. None is a signature of §3 (there is no bound for a numeric
    /// type, a literal is `i32` to the inference of a generic method, and a range is an iterator only by H.6 rule 3).
    pub fn is_typed_by_contract(self) -> bool {
        matches!(self, CalleeMethod::IteratorSum | CalleeMethod::IteratorFold | CalleeMethod::IteratorZip)
    }

    /// Whether the iterator the row yields can run backwards, which `Iterator<T>` does not write (H.7 rule 3, H.9 names one
    /// type): `iter` of an array and `rev` give one that can, `map` and `enumerate` keep the receiver's, `filter` gives one
    /// that cannot. `None` for a row that yields no iterator, and for `zip`, typed by its contract.
    pub fn result_can_run_backward(self, receiver: &CheckedType) -> Option<bool> {
        match self {
            CalleeMethod::ArrayIter | CalleeMethod::IteratorRev => Some(true),
            CalleeMethod::IteratorMap | CalleeMethod::IteratorEnumerate => Some(matches!(receiver, CheckedType::Iterator { reversible: true, .. })),
            CalleeMethod::IteratorFilter => Some(false),
            _ => None,
        }
    }

    /// Whether the row is one of H.5 to H.7 the elaborator lowers as a loop over a sequence and
    /// reads as a value (`first`, `last` and `get` are `Option`s, lowered on their pair).
    pub fn is_sequence_row(self) -> bool {
        matches!(
            self,
            CalleeMethod::ArrayLen | CalleeMethod::ArrayIsEmpty | CalleeMethod::ArrayContains | CalleeMethod::RangeContains | CalleeMethod::RangeIsEmpty | CalleeMethod::IteratorSum | CalleeMethod::IteratorCount | CalleeMethod::IteratorFold | CalleeMethod::IteratorAny | CalleeMethod::IteratorAll
        )
    }
}

/// The lowering of each intrinsic method of `std`: the `extern "intrinsic"` methods of `std/numbers.msl` (Appendix H.1 to
/// H.3) and of the sequences and `Option` (H.4 to H.7), each a language item (`LanguageItem::is_method`). A call of one is
/// found by the ordinary method lookup and records the row this table gives, which the elaborator lowers; this is the only
/// table from such an item to its lowering.
pub struct IntrinsicBinding;

impl IntrinsicBinding {
    /// The row a call of the intrinsic method `item` records; `None` for an item that is no intrinsic method.
    pub fn method(item: LanguageItem) -> Option<CalleeMethod> {
        match item {
            LanguageItem::FloatAbs => Some(CalleeMethod::Abs),
            LanguageItem::FloatSqrt => Some(CalleeMethod::Sqrt),
            LanguageItem::FloatPowf => Some(CalleeMethod::Powf),
            LanguageItem::FloatPowi => Some(CalleeMethod::Powi),
            LanguageItem::FloatExp => Some(CalleeMethod::Exp),
            LanguageItem::FloatLn => Some(CalleeMethod::Ln),
            LanguageItem::FloatLog10 => Some(CalleeMethod::Log10),
            LanguageItem::FloatLog2 => Some(CalleeMethod::Log2),
            LanguageItem::FloatSin => Some(CalleeMethod::Sin),
            LanguageItem::FloatCos => Some(CalleeMethod::Cos),
            LanguageItem::FloatTan => Some(CalleeMethod::Tan),
            LanguageItem::FloatAsin => Some(CalleeMethod::Asin),
            LanguageItem::FloatAcos => Some(CalleeMethod::Acos),
            LanguageItem::FloatAtan => Some(CalleeMethod::Atan),
            LanguageItem::FloatAtan2 => Some(CalleeMethod::Atan2),
            LanguageItem::FloatSinh => Some(CalleeMethod::Sinh),
            LanguageItem::FloatCosh => Some(CalleeMethod::Cosh),
            LanguageItem::FloatTanh => Some(CalleeMethod::Tanh),
            LanguageItem::FloatFloor => Some(CalleeMethod::Floor),
            LanguageItem::FloatCeil => Some(CalleeMethod::Ceil),
            LanguageItem::FloatRound => Some(CalleeMethod::Round),
            LanguageItem::FloatTrunc => Some(CalleeMethod::Trunc),
            LanguageItem::FloatFract => Some(CalleeMethod::Fract),
            LanguageItem::FloatMin => Some(CalleeMethod::Min),
            LanguageItem::FloatMax => Some(CalleeMethod::Max),
            LanguageItem::FloatClamp => Some(CalleeMethod::Clamp),
            LanguageItem::FloatSignum => Some(CalleeMethod::Signum),
            LanguageItem::FloatRemEuclid => Some(CalleeMethod::RemEuclid),
            LanguageItem::FloatHypot => Some(CalleeMethod::Hypot),
            LanguageItem::FloatIsNan => Some(CalleeMethod::IsNan),
            LanguageItem::FloatIsFinite => Some(CalleeMethod::IsFinite),
            LanguageItem::FloatIsInfinite => Some(CalleeMethod::IsInfinite),
            LanguageItem::FloatCopysign => Some(CalleeMethod::Copysign),
            LanguageItem::FloatMulAdd => Some(CalleeMethod::MulAdd),
            LanguageItem::FloatToDegrees => Some(CalleeMethod::ToDegrees),
            LanguageItem::FloatToRadians => Some(CalleeMethod::ToRadians),
            LanguageItem::FloatDivEuclid => Some(CalleeMethod::DivEuclid),
            LanguageItem::FloatCbrt => Some(CalleeMethod::Cbrt),
            LanguageItem::FloatExpM1 => Some(CalleeMethod::ExpM1),
            LanguageItem::FloatLn1p => Some(CalleeMethod::Ln1p),
            LanguageItem::UnsignedMin => Some(CalleeMethod::Min),
            LanguageItem::UnsignedMax => Some(CalleeMethod::Max),
            LanguageItem::UnsignedClamp => Some(CalleeMethod::Clamp),
            LanguageItem::UnsignedPow => Some(CalleeMethod::Pow),
            LanguageItem::UnsignedRemEuclid => Some(CalleeMethod::RemEuclid),
            LanguageItem::UnsignedCheckedAdd => Some(CalleeMethod::CheckedAdd),
            LanguageItem::UnsignedCheckedSub => Some(CalleeMethod::CheckedSub),
            LanguageItem::UnsignedCheckedMul => Some(CalleeMethod::CheckedMul),
            LanguageItem::UnsignedSaturatingAdd => Some(CalleeMethod::SaturatingAdd),
            LanguageItem::UnsignedSaturatingSub => Some(CalleeMethod::SaturatingSub),
            LanguageItem::UnsignedSaturatingMul => Some(CalleeMethod::SaturatingMul),
            LanguageItem::UnsignedAbsDiff => Some(CalleeMethod::AbsDiff),
            LanguageItem::UnsignedWrappingAdd => Some(CalleeMethod::WrappingAdd),
            LanguageItem::UnsignedWrappingSub => Some(CalleeMethod::WrappingSub),
            LanguageItem::UnsignedWrappingMul => Some(CalleeMethod::WrappingMul),
            LanguageItem::UnsignedLeadingZeros => Some(CalleeMethod::LeadingZeros),
            LanguageItem::UnsignedTrailingZeros => Some(CalleeMethod::TrailingZeros),
            LanguageItem::UnsignedCountOnes => Some(CalleeMethod::CountOnes),
            LanguageItem::UnsignedRotateLeft => Some(CalleeMethod::RotateLeft),
            LanguageItem::UnsignedRotateRight => Some(CalleeMethod::RotateRight),
            LanguageItem::UnsignedDivEuclid => Some(CalleeMethod::DivEuclid),
            LanguageItem::SignedAbs => Some(CalleeMethod::IntegerAbs),
            LanguageItem::SignedSignum => Some(CalleeMethod::Signum),
            LanguageItem::SignedMin => Some(CalleeMethod::Min),
            LanguageItem::SignedMax => Some(CalleeMethod::Max),
            LanguageItem::SignedClamp => Some(CalleeMethod::Clamp),
            LanguageItem::SignedPow => Some(CalleeMethod::Pow),
            LanguageItem::SignedRemEuclid => Some(CalleeMethod::RemEuclid),
            LanguageItem::SignedCheckedAdd => Some(CalleeMethod::CheckedAdd),
            LanguageItem::SignedCheckedSub => Some(CalleeMethod::CheckedSub),
            LanguageItem::SignedCheckedMul => Some(CalleeMethod::CheckedMul),
            LanguageItem::SignedSaturatingAdd => Some(CalleeMethod::SaturatingAdd),
            LanguageItem::SignedSaturatingSub => Some(CalleeMethod::SaturatingSub),
            LanguageItem::SignedSaturatingMul => Some(CalleeMethod::SaturatingMul),
            LanguageItem::SignedAbsDiff => Some(CalleeMethod::AbsDiff),
            LanguageItem::SignedWrappingAdd => Some(CalleeMethod::WrappingAdd),
            LanguageItem::SignedWrappingSub => Some(CalleeMethod::WrappingSub),
            LanguageItem::SignedWrappingMul => Some(CalleeMethod::WrappingMul),
            LanguageItem::SignedLeadingZeros => Some(CalleeMethod::LeadingZeros),
            LanguageItem::SignedTrailingZeros => Some(CalleeMethod::TrailingZeros),
            LanguageItem::SignedCountOnes => Some(CalleeMethod::CountOnes),
            LanguageItem::SignedRotateLeft => Some(CalleeMethod::RotateLeft),
            LanguageItem::SignedRotateRight => Some(CalleeMethod::RotateRight),
            LanguageItem::SignedDivEuclid => Some(CalleeMethod::DivEuclid),
            LanguageItem::BoolThen => Some(CalleeMethod::Then),
            LanguageItem::BoolThenSome => Some(CalleeMethod::ThenSome),
            LanguageItem::OptionIsSome => Some(CalleeMethod::IsSome),
            LanguageItem::OptionIsNone => Some(CalleeMethod::IsNone),
            LanguageItem::OptionUnwrap => Some(CalleeMethod::Unwrap),
            LanguageItem::OptionExpect => Some(CalleeMethod::Expect),
            LanguageItem::OptionUnwrapOr => Some(CalleeMethod::UnwrapOr),
            LanguageItem::OptionUnwrapOrElse => Some(CalleeMethod::UnwrapOrElse),
            LanguageItem::OptionMap => Some(CalleeMethod::Map),
            LanguageItem::OptionAndThen => Some(CalleeMethod::AndThen),
            LanguageItem::OptionOr => Some(CalleeMethod::Or),
            LanguageItem::ArrayLen => Some(CalleeMethod::ArrayLen),
            LanguageItem::ArrayIsEmpty => Some(CalleeMethod::ArrayIsEmpty),
            LanguageItem::ArrayIter => Some(CalleeMethod::ArrayIter),
            LanguageItem::ArrayContains => Some(CalleeMethod::ArrayContains),
            LanguageItem::ArrayFirst => Some(CalleeMethod::ArrayFirst),
            LanguageItem::ArrayLast => Some(CalleeMethod::ArrayLast),
            LanguageItem::ArrayGet => Some(CalleeMethod::ArrayGet),
            LanguageItem::RangeContains => Some(CalleeMethod::RangeContains),
            LanguageItem::RangeIsEmpty => Some(CalleeMethod::RangeIsEmpty),
            LanguageItem::IteratorMap => Some(CalleeMethod::IteratorMap),
            LanguageItem::IteratorFilter => Some(CalleeMethod::IteratorFilter),
            LanguageItem::IteratorFold => Some(CalleeMethod::IteratorFold),
            LanguageItem::IteratorSum => Some(CalleeMethod::IteratorSum),
            LanguageItem::IteratorCount => Some(CalleeMethod::IteratorCount),
            LanguageItem::IteratorZip => Some(CalleeMethod::IteratorZip),
            LanguageItem::IteratorEnumerate => Some(CalleeMethod::IteratorEnumerate),
            LanguageItem::IteratorRev => Some(CalleeMethod::IteratorRev),
            LanguageItem::IteratorAny => Some(CalleeMethod::IteratorAny),
            LanguageItem::IteratorAll => Some(CalleeMethod::IteratorAll),
            _ => None,
        }
    }
}

/// A method the checker treats as part of the language: the change and the history of a carrier (part I §3.3.7).
/// `rise` and `fall` are not among them: they are `std` methods compiled from their bodies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    /// `c.changed() -> Event`.
    Changed,
    /// `c.prev() -> T`: the value before the most recent change.
    Prev,
    /// `p.inflow() -> f64`: the flow entering the module at its port `p` (§6 rule 5).
    Inflow,
    /// `c.others() -> V` on a resolved carrier: the resolution of every drive but the module's own (§5.2.7).
    Others,
}

impl Builtin {
    /// The carrier method the language item `item` is: a method of the carrier traits of `std::core`.
    pub fn of(item: LanguageItem) -> Option<Builtin> {
        match item {
            LanguageItem::ChangesChanged => Some(Builtin::Changed),
            LanguageItem::ChangesPrevious => Some(Builtin::Prev),
            LanguageItem::SharedOthers => Some(Builtin::Others),
            LanguageItem::ConservedInflow => Some(Builtin::Inflow),
            _ => None,
        }
    }

    /// The carrier method a method name resolved to, by the identity of its declaration.
    pub fn resolved(design: &crate::pom::Design, resolution: crate::pom::PomResolution) -> Option<Builtin> {
        design.language_items().resolved(resolution).and_then(Builtin::of)
    }
}

/// What a call or a placement of the reachable set refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Callee {
    /// A function by its declaration.
    Function(DeclarationId),
    /// A core module of `std/core.msl` (§14), by its language item: an `extern "intrinsic"` module whose body the simulator
    /// provides (`ddt`, `cross`).
    CoreModule(LanguageItem),
    /// A core function of `std/core.msl` (§14), by its language item: the simulator gives its value.
    CoreFunction(LanguageItem),
    /// A module by its declaration.
    Module(DeclarationId),
    /// A method of the project called on a value, by the function it resolves to (§3.7.8).
    Method(DeclarationId),
    /// A method a type parameter's bound gives, by the trait's function: the instance a call reaches is
    /// the implementation for the concrete type, found where the function is instantiated.
    Bound {
        /// The trait's function.
        item: DeclarationId,
    },
    /// A function of §22.1 typed by its contract at the concrete type (`merge`, `same`, `cast`,
    /// `logic`, `matches_bits`), until `generics` lets it compile from its stdlib source.
    Intrinsic(Intrinsic),
}
