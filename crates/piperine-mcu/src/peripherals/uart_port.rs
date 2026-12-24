//! The serial port: its frames sent ahead, and each bit received sampled at its centre.

use piperine_embedded::bus::UartConfig;
use piperine_embedded::description::PortId;
use piperine_embedded::hal_nb::serial::ErrorKind;
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, PadIndex, Peripheral, PeripheralBus};
use crate::tick::TickLength;

/// A port: a transmitter and a receiver that work at once.
pub struct UartPort;

impl UartPort {
    /// The port `port` on the pads `tx`, at its idle level, and `rx`.
    pub fn new(_port: PortId, _tx: PadIndex, _rx: PadIndex, _config: &UartConfig, _resolution: TickLength) -> UartPort {
        panic!("not built yet (mcu-toolkit T45): the UART")
    }

    /// Sends `bytes` after those already given.
    pub fn start(&mut self, _bytes: &[u8]) {
        panic!("not built yet (mcu-toolkit T45): the bytes a UART sends")
    }

    /// Whether all the bytes given are sent, their stop bits too.
    pub fn is_done(&self) -> bool {
        panic!("not built yet (mcu-toolkit T45): the end of what a UART sends")
    }

    /// The bytes, or faults, received and not taken.
    pub fn received(&self) -> usize {
        panic!("not built yet (mcu-toolkit T45): the bytes a UART holds")
    }

    /// The bytes received and not taken, up to the first fault, without taking them.
    pub fn peek(&self) -> &[u8] {
        panic!("not built yet (mcu-toolkit T45): the bytes a UART holds")
    }

    /// Takes the oldest byte received, or the fault in its place; `None` when there is none.
    pub fn take(&mut self) -> Option<Result<u8, ErrorKind>> {
        panic!("not built yet (mcu-toolkit T45): a byte a UART received")
    }

    /// The interrupt raised at each byte or fault received.
    pub fn source(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T45): the interrupt of a byte received")
    }

    /// The interrupt raised when all is sent.
    pub fn source_of_sent(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T45): the interrupt of the end of what is sent")
    }
}

impl Peripheral for UartPort {
    /// Commits the frames up to the window, and samples the bits of the one being received.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T45): the frames of a UART")
    }
}
