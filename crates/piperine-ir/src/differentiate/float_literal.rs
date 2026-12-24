//! The literals of a float of another width than `f64`, as the tangent rules read and write them: `FloatBits` holds the pattern alone.

use crate::model::ValueType;

/// The literals of a float type, by their IEEE 754 patterns.
pub(crate) struct FloatLiteral;

impl FloatLiteral {
    /// The width of the exponent and of the fraction of the float type `width`; `None` for any other type.
    fn fields(width: &ValueType) -> Option<(u32, u32)> {
        match width {
            ValueType::F16 => Some((5, 10)),
            ValueType::F32 => Some((8, 23)),
            ValueType::F64 => Some((11, 52)),
            ValueType::F128 => Some((15, 112)),
            _ => None,
        }
    }

    /// The pattern of `value` in the float type `width` when it is `+0.0` or `1.0`.
    pub(crate) fn of_zero_or_one(width: &ValueType, value: f64) -> Option<u128> {
        let (exponent, fraction) = Self::fields(width)?;
        if value.to_bits() == 0 {
            return Some(0);
        }
        (value == 1.0).then_some(((1 << (exponent - 1)) - 1) << fraction)
    }

    /// The value of the pattern `bits` of the float type `width`, when it is zero or a normal number an `f64` holds exactly.
    pub(crate) fn value(width: &ValueType, bits: u128) -> Option<f64> {
        let (exponent_width, fraction_width) = Self::fields(width)?;
        let fraction = bits & ((1 << fraction_width) - 1);
        let exponent = (bits >> fraction_width) & ((1 << exponent_width) - 1);
        let sign = if (bits >> (exponent_width + fraction_width)) & 1 == 1 { -1.0 } else { 1.0 };
        if exponent == 0 && fraction == 0 {
            return Some(sign * 0.0);
        }
        // the fraction as the 52 bits of an `f64`
        let fraction = if fraction_width <= 52 {
            fraction << (52 - fraction_width)
        } else {
            let dropped = fraction_width - 52;
            (fraction.trailing_zeros() >= dropped).then_some(fraction >> dropped)?
        };
        let unbiased = i32::try_from(exponent).ok()? - ((1 << (exponent_width - 1)) - 1);
        let is_special = exponent == 0 || exponent == (1 << exponent_width) - 1;
        if is_special || !(-1022..=1023).contains(&unbiased) {
            return None;
        }
        let biased = u64::try_from(unbiased + 1023).ok()?;
        Some(sign * f64::from_bits((biased << 52) | u64::try_from(fraction).ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::FloatLiteral;
    use crate::model::ValueType;

    #[test]
    fn a_pattern_gives_the_value_it_holds() {
        // 1.0, -2.5 and 0.0 in each width; an infinity and a fraction no `f64` holds have none
        assert_eq!(FloatLiteral::value(&ValueType::F32, u128::from((-2.5f32).to_bits())), Some(-2.5));
        assert_eq!(FloatLiteral::value(&ValueType::F16, 0xc100), Some(-2.5));
        assert_eq!(FloatLiteral::value(&ValueType::F128, 0xc000_4000 << 96), Some(-2.5));
        assert_eq!(FloatLiteral::value(&ValueType::F32, u128::from(f32::INFINITY.to_bits())), None);
        assert_eq!(FloatLiteral::value(&ValueType::F128, (0x3fff << 112) | 1), None);
        for width in [ValueType::F16, ValueType::F32, ValueType::F64, ValueType::F128] {
            for value in [0.0, 1.0] {
                assert_eq!(FloatLiteral::of_zero_or_one(&width, value).and_then(|bits| FloatLiteral::value(&width, bits)), Some(value), "{width}");
            }
        }
        assert_eq!(FloatLiteral::of_zero_or_one(&ValueType::F32, -0.0), None);
    }
}
