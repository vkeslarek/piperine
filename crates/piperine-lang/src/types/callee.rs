//! What a call or a placement of the reachable set refers to: the row of a method, a built-in, a callee.

use crate::pom::{CarrierMethod, DeclarationId, LanguageItem};

use super::{Intrinsic, CheckedType};

/// What a `Deferred` method call of the reachable set resolves to: a row of the Appendix H
/// catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Exp,
    Ln,
    Sqrt,
    Abs,
    /// `a.min(b)` on an integer or `f64`.
    Min,
    /// `a.max(b)` on an integer or `f64`.
    Max,
    /// `x.clamp(lo, hi)` on an integer or `f64`.
    Clamp,
    /// `x.floor()` on `f64`.
    Floor,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sinh,
    Cosh,
    Tanh,
    Powf,
    /// `x.powi(e: i32)` on `f64`.
    Powi,
    Log10,
    Log2,
    Ceil,
    Round,
    Trunc,
    Fract,
    /// `x.signum()` on `f64` or a signed integer.
    Signum,
    /// `x.rem_euclid(d)` on `f64` or an integer.
    RemEuclid,
    Hypot,
    IsNan,
    IsFinite,
    IsInfinite,
    /// `x.abs()` on a signed integer.
    IntegerAbs,
    /// `x.pow(e: u32)` on an integer.
    Pow,
    SaturatingAdd,
    SaturatingSub,
    SaturatingMul,
    /// `a.checked_add(b)`: an `Option` of the wrapping sum.
    CheckedAdd,
    CheckedSub,
    CheckedMul,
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

impl Method {
    /// Whether the row is typed by its contract rather than by the signature its declaration writes (§3 rule 10): `sum`,
    /// whose element must be an integer or a float; `fold`, whose accumulator is an integer literal's of the element's type; and
    /// `zip`, whose argument is an iterator or an integer range. None is a signature of §3 (there is no bound for a numeric
    /// type, a literal is `i32` to the inference of a generic method, and a range is an iterator only by H.6 rule 3).
    pub fn is_typed_by_contract(self) -> bool {
        matches!(self, Method::IteratorSum | Method::IteratorFold | Method::IteratorZip)
    }

    /// Whether the iterator the row yields can run backwards, which `Iterator<T>` does not write (H.7 rule 3, H.9 names one
    /// type): `iter` of an array and `rev` give one that can, `map` and `enumerate` keep the receiver's, `filter` gives one
    /// that cannot. `None` for a row that yields no iterator, and for `zip`, typed by its contract.
    pub fn result_can_run_backward(self, receiver: &CheckedType) -> Option<bool> {
        match self {
            Method::ArrayIter | Method::IteratorRev => Some(true),
            Method::IteratorMap | Method::IteratorEnumerate => Some(matches!(receiver, CheckedType::Iterator { reversible: true, .. })),
            Method::IteratorFilter => Some(false),
            _ => None,
        }
    }

    /// Whether the row is one of H.5 to H.7 the elaborator lowers as a loop over a sequence and
    /// reads as a value (`first`, `last` and `get` are `Option`s, lowered on their pair).
    pub fn is_sequence_row(self) -> bool {
        matches!(
            self,
            Method::ArrayLen | Method::ArrayIsEmpty | Method::ArrayContains | Method::RangeContains | Method::RangeIsEmpty | Method::IteratorSum | Method::IteratorCount | Method::IteratorFold | Method::IteratorAny | Method::IteratorAll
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
    pub fn method(item: LanguageItem) -> Option<Method> {
        match item {
            LanguageItem::FloatAbs => Some(Method::Abs),
            LanguageItem::FloatSqrt => Some(Method::Sqrt),
            LanguageItem::FloatPowf => Some(Method::Powf),
            LanguageItem::FloatPowi => Some(Method::Powi),
            LanguageItem::FloatExp => Some(Method::Exp),
            LanguageItem::FloatLn => Some(Method::Ln),
            LanguageItem::FloatLog10 => Some(Method::Log10),
            LanguageItem::FloatLog2 => Some(Method::Log2),
            LanguageItem::FloatSin => Some(Method::Sin),
            LanguageItem::FloatCos => Some(Method::Cos),
            LanguageItem::FloatTan => Some(Method::Tan),
            LanguageItem::FloatAsin => Some(Method::Asin),
            LanguageItem::FloatAcos => Some(Method::Acos),
            LanguageItem::FloatAtan => Some(Method::Atan),
            LanguageItem::FloatAtan2 => Some(Method::Atan2),
            LanguageItem::FloatSinh => Some(Method::Sinh),
            LanguageItem::FloatCosh => Some(Method::Cosh),
            LanguageItem::FloatTanh => Some(Method::Tanh),
            LanguageItem::FloatFloor => Some(Method::Floor),
            LanguageItem::FloatCeil => Some(Method::Ceil),
            LanguageItem::FloatRound => Some(Method::Round),
            LanguageItem::FloatTrunc => Some(Method::Trunc),
            LanguageItem::FloatFract => Some(Method::Fract),
            LanguageItem::FloatMin => Some(Method::Min),
            LanguageItem::FloatMax => Some(Method::Max),
            LanguageItem::FloatClamp => Some(Method::Clamp),
            LanguageItem::FloatSignum => Some(Method::Signum),
            LanguageItem::FloatRemEuclid => Some(Method::RemEuclid),
            LanguageItem::FloatHypot => Some(Method::Hypot),
            LanguageItem::FloatIsNan => Some(Method::IsNan),
            LanguageItem::FloatIsFinite => Some(Method::IsFinite),
            LanguageItem::FloatIsInfinite => Some(Method::IsInfinite),
            LanguageItem::UnsignedMin => Some(Method::Min),
            LanguageItem::UnsignedMax => Some(Method::Max),
            LanguageItem::UnsignedClamp => Some(Method::Clamp),
            LanguageItem::UnsignedPow => Some(Method::Pow),
            LanguageItem::UnsignedRemEuclid => Some(Method::RemEuclid),
            LanguageItem::UnsignedCheckedAdd => Some(Method::CheckedAdd),
            LanguageItem::UnsignedCheckedSub => Some(Method::CheckedSub),
            LanguageItem::UnsignedCheckedMul => Some(Method::CheckedMul),
            LanguageItem::UnsignedSaturatingAdd => Some(Method::SaturatingAdd),
            LanguageItem::UnsignedSaturatingSub => Some(Method::SaturatingSub),
            LanguageItem::UnsignedSaturatingMul => Some(Method::SaturatingMul),
            LanguageItem::SignedAbs => Some(Method::IntegerAbs),
            LanguageItem::SignedSignum => Some(Method::Signum),
            LanguageItem::SignedMin => Some(Method::Min),
            LanguageItem::SignedMax => Some(Method::Max),
            LanguageItem::SignedClamp => Some(Method::Clamp),
            LanguageItem::SignedPow => Some(Method::Pow),
            LanguageItem::SignedRemEuclid => Some(Method::RemEuclid),
            LanguageItem::SignedCheckedAdd => Some(Method::CheckedAdd),
            LanguageItem::SignedCheckedSub => Some(Method::CheckedSub),
            LanguageItem::SignedCheckedMul => Some(Method::CheckedMul),
            LanguageItem::SignedSaturatingAdd => Some(Method::SaturatingAdd),
            LanguageItem::SignedSaturatingSub => Some(Method::SaturatingSub),
            LanguageItem::SignedSaturatingMul => Some(Method::SaturatingMul),
            LanguageItem::BoolThen => Some(Method::Then),
            LanguageItem::BoolThenSome => Some(Method::ThenSome),
            LanguageItem::OptionIsSome => Some(Method::IsSome),
            LanguageItem::OptionIsNone => Some(Method::IsNone),
            LanguageItem::OptionUnwrap => Some(Method::Unwrap),
            LanguageItem::OptionExpect => Some(Method::Expect),
            LanguageItem::OptionUnwrapOr => Some(Method::UnwrapOr),
            LanguageItem::OptionUnwrapOrElse => Some(Method::UnwrapOrElse),
            LanguageItem::OptionMap => Some(Method::Map),
            LanguageItem::OptionAndThen => Some(Method::AndThen),
            LanguageItem::OptionOr => Some(Method::Or),
            LanguageItem::ArrayLen => Some(Method::ArrayLen),
            LanguageItem::ArrayIsEmpty => Some(Method::ArrayIsEmpty),
            LanguageItem::ArrayIter => Some(Method::ArrayIter),
            LanguageItem::ArrayContains => Some(Method::ArrayContains),
            LanguageItem::ArrayFirst => Some(Method::ArrayFirst),
            LanguageItem::ArrayLast => Some(Method::ArrayLast),
            LanguageItem::ArrayGet => Some(Method::ArrayGet),
            LanguageItem::RangeContains => Some(Method::RangeContains),
            LanguageItem::RangeIsEmpty => Some(Method::RangeIsEmpty),
            LanguageItem::IteratorMap => Some(Method::IteratorMap),
            LanguageItem::IteratorFilter => Some(Method::IteratorFilter),
            LanguageItem::IteratorFold => Some(Method::IteratorFold),
            LanguageItem::IteratorSum => Some(Method::IteratorSum),
            LanguageItem::IteratorCount => Some(Method::IteratorCount),
            LanguageItem::IteratorZip => Some(Method::IteratorZip),
            LanguageItem::IteratorEnumerate => Some(Method::IteratorEnumerate),
            LanguageItem::IteratorRev => Some(Method::IteratorRev),
            LanguageItem::IteratorAny => Some(Method::IteratorAny),
            LanguageItem::IteratorAll => Some(Method::IteratorAll),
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
    /// The carrier method a method row of the builtin table is.
    pub fn of(id: crate::pom::BuiltinId) -> Option<Builtin> {
        match id.carrier_method()? {
            CarrierMethod::Changed => Some(Builtin::Changed),
            CarrierMethod::Previous => Some(Builtin::Prev),
            CarrierMethod::Others => Some(Builtin::Others),
            CarrierMethod::Inflow => Some(Builtin::Inflow),
        }
    }
}

/// What a call or a placement of the reachable set refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Callee {
    Function(DeclarationId),
    /// A core module of `std/core.msl` (§14), by its language item: an `extern "intrinsic"` module whose body the simulator
    /// provides (`ddt`, `cross`).
    CoreModule(LanguageItem),
    /// A core function of `std/core.msl` (§14), by its language item: the simulator gives its value.
    CoreFunction(LanguageItem),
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
