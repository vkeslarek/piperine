//! The ESP32 for `piperine-embedded`: its description on any host, and with the feature `chip` the chip itself over
//! `esp-hal`.
//!
//! Without `chip` the crate is constant data with no chip HAL in its graph, which the simulator reads. The chip half
//! builds for the Xtensa target alone: nothing in this workspace compiles it.
//!
//! Module map: `description` (`description::ESP32_WROOM_32E`). Behind the feature `chip`: `chip` (the type `Esp32`, a
//! `Chip`), `taken` (what of the chip has been given), `adc` and `power_pwm` (the drivers whose traits `esp-hal` does not
//! implement, on types of this crate), `interrupts` (those of the power PWM's period).
//!
//! Data path: the `ChipDescription` of `description` → a board's wiring as constants → on the chip, `Esp32`, which takes the
//! native peripheral the wiring names and gives the driver.

#![no_std]
#![deny(missing_docs)]

pub mod description;

#[cfg(feature = "chip")]
pub mod adc;
#[cfg(feature = "chip")]
pub mod chip;
#[cfg(feature = "chip")]
pub mod interrupts;
#[cfg(feature = "chip")]
pub mod power_pwm;
#[cfg(feature = "chip")]
pub mod taken;

#[cfg(feature = "chip")]
pub use chip::Esp32;
