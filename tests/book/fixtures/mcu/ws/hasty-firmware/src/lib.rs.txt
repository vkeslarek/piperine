use core::fmt::Write;

use piperine_embedded::bus::{I2cConfig, I2cPins};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::{Hertz, ProvidesI2c};
use sht4x::{Precision, Sht4x};

/// Prints the temperature, every 10 ms.
pub struct Thermometer;

impl Thermometer {
    /// Reads the sensor on `bus` and writes each reading to `console`.
    pub fn run<C: ProvidesI2c>(mut chip: C, bus: I2cPins, mut console: impl Write) -> ! {
        let config = I2cConfig::default().with_frequency(Hertz::kilo(400)).with_timeout_us(10);
        let bus = chip.i2c(bus, &config).expect("the I2C bus");
        let mut delay = chip.delay();
        let mut sensor = Sht4x::new(bus);
        loop {
            match sensor.measure(Precision::High, &mut delay) {
                Ok(reading) => {
                    let _ = writeln!(console, "t={}", reading.temperature_milli_celsius());
                }
                Err(_) => {
                    let _ = writeln!(console, "t=?");
                }
            }
            delay.delay_ms(10);
        }
    }
}
