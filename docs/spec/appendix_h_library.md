# Appendix H. Value library

This appendix is normative. It is the closed catalogue of the library of the value language: the methods of the numeric types, `Option`, arrays, ranges and iterators, and the traits and types a model may name without declaring them. Each entry is given with its signature and its meaning. §0.4 says the specification is complete; this appendix is where that holds for the library.

1. A method, trait or type that this appendix does not list, and that neither the model nor the standard library (§22) declares, does not resolve (`E0161`). The catalogue is closed.
2. The carrier and value methods of B.1 (`changed`, `prev`, `others`, `inflow`) and the functions a model declares are not in this appendix: the first four are the methods of the intrinsic traits `Changes<V>`, `Shared<V>` and `Conserved` of `std::core` (Part II).
3. A method listed here has the behavior its section states, in every analysis and at elaboration alike (§3.9.7). A panic is a panic of §1 rule 11.
4. The signatures use the notation of §3 with one shorthand: `Iterator<T>` stands for an iterator of elements of type `T` (H.7), the `extern "intrinsic"` struct of §22.10 that only a declaration of the standard library writes (H.9). A method that takes a closure is generic with an `Fn` bound, written in the table as the declaration in `std` writes it: `fn map<U, F: Fn(T) -> U>(self, f: F)` (§3.8.6); a row is never typed by contract: every method of this appendix is typed by the signature written in its row. Every receiver, argument and result is a value: a method reads a copy of its receiver, and the receiver stays as it was (§1.4.6).

> **Resolution.** Without a list, the library of a language has no edge. A method a fence of this specification calls is a row below; the type checker is written against these rows.

> **Note (informative).** The names are those of the same methods of Rust's standard library. The signatures differ in one way: where Rust lends a receiver, an argument or an element, MSL passes the value (§1.4.6). The meanings are stated here; where MSL differs further (integer overflow, the 64-bit `usize`), §0.4 lists the difference.

## H.1 Integer types

`uN`, `iN`, `UInt<N>`, `Int<N>`, `usize` and `isize`. Arithmetic wraps (§1). The methods are declared in the standard library (§22.12), as `extern "intrinsic"` methods of `impl<const N: usize> UInt<N>` and of `impl<const N: usize> Int<N>`, which alone has `abs` and `signum`; a method call finds them as it finds any method of an `impl` (§3.7.8).

| Name | Signature | Note |
| --- | --- | --- |
| `abs` | `fn abs(self) -> Self` | signed types only |
| `min` | `fn min(self, o: Self) -> Self` |  |
| `max` | `fn max(self, o: Self) -> Self` |  |
| `clamp` | `fn clamp(self, lo: Self, hi: Self) -> Self` | panics if `lo > hi` |
| `pow` | `fn pow(self, e: u32) -> Self` | wraps |
| `rem_euclid` | `fn rem_euclid(self, d: Self) -> Self` | panics if `d` is zero |
| `signum` | `fn signum(self) -> Self` | signed types only |
| `checked_add` | `fn checked_add(self, o: Self) -> Self?` | `None` on overflow |
| `checked_sub` | `fn checked_sub(self, o: Self) -> Self?` | `None` on overflow |
| `checked_mul` | `fn checked_mul(self, o: Self) -> Self?` | `None` on overflow |
| `saturating_add` | `fn saturating_add(self, o: Self) -> Self` | clamps at the bounds |
| `saturating_sub` | `fn saturating_sub(self, o: Self) -> Self` | clamps at the bounds |
| `saturating_mul` | `fn saturating_mul(self, o: Self) -> Self` | clamps at the bounds |
| `abs_diff` | `fn abs_diff(self, o: Self) -> UInt<N>` | the distance, never negative; for `UInt<N>` the result is `Self` |
| `wrapping_add` | `fn wrapping_add(self, o: Self) -> Self` | modulo `2^N` |
| `wrapping_sub` | `fn wrapping_sub(self, o: Self) -> Self` | modulo `2^N` |
| `wrapping_mul` | `fn wrapping_mul(self, o: Self) -> Self` | modulo `2^N` |
| `leading_zeros` | `fn leading_zeros(self) -> u32` | zero bits above the highest set bit, among the `N` |
| `trailing_zeros` | `fn trailing_zeros(self) -> u32` | zero bits below the lowest set bit |
| `count_ones` | `fn count_ones(self) -> u32` | set bits |
| `rotate_left` | `fn rotate_left(self, n: u32) -> Self` | the `N` bits rotated; `n` is taken modulo `N` |
| `rotate_right` | `fn rotate_right(self, n: u32) -> Self` | likewise |
| `div_euclid` | `fn div_euclid(self, d: Self) -> Self` | panics if `d` is zero |

**Dynamic semantics**

1. `abs` is the absolute value. For the least value of `Int<N>`, whose magnitude does not fit, it wraps to that same value.
2. `min` and `max` are the lesser and the greater of the two.
3. `clamp` is `lo` when the value is below `lo`, `hi` when it is above `hi`, and the value otherwise.
4. `pow` is the value raised to `e`, modulo `2^N`. Any value to the power 0 is 1.
5. `rem_euclid` is the remainder `r` with `0 <= r < |d|` such that the value is `q · d + r` for an integer `q`. For the least value of `Int<N>` and `d = -1` it is 0.
6. `signum` is `-1`, `0` or `1` as the value is negative, zero or positive.
7. `checked_add`, `checked_sub` and `checked_mul` are `Some` of the mathematical result when it fits the type, and `None` otherwise.
8. `saturating_add`, `saturating_sub` and `saturating_mul` are the mathematical result when it fits the type, the greatest value of the type when it lies above, and the least when it lies below.
9. `abs_diff` is `|self - o|` computed in the integers, as `UInt<N>`: it does not wrap for a signed type.
10. `wrapping_add`, `wrapping_sub` and `wrapping_mul` are the mathematical result modulo `2^N`, in the representation of the type; for the operators `+`, `-` and `*` this is what arithmetic already does (§1 rule 6), so they are the named form of it.
11. `leading_zeros` is `N` for the value 0 and `N - 1 - k` for a value whose highest set bit is bit `k`; `trailing_zeros` is `N` for 0; `count_ones` is the number of bits equal to 1, among the `N`.
12. `rotate_left(n)` moves each bit `n mod N` places toward the high end, the bits that leave entering at the low end; `rotate_right` is the opposite. A rotation by a multiple of `N` is the value.
13. `div_euclid` is the integer `q` of the division `self = q · d + r` with `0 <= r < |d|`, the same `r` as `rem_euclid` (rule 5). For the least value of `Int<N>` and `d = -1` it wraps to the least value, as `abs` does (rule 1).

### Associated constants (P1.13)

The associated constants of the integer types are declared in their `std` impls and are items of the table:

| Name | Declaration | Value |
| --- | --- | --- |
| `MIN` | `const MIN: Self` | `0` for `UInt<N>`, `-2^(N-1)` for `Int<N>` |
| `MAX` | `const MAX: Self` | `2^N - 1` for `UInt<N>`, `2^(N-1) - 1` for `Int<N>` |
| `BITS` | `const BITS: u32` | `N` |

`u8::MAX`, `i16::MIN` and `u32::BITS` resolve (§1.1 Resolution, whose sentence "are paths that do not resolve" is removed).

## H.2 Float types

`fN` and `Float<N>` for `N` in {16, 32, 64, 128}. The methods are declared in the standard library (§22.12), as `extern "intrinsic"` methods of `impl<const N: usize> Float<N>`.

Every `f64` method has its derivative in the last column. `dx` is the tangent of `self`; `da`, `db`, `dd`, `ds` those of the
arguments of the same name; "against `p`" is understood (P3.9: the tangent is taken against one leaf at a time). A derivative is
a statement beside the value, under the same control flow. **A method is not added to this table without its derivative**, and
no method yields a silent 0: where the tangent is 0, the cell says 0 and the reason is stated by the rule. The column belongs to
`f64`: an integer and a `bool` are constant under `ddx` (P3.9). A conversion from a float to an integer or to `bool`, `x as T` of §1.5, is a rounding or truncating function and has the derivative `0`: it is no method, so it has no row, and this sentence is its cell. The column is written for `f64` and holds for every float width, computed in that width; a conversion between float widths carries the derivative (§14.2.3). [EVAL-08; CD-59, SM-05, SM-16]

| Name | Signature | Note | Derivative |
| --- | --- | --- | --- |
| `abs` | `fn abs(self) -> Self` |  | `signum(x) · dx` |
| `sqrt` | `fn sqrt(self) -> Self` | NaN below zero | `dx / (2 · sqrt(x))` |
| `powf` | `fn powf(self, e: Self) -> Self` |  | `e · x.powf(e - 1.0) · dx + ln(x) · x.powf(e) · de`; the first term is 0 where `e` is 0, and the second is present only when `de` is not identically 0 *(PARA REVISÃO)* |
| `powi` | `fn powi(self, e: i32) -> Self` |  | `e · x.powi(e - 1) · dx`, 0 where `e` is 0 *(PARA REVISÃO)* |
| `exp` | `fn exp(self) -> Self` |  | `exp(x) · dx` |
| `ln` | `fn ln(self) -> Self` |  | `dx / x` |
| `log10` | `fn log10(self) -> Self` |  | `dx / (x · ln(10.0))` |
| `log2` | `fn log2(self) -> Self` |  | `dx / (x · ln(2.0))` |
| `sin` | `fn sin(self) -> Self` |  | `cos(x) · dx` |
| `cos` | `fn cos(self) -> Self` |  | `-sin(x) · dx` |
| `tan` | `fn tan(self) -> Self` |  | `dx / cos(x)²` |
| `asin` | `fn asin(self) -> Self` |  | `dx / sqrt(1.0 - x²)` |
| `acos` | `fn acos(self) -> Self` |  | `-dx / sqrt(1.0 - x²)` |
| `atan` | `fn atan(self) -> Self` |  | `dx / (1.0 + x²)` |
| `atan2` | `fn atan2(self, x: Self) -> Self` |  | with `y = self`: `(x · dy - y · dx) / (x² + y²)` |
| `sinh` | `fn sinh(self) -> Self` |  | `cosh(x) · dx` |
| `cosh` | `fn cosh(self) -> Self` |  | `sinh(x) · dx` |
| `tanh` | `fn tanh(self) -> Self` |  | `(1.0 - tanh(x)²) · dx` |
| `floor` | `fn floor(self) -> Self` |  | `0` |
| `ceil` | `fn ceil(self) -> Self` |  | `0` |
| `round` | `fn round(self) -> Self` |  | `0` |
| `trunc` | `fn trunc(self) -> Self` |  | `0` |
| `fract` | `fn fract(self) -> Self` |  | `dx` |
| `min` | `fn min(self, o: Self) -> Self` |  | the tangent of the operand the result is (`dx` on a tie) |
| `max` | `fn max(self, o: Self) -> Self` |  | the tangent of the operand the result is (`dx` on a tie) |
| `clamp` | `fn clamp(self, lo: Self, hi: Self) -> Self` | panics if `lo > hi` | `dx` inside `[lo, hi]`, `dlo` below, `dhi` above |
| `signum` | `fn signum(self) -> Self` |  | `0` |
| `rem_euclid` | `fn rem_euclid(self, d: Self) -> Self` |  | `dx - dd · signum(d) · floor(x / abs(d))` |
| `hypot` | `fn hypot(self, o: Self) -> Self` |  | `(x · dx + o · do) / hypot(x, o)` |
| `copysign` | `fn copysign(self, s: Self) -> Self` | magnitude of `self`, sign of `s` | `copysign(1.0, x) · copysign(1.0, r) · dx`, with `r` the result; `ds` contributes 0 |
| `mul_add` | `fn mul_add(self, a: Self, b: Self) -> Self` | `self · a + b`, one rounding | `a · dx + x · da + db` |
| `to_degrees` | `fn to_degrees(self) -> Self` |  | `dx · (180.0 / PI)` |
| `to_radians` | `fn to_radians(self) -> Self` |  | `dx · (PI / 180.0)` |
| `div_euclid` | `fn div_euclid(self, d: Self) -> Self` |  | `0` (piecewise constant) |
| `cbrt` | `fn cbrt(self) -> Self` |  | `dx / (3.0 · cbrt(x)²)` |
| `exp_m1` | `fn exp_m1(self) -> Self` | `exp(x) - 1`, exact near 0 | `exp(x) · dx` |
| `ln_1p` | `fn ln_1p(self) -> Self` | `ln(1 + x)`, exact near 0 | `dx / (1.0 + x)` |
| `is_nan` | `fn is_nan(self) -> bool` |  | none: a `bool` is constant |
| `is_finite` | `fn is_finite(self) -> bool` |  | none |
| `is_infinite` | `fn is_infinite(self) -> bool` |  | none |

The eight methods below `hypot` and above `is_nan` (`copysign` to `ln_1p`) are the floats of the survey (CD-15, answer (a)); `signum`, `floor`, `ceil`, `round`, `trunc` and `div_euclid` are "the rounding and sign functions" of P3.9, whose derivative is 0. [EVAL-08; CD-15, CD-59]

**Dynamic semantics**

1. `abs`, `floor`, `ceil`, `trunc`, `round`, `fract`, `min`, `max`, `clamp`, `signum`, `sqrt` and the three predicates are exact: each yields the value of the format that IEEE 754 defines. `floor` is the greatest integer not above the value, `ceil` the least not below, `trunc` the integer part toward zero. `round` is the nearest integer, a tie going away from zero. `fract` is the value minus its `trunc`.
2. `sqrt` is the correctly rounded square root. It is NaN for a value below zero, and `-0.0` for `-0.0`.
3. `min` and `max` are the lesser and the greater, `-0.0` being below `+0.0` (IEEE 754-2019 `minimumNumber` and `maximumNumber`). When exactly one operand is NaN the result is the other operand.
4. `clamp` follows H.1 rule 3. It panics if `lo > hi` or if `lo` or `hi` is NaN. A NaN value stays NaN.
5. `signum` is `1.0` for a positive value, `+0.0` and `+inf` included, `-1.0` for a negative value, `-0.0` and `-inf` included, and NaN for NaN.
6. `exp`, `ln`, `log10`, `log2`, `powf`, `powi`, the trigonometric and hyperbolic functions, `atan2`, `hypot`, `cbrt`, `exp_m1` and `ln_1p` are the mathematical functions of those names, in radians. The result is the mathematical value rounded to the format, with an error of at most one unit in the last place; within that bound it is implementation-defined. An implementation **MUST** give one result for one argument throughout a session (G.69).
7. Outside the domain of a function the result is NaN: `ln` and the logarithms of a value below zero, `asin` and `acos` of a magnitude above 1, `powf` of a negative base with an exponent that is not an integer. `ln(0.0)` is `-inf`. A result too large for the format is an infinity.
8. `y.atan2(x)` is the angle of the point `(x, y)`, from `-π` to `π`. `x.hypot(y)` is the square root of `x² + y²`, computed without overflow in the squares.
9. `rem_euclid` is the remainder `r = x - d · q`, with `q` the integer that makes `0 <= r < |d|`, rounded to the format; `d = 0.0` gives NaN.
10. `is_nan` is true for NaN. `is_infinite` is true for the two infinities. `is_finite` is true for every other value.
11. **Float `%`.** `a % b` on floats is the remainder of the division truncated toward zero: `a - b · trunc(a / b)`, with the sign of `a`, NaN for `b = 0.0` and for an infinite `a`, and `a` for an infinite `b`; it is the function of `Rem` for the four float widths (H.10), and `a.rem_euclid(b)` (rule 9) is the other remainder. In `analog`, in a reaction and in a const context it is one value, equal in the three. Under `ddx` its derivative is `da - db · trunc(a / b)`.
12. `copysign(s)` is the magnitude of the value with the sign bit of `s`, NaN included. `mul_add(a, b)` is `self · a + b` rounded once.
13. `to_degrees` is the value times the constant `180 / π` and `to_radians` the value times `π / 180`, each constant correctly rounded to the format. `cbrt` is the real cube root, odd (`cbrt(-8.0)` is `-2.0`). `exp_m1` is `exp(x) - 1` and `ln_1p` is `ln(1 + x)`, each accurate when `x` is near 0 (rule 6 bounds both); `ln_1p(-1.0)` is `-inf`, and below `-1.0` it is NaN (rule 7).
14. `div_euclid(d)` is the `q` of rule 9: `x = d · q + r`, `0 <= r < |d|`, rounded to the format; `d = 0.0` gives NaN, as does an infinite `x`. For an infinite `d` it is `0.0`, or the integer `-1.0` (`1.0` for a negative `d`) for a negative `x`.

### Associated constants (P1.13)

| Name | Declaration | Value |
| --- | --- | --- |
| `EPSILON` | `const EPSILON: Self` | the difference between 1.0 and the next value of the format |
| `MIN_POSITIVE` | `const MIN_POSITIVE: Self` | the least positive normal value |
| `MAX` | `const MAX: Self` | the greatest finite value |
| `MIN` | `const MIN: Self` | `-MAX` |
| `INFINITY` | `const INFINITY: Self` | positive infinity |
| `NEG_INFINITY` | `const NEG_INFINITY: Self` | negative infinity |
| `NAN` | `const NAN: Self` | a NaN (its bits are implementation-defined, G.69) |
| `PI` | `const PI: Self` | pi, correctly rounded to the format |
| `TAU` | `const TAU: Self` | 2 pi, correctly rounded to the format |
| `E` | `const E: Self` | Euler's number e, correctly rounded to the format |
| `SQRT_2` | `const SQRT_2: Self` | the square root of 2, correctly rounded to the format |
| `LN_2` | `const LN_2: Self` | the natural logarithm of 2, correctly rounded to the format |
| `LN_10` | `const LN_10: Self` | the natural logarithm of 10, correctly rounded to the format |
| `LOG2_E` | `const LOG2_E: Self` | the base-2 logarithm of e, correctly rounded to the format |
| `LOG10_E` | `const LOG10_E: Self` | the base-10 logarithm of e, correctly rounded to the format |
| `FRAC_1_SQRT_2` | `const FRAC_1_SQRT_2: Self` | 1 divided by the square root of 2, correctly rounded to the format |

`f64::EPSILON` resolves (§1.1 Resolution).

---

## H.3 `bool`

The methods are declared in the standard library (§22.12), in `impl bool`, written in MSL.

| Name | Signature | Note |
| --- | --- | --- |
| `then` | `fn then<T, F: Fn() -> T>(self, f: F) -> T?` | `Some(f())` when true |
| `then_some` | `fn then_some<T>(self, v: T) -> T?` | `Some(v)` when true |

**Dynamic semantics**

1. `b.then(f)` is `Some(f())` when `b` is true and `None` otherwise. `f` is called only when `b` is true.
2. `b.then_some(v)` is `Some(v)` when `b` is true and `None` otherwise. `v` is an argument and is always evaluated.

## H.4 `Option`

`Option` is declared in the standard library as an ordinary enum, in MSL (`std/option.msl`): `#[derive(..)] pub enum Option<T> { None, Some(T) }`, with `Some` and `None` re-exported by the prelude. No rule of the compiler names it: it is laid out by the derived-enum rule of §2 (one tag level, true for `Some`, then `T`), it has the traits that every enum has when its parts have them (so `Option<u8>` is ordered and `Option<bool>` is not), and `Option<T>` is written `T?` in every type position (§1.2.15). `?` (§1.8.14) is the function of the trait `Try` that `Option` implements, a left-out trailing parameter (§3.2.2) is `Omittable::omitted()`, which is `None` for `T?`, and an argument that is a `T` where a `T?` is wanted is `Lift::lift(x)`, `Some(x)` (§3.2.3); all three are in H.10. Its methods are declared there too, written in MSL, with no intrinsic body except `unwrap` (§22.11); one that takes a closure is generic with an `Fn` bound. `unwrap` gives what `match self { Some(v) => v, None => panic("unwrap on None") }` gives, `panic` being the `std::core` function of §1 rule 11.

| Name | Signature | Note |
| --- | --- | --- |
| `is_some` | `fn is_some(self) -> bool` |  |
| `is_none` | `fn is_none(self) -> bool` |  |
| `unwrap` | `fn unwrap(self) -> T` | panics on `None` (§1 rule 11) |
| `unwrap_or` | `fn unwrap_or(self, d: T) -> T` |  |
| `unwrap_or_else` | `fn unwrap_or_else<F: Fn() -> T>(self, f: F) -> T` |  |
| `map` | `fn map<U, F: Fn(T) -> U>(self, f: F) -> U?` |  |
| `and_then` | `fn and_then<U, F: Fn(T) -> U?>(self, f: F) -> U?` |  |
| `or` | `fn or(self, o: T?) -> T?` |  |

`expect` is no method of the library: `o.expect("msg")` is `E0161`, like any name this appendix does not list. What it did is written as a `where` (§8.1.1), or as a param with no default.

**Dynamic semantics**

1. `is_some` is true for a `Some`, `is_none` for `None`.
2. `unwrap` yields the payload of a `Some` and panics on `None`. At elaboration the panic is `E0104`; in a run it is `E0105` naming the instance and the time, whether or not a guard stands in the same expression.
3. `unwrap_or(d)` yields the payload of a `Some`, and `d` on `None`; `d` is always evaluated. `unwrap_or_else(f)` yields `f()` on `None` and calls `f` only then.
4. `map(f)` is `Some(f(v))` for `Some(v)` and `None` for `None`. `and_then(f)` is `f(v)` for `Some(v)` and `None` for `None`.
5. `a.or(b)` is `a` when `a` is a `Some`, and `b` otherwise.

## H.5 Arrays

`[T; N]`, for every `N`. The methods are declared in the standard library (§22.10), as `extern "intrinsic"` methods of `impl<T, const N: usize> [T; N]`, which also implements `IntoIterator<T>` and `Reversible<T>` (H.7, §22.7).

| Name | Signature | Note |
| --- | --- | --- |
| `len` | `fn len(self) -> usize` |  |
| `is_empty` | `fn is_empty(self) -> bool` |  |
| `iter` | `fn iter(self) -> Iterator<T>` | an iterator, see H.7 |
| `contains` | `fn contains(self, x: T) -> bool` | `T: PartialEq` |
| `first` | `fn first(self) -> T?` |  |
| `last` | `fn last(self) -> T?` |  |
| `get` | `fn get(self, i: usize) -> T?` | `None` past the end |

**Dynamic semantics**

1. `len` is the number of elements, `N`, and `is_empty` is `len() == 0`.
2. `iter` yields each element, from index 0 upwards (H.7).
3. `contains(x)` is true when some element equals `x` under `==`.
4. `first` and `last` are `Some` of element 0 and of the last element, and `None` when there is no element.
5. `get(i)` is `Some` of element `i`, and `None` when `i >= len()`. It never panics; `xs[i]` does (§1.5.25).

## H.6 Ranges

`a..b` and `a..=b`, of the type `Range<T>` (H.9). A range is also an iterator (H.7). The methods are declared in the standard library (§22.10), as `extern "intrinsic"` methods of `impl<T> Range<T>`; an integer range with both bounds implements `IntoIterator<T>`, and its inherent `impl` in `std` declares the methods of `Iterator<T>`, each `extern "intrinsic"` (the core lowers it as the loop of the same method of an iterator, and its result keeps the reversibility H.7 rule 3 gives), so they are found in rank 1 of the lookup (§3.7.8) like any inherent function; a range has no `Repr` and is an elaboration value (§1.5.11). `Range<T>` implements `IntoIterator<T>` and, over an integer type, `Reversible<T>` (rule 3).

| Name | Signature | Note |
| --- | --- | --- |
| `contains` | `fn contains(self, x: T) -> bool` | `a..b`, `a..=b` |
| `is_empty` | `fn is_empty(self) -> bool` |  |

**Dynamic semantics**

1. `(a..b).contains(x)` is `a <= x && x < b`, and `(a..=b).contains(x)` is `a <= x && x <= b`. A range without one bound (`a..`, `..b`, `..=b`) tests the bound it has, and `..` contains every value. With a float bound the comparisons are those of §1.5.23, so no range contains NaN.
2. `(a..b).is_empty()` is `!(a < b)`, and `(a..=b).is_empty()` is `!(a <= b)`. A range without one of its bounds has no end there to cross, so it is not empty.
3. As an iterator, `a..b` over an integer type yields `a`, `a + 1`, …, `b - 1`, and `a..=b` yields `a` through `b`. An empty range yields nothing. Ranges over a float type and ranges without a lower or an upper bound are not iterators.

## H.7 Iterator adaptors

The ten adaptors and consumers below, on an array's `iter()` and on a range. They are declared in the standard library (§22.10), as `extern "intrinsic"` methods of `impl<T> Iterator<T>`; one that takes a closure is generic with an `Fn` bound. `Iterator<T>` names one type; whether `rev` applies is the impl of `Reversible<T>` (rule 3).

| Name | Signature | Note |
| --- | --- | --- |
| `map` | `fn map<U, F: Fn(T) -> U>(self, f: F) -> Iterator<U>` |  |
| `filter` | `fn filter<F: Fn(T) -> bool>(self, f: F) -> Iterator<T>` |  |
| `fold` | `fn fold<A, F: Fn(A, T) -> A>(self, init: A, f: F) -> A` | `A` is inferred from `init` and the expected type |
| `sum` | `fn sum(self) -> T` | declared in `impl<T: Add + Zero> Iterator<T>`: `T` implements `Add` and `Zero` |
| `count` | `fn count(self) -> usize` |  |
| `zip` | `fn zip<U, I: IntoIterator<U>>(self, o: I) -> Iterator<(T, U)>` | `o` is any `IntoIterator<U>`: an iterator, an integer range or an array |
| `enumerate` | `fn enumerate(self) -> Iterator<(usize, T)>` |  |
| `rev` | `fn rev(self) -> Iterator<T>` | the function of `Reversible<T>` (§22.7), implemented by the reversible sources |
| `any` | `fn any<F: Fn(T) -> bool>(self, f: F) -> bool` |  |
| `all` | `fn all<F: Fn(T) -> bool>(self, f: F) -> bool` |  |

**Static semantics**

1. An iterator is a value that yields a finite sequence of elements, in order, once. It comes from `iter()` of an array (H.5), from an integer range (H.6), or from an adaptor below. Its type is `Iterator<T>`, `T` the type of its elements (H.9). It is an elaboration value (P2.1): its leaves are the sources and adaptors that make it, so it may stand wherever a value of its type may stand (P2.7): bound by a `let`, passed, returned, stored in an aggregate, matched, named as a type in a signature, passed to a `for` (§1.8.9), and be the receiver of the methods of this section. It has no `Repr`, so it is never carried or committed (`E0112`) and is not a record field.
2. `map`, `filter`, `zip`, `enumerate` and `rev` are adaptors: each yields a new iterator. `fold`, `sum`, `count`, `any` and `all` are consumers: each reads the sequence and yields a value.
3. `rev` is the function of `Reversible<T>`, implemented for the iterator of an array, for an integer range, and for a `map`, `enumerate`, `zip` or `rev` of those; a `rev` on any other iterator has no impl and is `E0161`, naming the missing impl. `sum` requires `Add` and `Zero` of the element type, which `std` implements for the integer and float types.

> **Amendment.** (question 23, decided 2026-12-24 by delegation) H.7 rule 3: a `rev` with no impl is `E0161`, as every method no impl gives. *(PARA REVISÃO)*

**Dynamic semantics**

4. An adaptor does nothing by itself. Its closure runs when a consumer or a `for` asks for an element, once per element, in the order of the sequence.
5. `map(f)` yields `f(x)` for each element `x`. `filter(f)` yields the elements for which `f` is true; `f` receives the element.
6. `a.zip(b)` yields the pairs `(x, y)` of the elements at the same position, and ends when either ends.
7. `enumerate` yields `(k, x)` with `k` counting from 0, of type `usize`. `rev` yields the same elements from the last to the first.
8. `fold(init, f)` starts with `init` and replaces it by `f(acc, x)` for each element; its value is the last `acc`. For an empty sequence it is `init`.
9. `sum` adds the elements with `+`, from the first to the last, starting from zero: integers wrap (§1 rule 6) and floats round at each addition. `count` is the number of elements.
10. `any(f)` is true when `f` is true for some element; it stops at the first one. `all(f)` is true when `f` is true for every element; it stops at the first for which it is false. On an empty sequence `any` is false and `all` is true.

## H.8 Traits

The traits a model may name in a bound, a derive or an `impl`. Each is declared in the standard library (§22.7) and re-exported by the prelude, beside `Repr` (§2) and `Resolve` (§4 rule 8), which are not listed here; `Nature` (§4) and `Fn` (§8.4) are the language's own bounds. The core implements them for the built-in types (rule 7). A trait is a capability (§3.7.13): a type has `==` when it implements `PartialEq`, `&` when it implements `BitAnd`, and may start without a value when it implements `Default`. A name inside `#[derive(..)]` resolves like a name in a bound: it must be one of these traits, `Repr`, or a trait the project declares; any other name (an unknown word, a type, a value) is `E0161` at the name.

| Trait | Written as | Note |
| --- | --- | --- |
| `PartialEq<Rhs = Self, Out = bool>` | `#[derive(PartialEq)]`, `T: PartialEq` | `==`, `!=` |
| `Eq` | `#[derive(Eq)]`, `T: Eq` |  |
| `PartialOrd` | `#[derive(PartialOrd)]`, `T: PartialOrd` | `<`, `<=`, `>`, `>=` |
| `Ord` | `#[derive(Ord)]`, `T: Ord` |  |
| `Default` | `#[derive(Default)]`, `T: Default` | `T::default()`; a carrier with no initial value |
| `Debug` | `#[derive(Debug)]`, `T: Debug` |  |
| `Hash` | `#[derive(Hash)]`, `T: Hash` |  |
| `From<T>` | `impl From<A> for B`, `B: From<A>` | `B::from(a)`; a total conversion |
| `Zero` | `trait Zero { const ZERO: Self; }`, `T: Zero` | implemented for the integer and float types; the start of `sum` |
| `IntoIterator<T>` | `trait IntoIterator<T> { fn into_iter(self) -> Iterator<T>; }` | implemented for `Iterator<T>`, for integer `Range<T>` and for `[T; N]`; `zip` takes any |
| `InstanceMultiplicity` | `impl InstanceMultiplicity for M { fn count(self) -> f64 { … } }` | the instance of `M` stands for `count` copies side by side (§8.5.6); a module opts in |

**Static semantics**

1. Copying is not a trait. Every value is copied where it is used (§1.4.6), so the table has no `Clone` and no `Copy`, and no method `clone`. Written in a derive or in a bound, either name is a name outside the table: it does not resolve (`E0161`), by the rule above and no rule of its own.
2. `PartialEq<Rhs = Self, Out = bool>` gives `==` and `!=`: `fn eq(self, other: Rhs) -> Out; fn ne(self, other: Rhs) -> Out;`. A bound or a derive that writes `PartialEq` alone means `PartialEq<Self, bool>`, the form that `contains`, `match` on a literal and derived comparison require. Derived, two values are equal when they are the same variant and their fields are equal, field by field. `Eq` adds nothing a model calls: it states that every value equals itself, and requires `PartialEq`.
3. `PartialOrd` gives `<`, `<=`, `>` and `>=`. Derived, a struct orders by its fields in declaration order, the first difference deciding; an enum orders by the discriminant of the variant (§1.3.7), then by the fields. It requires `PartialEq`. `Ord` adds nothing a model calls: it states that any two values are ordered, and requires `Eq` and `PartialOrd`.
4. `Default` gives `T::default()`, the value a carrier, a drive or a param starts at when it has no initial value (§3.3.4). Derived on a struct, each field has its own default, and the derive requires every field to implement `Default` (`E0187` naming the field and its type). The built-in types that implement `Default` are `()`, `Option<T>` (`None`, for every `T`, by an `impl` in `std/option.msl`), and a tuple or an array `[T; N]` when every part does; the library type `Logic<N>` implements it (X on every level, §22.1). **`bool`, `UInt<N>`, `Int<N>`, `Float<N>` and `str` do not implement `Default`**: `u8::default()` is `E0187` naming the type. This differs from Rust on purpose (§3.3.4). An enum does not derive `Default`; it may implement it by hand.
5. `Debug` and `Hash` add nothing a model calls. A type may state them, and a bound may require them.
6. A derive on a struct or an enum requires every field to implement the trait (§2 rule 3 for `Repr`). A derive on a generic type holds for the arguments that implement it, `Repr` included: `Option<P>` has a `Repr` only when `P` has one (§2 rule 3). *(PARA REVISÃO, pending user review)* A derive is an implementation of the trait for the type for §3.7.6; a derive and a written `impl` of the same trait for the same type overlap (`E0187`, at the written `impl`). The derive of a generic type is an implementation for each of its instances, so `#[derive(PartialEq)] struct G<T>` beside `impl PartialEq for G<f32>` is `E0187`; beside `impl PartialEq<u8> for G<f32>` it is not, and the type of the right operand chooses.
7. The built-in types implement these traits by impls written in `std`, and the structural types by P1.12:
    - `bool`, `UInt<N>` and `Int<N>`: all of them but `Default` (`bool` has no `PartialOrd`);
    - `()`: all of them, with a `Repr` of width 0. `()` is not a `TableRow`: it has no column (§22.6.4 rule 7);
    - `Float<N>`: `PartialEq`, `PartialOrd` and `Debug`;
    - `str`: `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Debug` and `Hash`, ordered lexicographically by code point;
    - a tuple and an array `[T; N]`: each trait that every part implements;
    - an `Option<T>`, like any enum with `#[derive(..)]`: each trait that `T` implements, and `Default` for every `T`;
    - a function pointer: `Debug`.

> **Amendment.** (question 23, decided 2026-12-24 by delegation) H.8 rules 4 and 6: a derive that does not hold is `E0187`, naming the field or the missing trait: `#[derive(Default)]` on an enum (question 48) and `#[derive(Eq)]` over a float field included; `sum` on an element type without `Add` is `E0187` too. *(PARA REVISÃO)*

8. `From<T>` is `trait From<T> { fn from(x: T) -> Self; }`. `B::from(a)` is the function of the one `impl From<A> for B`. When `B` has no `impl From` at all, `from` is not a name of `B` and does not resolve (`E0161`, the code of every name that does not resolve); when `B` has an `impl From<C> for B` for another type and `a` is not a `C`, the call is `E0180`, naming the missing impl. The generic resolution does this and no rule of its own names `from`. A conversion that can fail returns a `T?` instead (`to_bits`, §22.1). The library implements `Logic<N>: From<UInt<N>>` and `Logic<1>: From<bool>` (§22.1).

> **Resolution.** A float has no `Eq`, `Ord` or `Hash` because NaN is not equal to itself (§1.5.23). A type with a float field therefore derives `PartialEq` and `PartialOrd` only.

## H.9 Types

The types a model may name besides the carriers of Part II and the types it declares.

| Type | What it is | Defined in |
| --- | --- | --- |
| `bool` | the boolean type | §1 |
| `UInt<N>` | unsigned integer of `N` levels; `uN`, `usize` | §1 rule 5 |
| `Int<N>` | signed integer of `N` levels; `iN`, `isize` | §1 rule 5 |
| `Float<N>` | IEEE 754 float; `fN` | §1 |
| `T?` | an optional value, `Option<T>`, the enum of §22.11 (§1.2.15) | §1, §3.2 |
| `str` | the type of a string | §1.2.9 |

The unit type, tuples, arrays and function pointers are written with the type syntax of §1.2 and have no name. A closure has a type that cannot be written (§1.2.11).

`Range<T>`, the type of a range expression (§1.5.11, H.6), and `Iterator<T>`, the type of `iter()` (H.5) and of every adaptor of H.7, are declared in the standard library as `extern "intrinsic"` structs (§22.10, §3 rule 10), so a signature of the library names them. A model may name them as well: as a parameter, a result, a field of a struct that is not a carrier, and the type of a `let`. They are elaboration values (P2.1), so they stand where an elaboration value stands (P2.7) and nowhere a value must have a `Repr`: they are never carried or committed (`E0112`). No struct expression makes one (`E0186`). `Event` (§13), `Analysis` (§11.1) and the natures and bundles are the types of Parts II to IV.

## H.10 Operator traits

An operator on a struct, an enum or a library type is the function of an operator trait, so a type has an operator when it implements the trait: a capability in the sense of §3.7.13. `a & b` is `BitAnd::bitand(a, b)` of the one `impl` for the two operand types. A trait holds no type (§3.7.1), so the result type is a trait parameter. Every operator is the function of a trait declared in the standard library (§22.7); an `impl` that leaves out `Rhs` or `Out` takes its default (§3.8.7).

| Operator | Trait | Function |
| --- | --- | --- |
| bitwise and, `a & b` | `BitAnd<Rhs = Self, Out = Self>` | `fn bitand(self, rhs: Rhs) -> Out` |
| bitwise or, the vertical bar between two operands | `BitOr<Rhs = Self, Out = Self>` | `fn bitor(self, rhs: Rhs) -> Out` |
| bitwise exclusive or, `a ^ b` | `BitXor<Rhs = Self, Out = Self>` | `fn bitxor(self, rhs: Rhs) -> Out` |
| bitwise not, `!a` | `Not<Out = Self>` | `fn not(self) -> Out` |
| shifts, `a << k` and `a >> k` | `Shl<Rhs = usize, Out = Self>`, `Shr<Rhs = usize, Out = Self>` | `fn shl(self, rhs: Rhs) -> Out`, `fn shr(self, rhs: Rhs) -> Out` |
| equality, `a == b` and `a != b` | `PartialEq<Rhs = Self, Out = bool>` | `fn eq`, `fn ne` (H.8 rule 2) |
| addition, `a + b` | `Add<Rhs = Self, Out = Self>` | `fn add(self, rhs: Rhs) -> Out` |
| subtraction, `a - b` | `Sub<Rhs = Self, Out = Self>` | `fn sub(self, rhs: Rhs) -> Out` |
| multiplication, `a * b` | `Mul<Rhs = Self, Out = Self>` | `fn mul(self, rhs: Rhs) -> Out` |
| division, `a / b` | `Div<Rhs = Self, Out = Self>` | `fn div(self, rhs: Rhs) -> Out` |
| remainder, `a % b` | `Rem<Rhs = Self, Out = Self>` | `fn rem(self, rhs: Rhs) -> Out` |
| negation, `-a` | `Neg<Out = Self>` | `fn neg(self) -> Out` |
| ordering, `a < b`, `a <= b`, `a > b`, `a >= b` | `PartialOrd<Rhs = Self>` | `fn lt`, `fn le`, `fn gt`, `fn ge` (H.8 rule 3) |
| `a \|\| b` | `LogicalOr<Rhs = Self, Out = Self>` | `fn logical_or<F: Fn() -> Rhs>(self, rhs: F) -> Out` |
| `a && b` | `LogicalAnd<Rhs = Self, Out = Self>` | `fn logical_and<F: Fn() -> Rhs>(self, rhs: F) -> Out` |

The number types get their operators from impls in `std` with intrinsic bodies (`impl<const N: usize> Add for UInt<N> { extern "intrinsic" fn add(self, rhs: Self) -> Self; }`, and so on for `Int` and `Float`, with `Rem` for the four float widths), `bool` for `PartialEq`, and `str` for `PartialEq` and `PartialOrd`. What a type lacks, it lacks by having no impl: floats have no `Eq`, `Ord` or `Hash`, and `bool` has no `PartialOrd`, so it is not ordered (§1.5.23, H.8 rule 7).

**Static semantics**

1. An operator on operands is the function of the one `impl` whose type is the left operand's and whose `Rhs` is the right operand's, chosen by the one call check of §3.2.18 (the left operand is the receiver); with none it is `E0180`, naming the missing impl and, in a generic body, the missing bound.
2. For one operator trait, one type and one `Rhs`, at most one `impl` exists (`E0187`). `Out` is inferred as §1.5.1 to §1.5.5 say.
3. The built-in types implement these traits with the meaning §1.5 gives; §1.5 is unchanged.
4. A compound assignment `a &= b` is `a = a & b`.
5. An operator is typed as the path form `Add::add(a, b)` (§1.5.1 to §1.5.5 state it).

`||` and `&&` are the functions of `LogicalOr` and `LogicalAnd`: `a || b` is `LogicalOr::logical_or(a, || b)` and `a && b` is `LogicalAnd::logical_and(a, || b)`. The `bool` impls are MSL (`if self { true } else { rhs() }`); the compiler judges and lowers `||` and `&&` of a `bool` and of an `Event` itself, with the meaning of those bodies. `impl LogicalOr for Event` and `impl LogicalAnd<bool> for Event` have intrinsic bodies (§13 rule 1); `!` has no `Not` impl on `Event` and `bool && Event` has no impl, so outside a guard and a reaction body both are `E0180`. `settle() || ev` is `Event || Event`. A model may implement both traits for its own types.

**The traits of syntax.** These are `std` traits that a form of the language calls; none is an operator, and none has a special case in the compiler.

| Form | Trait | Declaration |
| --- | --- | --- |
| `x?` | `Try<T, R>` | `trait Try<T, R> { fn branch(self) -> ControlFlow<T, R>; }` |
| (the result of `branch`) | `ControlFlow<C, B>` | `enum ControlFlow<C, B> { Continue(C), Break(B) }` |
| a left-out optional parameter | `Omittable` | `trait Omittable { fn omitted() -> Self; }` |
| an argument that does not unify with its parameter | `Lift<U>` | `trait Lift<U> { fn lift(x: U) -> Self; }` |
| `x as T` | `As<T>` | `trait As<T> { fn cast(self) -> T; }` (§22.8.1) |

1. `x?` is `match Try::branch(x) { ControlFlow::Continue(v) => v, ControlFlow::Break(r) => return r }`, `R` being the result type of the enclosing function or closure. `Option` implements `Try` in MSL: `impl<T, U> Try<T, U?> for T?`. A result type with no impl is `E0180`; `?` outside a function and a closure is `E0185`. A model may implement `Try` for its own types.
2. `Option` is the one `std` type that implements `Omittable` (`omitted()` is `None`) and `impl<T> Lift<T> for T?` is the one `std` impl of `Lift`, so `idt(x, 0.5)` passes `Some(0.5)` and `idt(x, Some(0.5))` is legal. `Lift` is consulted only at an argument, a connection, a param-block value or a param's default, after unification fails, in one step, never for a receiver, an operand, a `let`, a result or a field, never at a bare type parameter; two impls that accept one argument are `E0181`, none with the types differing `E0180`.
3. `x as T` is `As::cast(x)` of the one `impl As<T>` for the type of `x`. The impls are written in `std`, one per row of §1.4.5; an enum without fields implements `As<uN>` and `As<iN>` by its declaration; with none the cast is `E0182`. The last row of §1.4.5 (a type to the same type) is a definition, `x`, with the warning `W0101`. A model writes no impl of `As`. `x as T?` is `(x as T)?` (B.3.7).

> **Resolution.** `Logic<N>` (§22.1) needs `&` that gives a `Logic` and an `==` that gives a `Logic`. Neither can be a library `impl` unless the operator names a trait and the trait names its result type. That is the whole reason for the `Out` parameter; the common case, an operator that returns what it took, writes one argument or none.
