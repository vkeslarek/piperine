//! The generic chip: a part of no maker, as wide as the simulator's core, for a firmware that has no chip yet.
//!
//! Every pin carries every digital function. The 16 ADC inputs are on pins 0 to 15 and the four DAC outputs on pins 16 to
//! 19, one pin each: a channel is one node, so it cannot be on every pin at once.

use super::{
    AdcLimits, Architecture, ChipDescription, ChipLimits, ClockRates, CostTable, DacLimits, PeripheralCounts, PinDescription, PinFunction, PinId, SupplyBank,
};
use crate::adc::Reference;
use crate::configuration::Hertz;

/// The supply of every pin.
const SUPPLY: SupplyBank = SupplyBank("VDD");

/// The functions of a pin with no converter behind it.
const DIGITAL: &[PinFunction] = &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain];

/// The 64 pins.
const PINS: &[PinDescription] = &[
    PinDescription { id: PinId(0), name: "GPIO0", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 0 }] },
    PinDescription { id: PinId(1), name: "GPIO1", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 1 }] },
    PinDescription { id: PinId(2), name: "GPIO2", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 2 }] },
    PinDescription { id: PinId(3), name: "GPIO3", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 3 }] },
    PinDescription { id: PinId(4), name: "GPIO4", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 4 }] },
    PinDescription { id: PinId(5), name: "GPIO5", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 5 }] },
    PinDescription { id: PinId(6), name: "GPIO6", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 6 }] },
    PinDescription { id: PinId(7), name: "GPIO7", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 7 }] },
    PinDescription { id: PinId(8), name: "GPIO8", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 8 }] },
    PinDescription { id: PinId(9), name: "GPIO9", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 9 }] },
    PinDescription { id: PinId(10), name: "GPIO10", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 10 }] },
    PinDescription { id: PinId(11), name: "GPIO11", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 11 }] },
    PinDescription { id: PinId(12), name: "GPIO12", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 12 }] },
    PinDescription { id: PinId(13), name: "GPIO13", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 13 }] },
    PinDescription { id: PinId(14), name: "GPIO14", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 14 }] },
    PinDescription { id: PinId(15), name: "GPIO15", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 15 }] },
    PinDescription { id: PinId(16), name: "GPIO16", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Dac { channel: 0 }] },
    PinDescription { id: PinId(17), name: "GPIO17", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Dac { channel: 1 }] },
    PinDescription { id: PinId(18), name: "GPIO18", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Dac { channel: 2 }] },
    PinDescription { id: PinId(19), name: "GPIO19", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Dac { channel: 3 }] },
    PinDescription { id: PinId(20), name: "GPIO20", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(21), name: "GPIO21", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(22), name: "GPIO22", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(23), name: "GPIO23", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(24), name: "GPIO24", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(25), name: "GPIO25", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(26), name: "GPIO26", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(27), name: "GPIO27", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(28), name: "GPIO28", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(29), name: "GPIO29", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(30), name: "GPIO30", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(31), name: "GPIO31", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(32), name: "GPIO32", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(33), name: "GPIO33", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(34), name: "GPIO34", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(35), name: "GPIO35", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(36), name: "GPIO36", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(37), name: "GPIO37", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(38), name: "GPIO38", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(39), name: "GPIO39", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(40), name: "GPIO40", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(41), name: "GPIO41", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(42), name: "GPIO42", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(43), name: "GPIO43", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(44), name: "GPIO44", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(45), name: "GPIO45", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(46), name: "GPIO46", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(47), name: "GPIO47", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(48), name: "GPIO48", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(49), name: "GPIO49", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(50), name: "GPIO50", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(51), name: "GPIO51", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(52), name: "GPIO52", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(53), name: "GPIO53", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(54), name: "GPIO54", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(55), name: "GPIO55", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(56), name: "GPIO56", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(57), name: "GPIO57", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(58), name: "GPIO58", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(59), name: "GPIO59", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(60), name: "GPIO60", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(61), name: "GPIO61", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(62), name: "GPIO62", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(63), name: "GPIO63", bank: SUPPLY, has_pull: true, functions: DIGITAL },
];

impl ChipDescription {
    /// The generic chip at its full width: 64 pins, 16 ADC inputs, four DAC outputs.
    pub const GENERIC: ChipDescription = ChipDescription::generic(64, 16, 4);

    /// The generic chip with the first `pads` pins, `adc_channels` ADC inputs and `dac_channels` DAC outputs, at most 64, 16
    /// and 4, each on a pin it has; anything else stops the build of a constant. The ADC has 12 bits and the DAC 8, both against the supply, and no memory
    /// limit is claimed.
    pub const fn generic(pads: u8, adc_channels: u8, dac_channels: u8) -> ChipDescription {
        assert!(pads as usize <= PINS.len(), "the generic chip has at most 64 pins");
        assert!(adc_channels <= 16, "the generic chip has at most 16 ADC inputs");
        assert!(dac_channels <= 4, "the generic chip has at most 4 DAC outputs");
        assert!(adc_channels <= pads, "ADC input k is on pin k, which the chip lacks");
        assert!(dac_channels == 0 || 16 + dac_channels <= pads, "DAC output k is on pin 16 + k, which the chip lacks");
        ChipDescription {
            name: "generic",
            package: "generic",
            architecture: Architecture::Host,
            pads,
            pins: PINS.split_at(pads as usize).0,
            clocks: ClockRates { core: Hertz::mega(100), timer: Hertz::mega(100), power_timer: Hertz::mega(100), bus: Hertz::mega(100) },
            peripherals: PeripheralCounts {
                timers: 8,
                power_timers: 4,
                power_legs: 3,
                i2c: 4,
                spi: 4,
                uart: 4,
                can: 2,
                adc_converters: 1,
                adc_channels,
                dac_channels,
            },
            adc: AdcLimits { bits: 12, maximum_rate: Hertz::mega(2), minimum_sample_time_ns: 100, conversion_time_ns: 500, reference: Reference::Supply },
            dac: DacLimits { bits: 8, reference: Reference::Supply },
            limits: ChipLimits { flash_bytes: None, ram_bytes: None, stack_bytes: None },
            costs: CostTable::UNCALIBRATED,
        }
    }
}
