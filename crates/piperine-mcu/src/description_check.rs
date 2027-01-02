//! The chip in MSL against the description compiled into the firmware: a run is refused before its first step when they
//! differ.

use piperine_abi::device::Fault;
use piperine_embedded::description::ChipDescription;

use crate::reaction::McuFault;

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
        let counts = description.peripherals;
        let fields = [
            ("pads", self.pads, u16::from(description.pads)),
            ("adc_channels", self.adc_channels, u16::from(counts.adc_converters) * u16::from(counts.adc_channels)),
            ("dac_channels", self.dac_channels, u16::from(counts.dac_channels)),
            ("adc_bits", self.adc_bits, u16::from(description.adc.bits)),
            ("dac_bits", self.dac_bits, u16::from(description.dac.bits)),
        ];
        match fields.into_iter().find(|(_, chip, described)| u16::from(*chip) != *described) {
            Some((field, chip, described)) => Err(McuFault::protocol(format!(
                "E0373: the chip is not the one the firmware was built for: `{field}` is {chip} in the design and {described} in the description of `{}`",
                description.name
            ))),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ElectricalSide;
    use crate::reaction::McuFault;
    use piperine_embedded::description::{ChipDescription, PeripheralCounts};

    #[test]
    fn the_first_field_that_differs_is_named_with_both_values() {
        // Two converters of 6 channels are 12 on the ports.
        let generic = ChipDescription::generic(24, 6, 3);
        let description = ChipDescription { peripherals: PeripheralCounts { adc_converters: 2, ..generic.peripherals }, ..generic };
        let same = ElectricalSide { pads: 24, adc_channels: 12, dac_channels: 3, adc_bits: 12, dac_bits: 8 };
        assert!(same.check(&description).is_ok());
        let cases = [
            (ElectricalSide { pads: 23, dac_bits: 9, ..same }, "`pads` is 23 in the design and 24 in"),
            (ElectricalSide { adc_channels: 6, ..same }, "`adc_channels` is 6 in the design and 12 in"),
            (ElectricalSide { dac_channels: 4, ..same }, "`dac_channels` is 4 in the design and 3 in"),
            (ElectricalSide { adc_bits: 10, ..same }, "`adc_bits` is 10 in the design and 12 in"),
            (ElectricalSide { dac_bits: 12, ..same }, "`dac_bits` is 12 in the design and 8 in"),
        ];
        for (side, message) in cases {
            let fault = side.check(&description).expect_err(message);
            assert_eq!(fault.code, McuFault::PROTOCOL, "{message}");
            assert!(fault.message.starts_with("E0373: ") && fault.message.contains(message) && fault.message.ends_with("the description of `generic`"), "{}", fault.message);
        }
    }
}
