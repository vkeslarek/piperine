//! What of the chip has been given to a driver: each instance and each pin once.

/// The instances and the pins given so far.
#[derive(Default)]
pub struct TakenPeripherals;

impl TakenPeripherals {
    /// Nothing given yet.
    pub fn none() -> TakenPeripherals {
        panic!("not built yet (mcu-toolkit T58): what of the ESP32 is taken")
    }
}
