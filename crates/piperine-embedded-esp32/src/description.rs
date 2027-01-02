//! The ESP32-WROOM-32E module as constant data.
//!
//! Sources, both public documents of Espressif: the *ESP32-WROOM-32E & ESP32-WROOM-32UE Datasheet*, version 2.1 (the
//! module), and the *ESP32 Series Datasheet*, version 5.3 (the chip on it). Each number below names its table or section
//! there; a number marked **provisional** is in neither document and was not measured. No electrical number is here: the
//! MSL package (`std::mcu::esp32`) holds those.
//!
//! Module pins: module datasheet, table 3. Pins 34 to 39 are inputs alone and have no pull resistor (chip datasheet,
//! section 2.3.1): their `has_pull` is false, and a pull asked of them is refused on the chip and in the simulator.
//! ADC channels: table 3 (`ADC1_CH0` on GPIO36, `CH3` on 39, `CH4` to `CH7` on 32 to 35); DAC: table 3
//! (`DAC_1` on GPIO25, `DAC_2` on GPIO26). The second ADC is left out: it is shared with the radio.
//!
//! Costs are provisional: nothing was timed on the chip.

use piperine_embedded::adc::Reference;
use piperine_embedded::bus::{I2cPins, UartPins};
use piperine_embedded::conformance::{I2cJumpers, Jig, PwmJumpers};
use piperine_embedded::power_pwm::LegPins;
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
    PinDescription { id: PinId(0), name: "GPIO0", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(1), name: "GPIO1", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(2), name: "GPIO2", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(3), name: "GPIO3", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(4), name: "GPIO4", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(5), name: "GPIO5", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(12), name: "GPIO12", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(13), name: "GPIO13", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(14), name: "GPIO14", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(15), name: "GPIO15", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(16), name: "GPIO16", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(17), name: "GPIO17", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(18), name: "GPIO18", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(19), name: "GPIO19", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(21), name: "GPIO21", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(22), name: "GPIO22", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(23), name: "GPIO23", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(25), name: "GPIO25", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Dac { channel: 0 }] },
    PinDescription { id: PinId(26), name: "GPIO26", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Dac { channel: 1 }] },
    PinDescription { id: PinId(27), name: "GPIO27", bank: SUPPLY, has_pull: true, functions: DIGITAL },
    PinDescription { id: PinId(32), name: "GPIO32", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 4 }] },
    PinDescription { id: PinId(33), name: "GPIO33", bank: SUPPLY, has_pull: true, functions: &[PinFunction::Input, PinFunction::Output, PinFunction::OpenDrain, PinFunction::Adc { converter: 0, channel: 5 }] },
    PinDescription { id: PinId(34), name: "GPIO34", bank: SUPPLY, has_pull: false, functions: &[PinFunction::Input, PinFunction::Adc { converter: 0, channel: 6 }] },
    PinDescription { id: PinId(35), name: "GPIO35", bank: SUPPLY, has_pull: false, functions: &[PinFunction::Input, PinFunction::Adc { converter: 0, channel: 7 }] },
    PinDescription { id: PinId(36), name: "GPIO36", bank: SUPPLY, has_pull: false, functions: &[PinFunction::Input, PinFunction::Adc { converter: 0, channel: 0 }] },
    PinDescription { id: PinId(39), name: "GPIO39", bank: SUPPLY, has_pull: false, functions: &[PinFunction::Input, PinFunction::Adc { converter: 0, channel: 3 }] },
];

/// The module ESP32-WROOM-32E: 40 pad numbers, the first ADC alone, two DAC outputs.
pub const ESP32_WROOM_32E: ChipDescription = ChipDescription {
    name: "ESP32-WROOM-32E",
    package: "module-38",
    architecture: Architecture::Xtensa,
    pads: 40,
    pins: PINS,
    clocks: ClockRates {
        // Module datasheet, section 1.1: up to 240 MHz.
        core: Hertz::mega(240),
        // Provisional: the 80 MHz of the APB bus is in the technical reference manual, not in a datasheet.
        timer: Hertz::mega(80),
        // Provisional: the clock of the MCPWM is in the technical reference manual, not in a datasheet.
        power_timer: Hertz::mega(160),
        // Provisional, as `timer`.
        bus: Hertz::mega(80),
    },
    peripherals: PeripheralCounts {
        // Chip datasheet, section 4.4.1: four general-purpose timers.
        timers: 4,
        // Chip datasheet, section 4.8.9: two MCPWM units (PWM0, PWM1). Each has three timers and three operators; this
        // crate drives one operator per unit, so it describes one power timer per unit.
        power_timers: 2,
        power_legs: 1,
        // Chip datasheet, section 4.8.4.
        i2c: 2,
        // Chip datasheet, section 4.8.2: four controllers, of which SPI2 and SPI3 are free for a firmware.
        spi: 2,
        // Chip datasheet, section 4.8.3.
        uart: 3,
        // Chip datasheet, table 4-6: one TWAI controller.
        can: 1,
        // Chip datasheet, section 4.9.1: two ADCs, the first alone here.
        adc_converters: 1,
        // Module datasheet, table 3: channels 0 to 7 of ADC1, of which 1 and 2 are on no pin of the module.
        adc_channels: 8,
        // Chip datasheet, section 4.9.2.
        dac_channels: 2,
    },
    adc: AdcLimits {
        // Module datasheet, section 5.3.1.
        bits: 12,
        // Module datasheet, table 10: 2 Msps with the digital controller, 200 ksps with the RTC controller.
        maximum_rate: Hertz::mega(2),
        // Provisional: neither datasheet gives a shortest sample time or a conversion time.
        minimum_sample_time_ns: 0,
        conversion_time_ns: 500,
        // Module datasheet, section 5.3.1 and table 11: the ADC measures against its own reference.
        reference: Reference::Internal,
    },
    // Chip datasheet, section 4.9.2: two 8-bit channels referenced to the supply.
    dac: DacLimits { bits: 8, reference: Reference::Supply },
    limits: ChipLimits {
        // Module datasheet, table 1: the smallest variant, ESP32-WROOM-32E-N4, has 4 MB of flash.
        flash_bytes: Some(4 * 1024 * 1024),
        // Module datasheet, section 1.1: 520 KB of SRAM in all; what a program may use of it is less, and is set by the
        // linker script, not by a datasheet.
        ram_bytes: Some(520 * 1024),
        // In neither datasheet.
        stack_bytes: None,
    },
    costs: CostTable::UNCALIBRATED,
};

/// The jumpers of the conformance suite on this module, the same on a bench and in the simulator's board.
pub struct Esp32Jig;

impl Esp32Jig {
    /// The serial port 0 to the host (GPIO1 sends, GPIO3 receives); GPIO18 to GPIO35; pulls on GPIO27 (up) and GPIO26
    /// (down) with nothing wired; GPIO25 open-drain with nothing wired; GPIO23 to GPIO34 (the ADC); the PWM on GPIO16 and
    /// GPIO17, read on GPIO32 and GPIO33; the serial port 2 looped (GPIO13 to GPIO14); I2C 0 on GPIO21 and GPIO22 with
    /// pull-ups, a device at 0x44 and none at 0x13.
    pub const WIRED: Jig = Jig::with_console(UartPins { port: CHIP.uart_port(0), tx: CHIP.output_pin(1), rx: CHIP.input_pin(3) })
        .with_gpio_loop(CHIP.output_pin(18), CHIP.input_pin(35))
        .with_pulls(CHIP.input_pin(27), CHIP.input_pin(26))
        .with_open_drain(CHIP.open_drain_pin(25))
        .with_adc_loop(CHIP.output_pin(23), CHIP.adc_pin(34))
        .with_pwm(PwmJumpers {
            timer: CHIP.power_timer(0),
            legs: LegPins { high: CHIP.output_pin(16), low: CHIP.output_pin(17) },
            sense_high: CHIP.input_pin(32),
            sense_low: CHIP.input_pin(33),
        })
        .with_uart_loop(UartPins { port: CHIP.uart_port(2), tx: CHIP.output_pin(13), rx: CHIP.input_pin(14) })
        .with_i2c(I2cJumpers {
            pins: I2cPins { bus: CHIP.i2c_bus(0), sda: CHIP.open_drain_pin(21), scl: CHIP.open_drain_pin(22) },
            target: 0x44,
            absent: 0x13,
        });
}

/// The description, for the constants of the jig.
const CHIP: ChipDescription = ESP32_WROOM_32E;
