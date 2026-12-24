//! The checks of the buses: a serial loopback and an I2C target on the jig.

use embedded_hal::i2c::{Error as _, ErrorKind, I2c};
use embedded_io::{Read, ReadReady, Write};

use crate::bus::{I2cConfig, UartConfig, UartPins};
use crate::chip::{ProvidesI2c, ProvidesUart};
use crate::conformance::report::Report;
use crate::conformance::{I2cJumpers, Jig};

/// The bytes sent round the loop.
const SENT: [u8; 4] = *b"loop";

/// How long they may take, in microseconds; at 115200 baud they take 347.
const TIMEOUT_US: u64 = 10_000;

/// The checks of the buses.
pub struct BusChecks;

impl BusChecks {
    /// The two of I2C.
    const I2C_NAMES: [&'static str; 2] = ["i2c.absent_address_is_not_acknowledged", "i2c.target_acknowledges"];

    /// Runs them.
    pub fn run<C: ProvidesUart + ProvidesI2c, W: Write>(chip: &mut C, jig: &Jig, report: &mut Report<W>) {
        match jig.uart_loop {
            Some(pins) => BusChecks::loopback(chip, pins, report),
            None => report.without(&["uart.loopback"], "uart_loop"),
        }
        match jig.i2c {
            Some(jumpers) => BusChecks::i2c(chip, jumpers, report),
            None => report.without(&BusChecks::I2C_NAMES, "i2c"),
        }
    }

    /// What is sent comes back.
    fn loopback<C: ProvidesUart, W: Write>(chip: &mut C, pins: UartPins, report: &mut Report<W>) {
        let name = "uart.loopback";
        let mut port = match chip.uart(pins, &UartConfig::default()) {
            Ok(port) => port,
            Err(error) => return report.fail(name, format_args!("{error}")),
        };
        if let Err(error) = port.write_all(&SENT).and_then(|()| port.flush()) {
            return report.fail(name, format_args!("the write failed: {error:?}"));
        }
        let mut received = [0; SENT.len()];
        let mut length = 0;
        let start = chip.uptime_us();
        while length < received.len() && chip.uptime_us() - start < TIMEOUT_US {
            match port.read_ready() {
                Ok(false) => continue,
                Ok(true) => {}
                Err(error) => return report.fail(name, format_args!("the port failed: {error:?}")),
            }
            match port.read(&mut received[length..]) {
                Ok(count) => length += count,
                Err(error) => return report.fail(name, format_args!("the read failed: {error:?}")),
            }
        }
        report.judge(name, "uart_loop", received == SENT, format_args!("sent {SENT:?}, received {:?}", &received[..length]));
    }

    /// An absent address is refused for want of an acknowledge, and the target's is not.
    fn i2c<C: ProvidesI2c, W: Write>(chip: &mut C, jumpers: I2cJumpers, report: &mut Report<W>) {
        let [absent, target] = BusChecks::I2C_NAMES;
        let mut bus = match chip.i2c(jumpers.pins, &I2cConfig::default()) {
            Ok(bus) => bus,
            Err(error) => {
                report.fail(absent, format_args!("{error}"));
                return report.fail(target, format_args!("{error}"));
            }
        };
        let answer = bus.write(jumpers.absent, &[0]);
        let refused = matches!(&answer, Err(error) if matches!(error.kind(), ErrorKind::NoAcknowledge(_)));
        report.judge(absent, "i2c", refused, format_args!("a write to {:#04x} gave {answer:?}", jumpers.absent));
        let answer = bus.write(jumpers.target, &[0]);
        report.judge(target, "i2c", answer.is_ok(), format_args!("a write to {:#04x} gave {answer:?}", jumpers.target));
    }
}
