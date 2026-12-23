// esp32/src/main.rs: o bring-up no chip. O que muda é só de onde vêm os pinos.
// As chamadas do esp-hal abaixo são as da 1.3.0 (o módulo do ADC pede a feature `unstable`); confira
// na versão que você usar. O adaptador do ADC é o único código "de cola".
#![no_std]
#![no_main]

use esp_hal::analog::adc::{Adc, AdcConfig, AdcPin, Attenuation};
use fonte_app::{BuckLoop, Telemetry};
use piperine_mcu::analog::AnalogInput;

/// `AnalogInput` sobre o ADC do esp-hal.
struct EspAnalog<'d, Pin> {
    adc: Adc<'d, esp_hal::peripherals::ADC1<'d>, esp_hal::Blocking>,
    pin: AdcPin<Pin, esp_hal::peripherals::ADC1<'d>>,
}

impl<Pin: esp_hal::analog::adc::AdcChannel> AnalogInput for EspAnalog<'_, Pin> {
    type Error = esp_hal::analog::adc::Error;

    fn read(&mut self) -> Result<u16, Self::Error> {
        nb::block!(self.adc.read_oneshot(&mut self.pin))
    }

    fn max_code(&self) -> u16 {
        4095
    }
}

#[esp_hal::main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());
    // ... monta `pwm` (LEDC ou MCPWM), `enable`, `i2c`, `uart` e `delay` com o esp-hal: todos já
    //     implementam embedded-hal 1.0 e embedded-io ...
    let mut config = AdcConfig::new();
    let pin = config.enable_pin(peripherals.GPIO34, Attenuation::_11dB);
    let sense = EspAnalog { adc: Adc::new(peripherals.ADC1, config).expect("o ADC1 está livre"), pin };

    let mut control = BuckLoop::new(pwm, sense, enable, 2482);       // a MESMA linha do simulador
    let mut telemetry = Telemetry::new(i2c, delay, uart);            // a MESMA linha do simulador
    // ... o mesmo laço ...
}
