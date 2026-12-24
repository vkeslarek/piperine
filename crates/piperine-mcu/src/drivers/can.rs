//! The CAN controller as `embedded-can` has it, and its frame.

use piperine_embedded::bus::{CanConfig, CanPins};
use piperine_embedded::can::{ErrorKind, Frame, Id, blocking, nb::Can};
use piperine_embedded::chip::ProvidesCan;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::nb;

use crate::drivers::DriverHandle;
use crate::peripherals::can_controller::CanController;
use crate::simulated::Simulated;

/// A frame of CAN 2.0: an identifier of either length, and at most eight bytes or a request for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CanFrame {
    /// The identifier.
    id: Id,
    /// Whether it asks for the data.
    remote: bool,
    /// The data length code.
    length: usize,
    /// The data, 0 past the length.
    data: [u8; 8],
}

impl Frame for CanFrame {
    /// A data frame; `None` when `data` is over eight bytes.
    fn new(id: impl Into<Id>, data: &[u8]) -> Option<CanFrame> {
        let mut bytes = [0; 8];
        bytes.get_mut(..data.len())?.copy_from_slice(data);
        Some(CanFrame { id: id.into(), remote: false, length: data.len(), data: bytes })
    }

    /// A remote frame that asks for `dlc` bytes; `None` over eight.
    fn new_remote(id: impl Into<Id>, dlc: usize) -> Option<CanFrame> {
        (dlc <= 8).then(|| CanFrame { id: id.into(), remote: true, length: dlc, data: [0; 8] })
    }

    /// Whether the identifier has 29 bits.
    fn is_extended(&self) -> bool {
        matches!(self.id, Id::Extended(_))
    }

    /// Whether the frame asks for data.
    fn is_remote_frame(&self) -> bool {
        self.remote
    }

    /// The identifier.
    fn id(&self) -> Id {
        self.id
    }

    /// The data length code.
    fn dlc(&self) -> usize {
        self.length
    }

    /// The data; a remote frame has none.
    fn data(&self) -> &[u8] {
        if self.remote { &[] } else { self.data.get(..self.length).unwrap_or_default() }
    }
}

/// A controller on the two lines of a transceiver.
pub struct SimulatedCan;

impl SimulatedCan {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<CanController> {
        panic!("not built yet (mcu-toolkit T40): the CAN controller")
    }
}

impl blocking::Can for SimulatedCan {
    type Frame = CanFrame;
    type Error = ErrorKind;

    /// Sends `frame`, and waits until it is acknowledged.
    fn transmit(&mut self, _frame: &CanFrame) -> Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T40): a CAN frame sent")
    }

    /// Waits for a frame.
    fn receive(&mut self) -> Result<CanFrame, ErrorKind> {
        panic!("not built yet (mcu-toolkit T40): a CAN frame received")
    }
}

impl Can for SimulatedCan {
    type Frame = CanFrame;
    type Error = ErrorKind;

    /// Gives `frame` to the controller; the frame it replaces comes back.
    fn transmit(&mut self, _frame: &CanFrame) -> nb::Result<Option<CanFrame>, ErrorKind> {
        panic!("not built yet (mcu-toolkit T40): a CAN frame sent")
    }

    /// The oldest frame received.
    fn receive(&mut self) -> nb::Result<CanFrame, ErrorKind> {
        panic!("not built yet (mcu-toolkit T40): a CAN frame received")
    }
}

impl ProvidesCan for Simulated {
    type Can = SimulatedCan;

    /// Takes the controller and the pins of `pins`.
    fn can(&mut self, _pins: CanPins, _config: &CanConfig) -> Result<SimulatedCan, ConfigError> {
        panic!("not built yet (mcu-toolkit T40): a CAN controller")
    }
}
