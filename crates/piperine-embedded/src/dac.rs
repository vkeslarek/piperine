//! The DAC, which `embedded-hal` 1.0 leaves out. A code runs from 0 to `max_code()`.

use core::fmt::Debug;

use crate::adc::Reference;

/// The configuration of a DAC output: the reference is the chip's own unless told otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DacConfig {
    /// The reference; `None` for the one the chip's description names.
    pub reference: Option<Reference>,
}

impl DacConfig {
    /// This configuration with `reference`.
    pub const fn with_reference(mut self, reference: Reference) -> DacConfig {
        self.reference = Some(reference);
        self
    }
}

/// A DAC output.
pub trait AnalogOutput {
    /// Why a write failed.
    type Error: Debug;

    /// Sets the output to `code`. A code over `max_code()` is an error and changes nothing.
    fn write(&mut self, code: u16) -> Result<(), Self::Error>;

    /// The code of the full scale.
    fn max_code(&self) -> u16;
}
