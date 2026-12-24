//! The CAN controller as `embedded-can` has it, and its frame.

use piperine_embedded::bus::{CanConfig, CanPins};
use piperine_embedded::can::{ErrorKind, Frame, Id, blocking, nb::Can};
use piperine_embedded::chip::ProvidesCan;
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::PinFunction;
use piperine_embedded::nb;

use crate::drivers::DriverHandle;
use crate::peripheral::PadIndex;
use crate::peripherals::can_controller::CanController;
use crate::simulated::{Claim, Simulated};
use crate::tick::CallKind;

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
pub struct SimulatedCan {
    /// The hold on the controller.
    handle: DriverHandle<CanController>,
}

impl SimulatedCan {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<CanController> {
        &self.handle
    }
}

impl blocking::Can for SimulatedCan {
    type Frame = CanFrame;
    type Error = ErrorKind;

    /// Sends `frame`, and waits until it is acknowledged. The first attempt that faults (no acknowledge, a bit error)
    /// gives the frame up and is the error.
    fn transmit(&mut self, frame: &CanFrame) -> Result<(), ErrorKind> {
        let frame = *frame;
        self.handle.wait(|controller| controller.is_done());
        self.handle.change(|controller| controller.start(frame));
        self.handle.wait(|controller| controller.is_done() || controller.send_fault().is_some());
        match self.handle.ask(|controller| controller.send_fault()) {
            Some(fault) => {
                self.handle.change(CanController::withdraw);
                Err(fault)
            }
            None => Ok(()),
        }
    }

    /// Waits for a frame.
    fn receive(&mut self) -> Result<CanFrame, ErrorKind> {
        self.handle.wait(CanController::has_received);
        self.handle.ask(CanController::take).unwrap_or(Err(ErrorKind::Other))
    }
}

impl Can for SimulatedCan {
    type Frame = CanFrame;
    type Error = ErrorKind;

    /// Gives `frame` to the controller; the frame it replaces comes back.
    fn transmit(&mut self, frame: &CanFrame) -> nb::Result<Option<CanFrame>, ErrorKind> {
        self.handle.clock().call(CallKind::Poll);
        if !self.handle.ask(|controller| controller.accepts(frame)) {
            return Err(nb::Error::WouldBlock);
        }
        let frame = *frame;
        Ok(self.handle.change(|controller| controller.start(frame)))
    }

    /// The oldest frame received.
    fn receive(&mut self) -> nb::Result<CanFrame, ErrorKind> {
        self.handle.clock().call(CallKind::Poll);
        match self.handle.ask(CanController::take) {
            Some(received) => received.map_err(nb::Error::Other),
            None => Err(nb::Error::WouldBlock),
        }
    }
}

impl ProvidesCan for Simulated {
    type Can = SimulatedCan;

    /// Takes the controller and the pins of `pins`.
    fn can(&mut self, pins: CanPins, config: &CanConfig) -> Result<SimulatedCan, ConfigError> {
        if config.bit_rate == 0 {
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::BitRate, asked: 0, limit: 1 });
        }
        let percent = u64::from(config.sample_point_percent);
        if !(1..=99).contains(&percent) {
            return Err(ConfigError::OutOfRange { what: ConfigQuantity::SamplePoint, asked: percent, limit: percent.clamp(1, 99) });
        }
        self.claim(Claim::Port(pins.port), "a CAN controller")?;
        self.claim(Claim::Pin(pins.tx, PinFunction::Output), "the TXD of a CAN controller")?;
        self.claim(Claim::Pin(pins.rx, PinFunction::Input), "the RXD of a CAN controller")?;
        let resolution = self.clock().timing().resolution;
        let controller = CanController::new(pins.port, PadIndex::of(pins.tx), PadIndex::of(pins.rx), config, resolution);
        let peripheral = self.clock().attach(controller);
        let handle = DriverHandle::new(self.clock(), peripheral);
        handle.change(|_| ());
        Ok(SimulatedCan { handle })
    }
}
