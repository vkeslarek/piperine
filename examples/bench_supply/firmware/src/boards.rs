//! The wiring of the boards, as data: each line is held to the chip's description when the crate is built.

use piperine_embedded::bus::{I2cPins, UartPins};
use piperine_embedded::power_pwm::LegPins;
use piperine_embedded::{AdcPin, ChipDescription, PinId, TimerId};

/// The chip the board carries.
const CHIP: ChipDescription = ChipDescription::GENERIC;

/// What of the chip the supply uses, and where.
pub struct Wiring {
    /// The timer of the stage.
    pub timer: TimerId,
    /// The gate commands.
    pub gate: LegPins,
    /// The divider of the output voltage.
    pub vout: AdcPin,
    /// The enable of the gate driver.
    pub enable: PinId,
    /// The bus of the sensor.
    pub i2c: I2cPins,
    /// The port of the telemetry.
    pub uart: UartPins,
}

impl Wiring {
    /// The board of the bench supply, with the generic chip.
    pub const BENCH_SUPPLY: Wiring = Wiring {
        timer: CHIP.power_timer(0),
        gate: LegPins { high: CHIP.output_pin(18), low: CHIP.output_pin(19) },
        vout: CHIP.adc_pin(4),
        enable: CHIP.output_pin(23),
        i2c: I2cPins { bus: CHIP.i2c_bus(0), sda: CHIP.open_drain_pin(21), scl: CHIP.open_drain_pin(22) },
        uart: UartPins { port: CHIP.uart_port(2), tx: CHIP.output_pin(17), rx: CHIP.input_pin(16) },
    };
}
