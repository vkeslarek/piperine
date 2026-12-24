//! The one-shot ADC: `esp-hal` asks for a typed pin, so a pin of the description is found once, when it is taken. One
//! input per chip: the driver of `esp-hal` owns the whole converter.

use esp_hal::Blocking;
use esp_hal::analog::adc::{Adc, AdcConfig, AdcPin, Attenuation, Error};
use esp_hal::peripherals::{ADC1, GPIO32, GPIO33, GPIO34, GPIO35, GPIO36, GPIO39};
use piperine_embedded::adc::OneShot;
use piperine_embedded::description::{PinFunction, PinId};
use piperine_embedded::{ConfigError, nb};

/// The attenuation of every input: the widest range (module datasheet, table 11: 150 mV to 2450 mV effective).
const ATTENUATION: Attenuation = Attenuation::_11dB;

/// The pin of an input, by its type.
enum Esp32AdcInput {
    /// `ADC1_CH4`.
    Gpio32(AdcPin<GPIO32<'static>, ADC1<'static>>),
    /// `ADC1_CH5`.
    Gpio33(AdcPin<GPIO33<'static>, ADC1<'static>>),
    /// `ADC1_CH6`.
    Gpio34(AdcPin<GPIO34<'static>, ADC1<'static>>),
    /// `ADC1_CH7`.
    Gpio35(AdcPin<GPIO35<'static>, ADC1<'static>>),
    /// `ADC1_CH0`.
    Gpio36(AdcPin<GPIO36<'static>, ADC1<'static>>),
    /// `ADC1_CH3`.
    Gpio39(AdcPin<GPIO39<'static>, ADC1<'static>>),
}

/// A channel of the first ADC.
pub struct Esp32Adc {
    /// The converter.
    converter: Adc<'static, ADC1<'static>, Blocking>,
    /// The pin it converts.
    input: Esp32AdcInput,
}

impl Esp32Adc {
    /// The first converter on `pin`, which the caller has taken along with the converter. A pin with no channel of it is
    /// refused.
    pub(crate) fn new(pin: PinId) -> Result<Esp32Adc, ConfigError> {
        let mut config = AdcConfig::new();
        // SAFETY (every `steal` here): the caller has recorded the pin and the converter as taken.
        let input = match pin.0 {
            32 => Esp32AdcInput::Gpio32(config.enable_pin(unsafe { GPIO32::steal() }, ATTENUATION)),
            33 => Esp32AdcInput::Gpio33(config.enable_pin(unsafe { GPIO33::steal() }, ATTENUATION)),
            34 => Esp32AdcInput::Gpio34(config.enable_pin(unsafe { GPIO34::steal() }, ATTENUATION)),
            35 => Esp32AdcInput::Gpio35(config.enable_pin(unsafe { GPIO35::steal() }, ATTENUATION)),
            36 => Esp32AdcInput::Gpio36(config.enable_pin(unsafe { GPIO36::steal() }, ATTENUATION)),
            39 => Esp32AdcInput::Gpio39(config.enable_pin(unsafe { GPIO39::steal() }, ATTENUATION)),
            _ => return Err(ConfigError::PinCannot { pin, function: PinFunction::Adc { converter: 0, channel: 0 } }),
        };
        // SAFETY: as above.
        let converter = Adc::new(unsafe { ADC1::steal() }, config).map_err(|_| ConfigError::Native(crate::chip::NATIVE_ADC))?;
        Ok(Esp32Adc { converter, input })
    }

    /// One poll of the conversion under way, starting it when none is.
    fn poll(&mut self) -> nb::Result<u16, Error> {
        match &mut self.input {
            Esp32AdcInput::Gpio32(pin) => self.converter.read_oneshot(pin),
            Esp32AdcInput::Gpio33(pin) => self.converter.read_oneshot(pin),
            Esp32AdcInput::Gpio34(pin) => self.converter.read_oneshot(pin),
            Esp32AdcInput::Gpio35(pin) => self.converter.read_oneshot(pin),
            Esp32AdcInput::Gpio36(pin) => self.converter.read_oneshot(pin),
            Esp32AdcInput::Gpio39(pin) => self.converter.read_oneshot(pin),
        }
    }
}

impl OneShot for Esp32Adc {
    type Error = Error;

    fn read(&mut self) -> Result<u16, Error> {
        loop {
            match self.poll() {
                Ok(code) => return Ok(code),
                Err(nb::Error::WouldBlock) => {}
                Err(nb::Error::Other(error)) => return Err(error),
            }
        }
    }

    fn max_code(&self) -> u16 {
        4095
    }
}
