//! The analog traits a firmware writes against: an ADC channel it reads and a DAC channel it writes.
//!
//! `embedded-hal` 1.0 has no analog traits, so this crate gives two small ones. They need neither `std` nor the
//! ABI: a firmware for a real chip implements them over its own HAL with `default-features = false`, and the
//! simulator implements them over the generic MCU's channels.

use core::fmt;

/// Why an analog call did not happen. (The spec names it `AnalogError`; that name is the analog solver's, and the
/// naming guard keeps one declaration per type name.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AnalogChannelError {
    /// A code above the channel's largest code was written; the output did not change.
    OutOfRange {
        /// The code the firmware wrote.
        code: u16,
        /// The channel's largest code.
        max_code: u16,
    },
}

impl fmt::Display for AnalogChannelError {
    /// Names the code and the range it fell outside of.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AnalogChannelError::OutOfRange { code, max_code } => write!(formatter, "analog code {code} is outside 0..={max_code}"),
        }
    }
}

/// An analog input: a channel whose voltage reads as a code from 0 to `max_code()`.
pub trait AnalogInput {
    /// Converts the channel's voltage now and returns its code.
    fn read(&mut self) -> Result<u16, AnalogChannelError>;

    /// The code of the full-scale voltage: `2^bits − 1` for a converter of `bits` bits.
    fn max_code(&self) -> u16;
}

/// An analog output: a channel whose voltage is set by a code from 0 to `max_code()`.
pub trait AnalogOutput {
    /// Sets the channel to `code`; a code above `max_code()` is `AnalogChannelError::OutOfRange` and changes nothing.
    fn write(&mut self, code: u16) -> Result<(), AnalogChannelError>;

    /// The code of the full-scale voltage: `2^bits − 1` for a converter of `bits` bits.
    fn max_code(&self) -> u16;
}

#[cfg(test)]
mod tests {
    use super::{AnalogChannelError, AnalogOutput};

    /// A DAC of a fixed range that keeps the last code written: the traits implemented the way a chip's HAL would.
    struct LatchedOutput {
        /// The last code accepted.
        code: u16,
        /// The largest code.
        max_code: u16,
    }

    impl AnalogOutput for LatchedOutput {
        /// Accepts a code in range, refuses one above it.
        fn write(&mut self, code: u16) -> Result<(), AnalogChannelError> {
            if code > self.max_code {
                return Err(AnalogChannelError::OutOfRange { code, max_code: self.max_code });
            }
            self.code = code;
            Ok(())
        }

        /// The fixed largest code.
        fn max_code(&self) -> u16 {
            self.max_code
        }
    }

    #[test]
    fn out_of_range_names_the_code_and_the_range() {
        let mut output = LatchedOutput { code: 3, max_code: 255 };
        let refused = output.write(256);
        assert_eq!(refused, Err(AnalogChannelError::OutOfRange { code: 256, max_code: 255 }));
        assert_eq!(output.code, 3);
        assert_eq!(refused.err().map(|error| error.to_string()), Some("analog code 256 is outside 0..=255".to_string()));
        assert_eq!(output.write(255), Ok(()));
        assert_eq!(output.code, 255);
    }
}
