//! Toggles one pin every millisecond.

#![no_std]
#![forbid(unsafe_code)]

use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::StatefulOutputPin;
use piperine_embedded::{Level, PinId, ProvidesGpio};

/// The blinking firmware.
pub struct Blink;

impl Blink {
    /// Blinks `led` on `chip`, for ever.
    pub fn run<C: ProvidesGpio>(mut chip: C, led: PinId) -> ! {
        let mut led = chip.output(led, Level::Low).expect("the pin is an output");
        let mut delay = chip.delay();
        loop {
            led.toggle().expect("a toggle cannot fail");
            delay.delay_ms(1);
        }
    }
}
