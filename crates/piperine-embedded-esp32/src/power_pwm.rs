//! The power PWM over the MCPWM. It has no break input: the fault detection of the unit is not implemented by `esp-hal`.

/// A timer of the MCPWM with one leg.
pub struct Esp32PowerPwm;

impl Esp32PowerPwm {
    /// The counts of a period.
    pub fn counts(&self) -> u32 {
        panic!("not built yet (mcu-toolkit T58): the power PWM of the ESP32")
    }
}
