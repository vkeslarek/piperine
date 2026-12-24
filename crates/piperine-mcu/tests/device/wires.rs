//! The UART, bit by bit, and the serial traits.

use std::fmt::Write as _;

use piperine_embedded::bus::{UartConfig, UartPins};
use piperine_embedded::chip::ProvidesUart;
use piperine_embedded::description::ChipDescription;
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::{hal_nb::serial, io, io_06, nb};
use piperine_mcu::drivers::uart::SimulatedUart;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::simulated::Simulated;

use crate::bench::{Bench, CHIP, Core};

/// The serial traits, each through one generic function, so that the handle is used by its trait alone. Each sends two
/// bytes and receives them on the line it is looped to, and says what it saw.
struct SerialTraits;

impl SerialTraits {
    /// `embedded-io` 0.7: `ReadReady`, `WriteReady`, `Write` and `Read`.
    fn io<U: io::Read + io::Write + io::ReadReady + io::WriteReady>(uart: &mut U) -> String {
        let before = (uart.read_ready().expect("a port"), uart.write_ready().expect("a port"));
        uart.write_all(b"ab").expect("a port");
        uart.flush().expect("a port");
        let after = uart.read_ready().expect("a port");
        let mut got = [0; 4];
        let count = uart.read(&mut got).expect("two bytes");
        format!("io07 before={before:?} after={after} got={:?}", &got[..count])
    }

    /// `embedded-io` 0.7's `BufRead`.
    fn buffered<U: io::BufRead + io::Write>(uart: &mut U) -> String {
        uart.write_all(b"cd").expect("a port");
        uart.flush().expect("a port");
        let first = uart.fill_buf().expect("two bytes").to_vec();
        uart.consume(1);
        let rest = uart.fill_buf().expect("one byte").to_vec();
        uart.consume(1);
        format!("buf07 got={first:?} rest={rest:?}")
    }

    /// `embedded-io` 0.6: the same traits of the other line.
    fn io_06<U: io_06::Read + io_06::Write + io_06::ReadReady + io_06::WriteReady>(uart: &mut U) -> String {
        let before = (uart.read_ready().expect("a port"), uart.write_ready().expect("a port"));
        uart.write_all(b"ef").expect("a port");
        uart.flush().expect("a port");
        let after = uart.read_ready().expect("a port");
        let mut got = [0; 4];
        let count = uart.read(&mut got).expect("two bytes");
        format!("io06 before={before:?} after={after} got={:?}", &got[..count])
    }

    /// `embedded-io` 0.6's `BufRead`.
    fn buffered_06<U: io_06::BufRead + io_06::Write>(uart: &mut U) -> String {
        uart.write_all(b"gh").expect("a port");
        uart.flush().expect("a port");
        let first = uart.fill_buf().expect("two bytes").to_vec();
        uart.consume(2);
        format!("buf06 got={first:?}")
    }

    /// `embedded-hal-nb`: `serial::Write` and `serial::Read`, polled until they stop asking to wait.
    fn polled<S: serial::Write, R: serial::Read>(sender: &mut S, receiver: &mut R) -> String {
        let empty = matches!(receiver.read(), Err(nb::Error::WouldBlock));
        while sender.write(b'i').is_err() {}
        let sending = matches!(sender.flush(), Err(nb::Error::WouldBlock));
        while matches!(sender.flush(), Err(nb::Error::WouldBlock)) {}
        let got = loop {
            match receiver.read() {
                Ok(byte) => break byte,
                Err(nb::Error::WouldBlock) => {}
                Err(nb::Error::Other(fault)) => panic!("a clean frame, not {fault:?}"),
            }
        };
        format!("nb empty={empty} sending={sending} got={got}")
    }
}

/// A firmware whose port's TX is looped to its RX, that speaks every serial trait.
struct SerialSpeaker;

impl SimulatedFirmware for SerialSpeaker {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let pins = UartPins { port: CHIP.uart_port(0), tx: CHIP.output_pin(0), rx: CHIP.input_pin(1) };
        let mut uart: SimulatedUart = chip.uart(pins, &UartConfig::default().with_baud(1_000_000)).expect("a port");
        let mut console = chip.console();
        // the line has to be idle for a frame before the first start bit
        chip.delay_us(20);
        let lines = [SerialTraits::io(&mut uart), SerialTraits::buffered(&mut uart), SerialTraits::io_06(&mut uart), SerialTraits::buffered_06(&mut uart)];
        for line in lines {
            writeln!(console, "{line}").expect("a line cannot fail");
        }
        let (mut receiver, mut sender) = uart.split();
        let line = SerialTraits::polled(&mut sender, &mut receiver);
        writeln!(console, "{line}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn the_uart_speaks_every_serial_trait() {
    let core = Core::of::<SerialSpeaker>("top.mcu", &[]).expect("the core creates").tied(1, 1);
    let mut bench = Bench::with(vec![core]);
    bench.start(true).expect("the transient starts");
    bench.run_until(1_000_000).expect("the port sends and receives");
    let lines: Vec<String> = bench.lines("top.mcu").into_iter().map(|(_, text)| text).collect();
    // a byte is what was sent (`a` is 97); nothing waits before a byte is sent, both wait once the flush returns, since a
    // stop bit is sampled half a bit before it ends; a write never waits for room
    assert_eq!(
        lines,
        [
            "io07 before=(false, true) after=true got=[97, 98]",
            "buf07 got=[99, 100] rest=[100]",
            "io06 before=(false, true) after=true got=[101, 102]",
            "buf06 got=[103, 104]",
            "nb empty=true sending=true got=105",
        ]
    );
}
