// firmware/src/boards.rs -- a fiação, como dados. Cada linha é conferida NA COMPILAÇÃO contra a descrição.
use piperine_embedded::bus::{I2cPins, UartPins};
use piperine_embedded::power_pwm::LegPins;
use piperine_embedded::{AdcPin, PinId, TimerId};
use piperine_embedded_esp32::description::ESP32_WROOM_32E as CHIP;

pub struct Wiring {
    pub timer: TimerId,
    pub gate: LegPins,
    pub vout: AdcPin,
    pub enable: PinId,
    pub i2c: I2cPins,
    pub uart: UartPins,
}

impl Wiring {
    /// A placa da fonte com um módulo ESP32-WROOM-32E.
    pub const BENCH_SUPPLY: Wiring = Wiring {
        timer: CHIP.power_timer(0),
        gate: LegPins { high: CHIP.output_pin(18), low: CHIP.output_pin(19) },
        vout: CHIP.adc_pin(34),                       // ADC1, só entrada: serve
        enable: CHIP.output_pin(23),
        i2c: I2cPins { bus: CHIP.i2c_bus(0), sda: CHIP.open_drain_pin(21), scl: CHIP.open_drain_pin(22) },
        uart: UartPins { port: CHIP.uart_port(2), tx: CHIP.output_pin(17), rx: CHIP.input_pin(16) },
    };
}

// Se alguém trocar o enable para o GPIO34, que no ESP32 é só entrada, o build para AQUI:
//
//     enable: CHIP.output_pin(34),
//             ^^^^^^^^^^^^^^^^^^^ evaluation panicked: pin cannot carry this function
