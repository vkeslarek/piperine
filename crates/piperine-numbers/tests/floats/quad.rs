//! `Float128` against exact rational arithmetic (`ExactOracle` over `num-bigint`): `+ - * /` and
//! `sqrt` rounded once, and every exact H.2 method, on special values, subnormals, ties,
//! overflow, cancellation and deterministic random operands (IEEE 754-2019 clause 5, H.2).


use piperine_numbers_fixtures::oracle::ExactOracle;
use piperine_numbers::format::BinaryFormat;
use piperine_numbers::quad::Float128;
use piperine_numbers_fixtures::random::ShiftGenerator;
use piperine_numbers_fixtures::pi::PiMultiples;
use num_bigint::BigInt;
use piperine_numbers::convert::NumberConversion;
use piperine_numbers_fixtures::exact::ExactRational;
use std::cmp::Ordering;

/// Operand generation and comparison for binary128 tests.
struct QuadScenario {
    /// The reference operations.
    oracle: ExactOracle,
    /// The deterministic operand source.
    random: ShiftGenerator,
    /// `180 / pi` correctly rounded to binary128, from the thousand digits of pi the vectors hold.
    degrees: u128,
    /// `pi / 180` correctly rounded to binary128.
    radians: u128,
}

impl QuadScenario {
    /// A scenario with a seeded generator.
    fn new(seed: u64) -> Self {
        QuadScenario { oracle: ExactOracle::new(BinaryFormat::QUAD), random: ShiftGenerator::new(seed), degrees: PiMultiples::degrees_per_radian(BinaryFormat::QUAD), radians: PiMultiples::radians_per_degree(BinaryFormat::QUAD) }
    }

    /// 128 random bits.
    fn word(&mut self) -> u128 {
        (self.random.next_bits() as u128) << 64 | self.random.next_bits() as u128
    }

    /// Asserts two results are the same value: equal bits, or both NaN.
    fn same(&self, expected: u128, actual: Float128, context: &str) {
        let both_nan = self.oracle.is_nan(expected) && actual.is_nan();
        assert!(both_nan || expected == actual.to_bits(), "{context}: expected {expected:#034x}, got {:#034x}", actual.to_bits());
    }

    /// Patterns of the special values: zeros, extremes, ties, infinities, NaN, both signs.
    fn specials() -> Vec<u128> {
        let mut values: Vec<u128> = vec![0, 1, 2, (1u128 << 112) - 1, 1u128 << 112, (1u128 << 112) + 1, 0x3FFF_0000_0000_0000_0000_0000_0000_0000, 0x3FFE_0000_0000_0000_0000_0000_0000_0000, 0x4000_0000_0000_0000_0000_0000_0000_0000, 0x3FFF_0000_0000_0000_0000_0000_0000_0001, 0x7FFE_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF, 0x7FFE_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFE, 0x7FFF_0000_0000_0000_0000_0000_0000_0000, 0x7FFF_8000_0000_0000_0000_0000_0000_0000, 0x7FFF_0000_0000_0000_0000_0000_0000_0001, 0x4000_8000_0000_0000_0000_0000_0000_0000, 0x3FFF_8000_0000_0000_0000_0000_0000_0000, 0x406F_0000_0000_0000_0000_0000_0000_0000];
        let negatives: Vec<u128> = values.iter().map(|bits| bits | 1u128 << 127).collect();
        values.extend(negatives);
        values
    }

    /// A random pattern of a random kind: any bits, a nearby exponent, sparse bits (ties),
    /// subnormal, near overflow, or a short significand.
    fn pattern(&mut self, anchor: u128) -> u128 {
        let sign = (self.word() & 1) << 127;
        let fraction = self.word() & ((1u128 << 112) - 1);
        let anchor_field = ((anchor >> 112) & 0x7FFF) as u64;
        let field = match self.random.next_bits() % 8 {
            0 => (self.word() as u128) % 0x7FFF,
            1 | 2 => ((anchor_field + (self.random.next_bits() % 5)).saturating_sub(2).min(0x7FFE)) as u128,
            3 => ((anchor_field + (self.random.next_bits() % 240)).saturating_sub(120).min(0x7FFE)) as u128,
            4 => (self.random.next_bits() % 4) as u128,
            5 => 0x7FFE - (self.random.next_bits() % 4) as u128,
            _ => ((anchor_field + (self.random.next_bits() % 120)).saturating_sub(60).min(0x7FFE)) as u128,
        };
        let kept = match self.random.next_bits() % 4 {
            0 => fraction & !((1u128 << (self.random.next_bits() % 112)) - 1),
            1 => fraction >> (self.random.next_bits() % 112) << (self.random.next_bits() % 4),
            _ => fraction,
        } & ((1u128 << 112) - 1);
        sign | field << 112 | kept
    }

    /// Checks `+ - * /` on one pair.
    fn check_arithmetic(&self, left: u128, right: u128) {
        let (x, y) = (Float128::from_bits(left), Float128::from_bits(right));
        let note = |name: &str| format!("{name}({left:#034x}, {right:#034x})");
        self.same(self.oracle.add(left, right), x + y, &note("add"));
        self.same(self.oracle.subtract(left, right), x - y, &note("sub"));
        self.same(self.oracle.multiply(left, right), x * y, &note("mul"));
        self.same(self.oracle.divide(left, right), x / y, &note("div"));
    }

    /// Checks `sqrt` on one pattern.
    fn check_square_root(&self, bits: u128) {
        self.same(self.oracle.square_root(bits), Float128::from_bits(bits).sqrt(), &format!("sqrt({bits:#034x})"));
    }

    /// Checks the unary exact methods on one pattern.
    fn check_unary(&self, bits: u128) {
        let value = Float128::from_bits(bits);
        let note = |name: &str| format!("{name}({bits:#034x})");
        self.same(self.oracle.floor(bits), value.floor(), &note("floor"));
        self.same(self.oracle.ceiling(bits), value.ceil(), &note("ceil"));
        self.same(self.oracle.round_half_away(bits), value.round(), &note("round"));
        self.same(self.oracle.truncate(bits), value.trunc(), &note("trunc"));
        self.same(self.oracle.fraction(bits), value.fract(), &note("fract"));
        self.same(self.oracle.signum(bits), value.signum(), &note("signum"));
        self.same(self.oracle.cube_root(bits), value.cbrt(), &note("cbrt"));
        self.same(self.oracle.multiply(bits, self.degrees), value.to_degrees(), &note("to_degrees"));
        self.same(self.oracle.multiply(bits, self.radians), value.to_radians(), &note("to_radians"));
        self.same(bits & !(1u128 << 127), value.abs(), &note("abs"));
        self.same(bits ^ 1u128 << 127, -value, &note("neg"));
        let infinite = self.oracle.is_infinite(bits);
        let nan = self.oracle.is_nan(bits);
        assert_eq!((value.is_nan(), value.is_infinite(), value.is_finite()), (nan, infinite, !nan && !infinite), "{}", note("predicates"));
    }

    /// Checks `mul_add` on one triple.
    fn check_mul_add(&self, first: u128, second: u128, third: u128) {
        let actual = Float128::from_bits(first).mul_add(Float128::from_bits(second), Float128::from_bits(third));
        self.same(self.oracle.multiply_add(first, second, third), actual, &format!("mul_add({first:#034x}, {second:#034x}, {third:#034x})"));
    }

    /// Checks the binary exact methods on one pair.
    fn check_binary(&self, left: u128, right: u128, with_division: bool) {
        let (x, y) = (Float128::from_bits(left), Float128::from_bits(right));
        let note = |name: &str| format!("{name}({left:#034x}, {right:#034x})");
        self.same(self.oracle.minimum(left, right), x.min(y), &note("min"));
        self.same(self.oracle.maximum(left, right), x.max(y), &note("max"));
        self.same(self.oracle.quotient_euclid(left, right), x.div_euclid(y), &note("div_euclid"));
        self.same((left & !(1u128 << 127)) | (right & (1u128 << 127)), x.copysign(y), &note("copysign"));
        let order = self.oracle.compare(left, right);
        assert_eq!((x.partial_cmp(&y), x == y, x < y, x > y), (order, order == Some(Ordering::Equal), order == Some(Ordering::Less), order == Some(Ordering::Greater)), "{}", note("compare"));
        let (low, high) = if self.oracle.compare(left, right) == Some(Ordering::Greater) { (right, left) } else { (left, right) };
        let clamped = x.clamp_checked(Float128::from_bits(low), Float128::from_bits(high));
        let expected = self.oracle.clamp(left, low, high);
        assert_eq!(expected.is_some(), clamped.is_some(), "{}", note("clamp"));
        if let (Some(expected), Some(actual)) = (expected, clamped) {
            self.same(expected, actual, &note("clamp"));
        }
        if with_division {
            self.same(self.oracle.remainder_euclid(left, right), x.rem_euclid(y), &note("rem_euclid"));
            self.same(self.oracle.hypot(left, right), x.hypot(y), &note("hypot"));
            self.same(self.oracle.remainder_truncated(left, right), x % y, &note("remainder"));
        }
    }

    /// Checks `x % y` on one pair against the exact oracle: the pattern the oracle rounds the exact remainder to,
    /// and, when both operands are finite and the divisor is not zero, that the remainder is exact (the pattern
    /// holds the very value `x - y * trunc(x / y)`), smaller than `|y|` and of the dividend's sign.
    fn check_remainder(&self, left: u128, right: u128) {
        let actual = Float128::from_bits(left) % Float128::from_bits(right);
        let note = format!("remainder({left:#034x}, {right:#034x})");
        self.same(self.oracle.remainder_truncated(left, right), actual, &note);
        let Some(exact) = self.oracle.exact_remainder_truncated(left, right) else { return };
        let held = self.oracle.value(actual.to_bits()).expect("a finite remainder");
        assert_eq!(held.compare(&exact), Ordering::Equal, "{note}: the remainder is exact");
        let divisor = self.oracle.value(right).expect("a finite divisor");
        let bound = if self.oracle.negative(right) { divisor.negated() } else { divisor };
        assert_eq!(exact.compare(&bound), Ordering::Less, "{note}: below the divisor");
        assert_eq!(exact.compare(&bound.negated()), Ordering::Greater, "{note}: above minus the divisor");
        let zero = exact.minus(&exact);
        if exact.compare(&zero) != Ordering::Equal {
            assert_eq!(exact.compare(&zero) == Ordering::Less, self.oracle.negative(left), "{note}: the dividend's sign");
        }
    }
}

#[test]
fn f128_arithmetic_and_square_root_are_correctly_rounded() {
    let mut scenario = QuadScenario::new(96);
    let specials = QuadScenario::specials();
    for &left in &specials {
        for &right in &specials {
            scenario.check_arithmetic(left, right);
        }
        scenario.check_square_root(left);
    }
    for _ in 0..50_000 {
        let left = scenario.pattern(0x3FFF << 112);
        let anchor = if scenario.random.next_bits() & 1 == 0 { left } else { 0x3FFF << 112 };
        let right = scenario.pattern(anchor);
        scenario.check_arithmetic(left, right);
        scenario.check_square_root(left & !(1u128 << 127));
        let root = scenario.pattern(0x3FFF << 112) & !(1u128 << 127) & !((1u128 << 56) - 1);
        let square = scenario.oracle.multiply(root, root);
        scenario.check_square_root(square);
    }
}

#[test]
fn f128_exact_methods_follow_the_value_method_of_the_methods_appendix() {
    let mut scenario = QuadScenario::new(961);
    let specials = QuadScenario::specials();
    for &left in &specials {
        scenario.check_unary(left);
        for &right in &specials {
            scenario.check_binary(left, right, true);
        }
    }
    let largest = 0x7FFE_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFFu128;
    scenario.check_binary(largest, largest, true);
    scenario.check_binary(largest, 1, true);
    scenario.check_binary(largest | 1u128 << 127, largest, true);
    for _ in 0..20_000 {
        let left = scenario.pattern(0x3FFF << 112);
        scenario.check_unary(left);
    }
    for index in 0..4_000 {
        let left = scenario.pattern(0x3FFF << 112);
        let right = scenario.pattern(left);
        scenario.check_binary(left, right, index % 4 == 0);
    }
}

#[test]
fn f128_remainder_is_exact_against_the_oracle() {
    // §1.5.22: the remainder of the division truncated toward zero is exact in every width; the special pairs, the
    // extremes against the least subnormal (the widest exponent gap), and random pairs near and far apart in exponent
    let mut scenario = QuadScenario::new(1_922);
    let specials = QuadScenario::specials();
    for &left in &specials {
        for &right in &specials {
            scenario.check_remainder(left, right);
        }
    }
    let largest = 0x7FFE_FFFF_FFFF_FFFF_FFFF_FFFF_FFFF_FFFFu128;
    scenario.check_remainder(largest, 1);
    scenario.check_remainder(largest | 1u128 << 127, 3 << 100);
    scenario.check_remainder(0x3FFF << 112, 1);
    for _ in 0..3_000 {
        let left = scenario.pattern(0x3FFF << 112);
        let right = scenario.pattern(left);
        scenario.check_remainder(left, right);
        let unrelated = scenario.pattern(0x3FFF << 112);
        scenario.check_remainder(left, unrelated);
    }
}

#[test]
fn f128_mul_add_is_the_exact_sum_rounded_once() {
    // H.2 rule 12: the special triples, then random triples whose addend sits near the product, far below it and far above it
    let mut scenario = QuadScenario::new(1_283);
    let specials = QuadScenario::specials();
    for &first in &specials {
        for &second in &specials {
            for &third in specials.iter().step_by(3) {
                scenario.check_mul_add(first, second, third);
            }
        }
    }
    for _ in 0..6_000 {
        let first = scenario.pattern(0x3FFF << 112);
        let second = scenario.pattern(first);
        let product = scenario.oracle.multiply(first, second);
        let near = if scenario.oracle.is_nan(product) || scenario.oracle.is_infinite(product) { 0x3FFF << 112 } else { product ^ 1u128 << 127 };
        let anchor = if scenario.random.next_bits() & 1 == 0 { near } else { first };
        let third = if scenario.random.next_bits() % 3 == 0 { near } else { scenario.pattern(anchor) };
        scenario.check_mul_add(first, second, third);
    }
}

#[test]
fn f128_to_degrees_and_to_radians_use_the_correctly_rounded_constants() {
    // H.2 rule 13: the constants in `f32` and `f64` Rust's own methods multiply by are the correctly rounded ones, so the
    // three contexts of one program agree
    let degrees = |format| PiMultiples::degrees_per_radian(format);
    let radians = |format| PiMultiples::radians_per_degree(format);
    assert_eq!(Float128::degrees_per_radian().to_bits(), degrees(BinaryFormat::QUAD));
    assert_eq!(Float128::radians_per_degree().to_bits(), radians(BinaryFormat::QUAD));
    assert_eq!(1.0f64.to_degrees().to_bits() as u128, degrees(BinaryFormat::DOUBLE));
    assert_eq!(1.0f64.to_radians().to_bits() as u128, radians(BinaryFormat::DOUBLE));
    assert_eq!(1.0f32.to_degrees().to_bits() as u128, degrees(BinaryFormat::SINGLE));
    assert_eq!(1.0f32.to_radians().to_bits() as u128, radians(BinaryFormat::SINGLE));
}

/// `exp_m1` and `ln_1p` of binary128 against their Taylor series summed in exact rational arithmetic: the series is
/// cut where the omitted tail cannot move the rounding, so both ends of the bracket round to the one expected pattern.
struct SeriesScenario {
    /// The exact value of the argument.
    x: ExactRational,
}

impl SeriesScenario {
    /// A series over the finite pattern `bits`.
    fn new(bits: u128) -> Self {
        SeriesScenario { x: ExactRational::from_pattern(BinaryFormat::QUAD, bits).unwrap_or_else(|| ExactRational::integer(&BigInt::from(0))) }
    }

    /// The terms 1 to `count` of `exp(x) - 1`: `x^k / k!`, summed.
    fn exp_m1_sum(&self, count: u32) -> ExactRational {
        let mut term = ExactRational::integer(&BigInt::from(1));
        let mut sum = ExactRational::integer(&BigInt::from(0));
        for k in 1..=count {
            term = term.times(&self.x).divided_by(&ExactRational::integer(&BigInt::from(k))).unwrap_or(term);
            sum = sum.plus(&term);
        }
        sum
    }

    /// The terms 1 to `count` of `ln(1 + x)`: `(-1)^(k+1) x^k / k`, summed.
    fn ln_1p_sum(&self, count: u32) -> ExactRational {
        let mut power = ExactRational::integer(&BigInt::from(1));
        let mut sum = ExactRational::integer(&BigInt::from(0));
        for k in 1..=count {
            power = power.times(&self.x);
            let term = power.divided_by(&ExactRational::integer(&BigInt::from(k))).unwrap_or(power.clone());
            sum = if k % 2 == 1 { sum.plus(&term) } else { sum.minus(&term) };
        }
        sum
    }

    /// The pattern both ends of `sum +- bound` round to, `None` when they differ.
    fn decided(sum: &ExactRational, bound: &ExactRational) -> Option<u128> {
        let (low, high) = (sum.minus(bound).nearest(BinaryFormat::QUAD), sum.plus(bound).nearest(BinaryFormat::QUAD));
        (low == high).then_some(low)
    }

    /// The bound `|x|^61` (every term after the 60th is below it, times a factor that is at most 2).
    fn tail(&self) -> ExactRational {
        let magnitude = self.x.magnitude_value();
        let mut tail = ExactRational::integer(&BigInt::from(2));
        for _ in 0..61 {
            tail = tail.times(&magnitude);
        }
        tail
    }
}

#[test]
fn f128_exp_m1_and_ln_1p_match_their_exact_series() {
    // |x| from 2^-120 (where the function is the argument itself) to 2^-4, both signs: 60 terms leave a tail under 2^-244
    let mut scenario = QuadScenario::new(7_001);
    for index in 0..400u64 {
        let exponent = 16383 - 4 - (scenario.random.next_bits() % 117);
        let sign = (scenario.random.next_bits() & 1) as u128;
        let fraction = scenario.word() & ((1u128 << 112) - 1);
        let bits = sign << 127 | (exponent as u128) << 112 | fraction;
        let series = SeriesScenario::new(bits);
        let x = Float128::from_bits(bits);
        let expected = SeriesScenario::decided(&series.exp_m1_sum(60), &series.tail());
        assert_eq!(Some(x.exp_m1().to_bits()), expected, "exp_m1({bits:#034x}), sample {index}");
        let expected = SeriesScenario::decided(&series.ln_1p_sum(60), &series.tail());
        assert_eq!(Some(x.ln_1p().to_bits()), expected, "ln_1p({bits:#034x}), sample {index}");
    }
}

#[test]
fn f128_ln_1p_is_the_logarithm_of_an_exact_sum() {
    // for x = 2^-k, 1 + x is a binary128 up to k = 112, so `ln_1p(x)` is `ln(1 + x)`, each correctly rounded
    for k in 1..=112u32 {
        let x = Float128::from_bits((16383 - k as u128) << 112);
        assert_eq!(x.ln_1p().to_bits(), (Float128::ONE + x).ln().to_bits(), "ln_1p(2^-{k})");
        assert_eq!((-x).ln_1p().to_bits(), (Float128::ONE - x).ln().to_bits(), "ln_1p(-2^-{k})");
    }
}

#[test]
fn f128_exp_m1_and_ln_1p_special_values_and_range_ends() {
    let nan = Float128::NAN;
    assert!(nan.exp_m1().is_nan() && nan.ln_1p().is_nan());
    assert_eq!(Float128::INFINITY.exp_m1().to_bits(), Float128::INFINITY.to_bits());
    assert_eq!(Float128::NEGATIVE_INFINITY.exp_m1().to_bits(), (-Float128::ONE).to_bits());
    assert_eq!(Float128::ZERO.exp_m1().to_bits(), 0);
    assert_eq!(Float128::NEGATIVE_ZERO.exp_m1().to_bits(), Float128::NEGATIVE_ZERO.to_bits());
    assert_eq!(Float128::NEGATIVE_ZERO.ln_1p().to_bits(), Float128::NEGATIVE_ZERO.to_bits());
    let minus_one = -Float128::ONE;
    assert_eq!(minus_one.ln_1p().to_bits(), Float128::NEGATIVE_INFINITY.to_bits(), "ln_1p(-1) is -inf (H.2 rule 13)");
    assert!((minus_one - Float128::ONE).ln_1p().is_nan() && Float128::NEGATIVE_INFINITY.ln_1p().is_nan(), "below -1 it is NaN");
    assert_eq!(Float128::INFINITY.ln_1p().to_bits(), Float128::INFINITY.to_bits());
    let large = Float128::from_bits(NumberConversion::float_to_float(BinaryFormat::DOUBLE, 12_000.0f64.to_bits() as u128, BinaryFormat::QUAD));
    assert_eq!(large.exp_m1().to_bits(), Float128::INFINITY.to_bits(), "exp_m1 overflows with exp");
    assert_eq!((-large).exp_m1().to_bits(), minus_one.to_bits(), "exp_m1 of a very negative value is -1");
    // away from zero, `exp_m1(x)` is within two units of `exp(x) - 1`
    for value in [0.75f64, 1.0, 3.5, -2.0, -30.0, 40.0, 700.0, -0.3] {
        let x = Float128::from_bits(NumberConversion::float_to_float(BinaryFormat::DOUBLE, value.to_bits() as u128, BinaryFormat::QUAD));
        let (fast, slow) = (x.exp_m1(), x.exp() - Float128::ONE);
        let gap = fast.to_bits().abs_diff(slow.to_bits());
        assert!(gap <= 2, "exp_m1({value}) against exp - 1: {gap} units");
    }
}
