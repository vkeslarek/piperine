//! The one-shot ADC: `esp-hal` asks for a typed pin, so a pin of the description is found once, when it is taken.

/// A channel of the first ADC.
pub struct Esp32Adc;

impl Esp32Adc {
    /// The code of one conversion.
    pub fn converted(&mut self) -> u16 {
        panic!("not built yet (mcu-toolkit T58): the ADC of the ESP32")
    }
}
