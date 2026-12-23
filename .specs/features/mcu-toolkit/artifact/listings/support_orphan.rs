// embedded-piperine-esp32/src/adc.rs

// (1) O que NÃO compila: o trait é do embedded-piperine, o tipo é do esp-hal, e este crate não é dono
//     de nenhum dos dois.
//
//     impl embedded_piperine::adc::OneShot for esp_hal::analog::adc::Adc<'_, ADC1<'_>, Blocking> { ... }
//     error[E0117]: only traits defined in the current crate can be implemented for types defined
//                   outside of the crate

// (2) O que compila: um tipo DESTE crate, que guarda o valor do esp-hal. Trait de fora, tipo local.
use embedded_piperine::adc::OneShot;
use esp_hal::Blocking;
use esp_hal::analog::adc::{Adc, AdcPin};
use esp_hal::peripherals::{ADC1, GPIO32, GPIO33, GPIO34, GPIO35};

/// Um canal do ADC1 do ESP32.
pub struct Esp32Adc<'d> {
    adc: Adc<'d, ADC1<'d>, Blocking>,
    input: Esp32AdcInput<'d>,
}

/// O esp-hal quer o pino com tipo (`AdcChannel` existe para cada `GPIOn` concreto, não para um pino
/// genérico); o `PinId` vira o pino tipado nesta tabela, uma vez.
enum Esp32AdcInput<'d> {
    Gpio32(AdcPin<GPIO32<'d>, ADC1<'d>>),
    Gpio33(AdcPin<GPIO33<'d>, ADC1<'d>>),
    Gpio34(AdcPin<GPIO34<'d>, ADC1<'d>>),
    Gpio35(AdcPin<GPIO35<'d>, ADC1<'d>>),
    // ... GPIO36 a GPIO39
}

impl OneShot for Esp32Adc<'_> {
    type Error = esp_hal::analog::adc::Error;

    fn read(&mut self) -> Result<u16, Self::Error> {
        match &mut self.input {
            Esp32AdcInput::Gpio32(pin) => nb::block!(self.adc.read_oneshot(pin)),
            Esp32AdcInput::Gpio33(pin) => nb::block!(self.adc.read_oneshot(pin)),
            Esp32AdcInput::Gpio34(pin) => nb::block!(self.adc.read_oneshot(pin)),
            Esp32AdcInput::Gpio35(pin) => nb::block!(self.adc.read_oneshot(pin)),
        }
    }

    fn max_code(&self) -> u16 {
        4095
    }
}
