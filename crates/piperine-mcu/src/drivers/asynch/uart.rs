//! The serial port, awaited, as `embedded-io-async` 0.7 and 0.6 have it. Once a byte is there, the read is the blocking one,
//! which then waits for nothing: the bytes and the faults are the same.

use piperine_embedded::asynch::ProvidesAsyncUart;
use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::chip::ProvidesUart;
use piperine_embedded::configuration_error::ConfigError;
use piperine_embedded::{io, io_06, io_async, io_async_06};

use crate::drivers::DriverHandle;
use crate::drivers::uart::{SimulatedUart, SimulatedUartReceiver, SimulatedUartSender};
use crate::peripherals::uart_port::UartPort;
use crate::simulated::Simulated;
use crate::tick::CallKind;

impl DriverHandle<UartPort> {
    /// Waits, as a task, until a byte or a fault is received; false when the run ended first.
    async fn arrival(&self) -> bool {
        self.end_of_work(self.ask(|port| port.source()), |port: &UartPort| port.received() > 0).await
    }

    /// Gives `bytes` to the port, which sends them after those it has: it takes them all at once.
    fn queue(&self, bytes: &[u8]) -> usize {
        self.change(|port| port.start(bytes));
        self.clock().call(CallKind::Register);
        bytes.len()
    }

    /// Waits, as a task, until every byte given is sent; false when the run ended first.
    async fn drained(&self) -> bool {
        self.end_of_work(self.ask(|port| port.source_of_sent()), UartPort::is_done).await
    }
}

impl io_async::Read for SimulatedUart {
    /// Waits for a byte, then gives those there are.
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, io::ErrorKind> {
        if buffer.is_empty() {
            return Ok(0);
        }
        if !self.handle().arrival().await {
            return Err(io::ErrorKind::Other);
        }
        io::Read::read(self, buffer)
    }
}

impl io_async::BufRead for SimulatedUart {
    /// Waits for a byte, then gives those there are without taking them.
    async fn fill_buf(&mut self) -> Result<&[u8], io::ErrorKind> {
        if !self.handle().arrival().await {
            return Err(io::ErrorKind::Other);
        }
        io::BufRead::fill_buf(self)
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, amount: usize) {
        io::BufRead::consume(self, amount);
    }
}

impl io_async::Write for SimulatedUart {
    /// Gives `buffer` to the port.
    async fn write(&mut self, buffer: &[u8]) -> Result<usize, io::ErrorKind> {
        Ok(self.handle().queue(buffer))
    }

    /// Waits until every byte is sent.
    async fn flush(&mut self) -> Result<(), io::ErrorKind> {
        if self.handle().drained().await { Ok(()) } else { Err(io::ErrorKind::Other) }
    }
}

impl io_async::Read for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are.
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, io::ErrorKind> {
        if buffer.is_empty() {
            return Ok(0);
        }
        if !self.handle().arrival().await {
            return Err(io::ErrorKind::Other);
        }
        io::Read::read(self, buffer)
    }
}

impl io_async::BufRead for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are without taking them.
    async fn fill_buf(&mut self) -> Result<&[u8], io::ErrorKind> {
        if !self.handle().arrival().await {
            return Err(io::ErrorKind::Other);
        }
        io::BufRead::fill_buf(self)
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, amount: usize) {
        io::BufRead::consume(self, amount);
    }
}

impl io_async::Write for SimulatedUartSender {
    /// Gives `buffer` to the port.
    async fn write(&mut self, buffer: &[u8]) -> Result<usize, io::ErrorKind> {
        Ok(self.handle().queue(buffer))
    }

    /// Waits until every byte is sent.
    async fn flush(&mut self) -> Result<(), io::ErrorKind> {
        if self.handle().drained().await { Ok(()) } else { Err(io::ErrorKind::Other) }
    }
}

impl io_async_06::Read for SimulatedUart {
    /// Waits for a byte, then gives those there are.
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, io_06::ErrorKind> {
        if buffer.is_empty() {
            return Ok(0);
        }
        if !self.handle().arrival().await {
            return Err(io_06::ErrorKind::Other);
        }
        io_06::Read::read(self, buffer)
    }
}

impl io_async_06::BufRead for SimulatedUart {
    /// Waits for a byte, then gives those there are without taking them.
    async fn fill_buf(&mut self) -> Result<&[u8], io_06::ErrorKind> {
        if !self.handle().arrival().await {
            return Err(io_06::ErrorKind::Other);
        }
        io_06::BufRead::fill_buf(self)
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, amount: usize) {
        io_06::BufRead::consume(self, amount);
    }
}

impl io_async_06::Write for SimulatedUart {
    /// Gives `buffer` to the port.
    async fn write(&mut self, buffer: &[u8]) -> Result<usize, io_06::ErrorKind> {
        Ok(self.handle().queue(buffer))
    }

    /// Waits until every byte is sent.
    async fn flush(&mut self) -> Result<(), io_06::ErrorKind> {
        if self.handle().drained().await { Ok(()) } else { Err(io_06::ErrorKind::Other) }
    }
}

impl io_async_06::Read for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are.
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, io_06::ErrorKind> {
        if buffer.is_empty() {
            return Ok(0);
        }
        if !self.handle().arrival().await {
            return Err(io_06::ErrorKind::Other);
        }
        io_06::Read::read(self, buffer)
    }
}

impl io_async_06::BufRead for SimulatedUartReceiver {
    /// Waits for a byte, then gives those there are without taking them.
    async fn fill_buf(&mut self) -> Result<&[u8], io_06::ErrorKind> {
        if !self.handle().arrival().await {
            return Err(io_06::ErrorKind::Other);
        }
        io_06::BufRead::fill_buf(self)
    }

    /// Takes `amount` bytes.
    fn consume(&mut self, amount: usize) {
        io_06::BufRead::consume(self, amount);
    }
}

impl io_async_06::Write for SimulatedUartSender {
    /// Gives `buffer` to the port.
    async fn write(&mut self, buffer: &[u8]) -> Result<usize, io_06::ErrorKind> {
        Ok(self.handle().queue(buffer))
    }

    /// Waits until every byte is sent.
    async fn flush(&mut self) -> Result<(), io_06::ErrorKind> {
        if self.handle().drained().await { Ok(()) } else { Err(io_06::ErrorKind::Other) }
    }
}

impl ProvidesAsyncUart for Simulated {
    type Uart = SimulatedUart;

    /// The port of `ProvidesUart`, which can be awaited too.
    fn uart(&mut self, pins: UartPins, config: &UartConfig) -> Result<SimulatedUart, ConfigError> {
        ProvidesUart::uart(self, pins, config)
    }
}
