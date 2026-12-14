//! `Float16` against exact rational arithmetic (`ExactOracle` over `num-bigint`): every unary
//! operation over all 65 536 patterns and the binary operations over the special values and
//! 2^22 deterministic pairs (IEEE 754-2019 clause 5, H.2).


use piperine_numbers_fixtures::oracle::ExactOracle;
use piperine_numbers::format::BinaryFormat;
use piperine_numbers::half::Float16;
use piperine_numbers_fixtures::random::ShiftGenerator;
use piperine_numbers_fixtures::pi::PiMultiples;
use std::cmp::Ordering;
use std::thread;

/// The scenario of one test: the oracle and the comparison of patterns.
struct HalfScenario {
    /// The reference operations.
    oracle: ExactOracle,
    /// `180 / pi` correctly rounded to `f16`, from the thousand digits of pi the vectors hold.
    degrees: u128,
    /// `pi / 180` correctly rounded to `f16`.
    radians: u128,
}

impl HalfScenario {
    /// A scenario over binary16.
    fn new() -> Self {
        HalfScenario { oracle: ExactOracle::new(BinaryFormat::HALF), degrees: PiMultiples::degrees_per_radian(BinaryFormat::HALF), radians: PiMultiples::radians_per_degree(BinaryFormat::HALF) }
    }

    /// Asserts two results are the same value: equal bits, or both NaN.
    fn same(&self, expected: u128, actual: Float16, context: &str) {
        let both_nan = self.oracle.is_nan(expected) && actual.is_nan();
        assert!(both_nan || expected == actual.to_bits() as u128, "{context}: expected {expected:#06x}, got {:#06x}", actual.to_bits());
    }

    /// Patterns of the special values: zeros, subnormal and normal extremes, ties, infinities, NaN.
    fn specials() -> Vec<u16> {
        let mut values = vec![0x0000, 0x0001, 0x0002, 0x03FF, 0x0400, 0x0401, 0x3400, 0x3800, 0x3C00, 0x3C01, 0x3E00, 0x4000, 0x4200, 0x4400, 0x5000, 0x6400, 0x6800, 0x6BFF, 0x7BFF, 0x7BFE, 0x7C00, 0x7E00, 0x7C01, 0x5BFF, 0x5C00, 0x0155, 0x3555, 0x2E66];
        let negatives: Vec<u16> = values.iter().map(|bits| bits | 0x8000).collect();
        values.extend(negatives);
        values
    }

    /// Checks every unary operation on one pattern.
    fn check_unary(&self, bits: u16) {
        let (pattern, value) = (bits as u128, Float16::from_bits(bits));
        let note = |name: &str| format!("{name}({bits:#06x})");
        self.same(self.oracle.square_root(pattern), value.sqrt(), &note("sqrt"));
        self.same(pattern ^ 0x8000, -value, &note("neg"));
        self.same(pattern & 0x7FFF, value.abs(), &note("abs"));
        self.same(self.oracle.floor(pattern), value.floor(), &note("floor"));
        self.same(self.oracle.ceiling(pattern), value.ceil(), &note("ceil"));
        self.same(self.oracle.round_half_away(pattern), value.round(), &note("round"));
        self.same(self.oracle.truncate(pattern), value.trunc(), &note("trunc"));
        self.same(self.oracle.fraction(pattern), value.fract(), &note("fract"));
        self.same(self.oracle.signum(pattern), value.signum(), &note("signum"));
        self.same(self.oracle.cube_root(pattern), value.cbrt(), &note("cbrt"));
        self.same(self.oracle.multiply(pattern, self.degrees), value.to_degrees(), &note("to_degrees"));
        self.same(self.oracle.multiply(pattern, self.radians), value.to_radians(), &note("to_radians"));
        let infinite = self.oracle.is_infinite(pattern);
        let nan = self.oracle.is_nan(pattern);
        assert_eq!((value.is_nan(), value.is_infinite(), value.is_finite()), (nan, infinite, !nan && !infinite), "predicates {bits:#06x}");
        let exact = self.oracle.value(pattern);
        if let Some(exact) = exact.filter(|value| !value.is_zero()) {
            assert_eq!(Float16::from_f32(value.to_f32()).to_bits(), bits, "f32 round trip {bits:#06x}");
            assert_eq!(Float16::from_f64(value.to_f64()).to_bits(), bits, "f64 round trip {bits:#06x}");
            assert_eq!(exact.nearest(BinaryFormat::SINGLE), value.to_f32().to_bits() as u128, "widening is exact {bits:#06x}");
        }
    }

    /// Checks every binary operation on the pair each word holds (its bits 0 to 15 and 32 to 47), the words split
    /// over the threads of the machine: the same pairs in the same order as one thread would check, `rem_euclid`
    /// and `hypot` on one pair in eight (they cost two exact roots or divisions).
    fn check_pairs(&self, words: &[u64]) {
        let workers = thread::available_parallelism().map(|number| number.get()).unwrap_or(4);
        thread::scope(|scope| {
            for worker in 0..workers {
                scope.spawn(move || {
                    for (index, word) in words.iter().enumerate().skip(worker).step_by(workers) {
                        self.check_binary(*word as u16, (*word >> 32) as u16, index % 8 == 0);
                    }
                });
            }
        });
    }

    /// Checks every binary operation on one pair.
    fn check_binary(&self, left: u16, right: u16, full: bool) {
        let (a, b) = (left as u128, right as u128);
        let (x, y) = (Float16::from_bits(left), Float16::from_bits(right));
        let note = |name: &str| format!("{name}({left:#06x}, {right:#06x})");
        self.same(self.oracle.add(a, b), x + y, &note("add"));
        self.same(self.oracle.subtract(a, b), x - y, &note("sub"));
        self.same(self.oracle.multiply(a, b), x * y, &note("mul"));
        self.same(self.oracle.divide(a, b), x / y, &note("div"));
        self.same(self.oracle.minimum(a, b), x.min(y), &note("min"));
        self.same(self.oracle.maximum(a, b), x.max(y), &note("max"));
        self.same(self.oracle.quotient_euclid(a, b), x.div_euclid(y), &note("div_euclid"));
        self.same((a & 0x7FFF) | (b & 0x8000), x.copysign(y), &note("copysign"));
        let order = self.oracle.compare(a, b);
        assert_eq!((x.partial_cmp(&y), x == y, x < y, x > y), (order, order == Some(Ordering::Equal), order == Some(Ordering::Less), order == Some(Ordering::Greater)), "{}", note("compare"));
        if full {
            self.same(self.oracle.remainder_euclid(a, b), x.rem_euclid(y), &note("rem_euclid"));
            self.same(self.oracle.hypot(a, b), x.hypot(y), &note("hypot"));
            self.same(self.oracle.remainder_truncated(a, b), x % y, &note("remainder"));
        }
    }

    /// Checks `x % y` on one pair against the exact oracle: the pattern the oracle rounds the exact remainder to,
    /// and, when both operands are finite and the divisor is not zero, that the remainder is exact (the pattern
    /// holds the very value `x - y * trunc(x / y)`), smaller than `|y|` and of the dividend's sign.
    fn check_remainder(&self, left: u16, right: u16) {
        let (a, b) = (left as u128, right as u128);
        let actual = Float16::from_bits(left) % Float16::from_bits(right);
        let note = format!("remainder({left:#06x}, {right:#06x})");
        self.same(self.oracle.remainder_truncated(a, b), actual, &note);
        let Some(exact) = self.oracle.exact_remainder_truncated(a, b) else { return };
        let held = self.oracle.value(actual.to_bits() as u128).expect("a finite remainder");
        assert_eq!(held.compare(&exact), Ordering::Equal, "{note}: the remainder is exact");
        let divisor = self.oracle.value(b).expect("a finite divisor");
        let bound = if self.oracle.negative(b) { divisor.negated() } else { divisor };
        assert_eq!(exact.compare(&bound), Ordering::Less, "{note}: below the divisor");
        assert_eq!(exact.compare(&bound.negated()), Ordering::Greater, "{note}: above minus the divisor");
        let zero = exact.minus(&exact);
        if exact.compare(&zero) != Ordering::Equal {
            assert_eq!(exact.compare(&zero) == Ordering::Less, self.oracle.negative(a), "{note}: the dividend's sign");
        }
    }
}

#[test]
fn every_unary_f16_operation_is_correctly_rounded_over_all_inputs() {
    let scenario = HalfScenario::new();
    for bits in 0..=u16::MAX {
        scenario.check_unary(bits);
    }
}

#[test]
fn binary_f16_operations_are_correctly_rounded() {
    let scenario = HalfScenario::new();
    let specials = HalfScenario::specials();
    for &left in &specials {
        for &right in &specials {
            scenario.check_binary(left, right, true);
            let low = Float16::from_bits(left.min(right));
            let high = Float16::from_bits(left.max(right));
            for &candidate in &specials {
                let expected = scenario.oracle.clamp(candidate as u128, left.min(right) as u128, left.max(right) as u128);
                let actual = Float16::from_bits(candidate).clamp_checked(low, high);
                assert_eq!(expected.is_some(), actual.is_some(), "clamp {candidate:#06x} {left:#06x} {right:#06x}");
                if let (Some(expected), Some(actual)) = (expected, actual) {
                    scenario.same(expected, actual, "clamp");
                }
            }
        }
    }
    let mut random = ShiftGenerator::new(95);
    let words: Vec<u64> = (0..(1u32 << 22)).map(|_| random.next_bits()).collect();
    scenario.check_pairs(&words);
}

#[test]
fn f16_remainder_is_exact_for_every_left_operand_against_the_special_right_operands() {
    // §1.5.22: the remainder of the division truncated toward zero is exact in every width, so every `f16` dividend,
    // against every special divisor (zeros, infinities, NaN, the extremes, ties, both signs), is the oracle's value
    let scenario = HalfScenario::new();
    let divisors = HalfScenario::specials();
    thread::scope(|scope| {
        for worker in 0..4u32 {
            let (scenario, divisors) = (&scenario, &divisors);
            scope.spawn(move || {
                for left in (worker..=0xFFFF).step_by(4) {
                    for &right in divisors {
                        scenario.check_remainder(left as u16, right);
                    }
                }
            });
        }
    });
}

#[test]
fn f16_remainder_is_exact_over_the_special_pairs_and_random_pairs() {
    let scenario = HalfScenario::new();
    let specials = HalfScenario::specials();
    for &left in &specials {
        for &right in &specials {
            scenario.check_remainder(left, right);
        }
    }
    let mut random = ShiftGenerator::new(1_616);
    for _ in 0..200_000 {
        let word = random.next_bits();
        scenario.check_remainder(word as u16, (word >> 32) as u16);
    }
}

#[test]
fn f16_mul_add_is_the_exact_sum_rounded_once() {
    // H.2 rule 12: every triple of the special patterns, then pairs against a third operand that cancels or swamps
    let scenario = HalfScenario::new();
    let specials = HalfScenario::specials();
    for &first in &specials {
        for &second in &specials {
            for &third in &specials {
                let note = format!("mul_add({first:#06x}, {second:#06x}, {third:#06x})");
                let actual = Float16::from_bits(first).mul_add(Float16::from_bits(second), Float16::from_bits(third));
                scenario.same(scenario.oracle.multiply_add(first as u128, second as u128, third as u128), actual, &note);
            }
        }
    }
    let mut random = ShiftGenerator::new(1_642);
    for _ in 0..400_000 {
        let word = random.next_bits();
        let (first, second, third) = (word as u16, (word >> 16) as u16, (word >> 32) as u16);
        let note = format!("mul_add({first:#06x}, {second:#06x}, {third:#06x})");
        let actual = Float16::from_bits(first).mul_add(Float16::from_bits(second), Float16::from_bits(third));
        scenario.same(scenario.oracle.multiply_add(first as u128, second as u128, third as u128), actual, &note);
    }
}

#[test]
fn f16_exp_m1_and_ln_1p_are_the_correctly_rounded_functions_of_binary128() {
    // the `f64` library functions the `f16` methods go through, against the correctly rounded `f128` ones, over all inputs
    let to_quad = |value: Float16| piperine_numbers::quad::Float128::from_bits(piperine_numbers::convert::NumberConversion::float_to_float(BinaryFormat::HALF, value.to_bits() as u128, BinaryFormat::QUAD));
    let narrow = |value: piperine_numbers::quad::Float128| Float16::from_bits(piperine_numbers::convert::NumberConversion::float_to_float(BinaryFormat::QUAD, value.to_bits(), BinaryFormat::HALF) as u16);
    for bits in 0..=u16::MAX {
        let value = Float16::from_bits(bits);
        for (name, actual, reference) in [("exp_m1", value.exp_m1(), narrow(to_quad(value).exp_m1())), ("ln_1p", value.ln_1p(), narrow(to_quad(value).ln_1p()))] {
            let both_nan = actual.is_nan() && reference.is_nan();
            assert!(both_nan || actual.to_bits() == reference.to_bits(), "{name}({bits:#06x}): {:#06x} against {:#06x}", actual.to_bits(), reference.to_bits());
        }
    }
}
