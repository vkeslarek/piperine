//! What of the chip has been given to a driver: each instance and each pin once. A singleton of `esp-hal` is taken here by
//! `steal`, after this record has refused a second claim of it.

use esp_hal::gpio::AnyPin;
use piperine_embedded::ConfigError;
use piperine_embedded::description::{PeripheralKind, PinId};

/// The instances and the pins given so far.
#[derive(Default)]
pub struct TakenPeripherals {
    /// A bit per pin number.
    pins: u64,
    /// A bit per instance, one word per kind that has instances here: I2C, UART, power timer, ADC converter.
    instances: [u8; 4],
}

impl TakenPeripherals {
    /// Nothing given yet.
    pub fn none() -> TakenPeripherals {
        TakenPeripherals::default()
    }

    /// Takes every pin of `pins`, or none of them when one of them was taken before or is named twice. The pins are those
    /// of the description, which the caller has checked.
    pub fn pins<const COUNT: usize>(&mut self, pins: [PinId; COUNT]) -> Result<[AnyPin<'static>; COUNT], ConfigError> {
        let mut taken = self.pins;
        for pin in pins {
            let bit = 1_u64 << pin.0;
            if taken & bit != 0 {
                return Err(ConfigError::AlreadyTaken { kind: PeripheralKind::Pin, index: pin.0 });
            }
            taken |= bit;
        }
        self.pins = taken;
        // SAFETY: each number is a pin of the module's description, and the bits above let each be given once.
        Ok(pins.map(|pin| unsafe { AnyPin::steal(pin.0) }))
    }

    /// Takes one pin.
    pub fn pin(&mut self, pin: PinId) -> Result<AnyPin<'static>, ConfigError> {
        let [pin] = self.pins([pin])?;
        Ok(pin)
    }

    /// Takes the instance `index` of `kind`.
    pub fn instance(&mut self, kind: PeripheralKind, index: u8) -> Result<(), ConfigError> {
        let word = match kind {
            PeripheralKind::I2c => 0,
            PeripheralKind::Uart => 1,
            PeripheralKind::PowerTimer => 2,
            PeripheralKind::AdcConverter => 3,
            _ => return Err(ConfigError::NoSuchInstance { kind, index }),
        };
        let bit = 1_u8 << index;
        if self.instances[word] & bit != 0 {
            return Err(ConfigError::AlreadyTaken { kind, index });
        }
        self.instances[word] |= bit;
        Ok(())
    }
}
