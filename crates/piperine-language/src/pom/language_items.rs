//! The language items: the declarations of `std` the compiler gives a meaning to (design.md).
//!
//! Each one is found **once**, by its path from the root of `std`, when the design is resolved; from then on the
//! compiler compares declaration ids, never names. A model's own item of the same name is another declaration with
//! another id, so it is the model's (shadowing needs no rule). This file holds the only table from a `std` path to a
//! [`LanguageItem`]; a later item is one more variant and one more row of [`LanguageItem::PATHS`], which names its path
//! and the [`ItemShape`] of its declaration.

use std::collections::BTreeMap;

use super::declaration::DeclarationKind;
use super::Design;
use super::ids::DeclarationId;
use super::resolution::PomResolution;
use super::ProbeRole;

/// A `std` item the compiler gives meaning to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LanguageItem {
    /// `std::io::parse_table`, the table reader of §22.6.4.
    ParseTable,
    /// `std::io::parse_hex`, the hex image reader of §22.6.4.
    ParseHex,
    /// `std::analog::table_model`, the interpolated table of §22.2.15.
    TableModel,
    /// `std::values::logic`, the function that makes a `Logic<N>` from a pattern (§22.1.4).
    LogicFunction,
    /// `std::values::matches_bits`, the pattern test of §22.1.4.
    MatchesBits,
    /// `std::logic::Logic`, the four-state struct of §22.1.
    Logic,
    /// `std::records::RecordValue`, the trait of a type a record field can carry (§3.2.13).
    RecordValue,
    /// `std::core::RecordFields`, the trait of the anonymous record type of a call's fields (§3.2.13).
    RecordFields,
    /// `std::core::EnumWithoutFields`, the trait of an enum none of whose variants has fields (§1.3.7), which the `As` impls to the integer types are written over.
    EnumWithoutFields,
    /// `std::records::emit`, the function that writes a record (§19).
    Emit,
    /// `std::io::finish`, the function that writes the reserved stream `sim` (§19 rule 4).
    Finish,
    /// `std::io::check`, the function that writes the reserved stream `checks` (§19 rule 4).
    Check,
    /// `std::io::include_str`, the text of a file read at elaboration (§20).
    IncludeStr,
    /// `std::traits::Repr`, the layout of a value on levels (§2).
    Repr,
    /// `std::traits::Repr::WIDTH`, the level count of a type (§2).
    ReprWidth,
    /// `std::traits::Repr::encode`, the levels of a value (§2).
    ReprEncode,
    /// `std::traits::Repr::decode`, the value of levels (§2).
    ReprDecode,
    /// `std::traits::PartialEq`, `==` and `!=` (H.8 rule 2).
    PartialEq,
    /// `std::traits::Eq` (H.8 rule 2).
    Eq,
    /// `std::traits::PartialOrd`, the ordering operators (H.8 rule 3).
    PartialOrd,
    /// `std::traits::Ord` (H.8 rule 3).
    Ord,
    /// `std::traits::Default`, the value with no initial value (H.8 rule 4).
    Default,
    /// `std::traits::Debug` (H.8 rule 5).
    Debug,
    /// `std::traits::Hash` (H.8 rule 5).
    Hash,
    /// `std::traits::From`, a total conversion (H.8 rule 8).
    From,
    /// `std::traits::BitAnd`, `a & b` (H.10).
    BitAnd,
    /// `std::traits::BitOr`, `a | b` (H.10).
    BitOr,
    /// `std::traits::BitXor`, `a ^ b` (H.10).
    BitXor,
    /// `std::traits::Not`, `!a` (H.10).
    Not,
    /// `std::traits::LogicalOr`, `a || b` (H.10).
    LogicalOr,
    /// `std::traits::LogicalAnd`, `a && b` (H.10).
    LogicalAnd,
    /// `std::traits::Try`, `x?` (H.10).
    Try,
    /// `std::core::As`, `x as T` (§1.4.5).
    As,
    /// `std::traits::Shl`, `a << k` (H.10).
    Shl,
    /// `std::traits::Shr`, `a >> k` (H.10).
    Shr,
    /// `std::traits::Add`, `a + b` (H.10).
    Add,
    /// `std::traits::Sub`, `a - b` (H.10).
    Sub,
    /// `std::traits::Mul`, `a * b` (H.10).
    Mul,
    /// `std::traits::Div`, `a / b` (H.10).
    Div,
    /// `std::traits::Rem`, `a % b` (H.10).
    Rem,
    /// `std::traits::Neg`, `-a` (H.10).
    Neg,
    /// `std::traits::Resolve`, the drives of a discrete nature combined (§4 rule 8).
    Resolve,
    /// `std::core::Discrete`, the capability of a nature whose carriers hold a value (§4 rule 2).
    DiscreteCapability,
    /// `std::core::Potential`, the capability of a nature whose carriers have a potential (§4 rule 2).
    PotentialCapability,
    /// `std::core::Flow`, the capability of a nature whose carriers have a flow (§4 rule 2).
    FlowCapability,
    /// `std::io::TableRow`, the rows `parse_table` reads: an `f64` or a tuple of `f64` (§22.6.4).
    TableRow,
    /// `std::io::Integer`, the elements `parse_hex` reads: the integer types (§22.6.4).
    Integer,
    /// `std::traits::Default::default`, the default value (H.8 rule 4).
    DefaultFunction,
    /// `std::traits::Omittable`, a type whose parameter may be left out (§3.2.2).
    Omittable,
    /// `std::traits::Omittable::omitted`, the value of a left-out parameter (§3.2.2).
    OmittableOmitted,
    /// `std::traits::Lift`, the one implicit conversion of an argument (§3.2.3).
    Lift,
    /// `std::traits::Lift::lift`, the parameter value an argument becomes (§3.2.3).
    LiftLift,
    /// `std::traits::Resolve::resolve`, the function that combines the drives of a discrete net (§4 rule 8).
    ResolveFunction,
    /// `std::prelude`, the namespace whose `pub` items every file sees without a `use` (§3.4).
    Prelude,
    /// `std::traits::From::from`, the conversion (H.8 rule 8).
    FromFunction,
    /// `std::traits::PartialEq::eq`, the function of `==` (H.8 rule 2).
    EqualFunction,
    /// `std::traits::PartialEq::ne`, the function of `!=` (H.8 rule 2).
    NotEqualFunction,
    /// `std::traits::BitAnd::bitand`, the function of `&` (H.10).
    BitAndFunction,
    /// `std::traits::BitOr::bitor`, the function of `|` (H.10).
    BitOrFunction,
    /// `std::traits::BitXor::bitxor`, the function of `^` (H.10).
    BitXorFunction,
    /// `std::traits::Not::not`, the function of `!` (H.10).
    NotFunction,
    /// `std::traits::Shl::shl`, the function of `<<` (H.10).
    ShlFunction,
    /// `std::traits::Shr::shr`, the function of `>>` (H.10).
    ShrFunction,
    /// `std::traits::Try::branch`, the function of `?` (H.10).
    TryBranchFunction,
    /// `std::core::As::cast`, the function of `x as T` (§1.4.5).
    AsCastFunction,
    /// `std::traits::LogicalOr::logical_or`, the function of `||` (H.10).
    LogicalOrFunction,
    /// `std::traits::LogicalAnd::logical_and`, the function of `&&` (H.10).
    LogicalAndFunction,
    /// `std::traits::Add::add`, the function of `a + b` (H.10).
    AddFunction,
    /// `std::traits::Zero::ZERO`, the value `sum` starts from (H.7).
    ZeroConstant,
    /// `std::traits::Sub::sub`, the function of `a - b` (H.10).
    SubFunction,
    /// `std::traits::Mul::mul`, the function of `a * b` (H.10).
    MulFunction,
    /// `std::traits::Div::div`, the function of `a / b` (H.10).
    DivFunction,
    /// `std::traits::Rem::rem`, the function of `a % b` (H.10).
    RemFunction,
    /// `std::traits::Neg::neg`, the function of `-a` (H.10).
    NegFunction,
    /// `std::traits::PartialOrd::lt`, the function of `<` (H.10).
    LessThanFunction,
    /// `std::traits::PartialOrd::le`, the function of `<=` (H.10).
    LessEqualFunction,
    /// `std::traits::PartialOrd::gt`, the function of `>` (H.10).
    GreaterThanFunction,
    /// `std::traits::PartialOrd::ge`, the function of `>=` (H.10).
    GreaterEqualFunction,
    /// `std::core::Analysis`, the kinds of analysis (§11.1.1).
    Analysis,
    /// `std::core::Analysis::Dc`, an operating point or a DC sweep (§11.1.1).
    AnalysisDc,
    /// `std::core::Analysis::Transient`, a transient (§11.1.1).
    AnalysisTransient,
    /// `std::core::Analysis::Ac`, a small-signal sweep (§11.1.1).
    AnalysisAc,
    /// `std::core::Analysis::Noise`, a noise sweep (§11.1.1).
    AnalysisNoise,
    /// `std::core::DelayInterpolation`, how a `delay` reads its history (§14.6).
    DelayInterpolation,
    /// `std::core::DelayInterpolation::Linear`, the line through the two neighbouring points (§14.6).
    DelayInterpolationLinear,
    /// `std::core::DelayInterpolation::Quadratic`, the quadratic through them and the point before them (§14.6).
    DelayInterpolationQuadratic,
    /// `std::core::DelayInterpolation::Mixed`, the quadratic unless it leaves the range of the three values (§14.6).
    DelayInterpolationMixed,
    /// `std::core::Probe`, the probe calls `ddx` differentiates by (§14.2.2).
    Probe,
    /// `std::core::temperature`, the run's temperature (§14.4).
    Temperature,
    /// `std::core::simparam`, a session parameter (§14.4.6).
    Simparam,
    /// `std::core::analysis`, whether the analysis is of a kind (§14.4).
    AnalysisFunction,
    /// `std::core::solve`, the namespace of the functions that read the solve (§3, §14.4.2).
    CoreSolve,
    /// `std::core::solve::potential`, the potential probe (§14.1).
    Potential,
    /// `std::core::solve::flow`, the flow probe (§14.1).
    Flow,
    /// `std::core::solve::now`, the time of the solve (§14.4).
    Now,
    /// `std::core::solve::freq`, the frequency of the sweep point (§14.4).
    Frequency,
    /// `std::core::solve::gmin`, the shunt conductance (§14.4.7).
    Gmin,
    /// `std::core::solve::source_scale`, the source factor (§14.4.7).
    SourceScale,
    /// `std::core::solve::is_static`, whether the solve is an equilibrium solve (§11.1.1).
    IsStatic,
    /// `std::core::solve::is_operating_point`, whether the solve is one of an operating point (§11.1.1).
    IsOperatingPoint,
    /// `std::core::analog`, the namespace of the functions allowed in `analog` alone (§14.2.1, §14.3.1).
    CoreAnalog,
    /// `std::core::analog::ddx`, the partial derivative (§14.2).
    Ddx,
    /// `std::core::analog::ac_stim`, the small-signal stimulus (§14.3).
    AcStim,
    /// `std::core::analog::bound_step`, the cap on the next transient step (§14.10).
    BoundStep,
    /// `std::core::cross`, the located event (§13, §14.9).
    Cross,
    /// `std::core::at`, the scheduled event (§13, §14.9).
    At,
    /// `std::core::settle`, the event of the settle phase (§13 rule 17, §14.9).
    Settle,
    /// `core::panic`: the failure of the path that runs (§1 rule 11).
    Panic,
    /// `std::core::structure`, the namespace of the core modules placed where instances go (§14.5 to §14.8, §8.3.4).
    CoreStructure,
    /// `std::core::solve::ddt`, the time derivative (§14.5).
    Ddt,
    /// `std::core::solve::delay`, the delayed value (§14.6).
    Delay,
    /// `std::core::solve::limit`, the potential of a branch with its Newton step limited (§14.7).
    Limit,
    /// `std::core::structure::noise`, a noise source (§14.8).
    Noise,
    /// `std::core::solve::convolve`, a convolution with a kernel over the accepted history (§14.14).
    Convolve,
    /// `std::core::solve::last_accepted`, the value at the last accepted time point (§14.15).
    LastAccepted,
    /// `std::sequences::Range`, the type of a range expression (§1.5.11, H.6).
    Range,
    /// `std::option::Option`, the optional value (§1, §3.2, H.4).
    Option,
    /// `std::option::Option::None`, no value (§3.3).
    OptionNone,
    /// `std::option::Option::Some`, a value (§3.3).
    OptionSome,
    /// `std::numbers::Float::abs`, the absolute value (H.2).
    FloatAbs,
    /// `std::numbers::Float::sqrt`, the square root, NaN below zero (H.2).
    FloatSqrt,
    /// `std::numbers::Float::powf`, the value raised to a float power (H.2).
    FloatPowf,
    /// `std::numbers::Float::powi`, the value raised to an integer power (H.2).
    FloatPowi,
    /// `std::numbers::Float::exp`, `e` raised to the value (H.2).
    FloatExp,
    /// `std::numbers::Float::ln`, the natural logarithm (H.2).
    FloatLn,
    /// `std::numbers::Float::log10`, the base-10 logarithm (H.2).
    FloatLog10,
    /// `std::numbers::Float::log2`, the base-2 logarithm (H.2).
    FloatLog2,
    /// `std::numbers::Float::sin`, the sine, in radians (H.2).
    FloatSin,
    /// `std::numbers::Float::cos`, the cosine, in radians (H.2).
    FloatCos,
    /// `std::numbers::Float::tan`, the tangent, in radians (H.2).
    FloatTan,
    /// `std::numbers::Float::asin`, the arcsine (H.2).
    FloatAsin,
    /// `std::numbers::Float::acos`, the arccosine (H.2).
    FloatAcos,
    /// `std::numbers::Float::atan`, the arctangent (H.2).
    FloatAtan,
    /// `std::numbers::Float::atan2`, the angle of the point `(x, self)`, from `-π` to `π` (H.2).
    FloatAtan2,
    /// `std::numbers::Float::sinh`, the hyperbolic sine (H.2).
    FloatSinh,
    /// `std::numbers::Float::cosh`, the hyperbolic cosine (H.2).
    FloatCosh,
    /// `std::numbers::Float::tanh`, the hyperbolic tangent (H.2).
    FloatTanh,
    /// `std::numbers::Float::floor`, the greatest integer not above the value (H.2).
    FloatFloor,
    /// `std::numbers::Float::ceil`, the least integer not below the value (H.2).
    FloatCeil,
    /// `std::numbers::Float::round`, the nearest integer, a tie going away from zero (H.2).
    FloatRound,
    /// `std::numbers::Float::trunc`, the integer part, toward zero (H.2).
    FloatTrunc,
    /// `std::numbers::Float::fract`, the value minus its `trunc` (H.2).
    FloatFract,
    /// `std::numbers::Float::min`, the lesser of the two (H.2).
    FloatMin,
    /// `std::numbers::Float::max`, the greater of the two (H.2).
    FloatMax,
    /// `std::numbers::Float::clamp`, the value held between `lo` and `hi`; panics if `lo > hi` (H.2).
    FloatClamp,
    /// `std::numbers::Float::signum`, `1.0`, `-1.0` or NaN, by the sign of the value (H.2).
    FloatSignum,
    /// `std::numbers::Float::rem_euclid`, the remainder `r` with `0 <= r < |d|` (H.2).
    FloatRemEuclid,
    /// `std::numbers::Float::hypot`, the square root of the sum of the squares, without overflow (H.2).
    FloatHypot,
    /// `std::numbers::Float::is_nan`, whether the value is NaN (H.2).
    FloatIsNan,
    /// `std::numbers::Float::is_finite`, whether the value is neither NaN nor an infinity (H.2).
    FloatIsFinite,
    /// `std::numbers::Float::is_infinite`, whether the value is an infinity (H.2).
    FloatIsInfinite,
    /// `std::numbers::Float::copysign`, the magnitude of the value with the sign of `s` (H.2).
    FloatCopysign,
    /// `std::numbers::Float::mul_add`, `self * a + b` rounded once (H.2).
    FloatMulAdd,
    /// `std::numbers::Float::to_degrees`, the value times `180 / pi` (H.2).
    FloatToDegrees,
    /// `std::numbers::Float::to_radians`, the value times `pi / 180` (H.2).
    FloatToRadians,
    /// `std::numbers::Float::div_euclid`, the integer `q` with `x = d * q + r`, `0 <= r < |d|` (H.2).
    FloatDivEuclid,
    /// `std::numbers::Float::cbrt`, the real cube root (H.2).
    FloatCbrt,
    /// `std::numbers::Float::exp_m1`, `exp(x) - 1`, accurate near zero (H.2).
    FloatExpM1,
    /// `std::numbers::Float::ln_1p`, `ln(1 + x)`, accurate near zero (H.2).
    FloatLn1p,
    /// `std::numbers::UInt::min`, the lesser of the two (H.1).
    UnsignedMin,
    /// `std::numbers::UInt::max`, the greater of the two (H.1).
    UnsignedMax,
    /// `std::numbers::UInt::clamp`, the value held between `lo` and `hi`; panics if `lo > hi` (H.1).
    UnsignedClamp,
    /// `std::numbers::UInt::pow`, the value raised to `e`, wrapping (H.1).
    UnsignedPow,
    /// `std::numbers::UInt::rem_euclid`, the remainder `r` with `0 <= r < |d|`; panics if `d` is zero (H.1).
    UnsignedRemEuclid,
    /// `std::numbers::UInt::checked_add`, `Some` of the sum, `None` on overflow (H.1).
    UnsignedCheckedAdd,
    /// `std::numbers::UInt::checked_sub`, `Some` of the difference, `None` on overflow (H.1).
    UnsignedCheckedSub,
    /// `std::numbers::UInt::checked_mul`, `Some` of the product, `None` on overflow (H.1).
    UnsignedCheckedMul,
    /// `std::numbers::UInt::saturating_add`, the sum, clamped at the bounds of the type (H.1).
    UnsignedSaturatingAdd,
    /// `std::numbers::UInt::saturating_sub`, the difference, clamped at the bounds of the type (H.1).
    UnsignedSaturatingSub,
    /// `std::numbers::UInt::saturating_mul`, the product, clamped at the bounds of the type (H.1).
    UnsignedSaturatingMul,
    /// `std::numbers::UInt::abs_diff`, the distance of the two as `UInt<N>`, never wrapping (H.1).
    UnsignedAbsDiff,
    /// `std::numbers::UInt::wrapping_add`, the sum modulo `2^N` (H.1).
    UnsignedWrappingAdd,
    /// `std::numbers::UInt::wrapping_sub`, the difference modulo `2^N` (H.1).
    UnsignedWrappingSub,
    /// `std::numbers::UInt::wrapping_mul`, the product modulo `2^N` (H.1).
    UnsignedWrappingMul,
    /// `std::numbers::UInt::leading_zeros`, the zero bits above the highest set bit (H.1).
    UnsignedLeadingZeros,
    /// `std::numbers::UInt::trailing_zeros`, the zero bits below the lowest set bit (H.1).
    UnsignedTrailingZeros,
    /// `std::numbers::UInt::count_ones`, the set bits (H.1).
    UnsignedCountOnes,
    /// `std::numbers::UInt::rotate_left`, the `N` bits rotated toward the high end (H.1).
    UnsignedRotateLeft,
    /// `std::numbers::UInt::rotate_right`, the `N` bits rotated toward the low end (H.1).
    UnsignedRotateRight,
    /// `std::numbers::UInt::div_euclid`, the integer `q` with `x = q * d + r`, `0 <= r < |d|`; panics if `d` is zero (H.1).
    UnsignedDivEuclid,
    /// `std::numbers::Int::abs`, the absolute value; the least value wraps to itself (H.1).
    SignedAbs,
    /// `std::numbers::Int::signum`, `-1`, `0` or `1`, by the sign of the value (H.1).
    SignedSignum,
    /// `std::numbers::Int::min`, the lesser of the two (H.1).
    SignedMin,
    /// `std::numbers::Int::max`, the greater of the two (H.1).
    SignedMax,
    /// `std::numbers::Int::clamp`, the value held between `lo` and `hi`; panics if `lo > hi` (H.1).
    SignedClamp,
    /// `std::numbers::Int::pow`, the value raised to `e`, wrapping (H.1).
    SignedPow,
    /// `std::numbers::Int::rem_euclid`, the remainder `r` with `0 <= r < |d|`; panics if `d` is zero (H.1).
    SignedRemEuclid,
    /// `std::numbers::Int::checked_add`, `Some` of the sum, `None` on overflow (H.1).
    SignedCheckedAdd,
    /// `std::numbers::Int::checked_sub`, `Some` of the difference, `None` on overflow (H.1).
    SignedCheckedSub,
    /// `std::numbers::Int::checked_mul`, `Some` of the product, `None` on overflow (H.1).
    SignedCheckedMul,
    /// `std::numbers::Int::saturating_add`, the sum, clamped at the bounds of the type (H.1).
    SignedSaturatingAdd,
    /// `std::numbers::Int::saturating_sub`, the difference, clamped at the bounds of the type (H.1).
    SignedSaturatingSub,
    /// `std::numbers::Int::saturating_mul`, the product, clamped at the bounds of the type (H.1).
    SignedSaturatingMul,
    /// `std::numbers::Int::abs_diff`, the distance of the two as `UInt<N>`, never wrapping (H.1).
    SignedAbsDiff,
    /// `std::numbers::Int::wrapping_add`, the sum modulo `2^N` (H.1).
    SignedWrappingAdd,
    /// `std::numbers::Int::wrapping_sub`, the difference modulo `2^N` (H.1).
    SignedWrappingSub,
    /// `std::numbers::Int::wrapping_mul`, the product modulo `2^N` (H.1).
    SignedWrappingMul,
    /// `std::numbers::Int::leading_zeros`, the zero bits above the highest set bit (H.1).
    SignedLeadingZeros,
    /// `std::numbers::Int::trailing_zeros`, the zero bits below the lowest set bit (H.1).
    SignedTrailingZeros,
    /// `std::numbers::Int::count_ones`, the set bits (H.1).
    SignedCountOnes,
    /// `std::numbers::Int::rotate_left`, the `N` bits rotated toward the high end (H.1).
    SignedRotateLeft,
    /// `std::numbers::Int::rotate_right`, the `N` bits rotated toward the low end (H.1).
    SignedRotateRight,
    /// `std::numbers::Int::div_euclid`, the integer `q` with `x = q * d + r`, `0 <= r < |d|`; panics if `d` is zero (H.1).
    SignedDivEuclid,
    /// `std::numbers::bool::then`, `Some(f())` when true, `None` otherwise; `f` is called only when true (H.3).
    BoolThen,
    /// `std::numbers::bool::then_some`, `Some(v)` when true, `None` otherwise (H.3).
    BoolThenSome,
    /// `std::option::Option::is_some`, whether the value is a `Some` (H.4).
    OptionIsSome,
    /// `std::option::Option::is_none`, whether the value is `None` (H.4).
    OptionIsNone,
    /// `std::option::Option::unwrap`, the payload of a `Some`; panics on `None` (§1 rule 11) (H.4).
    OptionUnwrap,
    /// `std::option::Option::unwrap_or`, the payload of a `Some`, `d` on `None`; `d` is always evaluated (H.4).
    OptionUnwrapOr,
    /// `std::option::Option::unwrap_or_else`, the payload of a `Some`, `f()` on `None`; `f` is called only then (H.4).
    OptionUnwrapOrElse,
    /// `std::option::Option::map`, `Some(f(v))` for `Some(v)`, `None` for `None` (H.4).
    OptionMap,
    /// `std::option::Option::and_then`, `f(v)` for `Some(v)`, `None` for `None` (H.4).
    OptionAndThen,
    /// `std::option::Option::or`, the value when it is a `Some`, `o` otherwise (H.4).
    OptionOr,
    /// `std::sequences::[T; N]::len`, the number of elements, `N` (H.5).
    ArrayLen,
    /// `std::sequences::[T; N]::is_empty`, whether the array has no element (H.5).
    ArrayIsEmpty,
    /// `std::sequences::[T; N]::iter`, the elements from index 0 upwards, as an iterator that `rev` reverses (H.7 rule 3) (H.5).
    ArrayIter,
    /// `std::sequences::[T; N]::contains`, whether some element equals `x` under `==`; `T` implements `PartialEq` (H.5).
    ArrayContains,
    /// `std::sequences::[T; N]::first`, `Some` of element 0, `None` for an empty array (H.5).
    ArrayFirst,
    /// `std::sequences::[T; N]::last`, `Some` of the last element, `None` for an empty array (H.5).
    ArrayLast,
    /// `std::sequences::[T; N]::get`, `Some` of element `i`, `None` past the end; it never panics (H.5).
    ArrayGet,
    /// `std::sequences::Range::contains`, whether `x` lies between the bounds the range has (H.6).
    RangeContains,
    /// `std::sequences::Range::is_empty`, whether no value lies between the bounds (H.6).
    RangeIsEmpty,
    /// `std::sequences::Range::rev`, the elements of an integer range from the last to the first (H.6 rule 3, H.7 rule 3).
    RangeRev,
    /// `std::sequences::Range::map`, `f(x)` for each element of an integer range, which stays reversible (H.6 rule 3, H.7 rule 3).
    RangeMap,
    /// `std::sequences::Range::enumerate`, `(k, x)` over an integer range, which stays reversible (H.7 rule 3).
    RangeEnumerate,
    /// `std::sequences::Range::zip`, the pairs of an integer range with another source, reversible when both are (H.7 rule 3).
    RangeZip,
    /// `std::sequences::Range::filter`: the elements of an integer range for which `f` is true (H.7).
    RangeFilter,
    /// `std::sequences::Range::fold`: `init` replaced by `f(acc, x)` for each element of an integer range (H.7).
    RangeFold,
    /// `std::sequences::Range::count`: the number of elements of an integer range (H.7).
    RangeCount,
    /// `std::sequences::Range::any`: whether `f` is true for some element of an integer range (H.7).
    RangeAny,
    /// `std::sequences::Range::all`: whether `f` is true for every element of an integer range (H.7).
    RangeAll,
    /// `std::sequences::Range::sum`: the elements of an integer range added with `+` from `T::ZERO` (H.7).
    RangeSum,
    /// `std::sequences::Iterator::map`, `f(x)` for each element `x` (H.7).
    IteratorMap,
    /// `std::sequences::Iterator::filter`, the elements for which `f` is true (H.7).
    IteratorFilter,
    /// `std::sequences::Iterator::fold`, `init` replaced by `f(acc, x)` for each element, the last `acc` (H.7).
    IteratorFold,
    /// `std::sequences::Iterator::sum`, the elements added with `+` from zero; `T` is an integer or a float type (H.7).
    IteratorSum,
    /// `std::sequences::Iterator::count`, the number of elements (H.7).
    IteratorCount,
    /// `std::sequences::Iterator::zip`, the pairs of the elements at the same position, ending when either ends (H.7).
    IteratorZip,
    /// `std::sequences::Iterator::enumerate`, `(k, x)` with `k` counting from 0 (H.7).
    IteratorEnumerate,
    /// `std::sequences::Iterator::rev`, the same elements from the last to the first, on an iterator H.7 rule 3 allows (H.7).
    IteratorRev,
    /// `std::sequences::Iterator::any`, whether `f` is true for some element, stopping at the first (H.7).
    IteratorAny,
    /// `std::sequences::Iterator::all`, whether `f` is true for every element, stopping at the first for which it is false (H.7).
    IteratorAll,
    /// `std::core::bool`, the truth value (§1.2).
    Bool,
    /// `std::core::str`, the string (§1.2.9).
    Str,
    /// `std::core::Event`, the event type (§13).
    Event,
    /// `std::core::UInt`, the unsigned integers `UInt<N>` (§1.1.2); `uN` and `usize` name it with a width.
    UnsignedFamily,
    /// `std::core::Int`, the signed integers `Int<N>` (§1.1.2); `iN` and `isize` name it with a width.
    SignedFamily,
    /// `std::core::Float`, the IEEE 754 floats `Float<N>` (§1.1.4); `fN` names it with a width.
    FloatFamily,
    /// `std::core::Nature`, the bound of a parameter that stands for a nature (§4).
    NatureBound,
    /// `std::core::Fn`, the callable bound (§3).
    FnBound,
    /// `std::core::Changes::changed`, whether a carrier's value changed at the instant (§14.9).
    ChangesChanged,
    /// `std::core::Changes::prev`, a carrier's value before the instant (§14.12).
    ChangesPrevious,
    /// `std::core::Shared::others`, the value the other drives of a resolved carrier combine into (§14.12).
    SharedOthers,
    /// `std::core::Conserved::inflow`, the flow into a port (§14.1).
    ConservedInflow,
    /// `std::core::InstanceMultiplicity::count`, the number of copies an instance stands for (§8.5.6).
    InstanceMultiplicityCount,
    /// `std::sequences::Iterator`, the type of an iterator (H.7).
    Iterator,
}

impl LanguageItem {
    /// Every language item with the path of its declaration from the root of `std` and the shape that declaration has,
    /// one row per item.
    pub const PATHS: [(LanguageItem, &'static str, ItemShape); 256] = [
        (LanguageItem::ParseTable, "io::parse_table", ItemShape::Function),
        (LanguageItem::ParseHex, "io::parse_hex", ItemShape::Function),
        (LanguageItem::TableModel, "analog::table_model", ItemShape::Function),
        (LanguageItem::LogicFunction, "values::logic", ItemShape::Function),
        (LanguageItem::MatchesBits, "values::matches_bits", ItemShape::Function),
        (LanguageItem::Logic, "logic::Logic", ItemShape::Struct),
        (LanguageItem::RecordValue, "records::RecordValue", ItemShape::Trait),
        (LanguageItem::RecordFields, "core::RecordFields", ItemShape::Trait),
        (LanguageItem::EnumWithoutFields, "core::EnumWithoutFields", ItemShape::Trait),
        (LanguageItem::Emit, "records::emit", ItemShape::Function),
        (LanguageItem::Finish, "io::finish", ItemShape::Function),
        (LanguageItem::Check, "io::check", ItemShape::Function),
        (LanguageItem::IncludeStr, "io::include_str", ItemShape::Function),
        (LanguageItem::Repr, "traits::Repr", ItemShape::Trait),
        (LanguageItem::ReprWidth, "traits::Repr::WIDTH", ItemShape::Const),
        (LanguageItem::ReprEncode, "traits::Repr::encode", ItemShape::Function),
        (LanguageItem::ReprDecode, "traits::Repr::decode", ItemShape::Function),
        (LanguageItem::PartialEq, "traits::PartialEq", ItemShape::Trait),
        (LanguageItem::Eq, "traits::Eq", ItemShape::Trait),
        (LanguageItem::PartialOrd, "traits::PartialOrd", ItemShape::Trait),
        (LanguageItem::Ord, "traits::Ord", ItemShape::Trait),
        (LanguageItem::Default, "traits::Default", ItemShape::Trait),
        (LanguageItem::Debug, "traits::Debug", ItemShape::Trait),
        (LanguageItem::Hash, "traits::Hash", ItemShape::Trait),
        (LanguageItem::From, "traits::From", ItemShape::Trait),
        (LanguageItem::BitAnd, "traits::BitAnd", ItemShape::Trait),
        (LanguageItem::BitOr, "traits::BitOr", ItemShape::Trait),
        (LanguageItem::BitXor, "traits::BitXor", ItemShape::Trait),
        (LanguageItem::Not, "traits::Not", ItemShape::Trait),
        (LanguageItem::LogicalOr, "traits::LogicalOr", ItemShape::Trait),
        (LanguageItem::LogicalAnd, "traits::LogicalAnd", ItemShape::Trait),
        (LanguageItem::Try, "traits::Try", ItemShape::Trait),
        (LanguageItem::As, "core::As", ItemShape::Trait),
        (LanguageItem::Shl, "traits::Shl", ItemShape::Trait),
        (LanguageItem::Shr, "traits::Shr", ItemShape::Trait),
        (LanguageItem::Add, "traits::Add", ItemShape::Trait),
        (LanguageItem::Sub, "traits::Sub", ItemShape::Trait),
        (LanguageItem::Mul, "traits::Mul", ItemShape::Trait),
        (LanguageItem::Div, "traits::Div", ItemShape::Trait),
        (LanguageItem::Rem, "traits::Rem", ItemShape::Trait),
        (LanguageItem::Neg, "traits::Neg", ItemShape::Trait),
        (LanguageItem::Resolve, "traits::Resolve", ItemShape::Trait),
        (LanguageItem::DiscreteCapability, "core::Discrete", ItemShape::Trait),
        (LanguageItem::PotentialCapability, "core::Potential", ItemShape::Trait),
        (LanguageItem::FlowCapability, "core::Flow", ItemShape::Trait),
        (LanguageItem::TableRow, "io::TableRow", ItemShape::Trait),
        (LanguageItem::Integer, "io::Integer", ItemShape::Trait),
        (LanguageItem::DefaultFunction, "traits::Default::default", ItemShape::Function),
        (LanguageItem::Omittable, "traits::Omittable", ItemShape::Trait),
        (LanguageItem::OmittableOmitted, "traits::Omittable::omitted", ItemShape::Function),
        (LanguageItem::Lift, "traits::Lift", ItemShape::Trait),
        (LanguageItem::LiftLift, "traits::Lift::lift", ItemShape::Function),
        (LanguageItem::ResolveFunction, "traits::Resolve::resolve", ItemShape::Function),
        (LanguageItem::Prelude, "prelude", ItemShape::Namespace),
        (LanguageItem::FromFunction, "traits::From::from", ItemShape::Function),
        (LanguageItem::EqualFunction, "traits::PartialEq::eq", ItemShape::Function),
        (LanguageItem::NotEqualFunction, "traits::PartialEq::ne", ItemShape::Function),
        (LanguageItem::BitAndFunction, "traits::BitAnd::bitand", ItemShape::Function),
        (LanguageItem::BitOrFunction, "traits::BitOr::bitor", ItemShape::Function),
        (LanguageItem::BitXorFunction, "traits::BitXor::bitxor", ItemShape::Function),
        (LanguageItem::NotFunction, "traits::Not::not", ItemShape::Function),
        (LanguageItem::ShlFunction, "traits::Shl::shl", ItemShape::Function),
        (LanguageItem::ShrFunction, "traits::Shr::shr", ItemShape::Function),
        (LanguageItem::TryBranchFunction, "traits::Try::branch", ItemShape::Function),
        (LanguageItem::AsCastFunction, "core::As::cast", ItemShape::Function),
        (LanguageItem::LogicalOrFunction, "traits::LogicalOr::logical_or", ItemShape::Function),
        (LanguageItem::LogicalAndFunction, "traits::LogicalAnd::logical_and", ItemShape::Function),
        (LanguageItem::AddFunction, "traits::Add::add", ItemShape::Function),
        (LanguageItem::ZeroConstant, "traits::Zero::ZERO", ItemShape::Const),
        (LanguageItem::SubFunction, "traits::Sub::sub", ItemShape::Function),
        (LanguageItem::MulFunction, "traits::Mul::mul", ItemShape::Function),
        (LanguageItem::DivFunction, "traits::Div::div", ItemShape::Function),
        (LanguageItem::RemFunction, "traits::Rem::rem", ItemShape::Function),
        (LanguageItem::NegFunction, "traits::Neg::neg", ItemShape::Function),
        (LanguageItem::LessThanFunction, "traits::PartialOrd::lt", ItemShape::Function),
        (LanguageItem::LessEqualFunction, "traits::PartialOrd::le", ItemShape::Function),
        (LanguageItem::GreaterThanFunction, "traits::PartialOrd::gt", ItemShape::Function),
        (LanguageItem::GreaterEqualFunction, "traits::PartialOrd::ge", ItemShape::Function),
        (LanguageItem::Analysis, "core::Analysis", ItemShape::Enum),
        (LanguageItem::AnalysisDc, "core::Analysis::Dc", ItemShape::Variant),
        (LanguageItem::AnalysisTransient, "core::Analysis::Transient", ItemShape::Variant),
        (LanguageItem::AnalysisAc, "core::Analysis::Ac", ItemShape::Variant),
        (LanguageItem::AnalysisNoise, "core::Analysis::Noise", ItemShape::Variant),
        (LanguageItem::DelayInterpolation, "core::DelayInterpolation", ItemShape::Enum),
        (LanguageItem::DelayInterpolationLinear, "core::DelayInterpolation::Linear", ItemShape::Variant),
        (LanguageItem::DelayInterpolationQuadratic, "core::DelayInterpolation::Quadratic", ItemShape::Variant),
        (LanguageItem::DelayInterpolationMixed, "core::DelayInterpolation::Mixed", ItemShape::Variant),
        (LanguageItem::Probe, "core::Probe", ItemShape::Trait),
        (LanguageItem::Temperature, "core::temperature", ItemShape::Function),
        (LanguageItem::Simparam, "core::simparam", ItemShape::Function),
        (LanguageItem::AnalysisFunction, "core::analysis", ItemShape::Function),
        (LanguageItem::CoreSolve, "core::solve", ItemShape::Namespace),
        (LanguageItem::Potential, "core::solve::potential", ItemShape::Function),
        (LanguageItem::Flow, "core::solve::flow", ItemShape::Function),
        (LanguageItem::Now, "core::solve::now", ItemShape::Function),
        (LanguageItem::Frequency, "core::solve::freq", ItemShape::Function),
        (LanguageItem::Gmin, "core::solve::gmin", ItemShape::Function),
        (LanguageItem::SourceScale, "core::solve::source_scale", ItemShape::Function),
        (LanguageItem::IsStatic, "core::solve::is_static", ItemShape::Function),
        (LanguageItem::IsOperatingPoint, "core::solve::is_operating_point", ItemShape::Function),
        (LanguageItem::CoreAnalog, "core::analog", ItemShape::Namespace),
        (LanguageItem::Ddx, "core::analog::ddx", ItemShape::Function),
        (LanguageItem::AcStim, "core::analog::ac_stim", ItemShape::Function),
        (LanguageItem::BoundStep, "core::analog::bound_step", ItemShape::Function),
        (LanguageItem::Cross, "core::cross", ItemShape::Function),
        (LanguageItem::At, "core::at", ItemShape::Module),
        (LanguageItem::Settle, "core::settle", ItemShape::Function),
        (LanguageItem::Panic, "core::panic", ItemShape::Function),
        (LanguageItem::CoreStructure, "core::structure", ItemShape::Namespace),
        (LanguageItem::Ddt, "core::solve::ddt", ItemShape::Function),
        (LanguageItem::Delay, "core::solve::delay", ItemShape::Function),
        (LanguageItem::Limit, "core::solve::limit", ItemShape::Function),
        (LanguageItem::Noise, "core::structure::noise", ItemShape::Module),
        (LanguageItem::Convolve, "core::solve::convolve", ItemShape::Function),
        (LanguageItem::LastAccepted, "core::solve::last_accepted", ItemShape::Function),
        (LanguageItem::Range, "sequences::Range", ItemShape::Struct),
        (LanguageItem::Option, "option::Option", ItemShape::Enum),
        (LanguageItem::OptionNone, "option::Option::None", ItemShape::Variant),
        (LanguageItem::OptionSome, "option::Option::Some", ItemShape::Variant),
        (LanguageItem::FloatAbs, "numbers::Float::abs", ItemShape::Method),
        (LanguageItem::FloatSqrt, "numbers::Float::sqrt", ItemShape::Method),
        (LanguageItem::FloatPowf, "numbers::Float::powf", ItemShape::Method),
        (LanguageItem::FloatPowi, "numbers::Float::powi", ItemShape::Method),
        (LanguageItem::FloatExp, "numbers::Float::exp", ItemShape::Method),
        (LanguageItem::FloatLn, "numbers::Float::ln", ItemShape::Method),
        (LanguageItem::FloatLog10, "numbers::Float::log10", ItemShape::Method),
        (LanguageItem::FloatLog2, "numbers::Float::log2", ItemShape::Method),
        (LanguageItem::FloatSin, "numbers::Float::sin", ItemShape::Method),
        (LanguageItem::FloatCos, "numbers::Float::cos", ItemShape::Method),
        (LanguageItem::FloatTan, "numbers::Float::tan", ItemShape::Method),
        (LanguageItem::FloatAsin, "numbers::Float::asin", ItemShape::Method),
        (LanguageItem::FloatAcos, "numbers::Float::acos", ItemShape::Method),
        (LanguageItem::FloatAtan, "numbers::Float::atan", ItemShape::Method),
        (LanguageItem::FloatAtan2, "numbers::Float::atan2", ItemShape::Method),
        (LanguageItem::FloatSinh, "numbers::Float::sinh", ItemShape::Method),
        (LanguageItem::FloatCosh, "numbers::Float::cosh", ItemShape::Method),
        (LanguageItem::FloatTanh, "numbers::Float::tanh", ItemShape::Method),
        (LanguageItem::FloatFloor, "numbers::Float::floor", ItemShape::Method),
        (LanguageItem::FloatCeil, "numbers::Float::ceil", ItemShape::Method),
        (LanguageItem::FloatRound, "numbers::Float::round", ItemShape::Method),
        (LanguageItem::FloatTrunc, "numbers::Float::trunc", ItemShape::Method),
        (LanguageItem::FloatFract, "numbers::Float::fract", ItemShape::Method),
        (LanguageItem::FloatMin, "numbers::Float::min", ItemShape::Method),
        (LanguageItem::FloatMax, "numbers::Float::max", ItemShape::Method),
        (LanguageItem::FloatClamp, "numbers::Float::clamp", ItemShape::Method),
        (LanguageItem::FloatSignum, "numbers::Float::signum", ItemShape::Method),
        (LanguageItem::FloatRemEuclid, "numbers::Float::rem_euclid", ItemShape::Method),
        (LanguageItem::FloatHypot, "numbers::Float::hypot", ItemShape::Method),
        (LanguageItem::FloatIsNan, "numbers::Float::is_nan", ItemShape::Method),
        (LanguageItem::FloatIsFinite, "numbers::Float::is_finite", ItemShape::Method),
        (LanguageItem::FloatIsInfinite, "numbers::Float::is_infinite", ItemShape::Method),
        (LanguageItem::FloatCopysign, "numbers::Float::copysign", ItemShape::Method),
        (LanguageItem::FloatMulAdd, "numbers::Float::mul_add", ItemShape::Method),
        (LanguageItem::FloatToDegrees, "numbers::Float::to_degrees", ItemShape::Method),
        (LanguageItem::FloatToRadians, "numbers::Float::to_radians", ItemShape::Method),
        (LanguageItem::FloatDivEuclid, "numbers::Float::div_euclid", ItemShape::Method),
        (LanguageItem::FloatCbrt, "numbers::Float::cbrt", ItemShape::Method),
        (LanguageItem::FloatExpM1, "numbers::Float::exp_m1", ItemShape::Method),
        (LanguageItem::FloatLn1p, "numbers::Float::ln_1p", ItemShape::Method),
        (LanguageItem::UnsignedMin, "numbers::UInt::min", ItemShape::Method),
        (LanguageItem::UnsignedMax, "numbers::UInt::max", ItemShape::Method),
        (LanguageItem::UnsignedClamp, "numbers::UInt::clamp", ItemShape::Method),
        (LanguageItem::UnsignedPow, "numbers::UInt::pow", ItemShape::Method),
        (LanguageItem::UnsignedRemEuclid, "numbers::UInt::rem_euclid", ItemShape::Method),
        (LanguageItem::UnsignedCheckedAdd, "numbers::UInt::checked_add", ItemShape::Method),
        (LanguageItem::UnsignedCheckedSub, "numbers::UInt::checked_sub", ItemShape::Method),
        (LanguageItem::UnsignedCheckedMul, "numbers::UInt::checked_mul", ItemShape::Method),
        (LanguageItem::UnsignedSaturatingAdd, "numbers::UInt::saturating_add", ItemShape::Method),
        (LanguageItem::UnsignedSaturatingSub, "numbers::UInt::saturating_sub", ItemShape::Method),
        (LanguageItem::UnsignedSaturatingMul, "numbers::UInt::saturating_mul", ItemShape::Method),
        (LanguageItem::UnsignedAbsDiff, "numbers::UInt::abs_diff", ItemShape::Method),
        (LanguageItem::UnsignedWrappingAdd, "numbers::UInt::wrapping_add", ItemShape::Method),
        (LanguageItem::UnsignedWrappingSub, "numbers::UInt::wrapping_sub", ItemShape::Method),
        (LanguageItem::UnsignedWrappingMul, "numbers::UInt::wrapping_mul", ItemShape::Method),
        (LanguageItem::UnsignedLeadingZeros, "numbers::UInt::leading_zeros", ItemShape::Method),
        (LanguageItem::UnsignedTrailingZeros, "numbers::UInt::trailing_zeros", ItemShape::Method),
        (LanguageItem::UnsignedCountOnes, "numbers::UInt::count_ones", ItemShape::Method),
        (LanguageItem::UnsignedRotateLeft, "numbers::UInt::rotate_left", ItemShape::Method),
        (LanguageItem::UnsignedRotateRight, "numbers::UInt::rotate_right", ItemShape::Method),
        (LanguageItem::UnsignedDivEuclid, "numbers::UInt::div_euclid", ItemShape::Method),
        (LanguageItem::SignedAbs, "numbers::Int::abs", ItemShape::Method),
        (LanguageItem::SignedSignum, "numbers::Int::signum", ItemShape::Method),
        (LanguageItem::SignedMin, "numbers::Int::min", ItemShape::Method),
        (LanguageItem::SignedMax, "numbers::Int::max", ItemShape::Method),
        (LanguageItem::SignedClamp, "numbers::Int::clamp", ItemShape::Method),
        (LanguageItem::SignedPow, "numbers::Int::pow", ItemShape::Method),
        (LanguageItem::SignedRemEuclid, "numbers::Int::rem_euclid", ItemShape::Method),
        (LanguageItem::SignedCheckedAdd, "numbers::Int::checked_add", ItemShape::Method),
        (LanguageItem::SignedCheckedSub, "numbers::Int::checked_sub", ItemShape::Method),
        (LanguageItem::SignedCheckedMul, "numbers::Int::checked_mul", ItemShape::Method),
        (LanguageItem::SignedSaturatingAdd, "numbers::Int::saturating_add", ItemShape::Method),
        (LanguageItem::SignedSaturatingSub, "numbers::Int::saturating_sub", ItemShape::Method),
        (LanguageItem::SignedSaturatingMul, "numbers::Int::saturating_mul", ItemShape::Method),
        (LanguageItem::SignedAbsDiff, "numbers::Int::abs_diff", ItemShape::Method),
        (LanguageItem::SignedWrappingAdd, "numbers::Int::wrapping_add", ItemShape::Method),
        (LanguageItem::SignedWrappingSub, "numbers::Int::wrapping_sub", ItemShape::Method),
        (LanguageItem::SignedWrappingMul, "numbers::Int::wrapping_mul", ItemShape::Method),
        (LanguageItem::SignedLeadingZeros, "numbers::Int::leading_zeros", ItemShape::Method),
        (LanguageItem::SignedTrailingZeros, "numbers::Int::trailing_zeros", ItemShape::Method),
        (LanguageItem::SignedCountOnes, "numbers::Int::count_ones", ItemShape::Method),
        (LanguageItem::SignedRotateLeft, "numbers::Int::rotate_left", ItemShape::Method),
        (LanguageItem::SignedRotateRight, "numbers::Int::rotate_right", ItemShape::Method),
        (LanguageItem::SignedDivEuclid, "numbers::Int::div_euclid", ItemShape::Method),
        (LanguageItem::BoolThen, "numbers::bool::then", ItemShape::Method),
        (LanguageItem::BoolThenSome, "numbers::bool::then_some", ItemShape::Method),
        (LanguageItem::OptionIsSome, "option::Option::is_some", ItemShape::Method),
        (LanguageItem::OptionIsNone, "option::Option::is_none", ItemShape::Method),
        (LanguageItem::OptionUnwrap, "option::Option::unwrap", ItemShape::Method),
        (LanguageItem::OptionUnwrapOr, "option::Option::unwrap_or", ItemShape::Method),
        (LanguageItem::OptionUnwrapOrElse, "option::Option::unwrap_or_else", ItemShape::Method),
        (LanguageItem::OptionMap, "option::Option::map", ItemShape::Method),
        (LanguageItem::OptionAndThen, "option::Option::and_then", ItemShape::Method),
        (LanguageItem::OptionOr, "option::Option::or", ItemShape::Method),
        (LanguageItem::ArrayLen, "sequences::[T; N]::len", ItemShape::Method),
        (LanguageItem::ArrayIsEmpty, "sequences::[T; N]::is_empty", ItemShape::Method),
        (LanguageItem::ArrayIter, "sequences::[T; N]::iter", ItemShape::Method),
        (LanguageItem::ArrayContains, "sequences::[T; N]::contains", ItemShape::Method),
        (LanguageItem::ArrayFirst, "sequences::[T; N]::first", ItemShape::Method),
        (LanguageItem::ArrayLast, "sequences::[T; N]::last", ItemShape::Method),
        (LanguageItem::ArrayGet, "sequences::[T; N]::get", ItemShape::Method),
        (LanguageItem::RangeContains, "sequences::Range::contains", ItemShape::Method),
        (LanguageItem::RangeIsEmpty, "sequences::Range::is_empty", ItemShape::Method),
        (LanguageItem::RangeRev, "sequences::Range::rev", ItemShape::Method),
        (LanguageItem::RangeMap, "sequences::Range::map", ItemShape::Method),
        (LanguageItem::RangeEnumerate, "sequences::Range::enumerate", ItemShape::Method),
        (LanguageItem::RangeZip, "sequences::Range::zip", ItemShape::Method),
        (LanguageItem::RangeFilter, "sequences::Range::filter", ItemShape::Method),
        (LanguageItem::RangeFold, "sequences::Range::fold", ItemShape::Method),
        (LanguageItem::RangeCount, "sequences::Range::count", ItemShape::Method),
        (LanguageItem::RangeAny, "sequences::Range::any", ItemShape::Method),
        (LanguageItem::RangeAll, "sequences::Range::all", ItemShape::Method),
        (LanguageItem::RangeSum, "sequences::Range::sum", ItemShape::Method),
        (LanguageItem::IteratorMap, "sequences::Iterator::map", ItemShape::Method),
        (LanguageItem::IteratorFilter, "sequences::Iterator::filter", ItemShape::Method),
        (LanguageItem::IteratorFold, "sequences::Iterator::fold", ItemShape::Method),
        (LanguageItem::IteratorSum, "sequences::Iterator::sum", ItemShape::Method),
        (LanguageItem::IteratorCount, "sequences::Iterator::count", ItemShape::Method),
        (LanguageItem::IteratorZip, "sequences::Iterator::zip", ItemShape::Method),
        (LanguageItem::IteratorEnumerate, "sequences::Iterator::enumerate", ItemShape::Method),
        (LanguageItem::IteratorRev, "sequences::Iterator::rev", ItemShape::Method),
        (LanguageItem::IteratorAny, "sequences::Iterator::any", ItemShape::Method),
        (LanguageItem::IteratorAll, "sequences::Iterator::all", ItemShape::Method),
        (LanguageItem::Bool, "core::bool", ItemShape::Struct),
        (LanguageItem::Str, "core::str", ItemShape::Struct),
        (LanguageItem::Event, "core::Event", ItemShape::Struct),
        (LanguageItem::UnsignedFamily, "core::UInt", ItemShape::Struct),
        (LanguageItem::SignedFamily, "core::Int", ItemShape::Struct),
        (LanguageItem::FloatFamily, "core::Float", ItemShape::Struct),
        (LanguageItem::NatureBound, "core::Nature", ItemShape::Trait),
        (LanguageItem::FnBound, "core::Fn", ItemShape::Trait),
        (LanguageItem::ChangesChanged, "core::Changes::changed", ItemShape::Function),
        (LanguageItem::ChangesPrevious, "core::Changes::prev", ItemShape::Function),
        (LanguageItem::SharedOthers, "core::Shared::others", ItemShape::Function),
        (LanguageItem::ConservedInflow, "core::Conserved::inflow", ItemShape::Function),
        (LanguageItem::InstanceMultiplicityCount, "core::InstanceMultiplicity::count", ItemShape::Function),
        (LanguageItem::Iterator, "sequences::Iterator", ItemShape::Struct),
    ];

    /// Compile-time proof that [`LanguageItem::PATHS`] holds the items in declaration order, so that `path` indexes it by
    /// the variant: a row out of place, repeated or missing does not build. A variant is added before `Iterator`, the last one, or
    /// `Iterator` moves and this proof moves with it.
    const PATHS_IN_DECLARATION_ORDER: () = {
        let mut row = 0;
        while row < LanguageItem::PATHS.len() {
            assert!(LanguageItem::PATHS[row].0 as usize == row, "`LanguageItem::PATHS` rows follow the variants' declaration order");
            row += 1;
        }
        assert!(LanguageItem::Iterator as usize + 1 == LanguageItem::PATHS.len(), "every variant up to the last (`Iterator`) has a row in `LanguageItem::PATHS`");
    };

    /// The reserved stream this item is the writer of: `finish` writes `sim`, `check` writes `checks`.
    pub fn reserved_stream(self) -> Option<piperine_ir::ReservedStream> {
        match self {
            LanguageItem::Finish => Some(piperine_ir::ReservedStream::Simulation),
            LanguageItem::Check => Some(piperine_ir::ReservedStream::Checks),
            _ => None,
        }
    }

    /// Whether this item is an `extern` function whose signature the checker types as it is declared: the writers of the
    /// reserved streams and `include_str`, which the engine runs (§19, §20), and the intrinsic methods of Appendix H.
    pub fn is_typed_as_declared(self) -> bool {
        self.reserved_stream().is_some() || self == LanguageItem::IncludeStr || self.is_method()
    }

    /// Whether this item is one of the five functions of `std` that read the characters of a `str` (§22.1.4, §22.2.15, §22.6.4):
    /// `matches_bits`, `logic`, `table_model`, `parse_table` and `parse_hex`, which the elaboration runs.
    pub fn reads_text(self) -> bool {
        matches!(self, LanguageItem::ParseTable | LanguageItem::ParseHex | LanguageItem::TableModel | LanguageItem::LogicFunction | LanguageItem::MatchesBits)
    }

    /// Whether a call of this item writes a record: `emit`, or the writer of a reserved stream.
    pub fn writes_record(self) -> bool {
        self == LanguageItem::Emit || self.reserved_stream().is_some()
    }

    /// Every language item, in declaration order.
    pub fn all() -> impl Iterator<Item = LanguageItem> {
        LanguageItem::PATHS.iter().map(|(item, _, _)| *item)
    }

    /// The path of the item's declaration from the root of `std`.
    pub fn path(self) -> &'static str {
        let () = LanguageItem::PATHS_IN_DECLARATION_ORDER;
        LanguageItem::PATHS[self as usize].1
    }

    /// Whether the item is one of the core functions `std/core.msl` declares (§14).
    pub fn is_core_function(self) -> bool {
        matches!(
            self,
            LanguageItem::Temperature
                | LanguageItem::Simparam
                | LanguageItem::AnalysisFunction
                | LanguageItem::Potential
                | LanguageItem::Flow
                | LanguageItem::Now
                | LanguageItem::Frequency
                | LanguageItem::Gmin
                | LanguageItem::SourceScale
                | LanguageItem::IsStatic
                | LanguageItem::IsOperatingPoint
                | LanguageItem::Ddx
                | LanguageItem::AcStim
                | LanguageItem::BoundStep
                | LanguageItem::Settle
                | LanguageItem::Panic
        ) || self.reads_a_carrier()
    }

    /// Whether the item is one of the core functions over a carrier (§14 rule 3a): the ones that read its history, `cross` and
    /// `limit`. The first argument and `b` name the branch, as a probe's nodes do.
    pub fn reads_a_carrier(self) -> bool {
        self.reads_a_carrier_history() || matches!(self, LanguageItem::Cross | LanguageItem::Limit)
    }

    /// Whether the item is one of the core functions over a carrier that read its history (§14 rule 3a): the solver keeps a site
    /// for a call of one, so an `analog` block that calls it has structure of its own.
    pub fn reads_a_carrier_history(self) -> bool {
        matches!(self, LanguageItem::Ddt | LanguageItem::Delay | LanguageItem::Convolve | LanguageItem::LastAccepted)
    }

    /// Whether the item is one of the core modules `std/core.msl` declares (§14): `extern "intrinsic"` modules whose body
    /// the simulator provides.
    pub fn is_core_module(self) -> bool {
        matches!(self, LanguageItem::At | LanguageItem::Noise)
    }

    /// Whether the item is one of the two types of `std/sequences.msl`, `Range` and `Iterator` (H.6, H.7).
    pub fn is_sequence_type(self) -> bool {
        matches!(self, LanguageItem::Range | LanguageItem::Iterator)
    }

    /// Whether the item is one of the two probe functions, `potential` and `flow` (§14.1).
    pub fn is_probe_function(self) -> bool {
        matches!(self, LanguageItem::Potential | LanguageItem::Flow)
    }

    /// Whether the item is a method of an inherent `impl` of `std` (the `extern "intrinsic"` methods of Appendix H, whose
    /// lowering `IntrinsicBinding` gives).
    pub fn is_method(self) -> bool {
        self.shape() == ItemShape::Method
    }

    /// The family of number types this item is: `UInt`, `Int` or `Float` of `std::core`.
    pub fn number_family(self) -> Option<NumberFamily> {
        match self {
            LanguageItem::UnsignedFamily => Some(NumberFamily::Unsigned),
            LanguageItem::SignedFamily => Some(NumberFamily::Signed),
            LanguageItem::FloatFamily => Some(NumberFamily::Float),
            _ => None,
        }
    }

    /// The type of the language this item declares when it is one of the intrinsic structs of `std::core` the checker
    /// holds as its own: `bool`, `str`, `Event`, or a family of numbers written with its width argument.
    pub fn primitive_type(self) -> Option<PrimitiveType> {
        match self {
            LanguageItem::Bool => Some(PrimitiveType::Bool),
            LanguageItem::Str => Some(PrimitiveType::Str),
            LanguageItem::Event => Some(PrimitiveType::Event),
            other => other.number_family().map(|family| PrimitiveType::Number { family, width: None }),
        }
    }

    /// Whether the item is one of the four methods of the carrier traits of `std::core` (`changed`, `prev`, `others`,
    /// `inflow`), whose value the engine reads from what the receiver is declared as (§14.1, §14.9, §14.12).
    pub fn is_carrier_method(self) -> bool {
        matches!(self, LanguageItem::ChangesChanged | LanguageItem::ChangesPrevious | LanguageItem::SharedOthers | LanguageItem::ConservedInflow)
    }

    /// The shape of the item's declaration: its row of [`LanguageItem::PATHS`].
    fn shape(self) -> ItemShape {
        let () = LanguageItem::PATHS_IN_DECLARATION_ORDER;
        LanguageItem::PATHS[self as usize].2
    }

    /// Whether a declaration of kind `kind` can be this item: it has the shape of the item's row of
    /// [`LanguageItem::PATHS`].
    fn is_declared_by(self, kind: &DeclarationKind) -> bool {
        self.shape().describes(kind)
    }
}

/// The kind of declaration a language item is in `std`: a declaration of another kind at the item's path is not the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemShape {
    /// A `fn`, of a namespace or of a trait.
    Function,
    /// A `module`: the core modules.
    Module,
    /// A `struct`.
    Struct,
    /// A `const`: an associated constant of a trait.
    Const,
    /// A `trait`.
    Trait,
    /// An `enum`.
    Enum,
    /// A variant of an `enum`.
    Variant,
    /// A namespace (`mod`).
    Namespace,
    /// A `fn` of an inherent `impl`: a method of the type the `impl` is written for. Its path names the namespace of the
    /// `impl`, then the head of the type it is written for (`numbers::Float::sqrt` for `impl<const N: usize> Float<N>`).
    Method,
}

impl ItemShape {
    /// Whether a declaration of kind `kind` has this shape.
    pub fn describes(self, kind: &DeclarationKind) -> bool {
        match self {
            ItemShape::Function => matches!(kind, DeclarationKind::Fn(_)),
            ItemShape::Module => matches!(kind, DeclarationKind::Module(_)),
            ItemShape::Struct => matches!(kind, DeclarationKind::Struct(_)),
            ItemShape::Const => matches!(kind, DeclarationKind::Const(_)),
            ItemShape::Trait => matches!(kind, DeclarationKind::Trait(_)),
            ItemShape::Enum => matches!(kind, DeclarationKind::Enum(_)),
            ItemShape::Variant => matches!(kind, DeclarationKind::Variant(_)),
            ItemShape::Namespace => matches!(kind, DeclarationKind::Namespace(_)),
            ItemShape::Method => matches!(kind, DeclarationKind::Fn(_)),
        }
    }
}

/// A family of number types written with its width as a generic argument (§1): `UInt<N>`, `Int<N>` or `Float<N>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberFamily {
    /// `UInt<N>`, the unsigned integers.
    Unsigned,
    /// `Int<N>`, the signed integers.
    Signed,
    /// `Float<N>`, the IEEE 754 floats.
    Float,
}

impl NumberFamily {
    /// The family's name as `std::core` declares it.
    pub fn name(self) -> &'static str {
        match self {
            NumberFamily::Unsigned => "UInt",
            NumberFamily::Signed => "Int",
            NumberFamily::Float => "Float",
        }
    }

    /// The language item of the family's declaration.
    pub fn item(self) -> LanguageItem {
        match self {
            NumberFamily::Unsigned => LanguageItem::UnsignedFamily,
            NumberFamily::Signed => LanguageItem::SignedFamily,
            NumberFamily::Float => LanguageItem::FloatFamily,
        }
    }

    /// The family and width a prelude name of a family gives (exception 7, P1.3): `u1` to `u128`, `i1` to `i128`,
    /// `f16`, `f32`, `f64`, `f128`, and `usize` and `isize`, which are `UInt<64>` and `Int<64>` (§1 Resolution).
    pub fn of_name(name: &str) -> Option<(NumberFamily, u8)> {
        match name {
            "usize" => return Some((NumberFamily::Unsigned, 64)),
            "isize" => return Some((NumberFamily::Signed, 64)),
            _ => {}
        }
        let digits = name.get(1..)?;
        if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let width: u16 = digits.parse().ok()?;
        let family = match name.as_bytes().first()? {
            b'u' if (1..=128).contains(&width) => NumberFamily::Unsigned,
            b'i' if (1..=128).contains(&width) => NumberFamily::Signed,
            b'f' if [16, 32, 64, 128].contains(&width) => NumberFamily::Float,
            _ => return None,
        };
        Some((family, u8::try_from(width).ok()?))
    }
}

/// A type the checker holds as its own, read from the intrinsic struct of `std::core` a name resolved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveType {
    /// `bool`.
    Bool,
    /// `str`.
    Str,
    /// `Event`.
    Event,
    /// `UInt`, `Int` or `Float`: with its width when a prelude name of the family gave one (`u8`), else written with
    /// its width argument (`UInt<N>`).
    Number {
        /// The family.
        family: NumberFamily,
        /// The width the name gave, `None` for the family's own name.
        width: Option<u8>,
    },
}

/// The declarations of the language items of one design, found once from `std`'s own files.
///
/// A `std` written for a test may declare only some of them: an item it does not declare is absent here, and a use
/// of it by the compiler is an internal error (`P0004`) at that use, never a fallback.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LanguageItems {
    /// The declaration of each item `std` declares.
    by_item: BTreeMap<LanguageItem, DeclarationId>,
    /// The item each of those declarations is.
    by_declaration: BTreeMap<DeclarationId, LanguageItem>,
}

impl LanguageItems {
    /// The language items `design`'s `std` declares, each at its [`LanguageItem::path`] and of its kind.
    pub(crate) fn of(design: &Design) -> LanguageItems {
        let standard = design.std_crate();
        let mut items = LanguageItems::default();
        for (item, path, _) in LanguageItem::PATHS {
            let Some(declaration) = standard.find(path).filter(|declaration| item.is_declared_by(declaration.kind())) else { continue };
            items.by_item.insert(item, declaration.id());
            items.by_declaration.insert(declaration.id(), item);
        }
        items
    }

    /// The declaration of `item`, `None` when `std` does not declare it.
    pub fn declaration(&self, item: LanguageItem) -> Option<DeclarationId> {
        self.by_item.get(&item).copied()
    }

    /// The declaration the type form `T?` stands for (§3.3): `T?` is that declaration applied to `T`, an enum like any other.
    pub fn optional_type_declaration(&self) -> Option<DeclarationId> {
        self.declaration(LanguageItem::Option)
    }

    /// The language item `declaration` is, `None` for any other declaration (a model's own among them).
    pub fn item(&self, declaration: DeclarationId) -> Option<LanguageItem> {
        self.by_declaration.get(&declaration).copied()
    }

    /// The language item a name resolved to, `None` when it names no declaration or one that is no item.
    pub fn resolved(&self, resolution: PomResolution) -> Option<LanguageItem> {
        match resolution {
            PomResolution::Declaration(declaration) => self.item(declaration),
            _ => None,
        }
    }

    /// The core function a name resolved to (§14), `None` when it names anything else.
    pub fn core_function(&self, resolution: PomResolution) -> Option<LanguageItem> {
        self.resolved(resolution).filter(|item| item.is_core_function())
    }

    /// The core module a name resolved to (§14), `None` when it names anything else.
    pub fn core_module(&self, resolution: PomResolution) -> Option<LanguageItem> {
        self.resolved(resolution).filter(|item| item.is_core_module())
    }

    /// Whether a name resolved to `potential` or `flow` (§14.1).
    pub fn names_probe_function(&self, resolution: PomResolution) -> bool {
        self.resolved(resolution).is_some_and(LanguageItem::is_probe_function)
    }

    /// The quantity a call of `potential` or `flow` reads (§14.1), `None` when the name resolved to anything else.
    pub fn probe_role(&self, resolution: PomResolution) -> Option<ProbeRole> {
        match self.resolved(resolution) {
            Some(LanguageItem::Potential) => Some(ProbeRole::Potential),
            Some(LanguageItem::Flow) => Some(ProbeRole::Flow),
            _ => None,
        }
    }

    /// Whether a name resolved to the declaration of `item`.
    pub fn names(&self, resolution: PomResolution, item: LanguageItem) -> bool {
        self.resolved(resolution) == Some(item)
    }

    /// The type of the language a name resolved to: an intrinsic struct of `std::core` the checker holds as its own, or a
    /// prelude name of a family with its width. `None` for any other resolution.
    pub fn primitive(&self, resolution: PomResolution) -> Option<PrimitiveType> {
        match resolution {
            PomResolution::Declaration(declaration) => self.item(declaration).and_then(LanguageItem::primitive_type),
            PomResolution::PreludeFamily { declaration, width } => self.item(declaration).and_then(LanguageItem::number_family).map(|family| PrimitiveType::Number { family, width: Some(width) }),
            _ => None,
        }
    }
}
