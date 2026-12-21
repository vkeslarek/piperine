//! Serial output and delays: the firmware's prints become timed records, and its delays wait simulated time.
//!
//! `Serial` implements `core::fmt::Write`: text is kept until a `\n` ends the line, and each line is one call
//! that writes one record at its instant (or several, at that one instant, when the line passes 256 bytes; it is
//! split at a character boundary). `McuDelay` and `Mcu` implement `embedded_hal::delay::DelayNs`: a delay of `d`
//! returns at `t + d`, rounded up to ticks, and costs nothing else.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use embedded_hal::delay::DelayNs;

use crate::clock::FirmwareClock;
use crate::link::Effect;
use crate::mcu::Mcu;

/// The most bytes of text one serial record holds.
pub const SERIAL_RECORD_BYTES: usize = 256;

/// Seconds per nanosecond.
const NANOSECOND: f64 = 1e-9;
/// Seconds per microsecond.
pub(crate) const MICROSECOND: f64 = 1e-6;
/// Seconds per millisecond.
pub(crate) const MILLISECOND: f64 = 1e-3;

/// The serial port of the generic MCU, output only: each line is a record of the stream `<core>.serial`.
pub struct Serial {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
    /// The line written so far, shared by every `Serial` of the firmware (one port, many writers).
    line: Rc<RefCell<String>>,
}

impl Serial {
    /// A handle on the port whose unfinished line is `line`.
    pub(crate) fn over(clock: Rc<FirmwareClock>, line: Rc<RefCell<String>>) -> Serial {
        Serial { clock, line }
    }

    /// Writes the finished `line` as records of at most `SERIAL_RECORD_BYTES` bytes, at one instant (one call).
    fn emit(&self, line: String) {
        let records = SerialRecords::split(line);
        self.clock.write(|at| records.into_iter().map(move |text| Effect::Line { text, at }));
    }
}

impl fmt::Write for Serial {
    /// Adds `text` to the line; each `\n` ends a line, which is written then (one call per line).
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for piece in text.split_inclusive('\n') {
            let ended = piece.strip_suffix('\n');
            let mut line = self.line.borrow_mut();
            line.push_str(ended.unwrap_or(piece));
            if ended.is_some() {
                let finished = std::mem::take(&mut *line);
                drop(line);
                self.emit(finished);
            }
        }
        Ok(())
    }
}

/// The split of a line into records.
struct SerialRecords;

impl SerialRecords {
    /// `line` cut into consecutive pieces of at most `SERIAL_RECORD_BYTES` bytes, each ending at a character
    /// boundary; an empty line is one empty record.
    fn split(line: String) -> Vec<String> {
        let mut records = Vec::new();
        let mut rest = line.as_str();
        while rest.len() > SERIAL_RECORD_BYTES {
            let mut end = SERIAL_RECORD_BYTES;
            while !rest.is_char_boundary(end) {
                end -= 1;
            }
            records.push(rest[..end].to_string());
            rest = &rest[end..];
        }
        records.push(rest.to_string());
        records
    }
}

/// The delays of the firmware, in simulated time.
pub struct McuDelay {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
}

impl McuDelay {
    /// The delay handle of the firmware whose clock is `clock`.
    pub(crate) fn over(clock: Rc<FirmwareClock>) -> McuDelay {
        McuDelay { clock }
    }

    /// Waits `count` units of `unit` seconds: the time advances by them, rounded up to ticks, and by nothing else.
    fn wait(&self, count: u32, unit: f64) {
        let seconds = f64::from(count) * unit;
        let Some(span) = self.clock.timing().resolution.ticks_up(seconds) else {
            panic!("a delay of {seconds:e} s is more than {} ticks", u64::MAX);
        };
        self.clock.delay(span);
    }
}

impl DelayNs for McuDelay {
    /// Waits `ns` nanoseconds of simulated time.
    fn delay_ns(&mut self, ns: u32) {
        self.wait(ns, NANOSECOND);
    }

    /// Waits `us` microseconds of simulated time, rounded up once.
    fn delay_us(&mut self, us: u32) {
        self.wait(us, MICROSECOND);
    }

    /// Waits `ms` milliseconds of simulated time, rounded up once.
    fn delay_ms(&mut self, ms: u32) {
        self.wait(ms, MILLISECOND);
    }
}

impl DelayNs for Mcu {
    /// Waits `ns` nanoseconds of simulated time.
    fn delay_ns(&mut self, ns: u32) {
        self.delay().delay_ns(ns);
    }

    /// Waits `us` microseconds of simulated time, rounded up once.
    fn delay_us(&mut self, us: u32) {
        self.delay().delay_us(us);
    }

    /// Waits `ms` milliseconds of simulated time, rounded up once.
    fn delay_ms(&mut self, ms: u32) {
        self.delay().delay_ms(ms);
    }
}

#[cfg(test)]
mod tests {
    use crate::link::{Effect, Wait};
    use crate::mcu::Mcu;
    use crate::scripted::ScriptedSolver;
    use crate::tick::Tick;
    use embedded_hal::delay::DelayNs;
    use std::fmt::Write;
    use std::sync::{Arc, Mutex};

    /// The records the tests expect.
    struct Records;

    impl Records {
        /// The record `text` at `at`.
        fn line(text: &str, at: u64) -> Effect {
            Effect::Line { text: text.to_string(), at: Tick(at) }
        }
    }

    #[test]
    fn writeln_prints_one_line() {
        let mut solver = ScriptedSolver::run_mcu(|mcu: &mut Mcu| {
            let mut serial = mcu.serial();
            writeln!(serial, "tick {}", 1).expect("a serial write cannot fail");
            write!(serial, "half ").expect("a serial write cannot fail");
            let mut other = mcu.serial();
            writeln!(other, "a line").expect("a serial write cannot fail");
            write!(serial, "two\nlines\n").expect("a serial write cannot fail");
            writeln!(serial).expect("a serial write cannot fail");
            write!(serial, "never ended").expect("a serial write cannot fail");
            mcu.flex(0).release();
        });
        // One call per line: at 0, 10, 20 and 30, and the empty line at 40; the unended text writes nothing;
        // the flex pin is taken at 50 and released at 60.
        let first = solver.resume(0).expect("the firmware yields");
        let effects = vec![
            Records::line("tick 1", 0),
            Records::line("half a line", 10),
            Records::line("two", 20),
            Records::line("lines", 30),
            Records::line("", 40),
            Effect::Drive { pin: 0, mode: 2, at: Tick(60) },
        ];
        assert_eq!(first.effects, effects);
    }

    #[test]
    fn long_line_splits_into_256_byte_records_at_char_boundary() {
        // 255 bytes of `a`, then `é` (two bytes, across byte 256), then 300 bytes of `b`.
        let line = format!("{}é{}", "a".repeat(255), "b".repeat(300));
        let firmware_line = line.clone();
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let mut serial = mcu.serial();
            writeln!(serial, "{firmware_line}").expect("a serial write cannot fail");
            writeln!(serial, "{}", "c".repeat(256)).expect("a serial write cannot fail");
            mcu.flex(0).release();
        });
        let first = solver.resume(0).expect("the firmware yields");
        let effects = vec![
            Records::line(&"a".repeat(255), 0),
            Records::line(&format!("é{}", "b".repeat(254)), 0),
            Records::line(&"b".repeat(46), 0),
            Records::line(&"c".repeat(256), 10),
            Effect::Drive { pin: 0, mode: 2, at: Tick(30) },
        ];
        assert_eq!(first.effects, effects);
        let joined: String = first.effects[..3].iter().map(|effect| if let Effect::Line { text, .. } = effect { text.as_str() } else { "" }).collect();
        assert_eq!(joined, line, "the records hold the line in order");
    }

    #[test]
    fn delays_wait_simulated_time_and_time_queries_are_calls() {
        let times = Arc::new(Mutex::new(Vec::new()));
        let firmware_times = Arc::clone(&times);
        let mut solver = ScriptedSolver::run_mcu(move |mcu: &mut Mcu| {
            let mut delay = mcu.delay();
            delay.delay_ns(15);
            delay.delay_ns(1);
            let at_16 = mcu.micros();
            mcu.delay_us(2);
            let after_us = mcu.micros();
            mcu.delay_ms(1);
            let millis = mcu.millis();
            DelayNs::delay_ms(mcu, 2);
            DelayNs::delay_us(mcu, 3);
            DelayNs::delay_ns(mcu, 4);
            let seconds = mcu.now_seconds();
            firmware_times.lock().expect("one writer").push((at_16, after_us, millis, seconds));
            mcu.flex(0).release();
        });
        // 15 + 1 ns; the query at 16 (0 µs) returns at 26; 2 µs pass the horizon 100: a wait at 2026. The query
        // there (2 µs) returns at 2036; 1 ms: a wait at 1_002_036. The query (1 ms) returns at 1_002_046; 2 ms: a
        // wait at 3_002_046; 3 µs: a wait at 3_005_046; 4 ns to 3_005_050, inside the horizon; the query in
        // seconds returns at 3_005_060, where the flex pin is taken; it is released at 3_005_070.
        let mut waits = Vec::new();
        let mut answer = solver.resume(0).expect("the firmware yields");
        while let (true, Wait::Time { at }) = (answer.effects.is_empty(), answer.wait) {
            waits.push(at.0);
            answer = solver.resume(at.0).expect("the firmware yields");
        }
        assert_eq!(waits, vec![2_026, 1_002_036, 3_002_046, 3_005_046]);
        assert_eq!(answer.effects, vec![Effect::Drive { pin: 0, mode: 2, at: Tick(3_005_070) }]);
        assert_eq!(*times.lock().expect("one writer"), vec![(0, 2, 1, 3_005_050e-9)]);
    }
}
