//! A device of an SPI bus: the bus, a chip select and a delay.
//!
//! It is not a capability of a chip: `embedded-hal-bus` builds one from any `SpiBus` and pin, over this kit's too.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_embedded::hal::spi::{ErrorKind, ErrorType, Operation, SpiDevice};

use crate::drivers::gpio::SimulatedOutput;
use crate::drivers::spi::{SimulatedSpi, SpiWord};
use crate::simulated::SimulatedDelay;

/// A device: its select is low from the start of a transaction to its end, also when an operation fails.
pub struct SimulatedSpiDevice;

impl SimulatedSpiDevice {
    /// The device that `select` selects on `bus`, which several devices may share; the select goes high.
    pub fn new(_bus: Rc<RefCell<SimulatedSpi>>, _select: SimulatedOutput, _delay: SimulatedDelay) -> SimulatedSpiDevice {
        panic!("not built yet (mcu-toolkit T38): a device of an SPI bus")
    }

    /// The bus.
    pub fn bus(&self) -> &Rc<RefCell<SimulatedSpi>> {
        panic!("not built yet (mcu-toolkit T38): the bus of an SPI device")
    }

    /// The chip select.
    pub fn select(&mut self) -> &mut SimulatedOutput {
        panic!("not built yet (mcu-toolkit T38): the chip select of an SPI device")
    }

    /// The delay.
    pub fn delay(&mut self) -> &mut SimulatedDelay {
        panic!("not built yet (mcu-toolkit T38): the delay of an SPI device")
    }
}

impl ErrorType for SimulatedSpiDevice {
    type Error = ErrorKind;
}

impl <W: SpiWord> SpiDevice<W> for SimulatedSpiDevice {
    /// Selects, runs `operations`, flushes and deselects.
    fn transaction(&mut self, _operations: &mut [Operation<'_, W>]) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T38): a transaction of an SPI device")
    }
}
