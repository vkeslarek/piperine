//! The report: one line per check.

use core::fmt::Arguments;

/// How long a line settles on a pin or a converter before it is read, in microseconds.
pub const SETTLE_US: u32 = 100;

/// The lines of the suite, on a serial port. A line the port refuses is lost: there is nowhere else to say it.
pub struct Report<W> {
    /// The port.
    port: W,
}

impl<W: embedded_io::Write> Report<W> {
    /// The report on `port`.
    pub fn on(port: W) -> Report<W> {
        Report { port }
    }

    /// Writes `PASS name`.
    pub fn pass(&mut self, name: &str) {
        self.line(format_args!("PASS {name}\n"));
    }

    /// Writes `FAIL name: detail`.
    pub fn fail(&mut self, name: &str, detail: Arguments<'_>) {
        self.line(format_args!("FAIL {name}: {detail}\n"));
    }

    /// `PASS name` when `holds`, else `FAIL name: detail` with the jumper of the check named, the first thing to look at.
    pub fn judge(&mut self, name: &str, jumper: &str, holds: bool, detail: Arguments<'_>) {
        if holds { self.pass(name) } else { self.fail(name, format_args!("{detail} (jumper `{jumper}`)")) }
    }

    /// Fails each of `names` for the jumper `jumper`, which the jig does not have.
    pub fn without(&mut self, names: &[&str], jumper: &str) {
        for name in names {
            self.fail(name, format_args!("the jig names no jumper `{jumper}`"));
        }
    }

    /// Writes one line and sends it.
    fn line(&mut self, line: Arguments<'_>) {
        self.port.write_fmt(line).ok();
        self.port.flush().ok();
    }
}
