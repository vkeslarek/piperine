//! The drivers of the simulated chip: one file for each capability of `piperine-embedded`, with the handle a firmware holds
//! and the capability's `impl` for `Simulated`.
//!
//! A driver claims its pins and its instance, checks the configuration, and holds its peripheral by a `DriverHandle`. The
//! blocking, the polled (`polled`) and the async (`asynch`) forms are on the same handle, over the same peripheral.

use std::cell::RefCell;
use std::rc::Rc;

use crate::clock::FirmwareClock;
use crate::peripheral::{PadMask, Peripheral};

pub mod adc;
pub mod asynch;
pub mod calendar;
pub mod can;
pub mod capture;
pub mod dac;
pub mod encoder;
pub mod gpio;
pub mod i2c;
pub mod polled;
pub mod power_pwm;
pub mod pwm;
pub mod random;
pub mod serial_fault;
pub mod spi;
pub mod spi_device;
pub mod timer;
pub mod uart;
pub mod watchdog;

/// A driver's hold on its peripheral, which other drivers may share.
pub struct DriverHandle<P> {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
    /// The peripheral.
    peripheral: Rc<RefCell<P>>,
}

impl<P> Clone for DriverHandle<P> {
    /// Another hold on the same peripheral.
    fn clone(&self) -> DriverHandle<P> {
        DriverHandle { clock: Rc::clone(&self.clock), peripheral: Rc::clone(&self.peripheral) }
    }
}

impl<P: Peripheral> DriverHandle<P> {
    /// The hold on `peripheral`, attached to `clock`.
    pub fn new(clock: &Rc<FirmwareClock>, peripheral: Rc<RefCell<P>>) -> DriverHandle<P> {
        DriverHandle { clock: Rc::clone(clock), peripheral }
    }

    /// The firmware's clock.
    pub fn clock(&self) -> &Rc<FirmwareClock> {
        &self.clock
    }

    /// Asks the peripheral something that changes no output and no instant: `is_done`, `take`.
    pub fn ask<R>(&self, act: impl FnOnce(&mut P) -> R) -> R {
        act(&mut self.peripheral.borrow_mut())
    }

    /// Changes the peripheral, then runs it at the firmware time: `start`, `set_duty`. A firmware ahead of a watched pad
    /// meets the solver first.
    pub fn change<R>(&self, act: impl FnOnce(&mut P) -> R) -> R {
        self.clock.see_crossings();
        let result = self.ask(act);
        self.clock.touch();
        result
    }

    /// Blocks until `done` holds of the peripheral.
    pub fn wait(&self, mut done: impl FnMut(&P) -> bool) {
        self.clock.block_until(None, PadMask::NONE, &mut |_| done(&self.peripheral.borrow()));
    }
}
