//! The polled forms of `embedded-hal-nb` that are not beside their driver: SPI word by word.
//!
//! A polled call never waits: it costs a poll, and gives `nb::Error::WouldBlock` until the peripheral is done.

use piperine_embedded::hal_nb::spi::{ErrorKind, FullDuplex};
use piperine_embedded::nb;

use crate::drivers::spi::{SimulatedSpi, SpiWord};

impl <W: SpiWord> FullDuplex<W> for SimulatedSpi {
    /// The word that came back for the last one written.
    fn read(&mut self) -> nb::Result<W, ErrorKind> {
        panic!("not built yet (mcu-toolkit T53): a polled read of an SPI bus")
    }

    /// Sends `word`.
    fn write(&mut self, _word: W) -> nb::Result<(), ErrorKind> {
        panic!("not built yet (mcu-toolkit T53): a polled write of an SPI bus")
    }
}
