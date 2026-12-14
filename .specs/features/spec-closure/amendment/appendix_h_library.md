# Amendment draft: Appendix H (value library)

**Status**: draft of phase 0b (T17), read by the review of T21 against the design. Nothing here is in `docs/spec/` yet.
**Sources**: `principles.md` (T4: P1.10 to P1.18, P2.1, P2.7, P3.9, P5.1, the code map), `design.md` (components "Appendix H",
D-6, D-10, D-16, D-17, D-18; the amendment plan rows "0", "4", "6" and "8"), `spec.md` (NAME-07 to NAME-13, EVAL-08, SM-14,
SM-16, SM-17, CHK-01 AC 6) and the decisions CD-15 (the Rust survey), CD-70, CD-92, CD-95. The open question 11, answered
2026-12-11 with option (a) "all", fixes the eighteen surveyed methods (ten of the integers, eight of the floats).
**How to read it**: each block names the section of `docs/spec/appendix_h_library.md` it rewrites and gives the text as it will
read. A tag at the end of a sentence names the requirement or decision it states. `Option<T>` is written `T?` in every
signature and example (P1.18); the type keeps the name `Option<T>` where H names it (H.4, H.9).
**Lands in**: the derivative column in phase 2 (the tangent rule), float `%` in phase 2 (SM-16), H.4, H.7 to H.10 and the typed
signatures in phase 4, `:191` and `:256` in phase 6, `Option::expect` leaving in phase 8; CD-95 in phase 0.
**One label, settled here.** The plan calls the float `%` row "H.6"; H.6 is "Ranges" in the text, and the operators of the float
types are in H.2, so the row is written there (H.2 rule 11). The header of the closing section lists where every named item of
the plan landed.

---

## Opening rules, two changed

> 2. The carrier and value methods of B.1 (`changed`, `prev`, `others`, `inflow`) and the functions a model declares are not in
>    this appendix: the first four are the methods of the intrinsic traits `Changes<V>`, `Shared<V>` and `Conserved` of
>    `std::core` (Part II, P1.5). [NAME-04]

> 4. The signatures use the notation of §3 with one shorthand: `Iterator<T>` stands for an iterator of elements of type `T`
>    (H.7), the `extern "intrinsic"` struct of §22.10. **A method that takes a closure is generic with an `Fn` bound, written
>    in the table as the declaration in `std` writes it: `fn map<U, F: Fn(T) -> U>(self, f: F)`. The earlier shorthand
>    `impl Fn(A) -> R` is not used and a row is never "typed by contract": every method of this appendix is typed by the
>    signature written in its row (P1.14).** [NAME-09; CD-70]

Rule 1 ("a method, trait or type that this appendix does not list, and that neither the model nor the standard library
declares, does not resolve (`E0161`)") and rule 3 are as they are. [TEXT-01]

---

## H.1 Integer types

### New rows (CD-15's survey, answer (a))

Ten methods join the table, declared in `std` as `extern "intrinsic"` methods with the other integer methods. Each is one
declaration with an intrinsic body, and an integer method has no derivative row (an integer is constant under `ddx`, P3.9).

| Name | Signature | Note |
| --- | --- | --- |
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

**Dynamic semantics**, rules 9 to 13 added:

9. `abs_diff` is `|self - o|` computed in the integers, as `UInt<N>`: it does not wrap for a signed type.
10. `wrapping_add`, `wrapping_sub` and `wrapping_mul` are the mathematical result modulo `2^N`, in the representation of the type;
    for the operators `+`, `-` and `*` this is what arithmetic already does (§1 rule 6), so they are the named form of it.
11. `leading_zeros` is `N` for the value 0 and `N - 1 - k` for a value whose highest set bit is bit `k`; `trailing_zeros` is `N` for
    0; `count_ones` is the number of bits equal to 1, among the `N`.
12. `rotate_left(n)` moves each bit `n mod N` places toward the high end, the bits that leave entering at the low end;
    `rotate_right` is the opposite. A rotation by a multiple of `N` is the value.
13. `div_euclid` is the integer `q` of the division `self = q · d + r` with `0 <= r < |d|`, the same `r` as `rem_euclid` (rule 5). For the least value of `Int<N>` and `d = -1` it wraps to the least value, as `abs` does (rule 1).
    For the least value of `Int<N>` and `d = -1` it wraps to the least value, as `abs` does (rule 1).

[NAME-09, CD-70; CD-15, open question 11 (a)]

### Associated constants (P1.13)

The associated constants of the integer types are declared in their `std` impls and are items of the table:

| Name | Declaration | Value |
| --- | --- | --- |
| `MIN` | `const MIN: Self` | `0` for `UInt<N>`, `-2^(N-1)` for `Int<N>` |
| `MAX` | `const MAX: Self` | `2^N - 1` for `UInt<N>`, `2^(N-1) - 1` for `Int<N>` |
| `BITS` | `const BITS: u32` | `N` |

`u8::MAX`, `i16::MIN` and `u32::BITS` resolve (§1.1 Resolution, whose sentence "are paths that do not resolve" is removed).
[NAME-09; CD-81 item 1]

---

## H.2 Float types

### The derivative column

Every `f64` method has its derivative in the last column. `dx` is the tangent of `self`; `da`, `db`, `dd`, `ds` those of the
arguments of the same name; "against `p`" is understood (P3.9: the tangent is taken against one leaf at a time). A derivative is
a statement beside the value, under the same control flow. **A method is not added to this table without its derivative**, and
no method yields a silent 0: where the tangent is 0, the cell says 0 and the reason is stated by the rule. The column belongs to
`f64`: a float of another width, an integer and a `bool` are constant under `ddx` (P3.9). [EVAL-08; CD-59, SM-05, SM-16]

| Name | Signature | Note | Derivative |
| --- | --- | --- | --- |
| `abs` | `fn abs(self) -> Self` |  | `signum(x) · dx` |
| `sqrt` | `fn sqrt(self) -> Self` | NaN below zero | `dx / (2 · sqrt(x))` |
| `powf` | `fn powf(self, e: Self) -> Self` |  | `e · x.powf(e - 1.0) · dx + ln(x) · x.powf(e) · de`; the second term is present only when `de` is not identically 0 |
| `powi` | `fn powi(self, e: i32) -> Self` |  | `e · x.powi(e - 1) · dx` |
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

The eight methods below `hypot` and above `is_nan` (`copysign` to `ln_1p`) are the floats of the survey (CD-15, answer (a));
`signum`, `floor`, `ceil`, `round`, `trunc` and `div_euclid` are "the rounding and sign functions" of P3.9, whose derivative is 0.
A conversion out of `f64` (`as` to an integer, to `f32`, `f16` or `f128`) is a rounding function whose derivative, 0, is stated
by the same rule (P3.9). [EVAL-08; CD-15, CD-59]

### Dynamic semantics, rules 11 to 14 added

11. **Float `%`.** `a % b` on floats is the remainder of the division truncated toward zero: `a - b · trunc(a / b)`, with the sign
    of `a`, NaN for `b = 0.0` and for an infinite `a`, and `a` for an infinite `b`; it is the function of `Rem` for the four
    float widths (H.10), and `a.rem_euclid(b)` (rule 9) is the other remainder. In `analog`, in a reaction and in a const
    context it is one value, equal in the three. Under `ddx` its derivative is `da - db · trunc(a / b)`. [SM-16; P1.11, EVAL-08]
12. `copysign(s)` is the magnitude of the value with the sign bit of `s`, NaN included. `mul_add(a, b)` is `self · a + b` rounded
    once. [CD-15]
13. `to_degrees` is the value times the constant `180 / π` and `to_radians` the value times `π / 180`, each constant correctly rounded to the format. `cbrt` is the real cube root, odd (`cbrt(-8.0)` is `-2.0`). `exp_m1` is `exp(x) - 1` and `ln_1p` is `ln(1 + x)`, each accurate when `x` is near 0 (rule 6 bounds both); `ln_1p(-1.0)` is `-inf`, and below `-1.0` it is NaN (rule 7). [CD-15]
14. `div_euclid(d)` is the `q` of rule 9: `x = d · q + r`, `0 <= r < |d|`, rounded to the format; `d = 0.0` gives NaN, as does an infinite `x`. For an infinite `d` it is `0.0`, or the integer `-1.0` (`1.0` for a negative `d`) for a negative `x`. [CD-15]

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

`f64::EPSILON` resolves (§1.1 Resolution). [NAME-09; CD-81 item 1]

---

## H.3 `bool`

| Name | Signature | Note |
| --- | --- | --- |
| `then` | `fn then<T, F: Fn() -> T>(self, f: F) -> T?` | `Some(f())` when true |
| `then_some` | `fn then_some<T>(self, v: T) -> T?` | `Some(v)` when true |

Rules 1 and 2 are as they are. [NAME-09]

---

## H.4 `Option`

The introduction reads:

> `Option` is declared in the standard library as an ordinary enum, in MSL (`std/option.msl`): `#[derive(..)] pub enum
> Option<T> { None, Some(T) }`, with `Some` and `None` re-exported by the prelude. **No rule of the compiler names it**: it is
> laid out by the derived-enum rule of §2 (one tag level, true for `Some`, then `T`), it has the traits that every enum has when
> its parts have them (so `Option<u8>` is ordered and `Option<bool>` is not), and `Option<T>` is written `T?` in every type
> position (P1.18). `?` (§1.8.14) is the function of the trait `Try` that `Option` implements, a left-out trailing parameter
> (§3.2.2) is `Omittable::omitted()`, which is `None` for `T?`, and an argument that is a `T` where a `T?` is wanted is
> `Lift::lift(x)`, `Some(x)` (§3.2.3); all three are in H.10. Its methods are declared there too, written in MSL, with no
> intrinsic body; one that takes a closure is generic with an `Fn` bound. `unwrap` is `match self { Some(v) => v, None =>
> panic("unwrap on None") }`, `panic` being the `std::core` function of §1 rule 11. [NAME-13; A3, CD-92]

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

**`expect` leaves.** `Option::expect` is no method of the library: `o.expect("msg")` is `E0161` like any name this appendix does
not list. The language has `where` for what `expect` did (CHK-01 AC 6): a param that must be given says so in a `where` or has no
default. `unwrap` stays. [CD-92; CHK-01 AC 6; the user: "o expect é útil ... mas aqui temos o `where` então pode eliminar"]

**Dynamic semantics**, rule 2 changed:

> 2. `unwrap` yields the payload of a `Some` and panics on `None`. At elaboration the panic is `E0104`; in a run it is `E0105`
>    naming the instance and the time (SM-14), whether or not a guard stands in the same expression. [SM-14; EVAL-07]

Rules 1, 3, 4 and 5 are as they are, the signatures reading `T?` where they read `Option<T>`.

---

## H.5 Arrays

| Name | Signature | Note |
| --- | --- | --- |
| `len` | `fn len(self) -> usize` |  |
| `is_empty` | `fn is_empty(self) -> bool` |  |
| `iter` | `fn iter(self) -> Iterator<T>` | an iterator, see H.7 |
| `contains` | `fn contains(self, x: T) -> bool` | `T: PartialEq` |
| `first` | `fn first(self) -> T?` |  |
| `last` | `fn last(self) -> T?` |  |
| `get` | `fn get(self, i: usize) -> T?` | `None` past the end |

`impl<T, const N: usize> [T; N]` also implements `IntoIterator<T>` and `Reversible<T>` (H.7, H.8). Rules 1 to 5 are as they are.
[NAME-09; P1.14]

---

## H.6 Ranges

`Range<T>` implements `IntoIterator<T>` and, over an integer type, `Reversible<T>`. The two methods and rules 1 to 3 are as they
are. The sentence "an integer range with both
bounds also has those of `Iterator<T>` (rule 3)" reads "an integer range with both bounds implements `IntoIterator<T>`, and its inherent
`impl` in `std` declares the methods of `Iterator<T>`, each written as `self.into_iter().f(..)`, so they are found in rank 1 of the
lookup (§3.7.8) like any inherent function; a range has no `Repr` and is an elaboration value (§1.5.11)". [NAME-09; P1.14]

---

## H.7 Iterator adaptors

### The introduction, `:191`

> 1. An iterator is a value that yields a finite sequence of elements, in order, once. It comes from `iter()` of an array (H.5),
>    from an integer range (H.6), or from an adaptor below. Its type is `Iterator<T>`, `T` the type of its elements (H.9). **It is
>    an elaboration value (P2.1): its leaves are the sources and adaptors that make it, so it may stand wherever a value of its
>    type may stand (P2.7): bound by a `let`, passed, returned, stored in an aggregate, matched, named as a type in a signature,
>    and be the receiver of the methods of this section. It has no `Repr`, so it is never carried or committed (`E0112`) and is
>    not a record field.** The earlier clause "and nothing else" is removed. [ELAB-06; P2.7, CD-61]

### Signatures

| Name | Signature | Note |
| --- | --- | --- |
| `map` | `fn map<U, F: Fn(T) -> U>(self, f: F) -> Iterator<U>` |  |
| `filter` | `fn filter<F: Fn(T) -> bool>(self, f: F) -> Iterator<T>` |  |
| `fold` | `fn fold<A, F: Fn(A, T) -> A>(self, init: A, f: F) -> A` | `A` is inferred by P5.2 from `init` and the expected type |
| `sum` | `fn sum(self) -> T` | declared in `impl<T: Add + Zero> Iterator<T>`: `T` implements `Add` and `Zero` |
| `count` | `fn count(self) -> usize` |  |
| `zip` | `fn zip<U, I: IntoIterator<U>>(self, o: I) -> Iterator<(T, U)>` | `o` is any `IntoIterator<U>`: an iterator, an integer range or an array |
| `enumerate` | `fn enumerate(self) -> Iterator<(usize, T)>` |  |
| `rev` | `fn rev(self) -> Iterator<T>` | the function of `Reversible<T>` (H.8), implemented by the reversible sources |
| `any` | `fn any<F: Fn(T) -> bool>(self, f: F) -> bool` |  |
| `all` | `fn all<F: Fn(T) -> bool>(self, f: F) -> bool` |  |

Rule 3 reads: "`rev` is the function of `Reversible<T>`, implemented for the iterator of an array, for an integer range, and for a
`map`, `enumerate`, `zip` or `rev` of those; a `rev` on any other iterator has no impl and is `E0180`, naming the missing impl.
`sum` requires `Add` and `Zero` of the element type, which `std` implements for the integer and float types." The sentence "Whether
`rev` applies is the engine's to know" goes. [NAME-09; P1.14]

---

## H.8 Traits

### The table, rows added

The prelude re-exports these beside the seven of today. Each is declared in `std` (§22.7); the compiler names none of them (P1.1).

| Trait | Written as | Note |
| --- | --- | --- |
| `Zero` | `trait Zero { const ZERO: Self; }`, `T: Zero` | implemented for the integer and float types; the start of `sum` |
| `IntoIterator<T>` | `trait IntoIterator<T> { fn into_iter(self) -> Iterator<T>; }` | implemented for `Iterator<T>`, for integer `Range<T>` and for `[T; N]`; `zip` takes any |
| `Reversible<T>` | `trait Reversible<T> { fn rev(self) -> Iterator<T>; }` | implemented by the reversible sources of H.7 rule 3 |
| `As<T>` | `trait As<T> { fn cast(self) -> T; }` | an intrinsic trait whose impls are `std`'s, one per row of §1.4.5 (H.10); a model writes none |
| `TableRow` | `#[derive(TableRow)]`, `T: TableRow` | the row type of `parse_table`; implemented for the number types, `bool` and `T?`, and structurally for a tuple, an array and a struct; derivable |

[NAME-03, NAME-09; P1.4, P1.14, T3]

### Rules changed

**Rule 1** is as it is. **Rule 4** (the `Default` rule) reads, in its list of built-in types that implement `Default`: "`()`,
`Option<T>` (`None`, for every `T`, by an `impl` in `std/option.msl`), and a tuple or an array `[T; N]` when every part does."
The integers, the floats, `bool` and `str` have no `Default` and no list of exceptions is written: they lack it by having no
impl (P1.11). [NAME-07, NAME-08]

**Rule 7** reads:

> 7. The built-in types implement these traits by impls written in `std`, and the structural types by P1.12:
>    - `bool`, `UInt<N>` and `Int<N>`: all of them but `Default` (`bool` has no `PartialOrd`);
>    - `()`: all of them, with a `Repr` of width 0;
>    - `Float<N>`: `PartialEq`, `PartialOrd` and `Debug`;
>    - `str`: `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Debug` and `Hash`, ordered lexicographically by code point;
>    - a tuple and an array `[T; N]`: each trait that every part implements;
>    - an `Option<T>`, like any enum with `#[derive(..)]`: each trait that `T` implements, and `Default` for every `T`;
>    - a function pointer: `Debug`.

[NAME-07, NAME-08; CD-16]

**Rule 8 (CD-95, option 2).** `From<T>` is `trait From<T> { fn from(x: T) -> Self; }`. `B::from(a)` is the function of the one
`impl From<A> for B`. **When `B` has no `impl From` at all, `from` is not a name of `B` and does not resolve (`E0161`, the code of
every name that does not resolve); when `B` has an `impl From<C> for B` for another type and `a` is not a `C`, the call is `E0180`,
naming the missing impl.** The generic resolution does this and no rule of its own names `from`. A conversion that can fail
returns a `T?` instead (`to_bits`, §22.1). The library implements `Logic<N>: From<UInt<N>>` and `Logic<1>: From<bool>` (§22.1).
[CD-95; NAME-01]

---

## H.9 Types

The row of the table for `Option<T>` reads "`T?`, the optional type: `Option<T>`, the enum of §22.11" and the first sentence of
the paragraph that follows is as it is.

**The paragraph at `:256`** (the one that begins "`Range<T>`, the type of a range expression") is rewritten, because it stated a
refusal (`P0001`) that no rule of the specification supports:

> `Range<T>`, the type of a range expression (§1.5.11, H.6), and `Iterator<T>`, the type of `iter()` (H.5) and of every adaptor
> of H.7, are declared in the standard library as `extern "intrinsic"` structs (§22.10, §3 rule 10), so a signature of the library
> names them. **A model may name them as well: as a parameter, a result, a field of a struct that is not a carrier, and the type
> of a `let`.** They are elaboration values (P2.1), so they stand where an elaboration value stands (P2.7) and nowhere a value
> must have a `Repr`: they are never carried or committed (`E0112`). No struct expression makes one (`E0186`). `Event` (§13),
> `Analysis` (§11.1) and the natures and bundles are the types of Parts II to IV.

[ELAB-06; P2.1, P2.7; `:256` of the plan]

---

## H.10 Operator traits and the traits of syntax

### Rule 5 reversed, and the table extended

The sentence "an operator on a struct, an enum or a library type is the function of an operator trait" stays, and **rule 5, "The
arithmetic and ordering operators have no trait: they apply to the types §1.5 lists", is reversed.** Every operator is the
function of a trait declared in `std::traits` (P1.10), and a model may implement them for its own types.

| Operator | Trait | Function |
| --- | --- | --- |
| addition, `a + b` | `Add<Rhs = Self, Out = Self>` | `fn add(self, rhs: Rhs) -> Out` |
| subtraction, `a - b` | `Sub<Rhs = Self, Out = Self>` | `fn sub(self, rhs: Rhs) -> Out` |
| multiplication, `a * b` | `Mul<Rhs = Self, Out = Self>` | `fn mul(self, rhs: Rhs) -> Out` |
| division, `a / b` | `Div<Rhs = Self, Out = Self>` | `fn div(self, rhs: Rhs) -> Out` |
| remainder, `a % b` | `Rem<Rhs = Self, Out = Self>` | `fn rem(self, rhs: Rhs) -> Out` |
| negation, `-a` | `Neg<Out = Self>` | `fn neg(self) -> Out` |
| ordering, `a < b`, `a <= b`, `a > b`, `a >= b` | `PartialOrd<Rhs = Self>` | `fn lt`, `fn le`, `fn gt`, `fn ge` (H.8 rule 3) |
| `a \|\| b` | `LogicalOr<Rhs = Self, Out = Self>` | `fn logical_or<F: Fn() -> Rhs>(self, rhs: F) -> Out` |
| `a && b` | `LogicalAnd<Rhs = Self, Out = Self>` | `fn logical_and<F: Fn() -> Rhs>(self, rhs: F) -> Out` |

The six traits of today (`BitAnd`, `BitOr`, `BitXor`, `Not`, `Shl`, `Shr`, `PartialEq`) stay. The number types get theirs from
impls in `std` with intrinsic bodies (`impl<const N: usize> Add for UInt<N> { extern "intrinsic" fn add(self, rhs: Self) ->
Self; }`, and so on for `Int` and `Float`, with `Rem` for the four float widths), and `bool` and `str` for `PartialEq` and
`PartialOrd`. What a type lacks, it lacks by having no impl: floats have no `Eq`, `Ord` or `Hash`. [NAME-07; P1.10, P1.11, CD-15]

### Static semantics, rules 1 to 5

1. An operator on operands is the function of the one `impl` whose type is the left operand's and whose `Rhs` is the right operand's;
   with none it is `E0180`, naming the missing impl and, in a generic body, the missing bound. [NAME-07]
2. For one operator trait, one type and one `Rhs`, at most one `impl` exists (`E0187`). `Out` is inferred as §1.5.1 to §1.5.5 say (D-6).
   [D-6; NAME-07 AC 8]
3. The built-in types implement these traits with the meaning §1.5 gives; §1.5 is unchanged.
4. A compound assignment `a &= b` is `a = a & b`.
5. An operator is typed as the path form `Add::add(a, b)` (§1.5.1 to §1.5.5 state it, D-10). [D-10; NAME-07]

`||` and `&&` are the functions of `LogicalOr` and `LogicalAnd`: `a || b` is `LogicalOr::logical_or(a, || b)` and `a && b` is
`LogicalAnd::logical_and(a, || b)`. The `bool` impls are MSL (`if self { true } else { rhs() }`), so short-circuit is the body of
the impl and no rule of evaluation. `impl LogicalOr for Event` and `impl LogicalAnd<bool> for Event` have intrinsic bodies (§13
rule 1); `!` has no `Not` impl on `Event` and `bool && Event` has no impl, so outside a guard and a reaction body both are `E0180`.
`settle() || ev` is `Event || Event`. A model may implement both traits for its own types. [NAME-11; A1, D-16]

### The traits of syntax (new)

These are `std` traits that a form of the language calls; none is an operator, and none has a special case in the compiler.

| Form | Trait | Declaration |
| --- | --- | --- |
| `x?` | `Try<T, R>` | `trait Try<T, R> { fn branch(self) -> ControlFlow<T, R>; }` |
| (the result of `branch`) | `ControlFlow<C, B>` | `enum ControlFlow<C, B> { Continue(C), Break(B) }` |
| a left-out optional parameter | `Omittable` | `trait Omittable { fn omitted() -> Self; }` |
| an argument that does not unify with its parameter | `Lift<U>` | `trait Lift<U> { fn lift(x: U) -> Self; }` |
| `x as T` | `As<T>` | `trait As<T> { fn cast(self) -> T; }` (H.8) |

1. `x?` is `match Try::branch(x) { ControlFlow::Continue(v) => v, ControlFlow::Break(r) => return r }`, `R` being the result type
   of the enclosing function or closure (P5.2). `Option` implements `Try` in MSL: `impl<T, U> Try<T, U?> for T?`. A result type
   with no impl is `E0180`, where `E0185` stood; `?` outside a function and a closure stays `E0185`. A model may implement `Try`
   for its own types. [NAME-12; A2, D-17]
2. `Option` is the one `std` type that implements `Omittable` (`omitted()` is `None`) and `impl<T> Lift<T> for T?` is the one `std`
   impl of `Lift`, so `idt(x, 0.5)` passes `Some(0.5)` and `idt(x, Some(0.5))` is legal. The scope of `Lift` is the one of P5.1
   (D-18): only at an argument, a connection or a param-block value, after unification fails, in one step, never for a
   receiver, an operand, a `let`, a result or a field, never at a bare type parameter; two impls that accept one argument are
   `E0181`, none with the types differing `E0180`. [CALL-01; A3, D-18]
3. `x as T` is `As::cast(x)` of the one `impl As<T>` for the type of `x`. The impls are written in `std`, one per row of §1.4.5; an
   enum without fields implements `As<uN>` and `As<iN>` by its declaration; with none the cast is `E0182`. The last row of §1.4.5
   (a type to the same type) is a definition, `x`, with the warning `W0101`. A model writes no impl of `As`. `x as T?` is
   `(x as T)?` (B.3.7). [NAME-10; CD-80]

---

## Where each item of the plan landed

| Item of the plan (T17) | Section of this draft |
| --- | --- |
| the derivative column, every `f64` method, `%` and `rem_euclid` included | H.2 table, rule 11 |
| H.4 (`Option` in MSL, `expect` leaves) | H.4 |
| H.6 (float `%`) | H.2 rule 11 (see "One label") |
| H.8 rule 8 (CD-95) | H.8 "Rule 8" |
| H.10 (rule 5 reversed, the operator traits, `LogicalOr`, `LogicalAnd`, `Try`, `ControlFlow`, `Omittable`, `Lift`) | H.10 |
| every method typed by its signature | opening rule 4, the tables of H.3 to H.7 |
| the surveyed methods of open question 11 | H.1 rows and rules 9 to 13; H.2 rows and rules 12 to 14 |
| `:191` | H.7 rule 1 |
| `:256` | H.9 |
