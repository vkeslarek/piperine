//! Where the floating-point values of a write are (ABI §7.1), for a caller that compares two answers.

/// The floating-point values of the bytes of one write.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WriteFloats {
    /// The bytes of one value, which a write of an array repeats; none where the leaves stand once.
    pub(crate) stride: Option<u32>,
    /// The start and the width, 4 or 8, of each floating-point leaf of one value.
    pub(crate) leaves: Vec<(u32, u32)>,
}

impl WriteFloats {
    /// A write that is one `f64`.
    pub fn real() -> WriteFloats {
        WriteFloats { stride: None, leaves: vec![(0, 8)] }
    }

    /// Gives every NaN of `bytes`, a write of this layout, one sign and one payload: IEEE 754 and Rust leave both to
    /// the operation that made it. Every other value, a zero's sign included, is left as it is.
    pub fn with_one_nan(&self, bytes: &mut [u8]) {
        let stride = match self.stride {
            Some(stride) if stride > 0 => stride as usize,
            _ => bytes.len().max(1),
        };
        for element in bytes.chunks_mut(stride) {
            for (start, width) in &self.leaves {
                let Some(leaf) = element.get_mut(*start as usize..(*start + *width) as usize) else { continue };
                if let Ok(eight) = <[u8; 8]>::try_from(&*leaf) {
                    if f64::from_le_bytes(eight).is_nan() {
                        leaf.copy_from_slice(&f64::NAN.to_le_bytes());
                    }
                } else if let Ok(four) = <[u8; 4]>::try_from(&*leaf)
                    && f32::from_le_bytes(four).is_nan()
                {
                    leaf.copy_from_slice(&f32::NAN.to_le_bytes());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_nan_leaf_of_each_element_takes_the_one_form_and_nothing_else_changes() {
        let floats = WriteFloats { stride: Some(16), leaves: vec![(0, 4), (8, 8)] };
        let element = |first: u32, tag: u32, second: u64| [first.to_le_bytes(), tag.to_le_bytes()].concat().into_iter().chain(second.to_le_bytes()).collect::<Vec<u8>>();
        let mut bytes = [element(0xffc0_0001, 0xffff_ffff, (-0.0f64).to_bits()), element(1.5f32.to_bits(), 7, 0xfff8_0000_0000_0001)].concat();
        floats.with_one_nan(&mut bytes);
        assert_eq!(bytes, [element(f32::NAN.to_bits(), 0xffff_ffff, (-0.0f64).to_bits()), element(1.5f32.to_bits(), 7, f64::NAN.to_bits())].concat());
    }
}
