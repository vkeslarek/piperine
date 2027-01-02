//! The chip's target: the bench supply on an ESP32-WROOM-32E.

#![no_std]
#![no_main]

use bench_supply_firmware::Supply;
use bench_supply_firmware::boards::Wiring;
use piperine_embedded_esp32::Esp32;

#[esp_hal::main]
fn main() -> ! {
    let chip = Esp32::take(esp_hal::init(esp_hal::Config::default()));
    Supply::run(chip, &Wiring::BENCH_SUPPLY)
}
