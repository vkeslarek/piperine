//! A firmware with its circuit end to end (`std::mcu`, §22.14; Part III §8.5.9 to §8.5.11): the `reader` firmware of
//! `piperine-mcu-fixtures` (`InputReport`: GPIO 0 toggled each pass, GPIO 1 and ADC 0 read and printed) runs on a
//! `GenericMcu` through `Session`, in a 10 ms transient with a square wave on GPIO 1 and a divider on ADC 0. The toggles
//! land at exact ticks, each printed line holds the level and the code the circuit gives at its read, each record is
//! stamped where it comes due and none after the stop, and two runs are the same byte for byte.

use std::cell::RefCell;
use std::rc::Rc;

use piperine::{ApiProject, ApiRecordField, Record, RequestOverrides, Session, Table, TableCell};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// The design: `GenericMcu` running `mcu_reader`, a square wave of period 5 ms (high from 2.5 ms) behind 1 kΩ on GPIO 1,
/// and ADC 0 on a divider of 10 kΩ from the 3.3 V supply and 20 kΩ to ground.
struct ReaderBench {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

/// The table and the records of one run.
struct ReaderRun {
    /// The table of the printed probes.
    table: Table,
    /// The records, in the order the run delivered them.
    records: Vec<Record>,
}

impl ReaderBench {
    /// The transient's stop, in seconds.
    const STOP: f64 = 10e-3;

    /// The bench, written to a directory of its own.
    fn new() -> ReaderBench {
        let library = McuFixtureLibrary::path(McuFixtureLibrary::READER);
        let source = format!(
            "use std::mcu::{{GenericMcu, McuIo}};\n\
             module Resistor(p: Electrical, n: Electrical) {{ r: f64; }}\n\
             analog for Resistor {{ i(p, n) +> v(p, n) / r; }}\n\
             module Supply(p: Electrical) {{ volts: f64; }}\n\
             analog for Supply {{ v(p) +> volts; }}\n\
             module Square(p: Electrical) {{ half: f64; high: f64; signal up: Bit = false; }}\n\
             digital for Square {{ on every(half, half) {{ up <- !up; }} }}\n\
             analog for Square {{ v(p) +> if up {{ high }} else {{ 0.0 }}; }}\n\
             #[link(\"{}\")]\nextern \"cosim\" module Reader(io: McuIo) {{}}\n\
             module Top() {{\n    signal gpio: [Electrical; 16];\n    signal adc: [Electrical; 4];\n    signal dac: [Electrical; 2];\n    \
             signal vdd: Electrical;\n    signal wave: Electrical;\n    let supply = Supply(vdd) {{ volts: 3.3 }};\n    \
             let mcu = GenericMcu(gpio, adc, dac, vdd, gnd) {{ firmware: Reader }};\n    \
             let square = Square(wave) {{ half: 2.5m, high: 3.3 }};\n    let feed = Resistor(wave, gpio[1]) {{ r: 1k }};\n    \
             let upper = Resistor(vdd, adc[0]) {{ r: 10k }};\n    let lower = Resistor(adc[0], gnd) {{ r: 20k }};\n}}\n",
            library.display()
        );
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        ReaderBench { directory }
    }

    /// A transient to `STOP` printing GPIO 0's drive, GPIO 1 and ADC 0, with every record kept.
    fn run(&self) -> ReaderRun {
        let project = ApiProject::file(&self.directory.path().join("top.msl")).unwrap_or_else(|f| panic!("{f}"));
        let print = ["Top.mcu.io.drive[0]", "Top.gpio[0]", "Top.gpio[1]", "Top.adc[0]"].map(String::from).to_vec();
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(ReaderBench::STOP), print, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()));
        let kept = Rc::new(RefCell::new(Kept::default()));
        let table = session.run(kept.clone()).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
        let records = kept.borrow().0.clone();
        ReaderRun { table, records }
    }
}

impl ReaderRun {
    /// The index of the column `name`.
    fn column(&self, name: &str) -> usize {
        self.table.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column {name} in {:?}", self.table.columns))
    }

    /// The time of a row in femtoseconds, the engine's tick.
    fn ticks(row: &[TableCell]) -> i64 {
        match row[0] {
            TableCell::Real(time) => (time * 1e15).round() as i64,
            ref other => panic!("a time, not {other:?}"),
        }
    }

    /// The value of the integer column `name` at its first row and at each change, with the tick of the change.
    fn changes(&self, name: &str) -> Vec<(i64, i128)> {
        let column = self.column(name);
        let mut found: Vec<(i64, i128)> = Vec::new();
        for row in &self.table.rows {
            let TableCell::Integer(value) = row[column] else { panic!("{name} is an integer column: {:?}", row[column]) };
            if found.last().is_none_or(|(_, last)| *last != value) {
                found.push((ReaderRun::ticks(row), value));
            }
        }
        found
    }

    /// The real column `name` in the last row at or before `tick`.
    fn real_at(&self, name: &str, tick: i64) -> f64 {
        let column = self.column(name);
        let row = self.table.rows.iter().take_while(|row| ReaderRun::ticks(row) <= tick).last().expect("a row at or before the tick");
        match row[column] {
            TableCell::Real(value) => value,
            ref other => panic!("{name} is real: {other:?}"),
        }
    }

    /// Each record's tick and text, after checking it is a `serial` record of `Top.mcu.core` with the one field `text`.
    fn lines(&self) -> Vec<(i64, String)> {
        self.records
            .iter()
            .map(|record| {
                assert_eq!((record.instance.as_str(), record.stream.as_str()), ("Top.mcu.core", "serial"), "{record:?}");
                match record.fields.as_slice() {
                    [(name, ApiRecordField::Text(text))] if name == "text" => ((record.time * 1e15).round() as i64, text.clone()),
                    other => panic!("one text field, not {other:?}"),
                }
            })
            .collect()
    }
}

/// The firmware's instants with the default costs (1 µs a call and a loop pass): a pass starts 1 µs after the last one's
/// 1 ms delay, toggles GPIO 0 (1 µs), reads GPIO 1 (1 µs), reads ADC 0, answered in the same tick (1 µs), prints and
/// waits.
struct ReaderSchedule;

impl ReaderSchedule {
    /// Femtoseconds in a microsecond.
    const MICROSECOND: i64 = 1_000_000_000;

    /// The tick of the toggle of pass `n`.
    fn toggle(n: i64) -> i64 {
        (4 + 1005 * n) * ReaderSchedule::MICROSECOND
    }

    /// The ADC code of `volts` at the defaults (3.3 V, 12 bits).
    fn code(volts: f64) -> i128 {
        ((volts / 3.3).clamp(0.0, 1.0) * 4095.0).round() as i128
    }
}

#[test]
fn firmware_runs_through_session() {
    let run = ReaderBench::new().run();
    // GPIO 0 is driven high, low, … at each pass, at exact ticks; ten passes fit the 10 ms
    let drive = run.changes("Top.mcu.io.drive[0]");
    let toggles: Vec<(i64, i128)> = (0..10).map(|n| (ReaderSchedule::toggle(n), if n % 2 == 0 { 1 } else { 0 })).collect();
    assert_eq!(drive[1..], toggles, "the toggles at their ticks: {drive:?}");
    // the pad follows the drive behind `ron`
    let high = run.real_at("Top.gpio[0]", ReaderSchedule::toggle(0) + 100 * ReaderSchedule::MICROSECOND);
    assert!((high - 3.3).abs() < 1e-3, "a driven-high pad: {high} V");
    // each line is the level of GPIO 1 and the code of ADC 0 at its read, read 1 µs and 2 µs after the toggle
    let lines = run.lines();
    assert_eq!(lines.len(), 10, "one line a pass: {lines:?}");
    for (n, (tick, text)) in lines.iter().enumerate() {
        let toggle = ReaderSchedule::toggle(n as i64);
        let read = toggle + ReaderSchedule::MICROSECOND;
        let level = if run.real_at("Top.gpio[1]", read) > 1.65 { "1" } else { "0" };
        let code = ReaderSchedule::code(run.real_at("Top.adc[0]", read + ReaderSchedule::MICROSECOND));
        assert_eq!(text, &format!("gpio1={level} adc0={code}"), "pass {n}");
        assert_eq!(*tick, toggle + 3 * ReaderSchedule::MICROSECOND, "the line of pass {n} comes due when it is printed");
    }
    // the square wave rises at 2.5 ms and 7.5 ms and falls at 5 ms: low at the reads of passes 0 to 2 and 5 to 7
    let levels: String = lines.iter().map(|(_, text)| text.as_bytes()[6] as char).collect();
    assert_eq!(levels, "0001100011", "GPIO 1 at the ten reads");
    assert!(lines.iter().all(|(_, text)| text.ends_with("adc0=2730")), "the divider is 2.2 V, code 2730: {lines:?}");
}

#[test]
fn two_runs_are_bit_identical() {
    let bench = ReaderBench::new();
    let (first, second) = (bench.run(), bench.run());
    assert_eq!(first.table.columns, second.table.columns);
    assert_eq!(first.table.rows.len(), second.table.rows.len(), "the same steps");
    for (a, b) in first.table.rows.iter().zip(&second.table.rows) {
        let bits = |row: &Vec<TableCell>| row.iter().map(|cell| format!("{cell:?}")).collect::<Vec<_>>();
        assert_eq!(bits(a), bits(b), "the same row, to the last bit");
    }
    assert_eq!(first.records, second.records, "the same records at the same instants");
}

#[test]
fn record_after_stop_time_is_not_delivered() {
    // the firmware runs up to 1 ms ahead of the engine (its lookahead): the line of pass 10, due at 10.057 ms, may be made
    // before the 10 ms stop, and is never delivered
    let run = ReaderBench::new().run();
    let stop = (ReaderBench::STOP * 1e15).round() as i64;
    let lines = run.lines();
    assert!(lines.iter().all(|(tick, _)| *tick <= stop), "no line after the stop: {lines:?}");
    assert_eq!(lines.last().map(|(tick, _)| *tick), Some(ReaderSchedule::toggle(9) + 3 * ReaderSchedule::MICROSECOND), "the last line is pass 9's");
}
