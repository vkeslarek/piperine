//! The CAN controller, on the two lines of a transceiver.

use piperine_embedded::bus::CanConfig;
use piperine_embedded::can::ErrorKind;
use piperine_embedded::description::PortId;
use piperine_embedded::interrupt::InterruptSource;

use crate::drivers::can::CanFrame;
use crate::peripheral::{Attention, PadIndex, Peripheral, PeripheralBus};
use crate::tick::TickLength;

/// A controller: it sends one frame at a time, again until one is acknowledged, and receives all the others.
pub struct CanController;

impl CanController {
    /// The controller `port` on the pads `tx`, recessive, and `rx`.
    pub fn new(_port: PortId, _tx: PadIndex, _rx: PadIndex, _config: &CanConfig, _resolution: TickLength) -> CanController {
        panic!("not built yet (mcu-toolkit T40): the CAN controller")
    }

    /// Sends `frame` once the bus is free. The frame it replaces, when one still waits with a lower priority, comes back.
    pub fn start(&mut self, _frame: CanFrame) -> Option<CanFrame> {
        panic!("not built yet (mcu-toolkit T40): a CAN frame sent")
    }

    /// Whether no frame waits to be sent.
    pub fn is_done(&self) -> bool {
        panic!("not built yet (mcu-toolkit T40): the end of a CAN frame")
    }

    /// Takes the oldest frame, or fault, received.
    pub fn take(&mut self) -> Option<Result<CanFrame, ErrorKind>> {
        panic!("not built yet (mcu-toolkit T40): a CAN frame received")
    }

    /// The interrupt raised at each frame or fault received.
    pub fn source(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T40): the interrupt of a CAN frame received")
    }

    /// The interrupt raised when a frame is acknowledged.
    pub fn source_of_sent(&self) -> InterruptSource {
        panic!("not built yet (mcu-toolkit T40): the interrupt of a CAN frame sent")
    }
}

impl Peripheral for CanController {
    /// Drives and samples the bus bit by bit.
    fn advance(&mut self, _bus: &mut PeripheralBus<'_>) -> Attention {
        panic!("not built yet (mcu-toolkit T40): the bits of a CAN frame")
    }
}
