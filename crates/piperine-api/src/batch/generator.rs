//! The generator of draws: a deviate from the seed, the number of the draw and the label of the param, with no state.
//!
//! The words are SplitMix64's finalizer over the seed, the draw and the FNV-1a hash of the label; the deviate is Wichura's
//! AS241 (PPND16). The order of operations is that of the feature's `reference/draws.py`, which the tests pin.

/// The draws of one seed. It holds no state: a value depends on the seed, the draw and the label alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DrawGenerator {
    /// The seed of the run.
    seed: u64,
}

impl DrawGenerator {
    /// The increment of SplitMix64's stream.
    const GOLDEN: u64 = 0x9E3779B97F4A7C15;

    /// The generator of `seed`.
    pub(crate) fn new(seed: u64) -> DrawGenerator {
        DrawGenerator { seed }
    }

    /// SplitMix64's finalizer.
    pub(crate) fn mix(z: u64) -> u64 {
        let z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    /// FNV-1a over the UTF-8 bytes of `label`.
    pub(crate) fn hash(label: &str) -> u64 {
        label.bytes().fold(0xCBF29CE484222325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100000001B3))
    }

    /// The word of `label` in draw `draw`.
    pub(crate) fn word(&self, draw: u32, label: &str) -> u64 {
        let seeded = DrawGenerator::mix(self.seed.wrapping_add(DrawGenerator::GOLDEN));
        let drawn = DrawGenerator::mix(seeded ^ u64::from(draw));
        DrawGenerator::mix(drawn ^ DrawGenerator::hash(label))
    }

    /// The unit value of `label` in draw `draw`, in (0, 1).
    pub(crate) fn unit(&self, draw: u32, label: &str) -> f64 {
        DrawGenerator::unit_of(self.word(draw, label))
    }

    /// `word` as a uniform value: the middle of one of 2^53 cells of the unit interval, and never 1: the middle of the last
    /// cell rounds to 1, so the largest `f64` below 1 takes its place.
    pub(crate) fn unit_of(word: u64) -> f64 {
        let middle = ((word >> 11) as f64 + 0.5) * (1.0 / (1u64 << 53) as f64);
        middle.min(1.0f64.next_down())
    }

    /// The standard normal deviate of the unit value of `label` in draw `draw`.
    pub(crate) fn deviate(&self, draw: u32, label: &str) -> f64 {
        DrawGenerator::normal(self.unit(draw, label))
    }

    /// The standard normal deviate of `unit`, the inverse of the normal distribution. The centre, `|unit - 0.5| <= 0.425`,
    /// uses `+ - * /` alone; the tails take a logarithm and a square root.
    pub(crate) fn normal(unit: f64) -> f64 {
        let q = unit - 0.5;
        if q.abs() <= 0.425 {
            let r = 0.180625 - q * q;
            return q * InverseNormal::horner(&InverseNormal::A, r) / InverseNormal::horner(&InverseNormal::B, r);
        }
        let tail = if q < 0.0 { unit } else { 1.0 - unit };
        let r = (-tail.ln()).sqrt();
        let value = if r <= 5.0 {
            let r = r - 1.6;
            InverseNormal::horner(&InverseNormal::C, r) / InverseNormal::horner(&InverseNormal::D, r)
        } else {
            let r = r - 5.0;
            InverseNormal::horner(&InverseNormal::E, r) / InverseNormal::horner(&InverseNormal::F, r)
        };
        if q < 0.0 { -value } else { value }
    }
}

/// The coefficients of AS241's three rational approximations, lowest power first.
struct InverseNormal;

impl InverseNormal {
    /// The numerator of the centre.
    const A: [f64; 8] = [
        3.3871328727963666080e0,
        1.3314166789178437745e2,
        1.9715909503065514427e3,
        1.3731693765509461125e4,
        4.5921953931549871457e4,
        6.7265770927008700853e4,
        3.3430575583588128105e4,
        2.5090809287301226727e3,
    ];
    /// The denominator of the centre.
    const B: [f64; 8] = [
        1.0,
        4.2313330701600911252e1,
        6.8718700749205790830e2,
        5.3941960214247511077e3,
        2.1213794301586595867e4,
        3.9307895800092710610e4,
        2.8729085735721942674e4,
        5.2264952788528545610e3,
    ];
    /// The numerator of the near tail.
    const C: [f64; 8] = [
        1.42343711074968357734e0,
        4.63033784615654529590e0,
        5.76949722146069140550e0,
        3.64784832476320460504e0,
        1.27045825245236838258e0,
        2.41780725177450611770e-1,
        2.27238449892691845833e-2,
        7.74545014278341407640e-4,
    ];
    /// The denominator of the near tail.
    const D: [f64; 8] = [
        1.0,
        2.05319162663775882187e0,
        1.67638483018380384940e0,
        6.89767334985100004550e-1,
        1.48103976427480074590e-1,
        1.51986665636164571966e-2,
        5.47593808499534494600e-4,
        1.05075007164441684324e-9,
    ];
    /// The numerator of the far tail.
    const E: [f64; 8] = [
        6.65790464350110377720e0,
        5.46378491116411436990e0,
        1.78482653991729133580e0,
        2.96560571828504891230e-1,
        2.65321895265761230930e-2,
        1.24266094738807843860e-3,
        2.71155556874348757815e-5,
        2.01033439929228813265e-7,
    ];
    /// The denominator of the far tail.
    const F: [f64; 8] = [
        1.0,
        5.99832206555887937690e-1,
        1.36929880922735805310e-1,
        1.48753612908506148525e-2,
        7.86869131145613259100e-4,
        1.84631831751005468180e-5,
        1.42151175831644588870e-7,
        2.04426310338993978564e-15,
    ];

    /// The polynomial at `r`, from the highest power down, one multiply and one add per step.
    fn horner(coefficients: &[f64; 8], r: f64) -> f64 {
        coefficients[..7].iter().rev().fold(coefficients[7], |value, coefficient| value * r + coefficient)
    }
}

#[cfg(test)]
mod tests {
    use super::DrawGenerator;

    /// What the tests of this file compare.
    struct Ulps;

    impl Ulps {
        /// How many representable values lie between `left` and `right`, both of one sign.
        fn between(left: f64, right: f64) -> u64 {
            left.to_bits().abs_diff(right.to_bits())
        }
    }

    #[test]
    fn mix_and_hash_are_the_published_vectors() {
        // `reference/draws.py`: the stream of SplitMix64 from the state 1234567, and FNV-1a of "a"
        let stream: Vec<u64> = (1..=3u64).map(|k| DrawGenerator::mix(1234567u64.wrapping_add(k.wrapping_mul(DrawGenerator::GOLDEN)))).collect();
        assert_eq!(stream, [6457827717110365317, 3203168211198807973, 9817491932198370423]);
        assert_eq!(DrawGenerator::hash("a"), 0xaf63dc4c8601ec8c);
    }

    #[test]
    fn a_word_its_unit_and_its_deviate_are_those_of_the_oracle() {
        let generator = DrawGenerator::new(7);
        assert_eq!(generator.word(0, "Top.r1.r"), 16339101393340797742);
        assert_eq!(generator.unit(0, "Top.r1.r").to_bits(), 0x3fec5804c4c46562);
        assert_eq!(generator.deviate(0, "Top.r1.r").to_bits(), 0x3ff3446a7fc77659);
        assert_eq!(generator.word(1, "Top.r1.r"), 6721346344928051632);
        assert_eq!(generator.deviate(1, "Top.r1.r").to_bits(), 0xbfd6323a33a44fd5);
        assert_eq!(generator.word(0, "Top.r2.r"), 7302542662914513677);
        assert_eq!(generator.deviate(0, "Top.r2.r").to_bits(), 0xbfd0e627c98db9c7);
        assert_eq!(generator.word(0, "Resistor::r"), 3682127426801790367);
    }

    #[test]
    fn the_word_of_the_last_cell_stays_below_one() {
        // `reference/draws.py`: the middle of the last cell rounds to 1, whose deviate is no number
        let unit = DrawGenerator::unit_of(u64::MAX);
        assert_eq!(unit.to_bits(), 0x3fefffffffffffff);
        let found = DrawGenerator::normal(unit);
        assert!(Ulps::between(found, f64::from_bits(0x40206b48528cea51)) <= 2, "{found:?}");
    }

    #[test]
    fn the_deviate_of_a_unit_is_the_oracle_s() {
        for (unit, bits) in [(0.5, 0x0000000000000000u64), (0.25, 0xbfe5956b87528a49), (0.975, 0x3fff5c0331eeff82)] {
            assert_eq!(DrawGenerator::normal(unit).to_bits(), bits, "unit {unit}");
        }
        // the far tails take the platform's logarithm
        for (unit, bits) in [(0.001, 0xc008b8cbb7204470u64), (1e-12, 0xc01c234fba57a32a)] {
            let found = DrawGenerator::normal(unit);
            assert!(Ulps::between(found, f64::from_bits(bits)) <= 2, "unit {unit}: {found:?}");
        }
    }
}
