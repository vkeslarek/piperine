//! `UInt<N>` and `Int<N>`: the MSL integer types for `N` in 1..=64, held in a `u64` or an `i64` (spec). Arithmetic wraps modulo `2^N` in every build, `Int<N>` in two's complement
//! (MSL §1 rule 6); an integer division or remainder by zero panics naming the operation
//! (§1 rule 11). `as` among integer types truncates to the target's width and extends by the
//! source's sign (§1 rule 1); from `f64` it saturates to the target's range, NaN giving 0
//! (ROADMAP G4); a shift by `N` or more gives the mathematical result truncated to `N` bits: 0
//! for `<<` and an unsigned `>>`, the sign for a signed `>>` (ROADMAP G5).
//! A `UInt<N>` always holds a value below `2^N`; an `Int<N>` always holds its value sign-extended
//! to 64 bits. Every operation restores that form, so derived equality and order are the
//! integers' own.

use core::ops::{Add, BitAnd, BitOr, BitXor, Div, Mul, Neg, Not, Rem, Shl, Shr, Sub};

use super::control::Panic;

/// `UInt<N>` (`uN`): `N` bits, unsigned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnsignedInteger<const N: u32>(u64);

/// `Int<N>` (`iN`): `N` bits, two's complement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Integer<const N: u32>(i64);

impl<const N: u32> UnsignedInteger<N> {
    /// A width outside 1..=64 does not compile.
    const WIDTH: u32 = {
        assert!(N >= 1 && N <= 64, "UInt<N> holds 1 to 64 bits");
        N
    };
    /// The largest value, `2^N - 1`.
    pub const MAX: u64 = if N >= 64 { u64::MAX } else { (1u64 << N) - 1 };

    /// `v` reduced modulo `2^N`.
    pub fn new(v: u64) -> UnsignedInteger<N> {
        let _ = Self::WIDTH;
        UnsignedInteger(v & Self::MAX)
    }

    /// The value.
    pub fn get(self) -> u64 {
        self.0
    }

    /// The smaller unsigned value.
    pub fn min(self, other: UnsignedInteger<N>) -> UnsignedInteger<N> {
        if other.0 < self.0 { other } else { self }
    }

    /// The larger unsigned value.
    pub fn max(self, other: UnsignedInteger<N>) -> UnsignedInteger<N> {
        if other.0 > self.0 { other } else { self }
    }

    /// `self` limited to `lo..=hi`; panics when `lo > hi`, as Rust's `clamp` does.
    pub fn clamp(self, lo: UnsignedInteger<N>, hi: UnsignedInteger<N>) -> UnsignedInteger<N> {
        if lo.0 > hi.0 {
            Panic::raise(format!("`clamp` on UInt<{N}> with a lower bound {} above the upper bound {}", lo.0, hi.0));
        }
        self.max(lo).min(hi)
    }

    /// `self as UInt<M>`: the low `M` bits.
    pub fn to_unsigned_integer<const M: u32>(self) -> UnsignedInteger<M> {
        UnsignedInteger::new(self.0)
    }

    /// `self as Int<M>`: the low `M` bits, read in two's complement.
    pub fn to_integer<const M: u32>(self) -> Integer<M> {
        Integer::new(self.0 as i64)
    }

    /// `self as f64`, rounded to nearest as Rust's `as` does.
    pub fn to_f64(self) -> f64 {
        self.0 as f64
    }

    /// `x as UInt<N>`: truncated toward zero and saturated to `0..=2^N - 1`; NaN is 0.
    pub fn from_f64(x: f64) -> UnsignedInteger<N> {
        // `as u64` truncates toward zero, saturates to the `u64` range and maps NaN to 0.
        UnsignedInteger::new((x as u64).min(Self::MAX))
    }

    /// `b as UInt<N>`: 1 or 0.
    pub fn from_bool(b: bool) -> UnsignedInteger<N> {
        UnsignedInteger::new(u64::from(b))
    }

    /// `self << amount`: the low `N` bits of `self · 2^amount`.
    pub fn shl_by(self, amount: u64) -> UnsignedInteger<N> {
        if amount >= u64::from(N) { UnsignedInteger::new(0) } else { UnsignedInteger::new(self.0 << amount) }
    }

    /// `self >> amount`: `floor(self / 2^amount)`.
    pub fn shr_by(self, amount: u64) -> UnsignedInteger<N> {
        if amount >= u64::from(N) { UnsignedInteger::new(0) } else { UnsignedInteger::new(self.0 >> amount) }
    }

    /// The amount of a shift: never negative.
    fn amount(self, _op: &str) -> u64 {
        self.0
    }

    /// `self.pow(e)`: wraps modulo `2^N`.
    pub fn pow(self, e: UnsignedInteger<32>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.wrapping_pow(e.0 as u32))
    }

    /// The Euclidean remainder, `self % d` for an unsigned value; a zero `d` panics naming the
    /// operation.
    pub fn rem_euclid(self, d: UnsignedInteger<N>) -> UnsignedInteger<N> {
        if d.0 == 0 {
            Panic::raise(format!("`rem_euclid` by zero: UInt<{N}> {} rem_euclid 0", self.0));
        }
        UnsignedInteger::new(self.0 % d.0)
    }

    /// `self + o` held at `2^N - 1`.
    pub fn saturating_add(self, o: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.saturating_add(o.0).min(Self::MAX))
    }

    /// `self - o` held at 0.
    pub fn saturating_sub(self, o: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.saturating_sub(o.0))
    }

    /// `self * o` held at `2^N - 1`.
    pub fn saturating_mul(self, o: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.saturating_mul(o.0).min(Self::MAX))
    }

    /// `|self - o|`: the distance, never wrapping.
    pub fn abs_diff(self, o: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.abs_diff(o.0))
    }

    /// `self + o` modulo `2^N`.
    pub fn wrapping_add(self, o: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.wrapping_add(o.0))
    }

    /// `self - o` modulo `2^N`.
    pub fn wrapping_sub(self, o: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.wrapping_sub(o.0))
    }

    /// `self * o` modulo `2^N`.
    pub fn wrapping_mul(self, o: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.wrapping_mul(o.0))
    }

    /// The zero bits above the highest set bit, among the `N`.
    pub fn leading_zeros(self) -> UnsignedInteger<32> {
        UnsignedInteger::new(u64::from(self.0.leading_zeros() - (64 - N)))
    }

    /// The zero bits below the lowest set bit; `N` for zero.
    pub fn trailing_zeros(self) -> UnsignedInteger<32> {
        UnsignedInteger::new(if self.0 == 0 { u64::from(N) } else { u64::from(self.0.trailing_zeros()) })
    }

    /// The set bits.
    pub fn count_ones(self) -> UnsignedInteger<32> {
        UnsignedInteger::new(u64::from(self.0.count_ones()))
    }

    /// The `N` bits rotated `n` places toward the high end, `n` taken modulo `N`.
    pub fn rotate_left(self, n: UnsignedInteger<32>) -> UnsignedInteger<N> {
        let places = (n.get() % u64::from(N)) as u32;
        if places == 0 { self } else { UnsignedInteger::new((self.0 << places) | (self.0 >> (N - places))) }
    }

    /// The `N` bits rotated `n` places toward the low end, `n` taken modulo `N`.
    pub fn rotate_right(self, n: UnsignedInteger<32>) -> UnsignedInteger<N> {
        self.rotate_left(UnsignedInteger::new(u64::from(N) - n.get() % u64::from(N)))
    }

    /// The Euclidean quotient, `self / d` for an unsigned value; a zero `d` panics naming the operation.
    pub fn div_euclid(self, d: UnsignedInteger<N>) -> UnsignedInteger<N> {
        if d.0 == 0 {
            Panic::raise(format!("`div_euclid` by zero: UInt<{N}> {} div_euclid 0", self.0));
        }
        UnsignedInteger::new(self.0 / d.0)
    }

    /// Whether `self + o` leaves `0..=2^N - 1`.
    pub fn add_overflows(self, o: UnsignedInteger<N>) -> bool {
        self.0.checked_add(o.0).is_none_or(|s| s > Self::MAX)
    }

    /// Whether `self - o` leaves `0..=2^N - 1`.
    pub fn sub_overflows(self, o: UnsignedInteger<N>) -> bool {
        self.0 < o.0
    }

    /// Whether `self * o` leaves `0..=2^N - 1`.
    pub fn mul_overflows(self, o: UnsignedInteger<N>) -> bool {
        self.0.checked_mul(o.0).is_none_or(|p| p > Self::MAX)
    }
}

impl<const N: u32> Integer<N> {
    /// A width outside 1..=64 does not compile.
    const WIDTH: u32 = {
        assert!(N >= 1 && N <= 64, "Int<N> holds 1 to 64 bits");
        N
    };
    /// The largest value, `2^(N-1) - 1`.
    pub const MAX: i64 = if N >= 64 { i64::MAX } else { (1i64 << (N - 1)) - 1 };
    /// The smallest value, `-2^(N-1)`.
    pub const MIN: i64 = if N >= 64 { i64::MIN } else { -(1i64 << (N - 1)) };

    /// `v` reduced modulo `2^N` into `MIN..=MAX`.
    pub fn new(v: i64) -> Integer<N> {
        let shift = 64 - Self::WIDTH;
        Integer((v << shift) >> shift)
    }

    /// The value.
    pub fn get(self) -> i64 {
        self.0
    }

    /// The smaller signed value.
    pub fn min(self, other: Integer<N>) -> Integer<N> {
        if other.0 < self.0 { other } else { self }
    }

    /// The larger signed value.
    pub fn max(self, other: Integer<N>) -> Integer<N> {
        if other.0 > self.0 { other } else { self }
    }

    /// `self` limited to `lo..=hi`; panics when `lo > hi`, as Rust's `clamp` does.
    pub fn clamp(self, lo: Integer<N>, hi: Integer<N>) -> Integer<N> {
        if lo.0 > hi.0 {
            Panic::raise(format!("`clamp` on Int<{N}> with a lower bound {} above the upper bound {}", lo.0, hi.0));
        }
        self.max(lo).min(hi)
    }

    /// `self as UInt<M>`: sign-extended, then the low `M` bits.
    pub fn to_unsigned_integer<const M: u32>(self) -> UnsignedInteger<M> {
        UnsignedInteger::new(self.0 as u64)
    }

    /// `self as Int<M>`: sign-extended, then the low `M` bits in two's complement.
    pub fn to_integer<const M: u32>(self) -> Integer<M> {
        Integer::new(self.0)
    }

    /// `self as f64`, rounded to nearest as Rust's `as` does.
    pub fn to_f64(self) -> f64 {
        self.0 as f64
    }

    /// `x as Int<N>`: truncated toward zero and saturated to `MIN..=MAX`; NaN is 0.
    pub fn from_f64(x: f64) -> Integer<N> {
        // `as i64` truncates toward zero, saturates to the `i64` range and maps NaN to 0.
        Integer::new((x as i64).clamp(Self::MIN, Self::MAX))
    }

    /// `b as Int<N>`: 1 or 0, so `true as i1` is -1, as two's complement has it.
    pub fn from_bool(b: bool) -> Integer<N> {
        Integer::new(i64::from(b))
    }

    /// `self << amount`: the low `N` bits of `self · 2^amount`.
    pub fn shl_by(self, amount: u64) -> Integer<N> {
        if amount >= u64::from(N) { Integer::new(0) } else { Integer::new(((self.0 as u64) << amount) as i64) }
    }

    /// `self >> amount`: `floor(self / 2^amount)`, filling with the sign.
    pub fn shr_by(self, amount: u64) -> Integer<N> {
        if amount >= u64::from(N) { Integer::new(if self.0 < 0 { -1 } else { 0 }) } else { Integer::new(self.0 >> amount) }
    }

    /// The amount of a shift: a negative one panics naming the operation.
    fn amount(self, op: &str) -> u64 {
        if self.0 < 0 {
            Panic::raise(format!("a shift by a negative amount: `{op}` by Int<{N}> {}", self.0));
        }
        self.0 as u64
    }

    /// `|self|`; `MIN` wraps to `MIN`, as Rust's `wrapping_abs`.
    pub fn abs(self) -> Integer<N> {
        Integer::new(self.0.wrapping_abs())
    }

    /// `-1`, `0` or `1` by the sign of `self`.
    pub fn signum(self) -> Integer<N> {
        Integer::new(self.0.signum())
    }

    /// `self.pow(e)`: wraps modulo `2^N`.
    pub fn pow(self, e: UnsignedInteger<32>) -> Integer<N> {
        Integer::new(self.0.wrapping_pow(e.get() as u32))
    }

    /// The Euclidean remainder, never negative; a zero `d` panics naming the operation.
    pub fn rem_euclid(self, d: Integer<N>) -> Integer<N> {
        if d.0 == 0 {
            Panic::raise(format!("`rem_euclid` by zero: Int<{N}> {} rem_euclid 0", self.0));
        }
        Integer::new(self.0.wrapping_rem_euclid(d.0))
    }

    /// `self + o` held in `MIN..=MAX`.
    pub fn saturating_add(self, o: Integer<N>) -> Integer<N> {
        Integer::new(self.0.saturating_add(o.0).clamp(Self::MIN, Self::MAX))
    }

    /// `self - o` held in `MIN..=MAX`.
    pub fn saturating_sub(self, o: Integer<N>) -> Integer<N> {
        Integer::new(self.0.saturating_sub(o.0).clamp(Self::MIN, Self::MAX))
    }

    /// `self * o` held in `MIN..=MAX`.
    pub fn saturating_mul(self, o: Integer<N>) -> Integer<N> {
        Integer::new(self.0.saturating_mul(o.0).clamp(Self::MIN, Self::MAX))
    }

    /// `|self - o|` as the unsigned type of the width: the distance, never wrapping.
    pub fn abs_diff(self, o: Integer<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.abs_diff(o.0))
    }

    /// `self + o` modulo `2^N`.
    pub fn wrapping_add(self, o: Integer<N>) -> Integer<N> {
        Integer::new(self.0.wrapping_add(o.0))
    }

    /// `self - o` modulo `2^N`.
    pub fn wrapping_sub(self, o: Integer<N>) -> Integer<N> {
        Integer::new(self.0.wrapping_sub(o.0))
    }

    /// `self * o` modulo `2^N`.
    pub fn wrapping_mul(self, o: Integer<N>) -> Integer<N> {
        Integer::new(self.0.wrapping_mul(o.0))
    }

    /// The zero bits above the highest set bit of the `N`-bit pattern.
    pub fn leading_zeros(self) -> UnsignedInteger<32> {
        self.to_unsigned_integer::<N>().leading_zeros()
    }

    /// The zero bits below the lowest set bit of the pattern; `N` for zero.
    pub fn trailing_zeros(self) -> UnsignedInteger<32> {
        self.to_unsigned_integer::<N>().trailing_zeros()
    }

    /// The set bits of the pattern.
    pub fn count_ones(self) -> UnsignedInteger<32> {
        self.to_unsigned_integer::<N>().count_ones()
    }

    /// The `N` bits rotated `n` places toward the high end, `n` taken modulo `N`.
    pub fn rotate_left(self, n: UnsignedInteger<32>) -> Integer<N> {
        self.to_unsigned_integer::<N>().rotate_left(n).to_integer::<N>()
    }

    /// The `N` bits rotated `n` places toward the low end, `n` taken modulo `N`.
    pub fn rotate_right(self, n: UnsignedInteger<32>) -> Integer<N> {
        self.to_unsigned_integer::<N>().rotate_right(n).to_integer::<N>()
    }

    /// The Euclidean quotient: `q` of `self = q * d + r`, `0 <= r < |d|`; the least value over `-1` wraps to itself; a
    /// zero `d` panics naming the operation.
    pub fn div_euclid(self, d: Integer<N>) -> Integer<N> {
        if d.0 == 0 {
            Panic::raise(format!("`div_euclid` by zero: Int<{N}> {} div_euclid 0", self.0));
        }
        Integer::new(self.0.wrapping_div_euclid(d.0))
    }

    /// Whether `self + o` leaves `MIN..=MAX`.
    pub fn add_overflows(self, o: Integer<N>) -> bool {
        self.0.checked_add(o.0).is_none_or(|s| !(Self::MIN..=Self::MAX).contains(&s))
    }

    /// Whether `self - o` leaves `MIN..=MAX`.
    pub fn sub_overflows(self, o: Integer<N>) -> bool {
        self.0.checked_sub(o.0).is_none_or(|s| !(Self::MIN..=Self::MAX).contains(&s))
    }

    /// Whether `self * o` leaves `MIN..=MAX`.
    pub fn mul_overflows(self, o: Integer<N>) -> bool {
        self.0.checked_mul(o.0).is_none_or(|p| !(Self::MIN..=Self::MAX).contains(&p))
    }
}

/// `unwrap` and `expect` of an `Option` carried as the pair `(is, value)`.
pub struct Unwrap;

impl Unwrap {
    /// `value` when `is` holds; otherwise a panic with Rust's `unwrap` text, or with `message`
    /// for `expect`. A panic in a device call is a fault of the run.
    pub fn of<T>(is: bool, value: T, message: Option<&str>) -> T {
        if is {
            return value;
        }
        match message {
            Some(message) => Panic::raise(message.to_string()),
            None => Panic::raise("called `Option::unwrap()` on a `None` value".to_string()),
        }
    }
}

impl<const N: u32> Add for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn add(self, rhs: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.wrapping_add(rhs.0))
    }
}

impl<const N: u32> Sub for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn sub(self, rhs: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.wrapping_sub(rhs.0))
    }
}

impl<const N: u32> Mul for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn mul(self, rhs: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.wrapping_mul(rhs.0))
    }
}

impl<const N: u32> Div for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn div(self, rhs: UnsignedInteger<N>) -> UnsignedInteger<N> {
        if rhs.0 == 0 {
            Panic::raise(format!("integer division by zero: UInt<{N}> {} / 0", self.0));
        }
        UnsignedInteger::new(self.0 / rhs.0)
    }
}

impl<const N: u32> Rem for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn rem(self, rhs: UnsignedInteger<N>) -> UnsignedInteger<N> {
        if rhs.0 == 0 {
            Panic::raise(format!("integer remainder by zero: UInt<{N}> {} % 0", self.0));
        }
        UnsignedInteger::new(self.0 % rhs.0)
    }
}

impl<const N: u32> Neg for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn neg(self) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0.wrapping_neg())
    }
}

impl<const N: u32> Not for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn not(self) -> UnsignedInteger<N> {
        UnsignedInteger::new(!self.0)
    }
}

impl<const N: u32> BitAnd for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn bitand(self, rhs: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0 & rhs.0)
    }
}

impl<const N: u32> BitOr for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn bitor(self, rhs: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0 | rhs.0)
    }
}

impl<const N: u32> BitXor for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn bitxor(self, rhs: UnsignedInteger<N>) -> UnsignedInteger<N> {
        UnsignedInteger::new(self.0 ^ rhs.0)
    }
}

impl<const N: u32, const M: u32> Shl<UnsignedInteger<M>> for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn shl(self, rhs: UnsignedInteger<M>) -> UnsignedInteger<N> {
        self.shl_by(rhs.amount("<<"))
    }
}

impl<const N: u32, const M: u32> Shl<Integer<M>> for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn shl(self, rhs: Integer<M>) -> UnsignedInteger<N> {
        self.shl_by(rhs.amount("<<"))
    }
}

impl<const N: u32, const M: u32> Shr<UnsignedInteger<M>> for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn shr(self, rhs: UnsignedInteger<M>) -> UnsignedInteger<N> {
        self.shr_by(rhs.amount(">>"))
    }
}

impl<const N: u32, const M: u32> Shr<Integer<M>> for UnsignedInteger<N> {
    type Output = UnsignedInteger<N>;
    fn shr(self, rhs: Integer<M>) -> UnsignedInteger<N> {
        self.shr_by(rhs.amount(">>"))
    }
}

impl<const N: u32> Add for Integer<N> {
    type Output = Integer<N>;
    fn add(self, rhs: Integer<N>) -> Integer<N> {
        Integer::new(self.0.wrapping_add(rhs.0))
    }
}

impl<const N: u32> Sub for Integer<N> {
    type Output = Integer<N>;
    fn sub(self, rhs: Integer<N>) -> Integer<N> {
        Integer::new(self.0.wrapping_sub(rhs.0))
    }
}

impl<const N: u32> Mul for Integer<N> {
    type Output = Integer<N>;
    fn mul(self, rhs: Integer<N>) -> Integer<N> {
        Integer::new(self.0.wrapping_mul(rhs.0))
    }
}

impl<const N: u32> Div for Integer<N> {
    type Output = Integer<N>;
    /// Truncated toward zero, as Rust's; `MIN / -1` wraps to `MIN`.
    fn div(self, rhs: Integer<N>) -> Integer<N> {
        if rhs.0 == 0 {
            Panic::raise(format!("integer division by zero: Int<{N}> {} / 0", self.0));
        }
        Integer::new(self.0.wrapping_div(rhs.0))
    }
}

impl<const N: u32> Rem for Integer<N> {
    type Output = Integer<N>;
    /// The sign of the dividend, as Rust's; `MIN % -1` is 0.
    fn rem(self, rhs: Integer<N>) -> Integer<N> {
        if rhs.0 == 0 {
            Panic::raise(format!("integer remainder by zero: Int<{N}> {} % 0", self.0));
        }
        Integer::new(self.0.wrapping_rem(rhs.0))
    }
}

impl<const N: u32> Neg for Integer<N> {
    type Output = Integer<N>;
    fn neg(self) -> Integer<N> {
        Integer::new(self.0.wrapping_neg())
    }
}

impl<const N: u32> Not for Integer<N> {
    type Output = Integer<N>;
    fn not(self) -> Integer<N> {
        Integer::new(!self.0)
    }
}

impl<const N: u32> BitAnd for Integer<N> {
    type Output = Integer<N>;
    fn bitand(self, rhs: Integer<N>) -> Integer<N> {
        Integer::new(self.0 & rhs.0)
    }
}

impl<const N: u32> BitOr for Integer<N> {
    type Output = Integer<N>;
    fn bitor(self, rhs: Integer<N>) -> Integer<N> {
        Integer::new(self.0 | rhs.0)
    }
}

impl<const N: u32> BitXor for Integer<N> {
    type Output = Integer<N>;
    fn bitxor(self, rhs: Integer<N>) -> Integer<N> {
        Integer::new(self.0 ^ rhs.0)
    }
}

impl<const N: u32, const M: u32> Shl<UnsignedInteger<M>> for Integer<N> {
    type Output = Integer<N>;
    fn shl(self, rhs: UnsignedInteger<M>) -> Integer<N> {
        self.shl_by(rhs.amount("<<"))
    }
}

impl<const N: u32, const M: u32> Shl<Integer<M>> for Integer<N> {
    type Output = Integer<N>;
    fn shl(self, rhs: Integer<M>) -> Integer<N> {
        self.shl_by(rhs.amount("<<"))
    }
}

impl<const N: u32, const M: u32> Shr<UnsignedInteger<M>> for Integer<N> {
    type Output = Integer<N>;
    fn shr(self, rhs: UnsignedInteger<M>) -> Integer<N> {
        self.shr_by(rhs.amount(">>"))
    }
}

impl<const N: u32, const M: u32> Shr<Integer<M>> for Integer<N> {
    type Output = Integer<N>;
    fn shr(self, rhs: Integer<M>) -> Integer<N> {
        self.shr_by(rhs.amount(">>"))
    }
}

#[cfg(test)]
mod tests {
    use crate::runtime::panic_text::PanicText;
    use super::{Integer, UnsignedInteger};

    /// The references: the operation done on the integers themselves in `i128` (wrapping only
    /// where a product of two 64-bit values would leave `i128`, which a reduction modulo
    /// `2^N <= 2^64` does not see), then reduced modulo `2^N` into the type's range.
    struct Reference;

    impl Reference {
        fn modulus(n: u32) -> i128 {
            1i128 << n
        }

        /// `v` modulo `2^n` in `0..2^n`.
        fn unsigned(v: i128, n: u32) -> i128 {
            v.rem_euclid(Self::modulus(n))
        }

        /// `v` modulo `2^n` in `-2^(n-1)..2^(n-1)`.
        fn signed(v: i128, n: u32) -> i128 {
            let r = Self::unsigned(v, n);
            if r >= Self::modulus(n) / 2 { r - Self::modulus(n) } else { r }
        }

        /// `a op b` on the integers; `None` for a division or remainder by zero.
        fn apply(op: &str, a: i128, b: i128) -> Option<i128> {
            Some(match op {
                "+" => a + b,
                "-" => a - b,
                "*" => a.wrapping_mul(b),
                "/" if b == 0 => return None,
                "%" if b == 0 => return None,
                "/" => a / b,
                "%" => a % b,
                "&" => a & b,
                "|" => a | b,
                "^" => a ^ b,
                _ => unreachable!("no operator {op}"),
            })
        }
    }

    /// A fixed linear congruential sequence of 64-bit words.
    struct Words(u64);

    impl Iterator for Words {
        type Item = u64;
        fn next(&mut self) -> Option<u64> {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            Some(self.0 ^ (self.0 >> 29))
        }
    }

    const OPS: [&str; 8] = ["+", "-", "*", "/", "%", "&", "|", "^"];

    /// Every operator of the fixed-width integers against the reference.
    struct OperatorSweep;

    impl OperatorSweep {
        /// Every operator of `UInt<N>` against the reference, at the boundaries and 1000 random
        /// pairs.
        fn unsigned<const N: u32>() {
            let max = UnsignedInteger::<N>::MAX;
            let mut values = vec![0, 1, 2, max / 2, max / 2 + 1, max.saturating_sub(1), max];
            let mut words = Words(u64::from(N) * 7919);
            let pairs: Vec<(u64, u64)> = (0..1000).map(|_| (words.next().unwrap_or(0) & max, words.next().unwrap_or(0) & max)).collect();
            values.retain(|v| *v <= max);
            values.sort_unstable();
            values.dedup();
            let edges: Vec<(u64, u64)> = values.iter().flat_map(|a| values.iter().map(move |b| (*a, *b))).collect();
            for (a, b) in edges.into_iter().chain(pairs) {
                let (x, y) = (UnsignedInteger::<N>::new(a), UnsignedInteger::<N>::new(b));
                assert_eq!((x.get(), y.get()), (a, b), "UInt<{N}> holds {a} and {b}");
                for op in OPS {
                    let got = match op {
                        "/" | "%" if b == 0 => {
                            let message = PanicText::panic_of(move || {
                                let _ = if op == "/" { x / y } else { x % y };
                            });
                            let what = if op == "/" { "division" } else { "remainder" };
                            let message = message.unwrap_or_else(|| panic!("UInt<{N}> {a} {op} 0 did not panic"));
                            assert!(message.contains(what) && message.contains(&format!("UInt<{N}>")), "the panic names the operation: {message}");
                            continue;
                        }
                        "+" => x + y,
                        "-" => x - y,
                        "*" => x * y,
                        "/" => x / y,
                        "%" => x % y,
                        "&" => x & y,
                        "|" => x | y,
                        _ => x ^ y,
                    };
                    let want = Reference::apply(op, i128::from(a), i128::from(b)).map(|v| Reference::unsigned(v, N));
                    assert_eq!(Some(i128::from(got.get())), want, "UInt<{N}>: {a} {op} {b}");
                }
                assert_eq!(i128::from((-x).get()), Reference::unsigned(-i128::from(a), N), "UInt<{N}>: -{a}");
                assert_eq!(i128::from((!x).get()), Reference::unsigned(!i128::from(a), N), "UInt<{N}>: !{a}");
                assert_eq!(x < y, a < b, "UInt<{N}>: {a} < {b}");
                assert_eq!(x == y, a == b, "UInt<{N}>: {a} == {b}");
                assert_eq!(x.min(y).get(), a.min(b));
                assert_eq!(x.max(y).get(), a.max(b));
            }
            // `u9` 511 + 1 is 0 (spec RS-10, Independent Test)
            if N == 9 {
                assert_eq!(UnsignedInteger::<9>::new(511) + UnsignedInteger::<9>::new(1), UnsignedInteger::<9>::new(0));
            }
        }

        /// Every operator of `Int<N>` against the reference, at the boundaries and 1000 random
        /// pairs.
        fn signed<const N: u32>() {
            let (min, max) = (Integer::<N>::MIN, Integer::<N>::MAX);
            let mut values = vec![min, min + 1, -2, -1, 0, 1, 2, max - 1, max];
            values.retain(|v| (min..=max).contains(v));
            values.sort_unstable();
            values.dedup();
            let mut words = Words(u64::from(N) * 104_729);
            let mut draw = || Integer::<N>::new(words.next().unwrap_or(0) as i64).get();
            let pairs: Vec<(i64, i64)> = (0..1000).map(|_| (draw(), draw())).collect();
            let edges: Vec<(i64, i64)> = values.iter().flat_map(|a| values.iter().map(move |b| (*a, *b))).collect();
            for (a, b) in edges.into_iter().chain(pairs) {
                let (x, y) = (Integer::<N>::new(a), Integer::<N>::new(b));
                assert_eq!((x.get(), y.get()), (a, b), "Int<{N}> holds {a} and {b}");
                for op in OPS {
                    let got = match op {
                        "/" | "%" if b == 0 => {
                            let message = PanicText::panic_of(move || {
                                let _ = if op == "/" { x / y } else { x % y };
                            });
                            let what = if op == "/" { "division" } else { "remainder" };
                            let message = message.unwrap_or_else(|| panic!("Int<{N}> {a} {op} 0 did not panic"));
                            assert!(message.contains(what) && message.contains(&format!("Int<{N}>")), "the panic names the operation: {message}");
                            continue;
                        }
                        "+" => x + y,
                        "-" => x - y,
                        "*" => x * y,
                        "/" => x / y,
                        "%" => x % y,
                        "&" => x & y,
                        "|" => x | y,
                        _ => x ^ y,
                    };
                    let want = Reference::apply(op, i128::from(a), i128::from(b)).map(|v| Reference::signed(v, N));
                    assert_eq!(Some(i128::from(got.get())), want, "Int<{N}>: {a} {op} {b}");
                }
                assert_eq!(i128::from((-x).get()), Reference::signed(-i128::from(a), N), "Int<{N}>: -{a}");
                assert_eq!(i128::from((!x).get()), Reference::signed(!i128::from(a), N), "Int<{N}>: !{a}");
                assert_eq!(x < y, a < b, "Int<{N}>: {a} < {b}");
                assert_eq!(x.min(y).get(), a.min(b));
                assert_eq!(x.max(y).get(), a.max(b));
            }
        }

        /// Shifts of `UInt<N>`/`Int<N>` by `0..=N + 70` against `floor(a · 2^k)` and `floor(a / 2^k)`
        /// reduced to `N` bits.
        fn shifts<const N: u32>() {
            let mut words = Words(u64::from(N) + 5);
            for _ in 0..50 {
                let w = words.next().unwrap_or(0);
                let (u, i) = (UnsignedInteger::<N>::new(w), Integer::<N>::new(w as i64));
                for k in 0..=u64::from(N) + 70 {
                    let (ua, ia) = (i128::from(u.get()), i128::from(i.get()));
                    let shl = |a: i128| if k >= 64 { 0 } else { a.wrapping_mul(1i128 << k) };
                    let shr = |a: i128| if k >= 127 { if a < 0 { -1 } else { 0 } } else { a >> k };
                    assert_eq!(i128::from(u.shl_by(k).get()), Reference::unsigned(shl(ua), N), "UInt<{N}> {ua} << {k}");
                    assert_eq!(i128::from(u.shr_by(k).get()), shr(ua), "UInt<{N}> {ua} >> {k}");
                    assert_eq!(i128::from(i.shl_by(k).get()), Reference::signed(shl(ia), N), "Int<{N}> {ia} << {k}");
                    assert_eq!(i128::from(i.shr_by(k).get()), shr(ia), "Int<{N}> {ia} >> {k}");
                }
            }
        }

        /// The saturating, overflow and `pow` rows of `UInt<N>`.
        fn unsigned_rows<const N: u32>() {
            let max = UnsignedInteger::<N>::MAX;
            let mut words = Words(u64::from(N) * 31);
            let mut values = vec![0, 1, 2, max / 2, max.saturating_sub(1), max];
            values.retain(|v| *v <= max);
            values.extend((0..40).map(|_| words.next().unwrap_or(0) & max));
            for &a in &values {
                for &b in &values {
                    let (x, y) = (UnsignedInteger::<N>::new(a), UnsignedInteger::<N>::new(b));
                    let (ia, ib) = (i128::from(a), i128::from(b));
                    let range = (0, i128::from(max));
                    assert_eq!(i128::from(x.saturating_add(y).get()), Rows::hold(ia + ib, range.0, range.1), "u{N}: {a} saturating_add {b}");
                    assert_eq!(i128::from(x.saturating_sub(y).get()), Rows::hold(ia - ib, range.0, range.1), "u{N}: {a} saturating_sub {b}");
                    assert_eq!(i128::from(x.saturating_mul(y).get()), Rows::hold(ia.saturating_mul(ib), range.0, range.1), "u{N}: {a} saturating_mul {b}");
                    assert_eq!(x.add_overflows(y), ia + ib > range.1, "u{N}: {a} add_overflows {b}");
                    assert_eq!(x.sub_overflows(y), ia - ib < 0, "u{N}: {a} sub_overflows {b}");
                    assert_eq!(x.mul_overflows(y), ia.saturating_mul(ib) > range.1, "u{N}: {a} mul_overflows {b}");
                    if b != 0 {
                        assert_eq!(x.rem_euclid(y).get(), a % b, "u{N}: {a} rem_euclid {b}");
                    }
                }
                for e in [0u32, 1, 2, 5, 13, 70] {
                    assert_eq!(i128::from(UnsignedInteger::<N>::new(a).pow(UnsignedInteger::<32>::new(u64::from(e))).get()), Rows::power(i128::from(a), e, N), "u{N}: {a}.pow({e})");
                }
            }
        }

        /// The same rows of `Int<N>`, with `abs` and `signum`.
        fn signed_rows<const N: u32>() {
            let (min, max) = (Integer::<N>::MIN, Integer::<N>::MAX);
            let mut words = Words(u64::from(N) * 37);
            let mut values = vec![min, min + 1, -2, -1, 0, 1, 2, max - 1, max];
            values.retain(|v| (min..=max).contains(v));
            values.extend((0..40).map(|_| Integer::<N>::new(words.next().unwrap_or(0) as i64).get()));
            for &a in &values {
                let x = Integer::<N>::new(a);
                let ia = i128::from(a);
                let range = (i128::from(min), i128::from(max));
                assert_eq!(i128::from(x.abs().get()), Reference::signed(ia.abs(), N), "i{N}: {a}.abs()");
                assert_eq!(i128::from(x.signum().get()), Reference::signed(ia.signum(), N), "i{N}: {a}.signum()");
                for &b in &values {
                    let (y, ib) = (Integer::<N>::new(b), i128::from(b));
                    assert_eq!(i128::from(x.saturating_add(y).get()), Rows::hold(ia + ib, range.0, range.1), "i{N}: {a} saturating_add {b}");
                    assert_eq!(i128::from(x.saturating_sub(y).get()), Rows::hold(ia - ib, range.0, range.1), "i{N}: {a} saturating_sub {b}");
                    assert_eq!(i128::from(x.saturating_mul(y).get()), Rows::hold(ia.saturating_mul(ib), range.0, range.1), "i{N}: {a} saturating_mul {b}");
                    assert_eq!(x.add_overflows(y), !(range.0..=range.1).contains(&(ia + ib)), "i{N}: {a} add_overflows {b}");
                    assert_eq!(x.sub_overflows(y), !(range.0..=range.1).contains(&(ia - ib)), "i{N}: {a} sub_overflows {b}");
                    assert_eq!(x.mul_overflows(y), !(range.0..=range.1).contains(&(ia.saturating_mul(ib))), "i{N}: {a} mul_overflows {b}");
                    if b != 0 {
                        // the Euclidean remainder is in 0..|b|, and `a - r` is a multiple of `b`
                        let r = i128::from(x.rem_euclid(y).get());
                        assert!((0..ib.abs()).contains(&r) && (ia - r) % ib == 0, "i{N}: {a} rem_euclid {b} = {r}");
                    }
                }
                for e in [0u32, 1, 2, 5, 13, 70] {
                    assert_eq!(i128::from(x.pow(UnsignedInteger::<32>::new(u64::from(e))).get()), Reference::signed(Rows::power(ia, e, N), N), "i{N}: {a}.pow({e})");
                }
            }
        }
    }

    #[test]
    fn arithmetic_wraps_at_every_width() {
        // spec RS-10 AC 1, MSL §1 rule 6 and rule 11: `+ - * / %` and unary `-` modulo `2^N`,
        // `Int<N>` in two's complement, a zero divisor a panic; the bit operators with them.
        OperatorSweep::unsigned::<1>();
        OperatorSweep::unsigned::<3>();
        OperatorSweep::unsigned::<8>();
        OperatorSweep::unsigned::<9>();
        OperatorSweep::unsigned::<12>();
        OperatorSweep::unsigned::<16>();
        OperatorSweep::unsigned::<31>();
        OperatorSweep::unsigned::<32>();
        OperatorSweep::unsigned::<63>();
        OperatorSweep::unsigned::<64>();
        OperatorSweep::signed::<1>();
        OperatorSweep::signed::<3>();
        OperatorSweep::signed::<8>();
        OperatorSweep::signed::<9>();
        OperatorSweep::signed::<12>();
        OperatorSweep::signed::<16>();
        OperatorSweep::signed::<31>();
        OperatorSweep::signed::<32>();
        OperatorSweep::signed::<63>();
        OperatorSweep::signed::<64>();
        // signed edge cases written out: MIN / -1 and -MIN wrap to MIN, MIN % -1 is 0, division
        // truncates toward zero and the remainder takes the dividend's sign (as Rust)
        let (min, minus_one) = (Integer::<8>::new(-128), Integer::<8>::new(-1));
        assert_eq!((min / minus_one).get(), -128);
        assert_eq!((-min).get(), -128);
        assert_eq!((min % minus_one).get(), 0);
        assert_eq!((Integer::<8>::new(-7) / Integer::<8>::new(2)).get(), -3);
        assert_eq!((Integer::<8>::new(-7) % Integer::<8>::new(2)).get(), -1);
        assert_eq!((Integer::<8>::new(7) % Integer::<8>::new(-2)).get(), 1);
        assert_eq!((Integer::<64>::new(i64::MIN) / Integer::<64>::new(-1)).get(), i64::MIN);
        assert_eq!((Integer::<1>::new(-1) * Integer::<1>::new(-1)).get(), -1, "i1: (-1)·(-1) = 1 = -1 mod 2");
        assert_eq!((UnsignedInteger::<9>::new(0) - UnsignedInteger::<9>::new(1)).get(), 511);
        assert_eq!((UnsignedInteger::<64>::new(u64::MAX) + UnsignedInteger::<64>::new(1)).get(), 0);
    }

    #[test]
    fn casts_truncate_and_extend_by_the_source_sign() {
        // spec RS-10 AC 2, MSL §1 rule 1 ("as in Rust"): at Rust's own widths every cast equals
        // Rust's `as`, over 1000 random words.
        for w in Words(42).take(1000) {
            let (u8_, i8_, u16_, i16_, u32_, i32_, u64_, i64_) = (w as u8, w as i8, w as u16, w as i16, w as u32, w as i32, w, w as i64);
            let x = UnsignedInteger::<8>::new(u64::from(u8_));
            assert_eq!(x.to_integer::<8>().get(), i64::from(u8_ as i8));
            assert_eq!(x.to_unsigned_integer::<16>().get(), u64::from(u8_ as u16));
            assert_eq!(x.to_integer::<64>().get(), u8_ as i64);
            let x = Integer::<8>::new(i64::from(i8_));
            assert_eq!(x.to_unsigned_integer::<8>().get(), u64::from(i8_ as u8));
            assert_eq!(x.to_unsigned_integer::<16>().get(), u64::from(i8_ as u16), "sign-extended, then truncated");
            assert_eq!(x.to_integer::<32>().get(), i64::from(i8_ as i32));
            assert_eq!(x.to_unsigned_integer::<64>().get(), i8_ as u64);
            let x = UnsignedInteger::<16>::new(u64::from(u16_));
            assert_eq!(x.to_unsigned_integer::<8>().get(), u64::from(u16_ as u8));
            assert_eq!(x.to_integer::<8>().get(), i64::from(u16_ as i8));
            let x = Integer::<16>::new(i64::from(i16_));
            assert_eq!(x.to_integer::<8>().get(), i64::from(i16_ as i8));
            assert_eq!(x.to_unsigned_integer::<32>().get(), u64::from(i16_ as u32));
            let x = UnsignedInteger::<32>::new(u64::from(u32_));
            assert_eq!(x.to_integer::<32>().get(), i64::from(u32_ as i32));
            assert_eq!(x.to_integer::<16>().get(), i64::from(u32_ as i16));
            let x = Integer::<32>::new(i64::from(i32_));
            assert_eq!(x.to_unsigned_integer::<64>().get(), i32_ as u64);
            assert_eq!(x.to_unsigned_integer::<16>().get(), u64::from(i32_ as u16));
            let x = UnsignedInteger::<64>::new(u64_);
            assert_eq!(x.to_integer::<64>().get(), u64_ as i64);
            assert_eq!(x.to_unsigned_integer::<32>().get(), u64::from(u64_ as u32));
            let x = Integer::<64>::new(i64_);
            assert_eq!(x.to_unsigned_integer::<64>().get(), i64_ as u64);
            assert_eq!(x.to_integer::<16>().get(), i64::from(i64_ as i16));
        }
        // widths Rust lacks: truncate to the target's bits, extend by the source's sign
        assert_eq!(UnsignedInteger::<9>::new(300).to_unsigned_integer::<8>().get(), 44, "300 = 0x12C: low 8 bits 0x2C");
        assert_eq!(UnsignedInteger::<9>::new(300).to_integer::<9>().get(), -212, "0x12C read as 9-bit two's complement");
        assert_eq!(UnsignedInteger::<3>::new(7).to_integer::<32>().get(), 7, "an unsigned source extends with zeros");
        assert_eq!(Integer::<3>::new(-1).to_integer::<32>().get(), -1, "a signed source extends with its sign");
        assert_eq!(Integer::<3>::new(-1).to_unsigned_integer::<9>().get(), 511);
        assert_eq!(Integer::<9>::new(-2).to_unsigned_integer::<3>().get(), 6);
        assert_eq!(UnsignedInteger::<1>::new(1).to_integer::<1>().get(), -1);
        assert_eq!(Integer::<12>::new(-2048).to_integer::<9>().get(), 0, "-2048 = 0x800: low 9 bits 0");
        assert_eq!(UnsignedInteger::<10>::new(1023).to_integer::<16>().get(), 1023);
        assert_eq!(UnsignedInteger::<10>::new(1023).to_integer::<10>().get(), -1);
        // `bool as` integer: 1 or 0
        assert_eq!(UnsignedInteger::<4>::from_bool(true).get(), 1);
        assert_eq!(Integer::<4>::from_bool(false).get(), 0);
        // `new` reduces a literal modulo 2^N, as the cast of the wider literal does
        assert_eq!(UnsignedInteger::<9>::new(512 + 3).get(), 3);
        assert_eq!(Integer::<9>::new(256).get(), -256);
    }

    #[test]
    fn a_float_cast_saturates_and_nan_is_zero() {
        // spec RS-10 AC 3, ROADMAP G4: saturate to the N-bit range, NaN to 0; inside the range,
        // truncation toward zero (Rust's `as`)
        assert_eq!(UnsignedInteger::<9>::from_f64(600.0).get(), 511);
        assert_eq!(UnsignedInteger::<9>::from_f64(511.99).get(), 511);
        assert_eq!(UnsignedInteger::<9>::from_f64(3.9).get(), 3);
        assert_eq!(UnsignedInteger::<9>::from_f64(-3.5).get(), 0);
        assert_eq!(UnsignedInteger::<9>::from_f64(f64::NAN).get(), 0);
        assert_eq!(UnsignedInteger::<9>::from_f64(f64::INFINITY).get(), 511);
        assert_eq!(UnsignedInteger::<9>::from_f64(f64::NEG_INFINITY).get(), 0);
        assert_eq!(UnsignedInteger::<1>::from_f64(0.99).get(), 0);
        assert_eq!(UnsignedInteger::<1>::from_f64(7.0).get(), 1);
        assert_eq!(UnsignedInteger::<10>::from_f64(1023.0).get(), 1023, "the Adc's top code");
        assert_eq!(UnsignedInteger::<64>::from_f64(1e30).get(), u64::MAX);
        assert_eq!(UnsignedInteger::<64>::from_f64(-1e30).get(), 0);
        assert_eq!(Integer::<8>::from_f64(200.0).get(), 127);
        assert_eq!(Integer::<8>::from_f64(-200.0).get(), -128);
        assert_eq!(Integer::<8>::from_f64(-3.9).get(), -3);
        assert_eq!(Integer::<8>::from_f64(127.5).get(), 127);
        assert_eq!(Integer::<8>::from_f64(f64::NAN).get(), 0);
        assert_eq!(Integer::<1>::from_f64(5.0).get(), 0, "i1 holds -1..=0");
        assert_eq!(Integer::<1>::from_f64(-5.0).get(), -1);
        assert_eq!(Integer::<12>::from_f64(1e9).get(), 2047);
        assert_eq!(Integer::<64>::from_f64(-1e30).get(), i64::MIN);
        assert_eq!(Integer::<64>::from_f64(1e30).get(), i64::MAX);
        assert_eq!(Integer::<64>::from_f64(f64::NAN).get(), 0);
        // and back: the value as f64
        assert_eq!(UnsignedInteger::<9>::new(511).to_f64(), 511.0);
        assert_eq!(Integer::<8>::new(-128).to_f64(), -128.0);
        // over the width and around it, against the saturated mathematical truncation
        for n_bits in [3u32, 9, 16, 31] {
            let (umax, imin, imax) = ((1i128 << n_bits) - 1, -(1i128 << (n_bits - 1)), (1i128 << (n_bits - 1)) - 1);
            for k in -40i32..40 {
                let x = f64::from(k) * (umax as f64) / 17.0 + 0.25;
                let t = x.trunc() as i128;
                let (u, i) = (t.clamp(0, umax), t.clamp(imin, imax));
                let (gu, gi) = match n_bits {
                    3 => (i128::from(UnsignedInteger::<3>::from_f64(x).get()), i128::from(Integer::<3>::from_f64(x).get())),
                    9 => (i128::from(UnsignedInteger::<9>::from_f64(x).get()), i128::from(Integer::<9>::from_f64(x).get())),
                    16 => (i128::from(UnsignedInteger::<16>::from_f64(x).get()), i128::from(Integer::<16>::from_f64(x).get())),
                    _ => (i128::from(UnsignedInteger::<31>::from_f64(x).get()), i128::from(Integer::<31>::from_f64(x).get())),
                };
                assert_eq!((gu, gi), (u, i), "N = {n_bits}, x = {x}");
            }
        }
    }

    #[test]
    fn a_shift_by_the_width_or_more_is_the_truncated_result() {
        // spec RS-10 AC 4, ROADMAP G5: 0 for `<<` and an unsigned `>>`, the sign for a signed `>>`
        let amount = |k: u64| UnsignedInteger::<8>::new(k);
        assert_eq!((UnsignedInteger::<9>::new(1) << amount(8)).get(), 256);
        assert_eq!((UnsignedInteger::<9>::new(1) << amount(9)).get(), 0);
        assert_eq!((UnsignedInteger::<9>::new(511) << amount(1)).get(), 510);
        assert_eq!((UnsignedInteger::<9>::new(511) >> amount(9)).get(), 0);
        assert_eq!((UnsignedInteger::<9>::new(511) >> amount(200)).get(), 0);
        assert_eq!((Integer::<8>::new(-128) >> amount(8)).get(), -1);
        assert_eq!((Integer::<8>::new(-128) >> amount(200)).get(), -1);
        assert_eq!((Integer::<8>::new(64) >> amount(8)).get(), 0);
        assert_eq!((Integer::<8>::new(1) << amount(7)).get(), -128);
        assert_eq!((Integer::<8>::new(1) << amount(8)).get(), 0);
        assert_eq!((Integer::<8>::new(-1) << amount(100)).get(), 0);
        assert_eq!((UnsignedInteger::<64>::new(1) << amount(63)).get(), 1 << 63);
        assert_eq!((UnsignedInteger::<64>::new(1) << amount(64)).get(), 0);
        assert_eq!((Integer::<64>::new(-1) >> amount(64)).get(), -1);
        assert_eq!((Integer::<64>::new(i64::MAX) >> amount(64)).get(), 0);
        // the amount may be any integer type: `(k & 1) << 2i32` of `rev3`
        assert_eq!((UnsignedInteger::<3>::new(1) << Integer::<32>::new(2)).get(), 4);
        assert_eq!((UnsignedInteger::<3>::new(4) >> Integer::<32>::new(2)).get(), 1);
        assert_eq!((Integer::<32>::new(-8) >> UnsignedInteger::<64>::new(u64::MAX)).get(), -1);
        // a negative amount has no mathematical meaning here: a panic naming the shift
        let message = std::panic::catch_unwind(|| UnsignedInteger::<8>::new(1) << Integer::<8>::new(-1)).err().map(|e| {
            e.downcast_ref::<String>().cloned().unwrap_or_default()
        });
        assert!(message.is_some_and(|m| m.contains("negative") && m.contains("<<")));
        OperatorSweep::shifts::<1>();
        OperatorSweep::shifts::<3>();
        OperatorSweep::shifts::<8>();
        OperatorSweep::shifts::<9>();
        OperatorSweep::shifts::<12>();
        OperatorSweep::shifts::<16>();
        OperatorSweep::shifts::<31>();
        OperatorSweep::shifts::<32>();
        OperatorSweep::shifts::<63>();
        OperatorSweep::shifts::<64>();
    }

    /// Widths 1 and 13 have no native type; the rows are checked against the integers in
    /// `i128`, reduced to the type's range; at 8 and 64 also against the native methods.
    struct Rows;

    impl Rows {
        /// `v` clamped to `lo..=hi`.
        fn hold(v: i128, lo: i128, hi: i128) -> i128 {
            v.clamp(lo, hi)
        }

        /// `a^e` modulo `2^n` by repeated multiplication.
        fn power(a: i128, e: u32, n: u32) -> i128 {
            (0..e).fold(1i128, |acc, _| acc.wrapping_mul(a).rem_euclid(Reference::modulus(n)))
        }
    }

    #[test]
    fn integer_rows_wrap_saturate_and_test_overflow() {
        OperatorSweep::unsigned_rows::<1>();
        OperatorSweep::unsigned_rows::<8>();
        OperatorSweep::unsigned_rows::<13>();
        OperatorSweep::unsigned_rows::<64>();
        OperatorSweep::signed_rows::<1>();
        OperatorSweep::signed_rows::<8>();
        OperatorSweep::signed_rows::<13>();
        OperatorSweep::signed_rows::<64>();
        // at the native widths every row is Rust's own method
        let mut words = Words(2026);
        for _ in 0..2000 {
            let (a, b) = (words.next().unwrap_or(0), words.next().unwrap_or(0));
            let e = (words.next().unwrap_or(0) % 40) as u32;
            let (x, y, p) = (UnsignedInteger::<8>::new(a), UnsignedInteger::<8>::new(b), (a as u8, b as u8));
            assert_eq!(x.pow(UnsignedInteger::new(u64::from(e))).get(), u64::from(p.0.wrapping_pow(e)));
            assert_eq!(x.saturating_add(y).get(), u64::from(p.0.saturating_add(p.1)));
            assert_eq!(x.saturating_sub(y).get(), u64::from(p.0.saturating_sub(p.1)));
            assert_eq!(x.saturating_mul(y).get(), u64::from(p.0.saturating_mul(p.1)));
            assert_eq!((x.add_overflows(y), x.sub_overflows(y), x.mul_overflows(y)), (p.0.checked_add(p.1).is_none(), p.0.checked_sub(p.1).is_none(), p.0.checked_mul(p.1).is_none()));
            let (x, y, p) = (Integer::<8>::new(a as i64), Integer::<8>::new(b as i64), (a as i8, b as i8));
            assert_eq!(x.pow(UnsignedInteger::new(u64::from(e))).get(), i64::from(p.0.wrapping_pow(e)));
            assert_eq!(x.abs().get(), i64::from(p.0.wrapping_abs()));
            assert_eq!(x.signum().get(), i64::from(p.0.signum()));
            assert_eq!(x.saturating_add(y).get(), i64::from(p.0.saturating_add(p.1)));
            assert_eq!(x.saturating_sub(y).get(), i64::from(p.0.saturating_sub(p.1)));
            assert_eq!(x.saturating_mul(y).get(), i64::from(p.0.saturating_mul(p.1)));
            assert_eq!((x.add_overflows(y), x.sub_overflows(y), x.mul_overflows(y)), (p.0.checked_add(p.1).is_none(), p.0.checked_sub(p.1).is_none(), p.0.checked_mul(p.1).is_none()));
            if p.1 != 0 {
                assert_eq!(x.rem_euclid(y).get(), i64::from(p.0.wrapping_rem_euclid(p.1)));
            }
            let (x, y) = (UnsignedInteger::<64>::new(a), UnsignedInteger::<64>::new(b));
            assert_eq!(x.pow(UnsignedInteger::new(u64::from(e))).get(), a.wrapping_pow(e));
            assert_eq!(x.saturating_add(y).get(), a.saturating_add(b));
            assert_eq!(x.saturating_sub(y).get(), a.saturating_sub(b));
            assert_eq!(x.saturating_mul(y).get(), a.saturating_mul(b));
            assert_eq!((x.add_overflows(y), x.sub_overflows(y), x.mul_overflows(y)), (a.checked_add(b).is_none(), a.checked_sub(b).is_none(), a.checked_mul(b).is_none()));
            let (x, y, p) = (Integer::<64>::new(a as i64), Integer::<64>::new(b as i64), (a as i64, b as i64));
            assert_eq!(x.pow(UnsignedInteger::new(u64::from(e))).get(), p.0.wrapping_pow(e));
            assert_eq!(x.abs().get(), p.0.wrapping_abs());
            assert_eq!(x.signum().get(), p.0.signum());
            assert_eq!(x.saturating_add(y).get(), p.0.saturating_add(p.1));
            assert_eq!(x.saturating_sub(y).get(), p.0.saturating_sub(p.1));
            assert_eq!(x.saturating_mul(y).get(), p.0.saturating_mul(p.1));
            assert_eq!((x.add_overflows(y), x.sub_overflows(y), x.mul_overflows(y)), (p.0.checked_add(p.1).is_none(), p.0.checked_sub(p.1).is_none(), p.0.checked_mul(p.1).is_none()));
        }
        // written out: u8 200 + 100 saturates to 255 and overflows; i8 -128.abs() wraps to -128
        // and -128 - 1 saturates to -128; 3u8.pow(6) = 729 mod 256 = 217
        assert_eq!(UnsignedInteger::<8>::new(200).saturating_add(UnsignedInteger::new(100)).get(), 255);
        assert!(UnsignedInteger::<8>::new(200).add_overflows(UnsignedInteger::new(100)));
        assert_eq!(Integer::<8>::new(-128).abs().get(), -128);
        assert_eq!(Integer::<8>::new(-128).saturating_sub(Integer::new(1)).get(), -128);
        assert_eq!(UnsignedInteger::<8>::new(3).pow(UnsignedInteger::new(6)).get(), 217);
    }

    #[test]
    fn rem_euclid_by_zero_panics_naming_it() {
        let message = PanicText::panic_of(|| {
            let _ = UnsignedInteger::<8>::new(5).rem_euclid(UnsignedInteger::new(0));
        })
        .expect("a zero divisor panics");
        assert!(message.contains("`rem_euclid`") && message.contains("UInt<8>"), "{message}");
        let message = PanicText::panic_of(|| {
            let _ = Integer::<13>::new(-5).rem_euclid(Integer::new(0));
        })
        .expect("a zero divisor panics");
        assert!(message.contains("`rem_euclid`") && message.contains("Int<13>"), "{message}");
        // Rust: (-7).rem_euclid(2) is 1 and 7.rem_euclid(-2) is 1
        assert_eq!(Integer::<8>::new(-7).rem_euclid(Integer::new(2)).get(), 1);
        assert_eq!(Integer::<8>::new(7).rem_euclid(Integer::new(-2)).get(), 1);
    }

    #[test]
    fn unwrap_panics_with_rusts_text_or_the_message() {
        use super::Unwrap;
        // a present value passes through, with or without a message
        assert_eq!(Unwrap::of(true, 7u8, None), 7);
        assert_eq!(Unwrap::of(true, 1.5, Some("never shown")), 1.5);
        // `Option::None.unwrap()` panics with `called `Option::unwrap()` on a `None` value`
        let rust = PanicText::panic_of(|| {
            let none: Option<u8> = None;
            let _ = none.unwrap();
        })
        .expect("Rust's unwrap panics");
        assert_eq!(PanicText::panic_of(|| {
            let _ = Unwrap::of(false, 0u8, None);
        }), Some(rust));
        // `Option::None.expect(msg)` panics with `msg`
        let rust = PanicText::panic_of(|| {
            let none: Option<u8> = None;
            let _ = none.expect("no flag");
        })
        .expect("Rust's expect panics");
        assert_eq!(PanicText::panic_of(|| {
            let _ = Unwrap::of(false, 0u8, Some("no flag"));
        }), Some(rust));
    }

    #[test]
    fn the_surveyed_integer_methods_work_on_the_bits_of_their_width() {
        let low = UnsignedInteger::<8>::new(0b0001_0110);
        assert_eq!((low.leading_zeros().get(), low.trailing_zeros().get(), low.count_ones().get()), (3, 1, 3));
        assert_eq!(UnsignedInteger::<8>::new(0).trailing_zeros().get(), 8);
        assert_eq!(UnsignedInteger::<8>::new(0b1000_0001).rotate_left(UnsignedInteger::new(1)).get(), 0b0000_0011);
        assert_eq!(UnsignedInteger::<8>::new(0b1000_0001).rotate_right(UnsignedInteger::new(9)).get(), 0b1100_0000);
        assert_eq!(UnsignedInteger::<8>::new(3).abs_diff(UnsignedInteger::new(250)).get(), 247);
        assert_eq!(Integer::<8>::new(-128).abs_diff(Integer::new(127)).get(), 255);
        assert_eq!(Integer::<8>::new(127).wrapping_add(Integer::new(1)).get(), -128);
        assert_eq!(UnsignedInteger::<8>::new(2).wrapping_sub(UnsignedInteger::new(3)).get(), 255);
        assert_eq!(UnsignedInteger::<8>::new(16).wrapping_mul(UnsignedInteger::new(17)).get(), 16);
        assert_eq!(Integer::<8>::new(-1).leading_zeros().get(), 0);
        assert_eq!(Integer::<8>::new(-7).div_euclid(Integer::new(2)).get(), -4);
        assert_eq!(Integer::<8>::new(-128).div_euclid(Integer::new(-1)).get(), -128);
    }

    #[test]
    fn a_div_euclid_by_zero_panics_naming_the_operation() {
        let text = PanicText::panic_of(|| {
            let _ = Integer::<8>::new(3).div_euclid(Integer::new(0));
        });
        assert!(text.is_some_and(|text| text.contains("div_euclid")));
    }
}
