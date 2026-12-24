//! The chip's target: the conformance suite on an ESP32-WROOM-32E wired as `Esp32Jig::WIRED` says.
//!
//! Untested: nothing here builds it. A binary of `esp-hal` 1.3.0 also needs the application descriptor of
//! `esp-bootloader-esp-idf` to be booted by the second stage loader, which this one does not declare.

#![no_std]
#![no_main]

use piperine_embedded::conformance::Suite;
use piperine_embedded_esp32::Esp32;
use piperine_embedded_esp32::description::Esp32Jig;

/// Stops where a panic happens: the line of the check that ran last is the one to look at.
#[panic_handler]
fn panicked(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

/// Runs the suite on the wired board, its report on the serial line.
#[esp_hal::main]
fn main() -> ! {
    let chip = Esp32::take(esp_hal::init(esp_hal::Config::default()));
    Suite::run(chip, &Esp32Jig::WIRED)
}
