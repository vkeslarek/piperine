//! The hardware functions of the simulated chip, one `Peripheral` each. A driver of `drivers` starts what its peripheral
//! does, waits for it, and takes what came.
//!
//! Every peripheral with a transaction has the same four calls: `start`, `is_done`, `take` and `source`. A blocking driver
//! waits with `FirmwareClock::block_until` on `is_done`, a polled one asks `is_done`, an async one gives its waker to
//! `FirmwareClock::wake_on` for `source`.

pub mod adc_sequencer;
pub mod can_controller;
pub mod countdown;
pub mod edge_detector;
pub mod i2c_controller;
pub mod i2c_target_port;
pub mod input_capture;
pub mod pwm_timer;
pub mod quadrature_decoder;
pub mod spi_controller;
pub mod spi_target_port;
pub mod uart_port;
pub mod watchdog;
