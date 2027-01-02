//! A device of an SPI bus: the bus, a chip select and a delay.
//!
//! It is not a capability of a chip: `embedded-hal-bus` builds one from any `SpiBus` and pin, over this kit's too.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::OutputPin;
use piperine_embedded::hal::spi::{ErrorKind, ErrorType, Operation, SpiBus, SpiDevice};

use crate::drivers::gpio::SimulatedOutput;
use crate::drivers::spi::{SimulatedSpi, SpiWord};
use crate::simulated::SimulatedDelay;

/// A device: its select is low from the start of a transaction to its end, also when an operation fails.
pub struct SimulatedSpiDevice {
    /// The bus.
    bus: Rc<RefCell<SimulatedSpi>>,
    /// The chip select, high between transactions.
    select: SimulatedOutput,
    /// The delay of `Operation::DelayNs`.
    delay: SimulatedDelay,
}

impl SimulatedSpiDevice {
    /// The device that `select` selects on `bus`, which several devices may share; the select goes high.
    pub fn new(bus: Rc<RefCell<SimulatedSpi>>, mut select: SimulatedOutput, delay: SimulatedDelay) -> SimulatedSpiDevice {
        if let Err(refused) = select.set_high() {
            panic!("the chip select of an SPI device cannot go high: {refused:?}");
        }
        SimulatedSpiDevice { bus, select, delay }
    }

    /// The bus.
    pub fn bus(&self) -> &Rc<RefCell<SimulatedSpi>> {
        &self.bus
    }

    /// The chip select.
    pub fn select(&mut self) -> &mut SimulatedOutput {
        &mut self.select
    }

    /// The delay.
    pub fn delay(&mut self) -> &mut SimulatedDelay {
        &mut self.delay
    }

    /// Runs `operations` in order on the bus, stopping at the first that fails.
    fn run<W: SpiWord>(bus: &mut SimulatedSpi, delay: &mut SimulatedDelay, operations: &mut [Operation<'_, W>]) -> Result<(), ErrorKind> {
        for operation in operations {
            match operation {
                Operation::Read(words) => bus.read(words)?,
                Operation::Write(words) => SpiBus::<W>::write(bus, words)?,
                Operation::Transfer(read, write) => bus.transfer(read, write)?,
                Operation::TransferInPlace(words) => bus.transfer_in_place(words)?,
                Operation::DelayNs(nanoseconds) => {
                    SpiBus::<W>::flush(bus)?;
                    delay.delay_ns(*nanoseconds);
                }
            }
        }
        Ok(())
    }
}

impl ErrorType for SimulatedSpiDevice {
    type Error = ErrorKind;
}

impl<W: SpiWord> SpiDevice<W> for SimulatedSpiDevice {
    /// Selects, runs `operations`, flushes and deselects. The first failure is the result; the flush and the deselect
    /// happen whatever failed. A bus another device holds (a transaction from inside a transaction) is `Other`.
    fn transaction(&mut self, operations: &mut [Operation<'_, W>]) -> Result<(), ErrorKind> {
        let mut bus = self.bus.try_borrow_mut().map_err(|_| ErrorKind::Other)?;
        self.select.set_low().map_err(|_| ErrorKind::ChipSelectFault)?;
        let run = SimulatedSpiDevice::run(&mut bus, &mut self.delay, operations);
        let flushed = SpiBus::<W>::flush(&mut *bus);
        let released = self.select.set_high().map_err(|_| ErrorKind::ChipSelectFault);
        run.and(flushed).and(released)
    }
}
