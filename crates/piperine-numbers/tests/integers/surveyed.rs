//! The ten integer methods of the survey (H.1 rules 9 to 13, `abs_diff` to `div_euclid`) on the wide integers and on
//! `DynamicInteger`, against exact `BigInt` arithmetic: the two implementations must agree with the mathematics and so
//! with each other.

use num_bigint::BigInt;
use piperine_numbers::dynamic::DynamicInteger;
use piperine_numbers::wide::{WideInteger, WideUnsignedInteger};
use piperine_numbers_fixtures::random::ShiftGenerator;

/// The exact reference of the survey for an integer type of `N` bits held in `L` limbs.
struct SurveyReference<const N: u32, const L: usize>;

impl<const N: u32, const L: usize> SurveyReference<N, L> {
    /// `2^N`.
    fn modulus() -> BigInt {
        BigInt::from(1u32) << N
    }

    /// `value` reduced into `0..2^N`.
    fn pattern(value: &BigInt) -> BigInt {
        ((value % Self::modulus()) + Self::modulus()) % Self::modulus()
    }

    /// `value` reduced into `-2^(N-1)..2^(N-1)`.
    fn signed(value: &BigInt) -> BigInt {
        let wrapped = Self::pattern(value);
        if wrapped >= (BigInt::from(1u32) << (N - 1)) { wrapped - Self::modulus() } else { wrapped }
    }

    /// The limbs of the `N`-bit pattern of `value`.
    fn limbs(value: &BigInt) -> Vec<u64> {
        Self::pattern(value).to_biguint().map(|magnitude| magnitude.to_u64_digits()).unwrap_or_default()
    }

    /// The `N`-bit pattern as a number.
    fn read(limbs: &[u64]) -> BigInt {
        limbs.iter().rev().fold(BigInt::from(0), |sum, limb| (sum << 64u32) + BigInt::from(*limb))
    }

    /// Operand patterns: the edges, then deterministic random ones of every density.
    fn operands(random: &mut ShiftGenerator, count: usize) -> Vec<BigInt> {
        let mut values = vec![BigInt::from(0), BigInt::from(1), BigInt::from(-1), Self::modulus() - 1, BigInt::from(1u32) << (N - 1), (BigInt::from(1u32) << (N - 1)) - 1, BigInt::from(1u32) << (N - 1) + 1, BigInt::from(2)];
        for _ in 0..count {
            let limbs: Vec<u64> = (0..L).map(|_| if random.next_bits() % 4 == 0 { 0 } else { random.next_bits() }).collect();
            let shift = random.next_bits() % u64::from(N);
            values.push(Self::pattern(&(Self::read(&limbs) >> shift)));
        }
        values
    }

    /// The bits of the `N`-bit pattern of `value`.
    fn bits(value: &BigInt) -> Vec<bool> {
        let pattern = Self::pattern(value);
        (0..N).map(|bit| ((&pattern >> bit) & BigInt::from(1)) == BigInt::from(1)).collect()
    }

    /// The rotation of the pattern of `value` by `amount` places toward the high end.
    fn rotated(value: &BigInt, amount: u64) -> BigInt {
        let places = (amount % u64::from(N)) as u32;
        let pattern = Self::pattern(value);
        Self::pattern(&((&pattern << places) | (&pattern >> (N - places))))
    }

    /// `q` of `a = q * d + r` with `0 <= r < |d|`.
    fn quotient_euclid(a: &BigInt, d: &BigInt) -> BigInt {
        let size = BigInt::from(d.magnitude().clone());
        let remainder = ((a % &size) + &size) % &size;
        (a - remainder) / d
    }

    /// Checks `UInt<N>`, `Int<N>` and both `DynamicInteger` flavours on `count` operand pairs.
    fn check(count: usize) {
        let mut random = ShiftGenerator::new(u64::from(N) * 11 + 5);
        let values = Self::operands(&mut random, count);
        for (index, a) in values.iter().enumerate() {
            let b = &values[(index * 5 + 2) % values.len()];
            let amount = random.next_bits() % (3 * u64::from(N) + 3);
            let note = format!("N={N} a={a} b={b} amount={amount}");
            Self::check_unsigned(&Self::pattern(a), &Self::pattern(b), amount, &note);
            Self::check_signed(&Self::signed(a), &Self::signed(b), amount, &note);
        }
    }

    /// `UInt<N>` and the unsigned `DynamicInteger`.
    fn check_unsigned(a: &BigInt, b: &BigInt, amount: u64, note: &str) {
        let (x, y) = (WideUnsignedInteger::<N, L>::from_limbs(&Self::limbs(a)), WideUnsignedInteger::<N, L>::from_limbs(&Self::limbs(b)));
        let (dx, dy) = (DynamicInteger::from_pattern(N, false, &Self::limbs(a)), DynamicInteger::from_pattern(N, false, &Self::limbs(b)));
        let read = |wide: WideUnsignedInteger<N, L>| Self::read(wide.limbs());
        let dynamic = |value: &DynamicInteger| Self::read(&value.canonical_limbs());
        let distance = (a - b).magnitude().clone();
        assert_eq!(read(x.abs_diff(y)), BigInt::from(distance.clone()), "UInt abs_diff {note}");
        assert_eq!(dynamic(&dx.abs_diff(&dy)), BigInt::from(distance), "dynamic UInt abs_diff {note}");
        let ones = Self::bits(a).iter().filter(|bit| **bit).count() as u32;
        let leading = Self::bits(a).iter().rev().take_while(|bit| !**bit).count() as u32;
        let trailing = Self::bits(a).iter().take_while(|bit| !**bit).count() as u32;
        assert_eq!((x.count_leading_zeros(), x.count_trailing_zeros(), x.count_set_bits()), (leading, trailing, ones), "UInt bit counts {note}");
        assert_eq!((dx.leading_zeros(), dx.trailing_zeros(), dx.count_ones()), (leading, trailing, ones), "dynamic UInt bit counts {note}");
        let left = Self::rotated(a, amount);
        let right = Self::rotated(a, u64::from(N) - amount % u64::from(N));
        assert_eq!(read(x.rotated_left(amount)), left, "UInt rotate_left {note}");
        assert_eq!(read(x.rotated_right(amount)), right, "UInt rotate_right {note}");
        assert_eq!(dynamic(&dx.rotate_left(amount)), left, "dynamic UInt rotate_left {note}");
        assert_eq!(dynamic(&dx.rotate_right(amount)), right, "dynamic UInt rotate_right {note}");
        let quotient = (b != &BigInt::from(0)).then(|| a / b);
        assert_eq!(x.div_euclid_checked(y).map(read), quotient, "UInt div_euclid {note}");
        assert_eq!(dx.divide_euclid(&dy).map(|value| dynamic(&value)), (b != &BigInt::from(0)).then(|| a / b), "dynamic UInt div_euclid {note}");
        assert_eq!(read(x.wrapping_add(y)), Self::pattern(&(a + b)), "UInt wrapping_add {note}");
        assert_eq!(read(x.wrapping_sub(y)), Self::pattern(&(a - b)), "UInt wrapping_sub {note}");
        assert_eq!(read(x.wrapping_mul(y)), Self::pattern(&(a * b)), "UInt wrapping_mul {note}");
    }

    /// `Int<N>` and the signed `DynamicInteger`.
    fn check_signed(a: &BigInt, b: &BigInt, amount: u64, note: &str) {
        let (x, y) = (WideInteger::<N, L>::from_limbs(&Self::limbs(a)), WideInteger::<N, L>::from_limbs(&Self::limbs(b)));
        let (dx, dy) = (DynamicInteger::from_pattern(N, true, &Self::limbs(a)), DynamicInteger::from_pattern(N, true, &Self::limbs(b)));
        let value = |wide: WideInteger<N, L>| Self::signed(&Self::read(wide.limbs()));
        let dynamic = |integer: &DynamicInteger| Self::signed(&Self::read(&integer.canonical_limbs()));
        let distance = BigInt::from((a - b).magnitude().clone());
        assert_eq!(Self::read(x.abs_diff(y).limbs()), distance, "Int abs_diff {note}");
        let unsigned = DynamicInteger::from_pattern(N, false, &Self::limbs(&distance));
        assert_eq!(Self::read(&dx.abs_diff(&dy).canonical_limbs()), Self::read(&unsigned.canonical_limbs()), "dynamic Int abs_diff {note}");
        let ones = Self::bits(a).iter().filter(|bit| **bit).count() as u32;
        let leading = Self::bits(a).iter().rev().take_while(|bit| !**bit).count() as u32;
        let trailing = Self::bits(a).iter().take_while(|bit| !**bit).count() as u32;
        assert_eq!((x.count_leading_zeros(), x.count_trailing_zeros(), x.count_set_bits()), (leading, trailing, ones), "Int bit counts {note}");
        assert_eq!((dx.leading_zeros(), dx.trailing_zeros(), dx.count_ones()), (leading, trailing, ones), "dynamic Int bit counts {note}");
        let left = Self::signed(&Self::rotated(a, amount));
        let right = Self::signed(&Self::rotated(a, u64::from(N) - amount % u64::from(N)));
        assert_eq!(value(x.rotated_left(amount)), left, "Int rotate_left {note}");
        assert_eq!(value(x.rotated_right(amount)), right, "Int rotate_right {note}");
        assert_eq!(dynamic(&dx.rotate_left(amount)), left, "dynamic Int rotate_left {note}");
        assert_eq!(dynamic(&dx.rotate_right(amount)), right, "dynamic Int rotate_right {note}");
        let quotient = (b != &BigInt::from(0)).then(|| Self::signed(&Self::quotient_euclid(a, b)));
        assert_eq!(x.div_euclid_checked(y).map(value), quotient, "Int div_euclid {note}");
        assert_eq!(dx.divide_euclid(&dy).map(|integer| dynamic(&integer)), (b != &BigInt::from(0)).then(|| Self::signed(&Self::quotient_euclid(a, b))), "dynamic Int div_euclid {note}");
        assert_eq!(value(x.wrapping_add(y)), Self::signed(&(a + b)), "Int wrapping_add {note}");
        assert_eq!(value(x.wrapping_sub(y)), Self::signed(&(a - b)), "Int wrapping_sub {note}");
        assert_eq!(value(x.wrapping_mul(y)), Self::signed(&(a * b)), "Int wrapping_mul {note}");
        assert_eq!(dynamic(&dx.wrapping_add(&dy)), Self::signed(&(a + b)), "dynamic Int wrapping_add {note}");
    }
}

#[test]
fn the_survey_of_h1_holds_on_wide_and_dynamic_integers() {
    SurveyReference::<65, 2>::check(3_000);
    SurveyReference::<100, 2>::check(3_000);
    SurveyReference::<128, 2>::check(3_000);
    SurveyReference::<129, 3>::check(2_000);
    SurveyReference::<200, 4>::check(2_000);
    SurveyReference::<256, 4>::check(2_000);
    SurveyReference::<1000, 16>::check(1_000);
}

#[test]
fn the_least_value_over_minus_one_wraps_and_a_zero_divisor_has_no_quotient() {
    // H.1 rule 13: `div_euclid` wraps the least value over `-1` to itself, and a zero divisor is a panic of the runtime
    let least = WideInteger::<70, 2>::minimum();
    let minus_one = WideInteger::<70, 2>::from_i64(-1);
    assert_eq!(least.div_euclid_checked(minus_one), Some(least));
    assert_eq!(least.div_euclid_checked(WideInteger::<70, 2>::ZERO), None);
    assert_eq!(WideInteger::<70, 2>::from_i64(-7).div_euclid_checked(WideInteger::<70, 2>::from_i64(2)), Some(WideInteger::<70, 2>::from_i64(-4)));
    assert_eq!(WideInteger::<70, 2>::from_i64(-7).div_euclid_checked(WideInteger::<70, 2>::from_i64(-2)), Some(WideInteger::<70, 2>::from_i64(4)));
    let dynamic_least = DynamicInteger::from_pattern(70, true, &[0, 1 << 5]);
    assert_eq!(dynamic_least.divide_euclid(&DynamicInteger::from_i128(70, true, -1)), Some(dynamic_least.clone()));
    assert_eq!(dynamic_least.divide_euclid(&DynamicInteger::from_i128(70, true, 0)), None);
}

#[test]
fn the_integer_cube_root_is_the_floor_and_says_when_it_is_exact() {
    use num_bigint::BigUint;
    use piperine_numbers::limbs::Limbs;
    let mut random = ShiftGenerator::new(27);
    for index in 0..2_000u64 {
        let length = 1 + random.next_bits() % 6;
        let limbs: Vec<u64> = (0..length).map(|_| random.next_bits() >> (random.next_bits() % 64)).collect();
        let number = BigUint::from_slice(&limbs.iter().flat_map(|limb| [*limb as u32, (*limb >> 32) as u32]).collect::<Vec<u32>>());
        let (root, exact) = limbs.integer_cube_root();
        let expected = number.cbrt();
        assert_eq!(BigUint::from_slice(&root.iter().flat_map(|limb| [*limb as u32, (*limb >> 32) as u32]).collect::<Vec<u32>>()), expected, "cbrt of {number}, sample {index}");
        assert_eq!(exact, &expected * &expected * &expected == number, "exactness of the cbrt of {number}");
        let cube = &expected * &expected * &expected;
        let cube_limbs = cube.to_u64_digits();
        assert_eq!(cube_limbs.integer_cube_root(), (expected.to_u64_digits(), true), "a cube has its root exactly");
    }
}
