//! A meter: it prints the code of one input.
#![no_std]
#![forbid(unsafe_code)]

use core::fmt::Write;

use piperine_embedded::adc::{AdcConfig, OneShot};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::{AdcPin, ProvidesAdc};

/// Prints the code of one input, every millisecond.
pub struct Meter;

impl Meter {
    /// Reads `input` on `chip` and writes each code to `console`.
    pub fn run<C: ProvidesAdc>(mut chip: C, input: AdcPin, mut console: impl Write) -> ! {
        let mut sense = chip.adc(input, &AdcConfig::default()).expect("the pin is an ADC input");
        let mut delay = chip.delay();
        loop {
            let code = sense.read().expect("a conversion");
            let _ = writeln!(console, "code={code}");
            delay.delay_ms(1);
        }
    }
}
