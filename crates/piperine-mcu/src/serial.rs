//! `Console`: the lines a firmware prints as records of the stream `serial`, on no pin.
//!
//! `Console` implements `core::fmt::Write`: text is kept until a `\n` ends the line, and each line is one call that writes
//! one record at its instant (or several, at that one instant, when the line passes 256 bytes; it is split at a character
//! boundary). A UART on its pins is `ProvidesUart`.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use piperine_abi::layout::TextLeaf;

use crate::clock::FirmwareClock;
use crate::link::RecordStream;
use crate::simulated::Simulated;
use crate::tick::CallKind;

/// The most bytes of text one record of `serial` holds.
pub const SERIAL_RECORD_BYTES: usize = 256;

/// The line of the console not ended yet, shared by every `Console` of the firmware.
#[derive(Default)]
struct ConsoleLine(String);

/// The console of the firmware, output only: each line is a record of the stream `<core>.serial`.
pub struct Console {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
    /// The line written so far.
    line: Rc<RefCell<ConsoleLine>>,
}

impl Console {
    /// The console of `chip`; every one writes to the same line.
    pub(crate) fn of(chip: &mut Simulated) -> Console {
        let line = chip.shared(0, |_| Rc::new(RefCell::new(ConsoleLine::default())));
        Console { clock: Rc::clone(chip.clock()), line }
    }

    /// Writes the finished `line` as records of at most `SERIAL_RECORD_BYTES` bytes, at one instant (one call).
    fn emit(&self, line: String) {
        self.clock.on_bus(|bus| {
            for record in SerialRecords::split(line) {
                bus.record(RecordStream::Serial, TextLeaf::written(&record, SERIAL_RECORD_BYTES), bus.now());
            }
        });
        self.clock.call(CallKind::Register);
    }
}

impl fmt::Write for Console {
    /// Adds `text` to the line; each `\n` ends a line, which is written then (one call per line).
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for piece in text.split_inclusive('\n') {
            let ended = piece.strip_suffix('\n');
            let mut line = self.line.borrow_mut();
            line.0.push_str(ended.unwrap_or(piece));
            if ended.is_some() {
                let finished = std::mem::take(&mut line.0);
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

#[cfg(test)]
mod tests {
    use super::SERIAL_RECORD_BYTES;
    use crate::link::{Commit, SiteBytes, RecordStream, Site};
    use crate::scripted::ScriptedSolver;
    use crate::simulated::Simulated;
    use crate::tick::Tick;
    use piperine_abi::layout::TextLeaf;
    use piperine_embedded::chip::Chip;
    use piperine_embedded::hal::delay::DelayNs;
    use std::fmt::Write;
    use std::sync::{Arc, Mutex};

    /// The records the tests expect.
    struct Records;

    impl Records {
        /// The record `text` at `at`.
        fn line(text: &str, at: u64) -> Commit {
            Commit { site: Site::Record(RecordStream::Serial), element: 0, bytes: SiteBytes::Record(TextLeaf::written(text, SERIAL_RECORD_BYTES)), at: Tick(at) }
        }
    }

    #[test]
    fn writeln_prints_one_line() {
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), |chip: &mut Simulated| {
            let mut console = chip.console();
            writeln!(console, "tick {}", 1).expect("a line cannot fail");
            write!(console, "half ").expect("a line cannot fail");
            let mut other = chip.console();
            writeln!(other, "a line").expect("a line cannot fail");
            write!(console, "two\nlines\n").expect("a line cannot fail");
            writeln!(console).expect("a line cannot fail");
            write!(console, "never ended").expect("a line cannot fail");
        });
        // One call per line, 10 ticks each; the text not ended writes nothing.
        let lines = [("tick 1", 0), ("half a line", 10), ("two", 20), ("lines", 30), ("", 40)];
        assert_eq!(solver.commits(5), lines.map(|(text, at)| Records::line(text, at)));
    }

    #[test]
    fn long_line_splits_into_256_byte_records_at_char_boundary() {
        // 255 bytes of `a`, then `é` (two bytes, across byte 256), then 300 bytes of `b`.
        let line = format!("{}é{}", "a".repeat(255), "b".repeat(300));
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let mut console = chip.console();
            writeln!(console, "{line}").expect("a line cannot fail");
            writeln!(console, "{}", "c".repeat(256)).expect("a line cannot fail");
        });
        let expected = vec![
            Records::line(&"a".repeat(255), 0),
            Records::line(&format!("é{}", "b".repeat(254)), 0),
            Records::line(&"b".repeat(46), 0),
            Records::line(&"c".repeat(256), 10),
        ];
        assert_eq!(solver.commits(4), expected, "the records hold the line in order");
    }

    #[test]
    fn delays_wait_simulated_time_and_time_queries_are_calls() {
        let times = Arc::new(Mutex::new(Vec::new()));
        let firmware_times = Arc::clone(&times);
        let mut solver = ScriptedSolver::run(ScriptedSolver::timing(), move |chip: &mut Simulated| {
            let mut delay = chip.delay();
            delay.delay_ns(15);
            delay.delay_ns(1);
            let at_16 = chip.uptime_us();
            chip.delay_us(2);
            let after_us = chip.uptime_us();
            chip.delay_ms(1);
            let after_ms = chip.uptime_us();
            chip.delay_ms(2);
            chip.delay_us(3);
            chip.delay_ns(4);
            firmware_times.lock().expect("one writer").push((at_16, after_us, after_ms));
            writeln!(chip.console(), "done").expect("a line cannot fail");
        });
        // 15 + 1 ns; the question at 16 (0 us) returns at 26; 2 us end at 2026, where the question (2 us) returns at 2036;
        // 1 ms ends at 1_002_036, where the question (1002 us) returns at 1_002_046; 2 ms, 3 us and 4 ns end at 3_005_050.
        assert_eq!(solver.commits(1), [Records::line("done", 3_005_050)]);
        assert_eq!(*times.lock().expect("one writer"), vec![(0, 2, 1_002)]);
    }
}
