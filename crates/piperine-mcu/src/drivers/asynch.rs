//! The async forms of the drivers, on the handles of the blocking ones and over the same peripherals.
//!
//! A future starts its transaction at its first poll, leaves its waker with the peripheral's interrupt source
//! (`FirmwareClock::wake_on`) and ends when the peripheral is done. Dropped half way it leaves the bus released.

pub mod adc;
pub mod delay;
pub mod gpio;
pub mod i2c;
pub mod spi;
pub mod uart;
