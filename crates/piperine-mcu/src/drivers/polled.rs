//! The polled forms of `embedded-hal-nb` that are not beside their driver: SPI word by word.
//!
//! A polled call never waits: it costs a poll, and gives `nb::Error::WouldBlock` until the peripheral is done. The cost is
//! paid first, so what it brings is seen by the same call and a loop of polls moves in time.

use piperine_embedded::hal_nb::spi::{ErrorKind, FullDuplex};
use piperine_embedded::nb;

use crate::drivers::DriverHandle;
use crate::drivers::spi::{SimulatedSpi, SpiWord};
use crate::peripherals::spi_controller::{SpiController, SpiTransfer};
use crate::tick::CallKind;

impl DriverHandle<SpiController> {
    /// Polls the bus: `WouldBlock` while a word is on the wire.
    fn poll_idle(&self) -> nb::Result<(), ErrorKind> {
        self.clock().call(CallKind::Poll);
        if self.ask(|controller| controller.is_done()) { Ok(()) } else { Err(nb::Error::WouldBlock) }
    }
}

impl<W: SpiWord> FullDuplex<W> for SimulatedSpi {
    /// The word that came back for the last one written, given once. With none (no word was written since the last read) it
    /// is `ErrorKind::Other`: no poll would ever give one.
    fn read(&mut self) -> nb::Result<W, ErrorKind> {
        self.handle().poll_idle()?;
        let received = self.handle().ask(SpiController::take).map_err(nb::Error::Other)?;
        received.first().map(|wire| W::from_wire(*wire)).ok_or(nb::Error::Other(ErrorKind::Other))
    }

    /// Sends `word`; a word that came back and was not read is dropped.
    fn write(&mut self, word: W) -> nb::Result<(), ErrorKind> {
        self.handle().poll_idle()?;
        let transfer = SpiTransfer { words: vec![word.to_wire()], bits: W::BITS, receive: true };
        self.handle().change(|controller| controller.start(transfer));
        Ok(())
    }
}
