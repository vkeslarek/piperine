//! `PiMultiples`: `180 / pi` and `pi / 180` rounded to a binary format, from the thousand decimal digits of pi that
//! `piperine-numbers/tests/vectors/constants.txt` holds (`mpmath`, truncated), which is far more than any format needs.

use crate::exact::ExactRational;
use num_bigint::{BigInt, BigUint};
use piperine_numbers::format::BinaryFormat;

/// The two constants of `to_degrees` and `to_radians` (H.2 rule 13) by exact rational arithmetic.
pub struct PiMultiples;

impl PiMultiples {
    /// pi as an exact fraction: the digits of the first row of `constants.txt`.
    fn pi() -> ExactRational {
        let text = include_str!("../../piperine-numbers/tests/vectors/constants.txt");
        let row = text.lines().find(|line| line.starts_with("pi\t")).unwrap_or_default();
        let digits: String = row.trim_start_matches("pi\t").chars().filter(char::is_ascii_digit).collect();
        let places = digits.len() as i64 - 1;
        ExactRational::decimal(false, &digits.parse::<BigUint>().unwrap_or_default(), -places)
    }

    /// `180 / pi` correctly rounded to `format`.
    pub fn degrees_per_radian(format: BinaryFormat) -> u128 {
        ExactRational::integer(&BigInt::from(180)).divided_by(&Self::pi()).map_or(0, |value| value.nearest(format))
    }

    /// `pi / 180` correctly rounded to `format`.
    pub fn radians_per_degree(format: BinaryFormat) -> u128 {
        Self::pi().divided_by(&ExactRational::integer(&BigInt::from(180))).map_or(0, |value| value.nearest(format))
    }
}
