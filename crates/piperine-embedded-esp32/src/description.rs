//! The ESP32-WROOM-32E module as constant data.
//!
//! The numbers are provisional: the shape and the pins of the module are here so that a board's wiring builds, and no
//! number has been held to the datasheet yet. Nothing is claimed of its memory, and its costs are not calibrated.

use piperine_embedded::adc::Reference;
use piperine_embedded::configuration::Hertz;
use piperine_embedded::description::{
    AdcLimits, Architecture, ChipDescription, ChipLimits, ClockRates, CostTable, DacLimits, PeripheralCounts, PinDescription, PinFunction, PinId, SupplyBank,
};

/// The supply of every pin.
const SUPPLY: SupplyBank = SupplyBank("3V3");

/// The functions of a pin with no converter behind it.
const DIGITAL: &[PinFunction] = &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain];

/// The pins the module brings out. Pins 34 to 39 are inputs alone, with no pull.
const PINS: &[PinDescription] = &[
    PinDescription { id: PinId(0), name: "GPIO0", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(1), name: "GPIO1", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(2), name: "GPIO2", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(3), name: "GPIO3", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(4), name: "GPIO4", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(5), name: "GPIO5", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(12), name: "GPIO12", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(13), name: "GPIO13", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(14), name: "GPIO14", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(15), name: "GPIO15", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(16), name: "GPIO16", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(17), name: "GPIO17", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(18), name: "GPIO18", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(19), name: "GPIO19", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(21), name: "GPIO21", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(22), name: "GPIO22", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(23), name: "GPIO23", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(25), name: "GPIO25", bank: SUPPLY, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Dac { channel: 0 }] },
    PinDescription { id: PinId(26), name: "GPIO26", bank: SUPPLY, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Dac { channel: 1 }] },
    PinDescription { id: PinId(27), name: "GPIO27", bank: SUPPLY, functions: DIGITAL },
    PinDescription { id: PinId(32), name: "GPIO32", bank: SUPPLY, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 4 }] },
    PinDescription { id: PinId(33), name: "GPIO33", bank: SUPPLY, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 5 }] },
    PinDescription { id: PinId(34), name: "GPIO34", bank: SUPPLY, functions: &[PinFunction::Input, PinFunction::Adc { converter: 0, channel: 6 }] },
    PinDescription { id: PinId(35), name: "GPIO35", bank: SUPPLY, functions: &[PinFunction::Input, PinFunction::Adc { converter: 0, channel: 7 }] },
    PinDescription { id: PinId(36), name: "GPIO36", bank: SUPPLY, functions: &[PinFunction::Input, PinFunction::Adc { converter: 0, channel: 0 }] },
    PinDescription { id: PinId(39), name: "GPIO39", bank: SUPPLY, functions: &[PinFunction::Input, PinFunction::Adc { converter: 0, channel: 3 }] },
];

/// The module ESP32-WROOM-32E: 40 pad numbers, the first ADC alone (the second serves the radio too), two DAC outputs.
pub const ESP32_WROOM_32E: ChipDescription = ChipDescription {
    name: "ESP32-WROOM-32E",
    package: "module-38",
    architecture: Architecture::Xtensa,
    pads: 40,
    pins: PINS,
    clocks: ClockRates { core: Hertz::mega(240), timer: Hertz::mega(80), power_timer: Hertz::mega(160), bus: Hertz::mega(80) },
    peripherals: PeripheralCounts {
        timers: 4,
        power_timers: 6,
        power_legs: 1,
        i2c: 2,
        spi: 2,
        uart: 3,
        can: 1,
        adc_converters: 1,
        adc_channels: 8,
        dac_channels: 2,
    },
    adc: AdcLimits { bits: 12, maximum_rate: Hertz::mega(2), minimum_sample_time_ns: 0, conversion_time_ns: 500, reference: Reference::Internal },
    dac: DacLimits { bits: 8, reference: Reference::Supply },
    limits: ChipLimits { flash_bytes: None, ram_bytes: None, stack_bytes: None },
    costs: CostTable::UNCALIBRATED,
};
