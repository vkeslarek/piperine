//! The ESP32 as a `Chip`: a type of this crate, so that it can have the capabilities of `piperine-embedded`.

use esp_hal::peripherals::Peripherals;

/// The chip.
pub struct Esp32;

impl Esp32 {
    /// The chip over the peripherals `esp_hal::init` gives.
    pub fn take(_peripherals: Peripherals) -> Esp32 {
        panic!("not built yet (mcu-toolkit T58): the ESP32 as a chip")
    }
}
