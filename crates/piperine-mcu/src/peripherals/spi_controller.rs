//! The SPI controller: one transfer at a time, a write alone committed ahead.

use piperine_embedded::bus::SpiConfig;
use piperine_embedded::description::BusId;
use piperine_embedded::hal::spi::ErrorKind;
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, PadIndex, Peripheral, PeripheralBus};
use crate::tick::TickLength;

/// The pads of a bus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpiPads {
    /// The clock.
    pub sck: PadIndex,
    /// The data from the controller.
    pub mosi: Option<PadIndex>,
    /// The data to the controller.
    pub miso: Option<PadIndex>,
}

/// One transfer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpiTransfer {
    /// The words sent, one for each word received.
    pub words: Vec<u16>,
    /// The bits of a word, 8 or 16.
    pub bits: u8,
    /// Whether the words received matter: when not, nothing is sampled and the edges are committed ahead.
    pub receive: bool,
}

/// The controller of one bus. The chip select is not its own.
pub struct SpiController;

impl SpiController {
    /// The controller of `bus` on `pads`, its clock idle.
    pub fn new(_bus: BusId, _pads: SpiPads, _config: &SpiConfig, _resolution: TickLength) -> SpiController {
        panic!("not built yet (mcu-toolkit T37): the SPI controller")
    }

    /// Starts a transfer.
    pub fn start(&mut self, _transfer: SpiTransfer) {
        panic!("not built yet (mcu-toolkit T37): an SPI transfer")
    }

    /// Whether the bus is idle.
    pub fn is_done(&self) -> bool {
        panic!("not built yet (mcu-toolkit T37): the end of an SPI transfer")
    }

    /// Takes the words received in the last transfer; empty when they did not matter.
    pub fn take(&mut self) -> Result<Vec<u16>, ErrorKind> {
        panic!("not built yet (mcu-toolkit T37): the words of an SPI transfer")
    }

    /// Drops the transfer under way and leaves the clock idle.
    pub fn abort(&mut self) {
        panic!("not built yet (mcu-toolkit T37): the end of an SPI transfer half way")
    }

    /// The interrupt raised at the end of a transfer.
    pub fn source(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T37): the interrupt of an SPI controller")
    }
}

impl Peripheral for SpiController {
    /// Commits the edges and samples the data at the edge of the mode.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T37): the bits of an SPI transfer")
    }
}
