//! The UART, bit by bit, and the serial traits.

use std::fmt::Write as _;

use piperine_embedded::bus::{Parity, UartConfig, UartPins};
use piperine_embedded::chip::ProvidesUart;
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::{hal_nb::serial, io, io_06, nb};
use piperine_mcu::drivers::uart::SimulatedUart;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::peripheral::{Attention, DriveCode, PadIndex, Peripheral, PeripheralBus};
use piperine_mcu::serial::Console;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::tick::Tick;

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

/// A peripheral that drives pad 0 at the instants of a script: the far end of a line tied to it.
struct ScriptedLine(Vec<(u64, bool)>);

impl ScriptedLine {
    /// The ticks of a bit at 1 Mbaud.
    const BIT: u64 = 1_000;

    /// Attaches the line of `script`, its instants in order.
    fn attach(chip: &Simulated, script: Vec<(u64, bool)>) {
        chip.clock().attach(ScriptedLine(script));
        chip.clock().touch();
    }

    /// The levels `bits` from `start` on, each for a bit.
    fn frame(start: u64, bits: &[bool]) -> impl Iterator<Item = (u64, bool)> {
        (0..).zip(bits.to_vec()).map(move |(place, level)| (start + place * ScriptedLine::BIT, level))
    }
}

impl Peripheral for ScriptedLine {
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        while let Some((at, level)) = self.0.first().copied() {
            if Tick(at) > bus.now() {
                return Attention::at(Tick(at));
            }
            bus.drive(PadIndex::of(PinId(0)), if level { DriveCode::High } else { DriveCode::Low }, bus.now());
            self.0.remove(0);
        }
        Attention::IDLE
    }
}

/// What the firmwares of the bit-level tests share.
struct SerialReader;

impl SerialReader {
    /// The port 0 that sends on pad `tx` and receives on pad 1.
    fn port(chip: &mut Simulated, tx: u8, config: &UartConfig) -> SimulatedUart {
        let pins = UartPins { port: CHIP.uart_port(0), tx: CHIP.output_pin(tx), rx: CHIP.input_pin(1) };
        chip.uart(pins, config).expect("a port")
    }

    /// Waits for the next `count` bytes or faults and prints each as the next read gives it.
    fn print(uart: &mut SimulatedUart, console: &mut Console, count: usize) {
        for _ in 0..count {
            uart.handle().wait(|port| port.received() > 0);
            let read = serial::Read::read(uart);
            writeln!(console, "{read:?}").expect("a line cannot fail");
        }
    }

    /// Does nothing more.
    fn idle(mut chip: Simulated) -> ! {
        loop {
            chip.delay_ms(10);
        }
    }

    /// The bench of the firmware `F`, its pads `0..count` tied each to the one `offset` above, run to `end`; and its lines.
    fn run<F: SimulatedFirmware>(count: u32, offset: u32, end: u64) -> (Bench, Vec<String>) {
        let mut bench = Bench::with(vec![Core::of::<F>("top.mcu", &[]).expect("the core creates").tied(count, offset)]);
        bench.start(true).expect("the transient starts");
        bench.run_until(end).expect("the firmware runs");
        let lines = bench.lines("top.mcu").into_iter().map(|(_, text)| text).collect();
        (bench, lines)
    }
}

/// Receives one byte whose bits are right only around their centres.
struct CentredByte;

impl CentredByte {
    /// The frame of 0xA3 from tick 2000 at 1000 ticks a bit. Each bit has its level from 50 ticks before its centre to 50 after,
    /// and the opposite of the bit that follows in between; the start bit is low from its edge on, as an edge asks.
    fn script() -> Vec<(u64, bool)> {
        let bits = [false, true, true, false, false, false, true, false, true, true];
        let mut script = vec![(0, true), (2_000, false)];
        for (place, level) in (1..).zip(&bits[1..]) {
            let centre = 2_000 + place * 1_000 + 500;
            script.extend([(centre - 950, !level), (centre - 50, *level)]);
        }
        script
    }
}

impl SimulatedFirmware for CentredByte {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        ScriptedLine::attach(&chip, CentredByte::script());
        let mut uart = SerialReader::port(&mut chip, 2, &UartConfig::default().with_baud(1_000_000));
        SerialReader::print(&mut uart, &mut chip.console(), 1);
        SerialReader::idle(chip)
    }
}

/// Sends four bytes back to back to itself at `BAUD`, with the parity `PARITY` (0 none, 1 even, 2 odd).
struct LoopedBytes<const BAUD: u32, const PARITY: u8>;

impl<const BAUD: u32, const PARITY: u8> SimulatedFirmware for LoopedBytes<BAUD, PARITY> {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let parity = [Parity::None, Parity::Even, Parity::Odd][usize::from(PARITY)];
        let mut uart = SerialReader::port(&mut chip, 0, &UartConfig::default().with_baud(BAUD).with_parity(parity));
        chip.delay_us(5);
        io::Write::write(&mut uart, &[0x00, 0xFF, 0x55, 0xA3]).expect("a write cannot fail");
        SerialReader::print(&mut uart, &mut chip.console(), 4);
        SerialReader::idle(chip)
    }
}

#[test]
fn a_byte_is_sampled_at_the_centre_of_its_bits() {
    // a sample more than 50 ticks off a centre reads the opposite of the bit
    assert_eq!(SerialReader::run::<CentredByte>(1, 1, 100_000).1, ["Ok(163)"]);

    let sent = ["Ok(0)", "Ok(255)", "Ok(85)", "Ok(163)"];
    let (bench, lines) = SerialReader::run::<LoopedBytes<1_000_000, 0>>(1, 1, 200_000);
    assert_eq!(lines, sent);
    // the frames of 10 bits follow each other: 0x00 is low for 9 bits; 0xFF, 0x55 and 0xA3 (1100 0101, the low bit first)
    // start at the ticks 10000, 20000 and 30000 after it, each the end of the stop bit before
    let drives = bench.drive("top.mcu", 0);
    let origin = drives.iter().find(|(_, code)| *code == 0).expect("a start bit").0;
    let falls_and_rises: Vec<(u64, u8)> = drives.iter().filter(|(at, _)| *at >= origin).map(|(at, code)| ((at - origin) / 1_000, *code)).collect();
    assert!(drives.iter().all(|(at, _)| *at < origin || (at - origin) % 1_000 == 0), "every edge is on a bit: {drives:?}");
    let expected =
        [(0, 0), (9, 1), (10, 0), (11, 1), (20, 0), (21, 1), (22, 0), (23, 1), (24, 0), (25, 1), (26, 0), (27, 1), (28, 0), (29, 1), (30, 0), (31, 1), (33, 0), (36, 1), (37, 0), (38, 1)];
    assert_eq!(falls_and_rises, expected);

    // the same bytes with each parity, and at 3 Mbaud, whose bit is 333.33 ticks
    assert_eq!(SerialReader::run::<LoopedBytes<1_000_000, 1>>(1, 1, 200_000).1, sent);
    assert_eq!(SerialReader::run::<LoopedBytes<1_000_000, 2>>(1, 1, 200_000).1, sent);
    assert_eq!(SerialReader::run::<LoopedBytes<3_000_000, 1>>(1, 1, 200_000).1, sent);
}

/// Receives frames with faults, then sleeps while more come than its buffer of two holds.
struct FaultyFrames;

impl FaultyFrames {
    /// The frame at place `place`, 12000 ticks apart from 2000 on: 0x41 + `place` with an even parity bit, changed when
    /// `is_parity_wrong`, and the stop bit `stop`; the line is high for a bit after it.
    fn frame(place: u64, is_parity_wrong: bool, stop: bool) -> Vec<(u64, bool)> {
        let byte = 0x41 + place as u8;
        let mut bits = vec![false];
        bits.extend((0..8).map(|bit| byte >> bit & 1 == 1));
        bits.extend([(byte.count_ones() % 2 == 1) != is_parity_wrong, stop, true]);
        ScriptedLine::frame(2_000 + place * 12_000, &bits).collect()
    }
}

impl SimulatedFirmware for FaultyFrames {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut script = vec![(0, true)];
        for (place, is_parity_wrong, stop) in [(0, false, true), (1, true, true), (2, false, false), (3, false, true)] {
            script.extend(FaultyFrames::frame(place, is_parity_wrong, stop));
        }
        for place in [4, 5, 6, 7, 8, 10] {
            script.extend(FaultyFrames::frame(place, false, true));
        }
        ScriptedLine::attach(&chip, script);
        let config = UartConfig::default().with_baud(1_000_000).with_parity(Parity::Even).with_receive_buffer(2);
        let mut uart = SerialReader::port(&mut chip, 2, &config);
        let mut console = chip.console();
        SerialReader::print(&mut uart, &mut console, 4);
        chip.delay_us(70);
        SerialReader::print(&mut uart, &mut console, 4);
        SerialReader::idle(chip)
    }
}

#[test]
fn each_fault_of_a_frame_is_the_error_of_the_next_read() {
    // the frames are 0x41 (65) to 0x44: the second with a wrong parity, the third with a low stop bit. The fourth ends at 48500;
    // the firmware sleeps to 118500, over the five frames that end by 110000: two fit, and one overrun stands for the other
    // three. The frame at 122000 is 0x4B (75)
    let (_, lines) = SerialReader::run::<FaultyFrames>(1, 1, 200_000);
    assert_eq!(lines, ["Ok(65)", "Err(Other(Parity))", "Err(Other(FrameFormat))", "Ok(68)", "Ok(69)", "Ok(70)", "Err(Other(Overrun))", "Ok(75)"]);
}

/// Opens a port nobody speaks to.
struct IdleListener;

impl SimulatedFirmware for IdleListener {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let _uart = SerialReader::port(&mut chip, 0, &UartConfig::default());
        SerialReader::idle(chip)
    }
}

#[test]
fn an_idle_line_schedules_no_wake() {
    // the port is made within the first microsecond, and the firmware sleeps to 10 ms: until then nothing runs it
    let (bench, _) = SerialReader::run::<IdleListener>(1, 1, 9_000_000);
    let wakes = bench.wakes("top.mcu");
    assert!(!wakes.is_empty(), "the firmware asks for the end of its sleep");
    assert!(wakes.iter().all(|(made, _)| *made < 1_000), "no wake is asked on the idle line: {wakes:?}");
    assert!(bench.firings("top.mcu").iter().all(|(at, ..)| *at < 1_000), "the core does not run: {:?}", bench.firings("top.mcu"));
}

/// Sends at 1 Mbaud from port 0 to port 1, which listens at 800 kbaud.
struct MismatchedPorts;

impl SimulatedFirmware for MismatchedPorts {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let config = UartConfig::default().with_baud(1_000_000);
        let mut sender = SerialReader::port(&mut chip, 0, &config);
        let pins = UartPins { port: CHIP.uart_port(1), tx: CHIP.output_pin(2), rx: CHIP.input_pin(4) };
        let mut listener = chip.uart(pins, &config.with_baud(800_000)).expect("a second port");
        let mut console = chip.console();
        chip.delay_us(5);
        io::Write::write(&mut sender, &[0x00, 0x00]).expect("a write cannot fail");
        SerialReader::print(&mut listener, &mut console, 1);
        chip.delay_us(50);
        io::Write::write(&mut sender, &[0xFF]).expect("a write cannot fail");
        SerialReader::print(&mut listener, &mut console, 1);
        SerialReader::idle(chip)
    }
}

#[test]
fn ends_of_two_baud_rates_report_their_frames() {
    // the listener's bit is 1250 ticks, and its stop bit is sampled 9.5 bits = 11875 ticks after the edge: the second 0x00, whose
    // frame lasts from 10000 to 20000, holds the line low there. The line is high from 19000, so no other frame starts. The
    // 0xFF is low for its first 1000 ticks alone, over the listener's start centre at 625: it reads right
    assert_eq!(SerialReader::run::<MismatchedPorts>(4, 4, 300_000).1, ["Err(Other(FrameFormat))", "Ok(255)"]);
}
