//! The serial port as `embedded-io` 0.7 and 0.6 and `embedded-hal-nb` have it, whole or in two halves.
//!
//! A fault of the line stays with the byte it belongs to: the read that reaches it gives it.

use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::chip::ProvidesUart;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::{hal_nb::serial, io, io_06, nb};

use crate::drivers::DriverHandle;
use crate::peripherals::uart_port::UartPort;
use crate::simulated::Simulated;

/// A serial port.
pub struct SimulatedUart;

/// The half of a port that receives.
pub struct SimulatedUartReceiver;

/// The half of a port that sends.
pub struct SimulatedUartSender;

impl SimulatedUart {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<UartPort> {
        panic!("not built yet (mcu-toolkit T46): the port of a UART")
    }

    /// The two halves, over the same port.
    pub fn split(self) -> (SimulatedUartReceiver, SimulatedUartSender) {
        panic!("not built yet (mcu-toolkit T46): the halves of a UART")
    }
}

impl SimulatedUartReceiver {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<UartPort> {
        panic!("not built yet (mcu-toolkit T46): the port of a UART")
    }
}

impl SimulatedUartSender {
    /// The hold on the peripheral, for the other forms of the driver and for a firmware of the simulator alone.
    pub fn handle(&self) -> &DriverHandle<UartPort> {
        panic!("not built yet (mcu-toolkit T46): the port of a UART")
    }
}

impl io::ErrorType for SimulatedUart {
    type Error = io::ErrorKind;
}

impl io::Read for SimulatedUart {
    /// Waits for a byte, then gives those there are.
    fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }
}

impl io::BufRead for SimulatedUart {
    /// Waits for a byte, then gives those there are without taking them.
    fn fill_buf(&mut self) -> Result<&[u8], io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, _amount: usize) {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }
}

impl io::ReadReady for SimulatedUart {
    /// Whether a read would not wait.
    fn read_ready(&mut self) -> Result<bool, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the bytes a UART holds")
    }
}

impl io::Write for SimulatedUart {
    /// Gives `buffer` to the port.
    fn write(&mut self, _buffer: &[u8]) -> Result<usize, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a write of a UART")
    }

    /// Waits until every byte is sent.
    fn flush(&mut self) -> Result<(), io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the flush of a UART")
    }
}

impl io::WriteReady for SimulatedUart {
    /// Whether a write would not wait.
    fn write_ready(&mut self) -> Result<bool, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the room of a UART")
    }
}

impl io::ErrorType for SimulatedUartReceiver {
    type Error = io::ErrorKind;
}

impl io::Read for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are.
    fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }
}

impl io::BufRead for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are without taking them.
    fn fill_buf(&mut self) -> Result<&[u8], io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, _amount: usize) {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }
}

impl io::ReadReady for SimulatedUartReceiver {
    /// Whether a read would not wait.
    fn read_ready(&mut self) -> Result<bool, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the bytes a UART holds")
    }
}

impl io::ErrorType for SimulatedUartSender {
    type Error = io::ErrorKind;
}

impl io::Write for SimulatedUartSender {
    /// Gives `buffer` to the port.
    fn write(&mut self, _buffer: &[u8]) -> Result<usize, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a write of a UART")
    }

    /// Waits until every byte is sent.
    fn flush(&mut self) -> Result<(), io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the flush of a UART")
    }
}

impl io::WriteReady for SimulatedUartSender {
    /// Whether a write would not wait.
    fn write_ready(&mut self) -> Result<bool, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the room of a UART")
    }
}

impl io_06::ErrorType for SimulatedUart {
    type Error = io_06::ErrorKind;
}

impl io_06::Read for SimulatedUart {
    /// Waits for a byte, then gives those there are.
    fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }
}

impl io_06::BufRead for SimulatedUart {
    /// Waits for a byte, then gives those there are without taking them.
    fn fill_buf(&mut self) -> Result<&[u8], io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, _amount: usize) {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }
}

impl io_06::ReadReady for SimulatedUart {
    /// Whether a read would not wait.
    fn read_ready(&mut self) -> Result<bool, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the bytes a UART holds")
    }
}

impl io_06::Write for SimulatedUart {
    /// Gives `buffer` to the port.
    fn write(&mut self, _buffer: &[u8]) -> Result<usize, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a write of a UART")
    }

    /// Waits until every byte is sent.
    fn flush(&mut self) -> Result<(), io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the flush of a UART")
    }
}

impl io_06::WriteReady for SimulatedUart {
    /// Whether a write would not wait.
    fn write_ready(&mut self) -> Result<bool, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the room of a UART")
    }
}

impl io_06::ErrorType for SimulatedUartReceiver {
    type Error = io_06::ErrorKind;
}

impl io_06::Read for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are.
    fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }
}

impl io_06::BufRead for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are without taking them.
    fn fill_buf(&mut self) -> Result<&[u8], io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, _amount: usize) {
        panic!("not built yet (mcu-toolkit T46): a read of a UART")
    }
}

impl io_06::ReadReady for SimulatedUartReceiver {
    /// Whether a read would not wait.
    fn read_ready(&mut self) -> Result<bool, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the bytes a UART holds")
    }
}

impl io_06::ErrorType for SimulatedUartSender {
    type Error = io_06::ErrorKind;
}

impl io_06::Write for SimulatedUartSender {
    /// Gives `buffer` to the port.
    fn write(&mut self, _buffer: &[u8]) -> Result<usize, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a write of a UART")
    }

    /// Waits until every byte is sent.
    fn flush(&mut self) -> Result<(), io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the flush of a UART")
    }
}

impl io_06::WriteReady for SimulatedUartSender {
    /// Whether a write would not wait.
    fn write_ready(&mut self) -> Result<bool, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): the room of a UART")
    }
}

impl serial::ErrorType for SimulatedUart {
    type Error = serial::ErrorKind;
}

impl serial::Read for SimulatedUart {
    /// The oldest byte received.
    fn read(&mut self) -> nb::Result<u8, serial::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a polled read of a UART")
    }
}

impl serial::Write for SimulatedUart {
    /// Gives `word` to the port.
    fn write(&mut self, _word: u8) -> nb::Result<(), serial::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a polled write of a UART")
    }

    /// Whether every byte is sent.
    fn flush(&mut self) -> nb::Result<(), serial::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a polled flush of a UART")
    }
}

impl serial::ErrorType for SimulatedUartReceiver {
    type Error = serial::ErrorKind;
}

impl serial::Read for SimulatedUartReceiver {
    /// The oldest byte received.
    fn read(&mut self) -> nb::Result<u8, serial::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a polled read of a UART")
    }
}

impl serial::ErrorType for SimulatedUartSender {
    type Error = serial::ErrorKind;
}

impl serial::Write for SimulatedUartSender {
    /// Gives `word` to the port.
    fn write(&mut self, _word: u8) -> nb::Result<(), serial::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a polled write of a UART")
    }

    /// Whether every byte is sent.
    fn flush(&mut self) -> nb::Result<(), serial::ErrorKind> {
        panic!("not built yet (mcu-toolkit T46): a polled flush of a UART")
    }
}

impl ProvidesUart for Simulated {
    type Uart = SimulatedUart;

    /// Takes the port and the pins of `pins`.
    fn uart(&mut self, _pins: UartPins, _config: &UartConfig) -> Result<SimulatedUart, ConfigError> {
        panic!("not built yet (mcu-toolkit T46): a UART")
    }
}
