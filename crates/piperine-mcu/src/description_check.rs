//! The chip in MSL against the description compiled into the firmware: a run is refused before its first step when they
//! differ.

use piperine_abi::device::Fault;
use piperine_embedded::description::ChipDescription;

/// What the electrical side of the chip says of itself, as the core reads it on `McuIo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ElectricalSide {
    /// `pads`.
    pub pads: u8,
    /// `adc_channels`, those of every converter.
    pub adc_channels: u8,
    /// `dac_channels`.
    pub dac_channels: u8,
    /// `adc_bits`.
    pub adc_bits: u8,
    /// `dac_bits`.
    pub dac_bits: u8,
}

impl ElectricalSide {
    /// `Ok` when every number is the description's; else the fault that names the first that is not, with both values.
    pub fn check(&self, description: &ChipDescription) -> Result<(), Fault> {
        Err(Fault::new(
            crate::reaction::McuFault::PROTOCOL,
            format!("not built yet (mcu-toolkit T16): the chip in MSL ({} pads) against the description of `{}`", self.pads, description.name),
        ))
    }
}
