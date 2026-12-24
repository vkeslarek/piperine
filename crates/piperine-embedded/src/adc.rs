//! The ADC, which `embedded-hal` 1.0 leaves out: a conversion on demand, several in one request, one started by a hardware
//! event, and a stream at a fixed rate. A code runs from 0 to `max_code()`.

use core::fmt::Debug;

use crate::description::PinId;

/// The voltage a converter measures against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reference {
    /// The chip's own reference.
    #[default]
    Internal,
    /// The chip's supply.
    Supply,
    /// A pin.
    Pin(PinId),
}

/// The configuration of an ADC input. By default the resolution and the reference are the chip's own and the sample time
/// is 1 µs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AdcConfig {
    /// The bits of a code; `None` for those of the converter.
    pub resolution_bits: Option<u8>,
    /// The reference; `None` for the one the chip's description names.
    pub reference: Option<Reference>,
    /// How long the input is connected to the sampling capacitor, in nanoseconds: a source of high resistance needs longer.
    pub sample_time_ns: u32,
}

impl Default for AdcConfig {
    fn default() -> AdcConfig {
        AdcConfig { resolution_bits: None, reference: None, sample_time_ns: 1_000 }
    }
}

impl AdcConfig {
    /// This configuration with codes of `bits` bits.
    pub const fn with_resolution_bits(mut self, bits: u8) -> AdcConfig {
        self.resolution_bits = Some(bits);
        self
    }

    /// This configuration with `reference`.
    pub const fn with_reference(mut self, reference: Reference) -> AdcConfig {
        self.reference = Some(reference);
        self
    }

    /// This configuration with a sample time of `nanoseconds`.
    pub const fn with_sample_time_ns(mut self, nanoseconds: u32) -> AdcConfig {
        self.sample_time_ns = nanoseconds;
        self
    }
}

/// An ADC input converted on demand.
pub trait OneShot {
    /// Why a conversion failed.
    type Error: Debug;

    /// Converts now and gives the code.
    fn read(&mut self) -> Result<u16, Self::Error>;

    /// The code of the full scale.
    fn max_code(&self) -> u16;
}

/// An ADC input whose conversion is awaited.
#[expect(async_fn_in_trait, reason = "as embedded-hal-async: the executors of a chip run on one thread, so no Send bound is asked")]
pub trait AsyncOneShot {
    /// Why a conversion failed.
    type Error: Debug;

    /// Converts now and gives the code.
    async fn read(&mut self) -> Result<u16, Self::Error>;

    /// The code of the full scale.
    fn max_code(&self) -> u16;
}

/// ADC inputs converted one after another in one request.
pub trait AdcSequence {
    /// Why a conversion failed.
    type Error: Debug;

    /// Converts each channel once, in the order they were given; `codes` has one element per channel.
    fn read(&mut self, codes: &mut [u16]) -> Result<(), Self::Error>;

    /// The code of the full scale.
    fn max_code(&self) -> u16;
}

/// An ADC input whose conversions a hardware event starts.
pub trait TriggeredAdc {
    /// Why a conversion failed.
    type Error: Debug;

    /// The code of the last conversion that finished, without waiting; `None` before the first.
    fn latest(&self) -> Option<u16>;

    /// Waits for the next conversion to finish and gives its code. A conversion is given once.
    fn next(&mut self) -> Result<u16, Self::Error>;

    /// The code of the full scale.
    fn max_code(&self) -> u16;
}

/// ADC inputs converted at a fixed rate into a buffer.
pub trait SampleStream {
    /// Why the stream failed; a conversion that found the buffer full is one.
    type Error: Debug;

    /// Fills `codes` with the conversions that follow those already read, in the order of the channels.
    fn read(&mut self, codes: &mut [u16]) -> Result<(), Self::Error>;

    /// The code of the full scale.
    fn max_code(&self) -> u16;
}
