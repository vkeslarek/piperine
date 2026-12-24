//! The serial port, awaited, as `embedded-io-async` 0.7 and 0.6 have it.

use piperine_embedded::asynch::ProvidesAsyncUart;
use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::chip::ProvidesUart;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::{io, io_06, io_async, io_async_06};

use crate::drivers::uart::{SimulatedUart, SimulatedUartReceiver, SimulatedUartSender};
use crate::simulated::Simulated;

impl io_async::Read for SimulatedUart {
    /// Waits for a byte, then gives those there are.
    async fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }
}

impl io_async::BufRead for SimulatedUart {
    /// Waits for a byte, then gives those there are without taking them.
    async fn fill_buf(&mut self) -> Result<&[u8], io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, _amount: usize) {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }
}

impl io_async::Write for SimulatedUart {
    /// Gives `buffer` to the port.
    async fn write(&mut self, _buffer: &[u8]) -> Result<usize, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited write of a UART")
    }

    /// Waits until every byte is sent.
    async fn flush(&mut self) -> Result<(), io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): the awaited flush of a UART")
    }
}

impl io_async::Read for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are.
    async fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }
}

impl io_async::BufRead for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are without taking them.
    async fn fill_buf(&mut self) -> Result<&[u8], io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, _amount: usize) {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }
}

impl io_async::Write for SimulatedUartSender {
    /// Gives `buffer` to the port.
    async fn write(&mut self, _buffer: &[u8]) -> Result<usize, io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited write of a UART")
    }

    /// Waits until every byte is sent.
    async fn flush(&mut self) -> Result<(), io::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): the awaited flush of a UART")
    }
}

impl io_async_06::Read for SimulatedUart {
    /// Waits for a byte, then gives those there are.
    async fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }
}

impl io_async_06::BufRead for SimulatedUart {
    /// Waits for a byte, then gives those there are without taking them.
    async fn fill_buf(&mut self) -> Result<&[u8], io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, _amount: usize) {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }
}

impl io_async_06::Write for SimulatedUart {
    /// Gives `buffer` to the port.
    async fn write(&mut self, _buffer: &[u8]) -> Result<usize, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited write of a UART")
    }

    /// Waits until every byte is sent.
    async fn flush(&mut self) -> Result<(), io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): the awaited flush of a UART")
    }
}

impl io_async_06::Read for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are.
    async fn read(&mut self, _buffer: &mut [u8]) -> Result<usize, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }
}

impl io_async_06::BufRead for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are without taking them.
    async fn fill_buf(&mut self) -> Result<&[u8], io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, _amount: usize) {
        panic!("not built yet (mcu-toolkit T52): an awaited read of a UART")
    }
}

impl io_async_06::Write for SimulatedUartSender {
    /// Gives `buffer` to the port.
    async fn write(&mut self, _buffer: &[u8]) -> Result<usize, io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): an awaited write of a UART")
    }

    /// Waits until every byte is sent.
    async fn flush(&mut self) -> Result<(), io_06::ErrorKind> {
        panic!("not built yet (mcu-toolkit T52): the awaited flush of a UART")
    }
}

impl ProvidesAsyncUart for Simulated {
    type Uart = SimulatedUart;

    /// The port of `ProvidesUart`, which can be awaited too.
    fn uart(&mut self, pins: UartPins, config: &UartConfig) -> Result<SimulatedUart, ConfigError> {
        ProvidesUart::uart(self, pins, config)
    }
}
