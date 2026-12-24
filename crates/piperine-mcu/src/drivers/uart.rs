//! The serial port as `embedded-io` 0.7 and 0.6 and `embedded-hal-nb` have it, whole or in two halves.
//!
//! A fault of the line stays with the byte it belongs to: the read that reaches it gives it. `embedded-hal-nb` names the
//! fault (`FrameFormat`, `Parity`, `Overrun`); the `embedded-io` error of the port is `ErrorKind`, whose kind for any of
//! them is `Other`.
//!
//! What a write is given is queued: it never waits for room.

use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::chip::ProvidesUart;
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::{PeripheralKind, PinFunction};
use piperine_embedded::{hal_nb::serial, io, io_06, nb};

use crate::drivers::DriverHandle;
use crate::peripheral::PadIndex;
use crate::peripherals::uart_port::UartPort;
use crate::simulated::{Claim, Simulated};
use crate::tick::{CallKind, TickLength};

/// A serial port.
pub struct SimulatedUart {
    /// The half that receives.
    receiver: SimulatedUartReceiver,
    /// The half that sends.
    sender: SimulatedUartSender,
}

/// The half of a port that receives.
pub struct SimulatedUartReceiver {
    /// The port.
    port: DriverHandle<UartPort>,
    /// The bytes the last `fill_buf` gave and nothing has consumed.
    peeked: Vec<u8>,
}

/// The half of a port that sends.
pub struct SimulatedUartSender {
    /// The port.
    port: DriverHandle<UartPort>,
}

impl SimulatedUart {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<UartPort> {
        &self.receiver.port
    }

    /// The two halves, over the same port.
    pub fn split(self) -> (SimulatedUartReceiver, SimulatedUartSender) {
        (self.receiver, self.sender)
    }
}

impl SimulatedUartReceiver {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<UartPort> {
        &self.port
    }

    /// Waits for a byte or a fault. A fault at the head is taken and given.
    fn arrive(&mut self) -> Result<(), serial::ErrorKind> {
        self.port.clock().call(CallKind::Register);
        self.port.wait(|port| port.received() > 0);
        self.port.ask(|port| {
            if port.peek().is_empty()
                && let Some(Err(fault)) = port.take()
            {
                return Err(fault);
            }
            Ok(())
        })
    }

    /// Waits for a byte, then takes those there are, up to the first fault.
    fn receive(&mut self, buffer: &mut [u8]) -> Result<usize, serial::ErrorKind> {
        if buffer.is_empty() {
            return Ok(0);
        }
        self.arrive()?;
        Ok(self.port.ask(|port| {
            let count = buffer.len().min(port.peek().len());
            buffer[..count].copy_from_slice(&port.peek()[..count]);
            for _ in 0..count {
                port.take();
            }
            count
        }))
    }

    /// Waits for a byte, then gives those there are, without taking them.
    fn fill(&mut self) -> Result<&[u8], serial::ErrorKind> {
        self.arrive()?;
        let peeked = &mut self.peeked;
        self.port.ask(|port| {
            peeked.clear();
            peeked.extend_from_slice(port.peek());
        });
        Ok(&self.peeked)
    }

    /// Takes `amount` of the bytes `fill` gave. More than it gave is a panic of the firmware.
    fn drop_first(&mut self, amount: usize) {
        assert!(amount <= self.peeked.len(), "consume of {amount} bytes after a fill_buf of {}", self.peeked.len());
        self.port.ask(|port| {
            for _ in 0..amount {
                port.take();
            }
        });
        self.peeked.drain(..amount);
    }

    /// Whether a byte or a fault waits.
    fn waiting(&mut self) -> bool {
        self.port.clock().call(CallKind::Register);
        self.port.ask(|port| port.received() > 0)
    }

    /// The oldest byte or fault, or `WouldBlock`; one poll.
    fn poll(&mut self) -> nb::Result<u8, serial::ErrorKind> {
        self.port.clock().call(CallKind::Poll);
        match self.port.ask(UartPort::take) {
            Some(Ok(byte)) => Ok(byte),
            Some(Err(fault)) => Err(nb::Error::Other(fault)),
            None => Err(nb::Error::WouldBlock),
        }
    }
}

impl SimulatedUartSender {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<UartPort> {
        &self.port
    }

    /// Queues `bytes`; one call of `kind`.
    fn send(&mut self, bytes: &[u8], kind: CallKind) {
        self.port.clock().call(kind);
        self.port.change(|port| port.start(bytes));
    }

    /// Queues `buffer`; an empty one is no call.
    fn accept(&mut self, buffer: &[u8]) -> usize {
        if !buffer.is_empty() {
            self.send(buffer, CallKind::Register);
        }
        buffer.len()
    }

    /// Whether a write would not wait: it never does.
    fn roomy(&mut self) -> bool {
        self.port.clock().call(CallKind::Register);
        true
    }

    /// Waits until every byte is sent, its stop bits too.
    fn drain(&mut self) {
        self.port.clock().call(CallKind::Register);
        self.port.wait(UartPort::is_done);
    }

    /// Whether every byte is sent, or `WouldBlock`; one poll.
    fn poll_drained(&mut self) -> nb::Result<(), serial::ErrorKind> {
        self.port.clock().call(CallKind::Poll);
        if self.port.ask(|port| port.is_done()) { Ok(()) } else { Err(nb::Error::WouldBlock) }
    }
}

impl io::ErrorType for SimulatedUart {
    type Error = io::ErrorKind;
}

impl io::Read for SimulatedUart {
    /// Waits for a byte, then gives those there are.
    fn read(&mut self, buffer: &mut [u8]) -> Result<usize, io::ErrorKind> {
        self.receiver.receive(buffer).map_err(|_| io::ErrorKind::Other)
    }
}

impl io::BufRead for SimulatedUart {
    /// Waits for a byte, then gives those there are without taking them.
    fn fill_buf(&mut self) -> Result<&[u8], io::ErrorKind> {
        self.receiver.fill().map_err(|_| io::ErrorKind::Other)
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, amount: usize) {
        self.receiver.drop_first(amount);
    }
}

impl io::ReadReady for SimulatedUart {
    /// Whether a read would not wait.
    fn read_ready(&mut self) -> Result<bool, io::ErrorKind> {
        Ok(self.receiver.waiting())
    }
}

impl io::Write for SimulatedUart {
    /// Gives `buffer` to the port.
    fn write(&mut self, buffer: &[u8]) -> Result<usize, io::ErrorKind> {
        Ok(self.sender.accept(buffer))
    }

    /// Waits until every byte is sent.
    fn flush(&mut self) -> Result<(), io::ErrorKind> {
        self.sender.drain();
        Ok(())
    }
}

impl io::WriteReady for SimulatedUart {
    /// Whether a write would not wait.
    fn write_ready(&mut self) -> Result<bool, io::ErrorKind> {
        Ok(self.sender.roomy())
    }
}

impl io::ErrorType for SimulatedUartReceiver {
    type Error = io::ErrorKind;
}

impl io::Read for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are.
    fn read(&mut self, buffer: &mut [u8]) -> Result<usize, io::ErrorKind> {
        self.receive(buffer).map_err(|_| io::ErrorKind::Other)
    }
}

impl io::BufRead for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are without taking them.
    fn fill_buf(&mut self) -> Result<&[u8], io::ErrorKind> {
        self.fill().map_err(|_| io::ErrorKind::Other)
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, amount: usize) {
        self.drop_first(amount);
    }
}

impl io::ReadReady for SimulatedUartReceiver {
    /// Whether a read would not wait.
    fn read_ready(&mut self) -> Result<bool, io::ErrorKind> {
        Ok(self.waiting())
    }
}

impl io::ErrorType for SimulatedUartSender {
    type Error = io::ErrorKind;
}

impl io::Write for SimulatedUartSender {
    /// Gives `buffer` to the port.
    fn write(&mut self, buffer: &[u8]) -> Result<usize, io::ErrorKind> {
        Ok(self.accept(buffer))
    }

    /// Waits until every byte is sent.
    fn flush(&mut self) -> Result<(), io::ErrorKind> {
        self.drain();
        Ok(())
    }
}

impl io::WriteReady for SimulatedUartSender {
    /// Whether a write would not wait.
    fn write_ready(&mut self) -> Result<bool, io::ErrorKind> {
        Ok(self.roomy())
    }
}

impl io_06::ErrorType for SimulatedUart {
    type Error = io_06::ErrorKind;
}

impl io_06::Read for SimulatedUart {
    /// Waits for a byte, then gives those there are.
    fn read(&mut self, buffer: &mut [u8]) -> Result<usize, io_06::ErrorKind> {
        self.receiver.receive(buffer).map_err(|_| io_06::ErrorKind::Other)
    }
}

impl io_06::BufRead for SimulatedUart {
    /// Waits for a byte, then gives those there are without taking them.
    fn fill_buf(&mut self) -> Result<&[u8], io_06::ErrorKind> {
        self.receiver.fill().map_err(|_| io_06::ErrorKind::Other)
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, amount: usize) {
        self.receiver.drop_first(amount);
    }
}

impl io_06::ReadReady for SimulatedUart {
    /// Whether a read would not wait.
    fn read_ready(&mut self) -> Result<bool, io_06::ErrorKind> {
        Ok(self.receiver.waiting())
    }
}

impl io_06::Write for SimulatedUart {
    /// Gives `buffer` to the port.
    fn write(&mut self, buffer: &[u8]) -> Result<usize, io_06::ErrorKind> {
        Ok(self.sender.accept(buffer))
    }

    /// Waits until every byte is sent.
    fn flush(&mut self) -> Result<(), io_06::ErrorKind> {
        self.sender.drain();
        Ok(())
    }
}

impl io_06::WriteReady for SimulatedUart {
    /// Whether a write would not wait.
    fn write_ready(&mut self) -> Result<bool, io_06::ErrorKind> {
        Ok(self.sender.roomy())
    }
}

impl io_06::ErrorType for SimulatedUartReceiver {
    type Error = io_06::ErrorKind;
}

impl io_06::Read for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are.
    fn read(&mut self, buffer: &mut [u8]) -> Result<usize, io_06::ErrorKind> {
        self.receive(buffer).map_err(|_| io_06::ErrorKind::Other)
    }
}

impl io_06::BufRead for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are without taking them.
    fn fill_buf(&mut self) -> Result<&[u8], io_06::ErrorKind> {
        self.fill().map_err(|_| io_06::ErrorKind::Other)
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, amount: usize) {
        self.drop_first(amount);
    }
}

impl io_06::ReadReady for SimulatedUartReceiver {
    /// Whether a read would not wait.
    fn read_ready(&mut self) -> Result<bool, io_06::ErrorKind> {
        Ok(self.waiting())
    }
}

impl io_06::ErrorType for SimulatedUartSender {
    type Error = io_06::ErrorKind;
}

impl io_06::Write for SimulatedUartSender {
    /// Gives `buffer` to the port.
    fn write(&mut self, buffer: &[u8]) -> Result<usize, io_06::ErrorKind> {
        Ok(self.accept(buffer))
    }

    /// Waits until every byte is sent.
    fn flush(&mut self) -> Result<(), io_06::ErrorKind> {
        self.drain();
        Ok(())
    }
}

impl io_06::WriteReady for SimulatedUartSender {
    /// Whether a write would not wait.
    fn write_ready(&mut self) -> Result<bool, io_06::ErrorKind> {
        Ok(self.roomy())
    }
}

impl serial::ErrorType for SimulatedUart {
    type Error = serial::ErrorKind;
}

impl serial::Read for SimulatedUart {
    /// The oldest byte received.
    fn read(&mut self) -> nb::Result<u8, serial::ErrorKind> {
        self.receiver.poll()
    }
}

impl serial::Write for SimulatedUart {
    /// Gives `word` to the port.
    fn write(&mut self, word: u8) -> nb::Result<(), serial::ErrorKind> {
        self.sender.send(&[word], CallKind::Poll);
        Ok(())
    }

    /// Whether every byte is sent.
    fn flush(&mut self) -> nb::Result<(), serial::ErrorKind> {
        self.sender.poll_drained()
    }
}

impl serial::ErrorType for SimulatedUartReceiver {
    type Error = serial::ErrorKind;
}

impl serial::Read for SimulatedUartReceiver {
    /// The oldest byte received.
    fn read(&mut self) -> nb::Result<u8, serial::ErrorKind> {
        self.poll()
    }
}

impl serial::ErrorType for SimulatedUartSender {
    type Error = serial::ErrorKind;
}

impl serial::Write for SimulatedUartSender {
    /// Gives `word` to the port.
    fn write(&mut self, word: u8) -> nb::Result<(), serial::ErrorKind> {
        self.send(&[word], CallKind::Poll);
        Ok(())
    }

    /// Whether every byte is sent.
    fn flush(&mut self) -> nb::Result<(), serial::ErrorKind> {
        self.poll_drained()
    }
}

/// What a configuration asks of the port that the simulator checks.
struct UartRequest<'a>(&'a UartConfig);

impl UartRequest<'_> {
    /// The data bits are 5 to 8, the buffer holds a byte and a bit lasts two ticks of `resolution` at least.
    fn check(&self, resolution: TickLength) -> Result<(), ConfigError> {
        let UartRequest(config) = self;
        let refused = |what, asked, limit| Err(ConfigError::OutOfRange { what, asked, limit });
        if !(5..=8).contains(&config.data_bits) {
            let limit = if config.data_bits < 5 { 5 } else { 8 };
            return refused(ConfigQuantity::DataBits, u64::from(config.data_bits), limit);
        }
        if config.receive_buffer == 0 {
            return refused(ConfigQuantity::BufferLength, 0, 1);
        }
        if config.baud == 0 {
            return refused(ConfigQuantity::BitRate, 0, 1);
        }
        // the fastest rate whose bit lasts two ticks
        let fastest = (0.5 / resolution.seconds_per_tick()) as u64;
        if u64::from(config.baud) > fastest {
            return refused(ConfigQuantity::BitRate, u64::from(config.baud), fastest);
        }
        Ok(())
    }
}

impl ProvidesUart for Simulated {
    type Uart = SimulatedUart;

    /// Takes the port and the pins of `pins`.
    fn uart(&mut self, pins: UartPins, config: &UartConfig) -> Result<SimulatedUart, ConfigError> {
        if pins.port.kind() != PeripheralKind::Uart {
            return Err(ConfigError::NoSuchInstance { kind: PeripheralKind::Uart, index: pins.port.index() });
        }
        let resolution = self.clock().timing().resolution;
        UartRequest(config).check(resolution)?;
        let user = "a UART";
        self.claim(Claim::Port(pins.port), user)?;
        self.claim(Claim::Pin(pins.tx, PinFunction::Output), user)?;
        self.claim(Claim::Pin(pins.rx, PinFunction::Input), user)?;
        let peripheral = UartPort::new(pins.port, PadIndex::of(pins.tx), PadIndex::of(pins.rx), config, resolution);
        let port = DriverHandle::new(self.clock(), self.clock().attach(peripheral));
        // the transmitter takes its idle level at once
        port.change(|_| {});
        Ok(SimulatedUart { receiver: SimulatedUartReceiver { port: port.clone(), peeked: Vec::new() }, sender: SimulatedUartSender { port } })
    }
}
