//! Interrupts, critical sections, polled calls, futures and resets through `Session`: a firmware on the generic chip in an
//! electrical bench. Each library of the styles chooses its case by the pads 8 and 9 at its start: both low is the echo.

use piperine_api::{Project, Record, RecordField, RequestOverrides, Session};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// The bench of a firmware of the styles, written to a directory of its own.
struct StylesBench {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

impl StylesBench {
    /// `library` on the generic chip of 18 pads at 3.3 V. Pads 8 and 9 are at the levels `case` gives; pad 10 is a square
    /// wave that rises at 2.5 ms and falls at 5 ms. A terminal of 1 Mbaud sends 0x55, 0xA3, 0xFF and 0x01 to pad 5, one each
    /// 40 µs from 40 µs on, and records what pad 4 sends. The watchdog of the lockstep is 0.5 s.
    fn of(library: &str, case: [bool; 2]) -> StylesBench {
        let rail = |high: bool| if high { "vdd" } else { "gnd" };
        let source = format!(
            "use std::mcu::{{Mcu, McuIo}};\nuse std::bus::UartEnd;\n\
             module Resistor(p: Electrical, n: Electrical) {{ r: f64; }}\n\
             analog for Resistor {{ i(p, n) +> v(p, n) / r; }}\n\
             module Supply(p: Electrical) {{ volts: f64; }}\n\
             analog for Supply {{ v(p) +> volts; }}\n\
             module Square(p: Electrical) {{ half: f64; high: f64; signal up: Bit = false; }}\n\
             digital for Square {{ on every(half, half) {{ up <- !up; }} }}\n\
             analog for Square {{ v(p) +> transition(if up {{ high }} else {{ 0.0 }}, 0.0, 10n, 10n); }}\n\
             module Bytes(out byte: Bit<u8> = 0, out count: Bit<u32> = 0) {{ }}\n\
             digital for Bytes {{ on every(40u, 40u) {{ if count < 4 {{ count <- count + 1; \
             byte <- match count {{ 0 => 0x55, 1 => 0xA3, 2 => 0xFF, _ => 0x01 }}; }} }} }}\n\
             #[link(\"{}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{ watchdog: f64 = 0.5; }}\n\
             module Top() {{\n    signal gpio: [Electrical; 18];\n    signal adc: [Electrical; 4];\n    signal dac: [Electrical; 2];\n    \
             signal vdd: Electrical;\n    let supply = Supply(vdd) {{ volts: 3.3 }};\n    \
             let mcu = Mcu(gpio, adc, dac, vdd, vdd, gnd) {{ firmware: Firmware }};\n    \
             let first = Resistor({}, gpio[8]) {{ r: 1k }};\n    let second = Resistor({}, gpio[9]) {{ r: 1k }};\n    \
             let square = Square(gpio[10]) {{ half: 2.5m, high: 3.3 }};\n    \
             signal host: Bit<u8>;\n    signal sent: Bit<u32>;\n    signal echoed: Bit<u8>;\n    signal echoes: Bit<u32>;\n    \
             let bytes = Bytes(host, sent);\n    let line = Resistor(vdd, gpio[5]) {{ r: 1k }};\n    \
             let terminal = UartEnd(gpio[4], gpio[5], vdd, gnd, host, sent, echoed, echoes) {{ baud: 1M }};\n}}\n",
            McuFixtureLibrary::path(library).display(),
            rail(case[0]),
            rail(case[1]),
        );
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        StylesBench { directory }
    }

    /// Runs a transient to `stop` seconds: its records, or the report of the failure that ended it.
    fn run(&self, stop: f64) -> Result<Vec<Record>, String> {
        let project = Project::file(&self.directory.path().join("top.msl")).map_err(|failure| failure.report())?;
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(stop), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).map_err(|failure| failure.report())?;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).map_err(|failure| failure.report())?;
        let mut kept = Kept::default();
        session.run(&mut kept).map_err(|failure| failure.report())?;
        Ok(kept.0)
    }

    /// The report of the failure the firmware ends a transient of 4 ms with.
    fn failure(&self) -> String {
        self.run(4e-3).expect_err("the firmware fails the run")
    }
}

#[test]
fn a_panic_in_a_handler_or_a_task_is_the_firmwares() {
    // the handler of the rise of pad 10, at 2.5 ms, panics with the firmware asleep
    let report = StylesBench::of(McuFixtureLibrary::ECHO_INTERRUPT, [true, false]).failure();
    assert!(report.contains("`Top.mcu.core`"), "the instance: {report}");
    assert!(report.contains("the firmware panicked at t = 2.5"), "the instant: {report}");
    assert!(report.contains("the handler of the fixture panics"), "the message: {report}");
    // a task panics 1 ms after its first poll, in the poll after the wake
    let report = StylesBench::of(McuFixtureLibrary::ECHO_ASYNC, [true, false]).failure();
    assert!(report.contains("the firmware panicked at t = 1.0"), "the instant: {report}");
    assert!(report.contains("the task of the fixture panics"), "the message: {report}");
}

#[test]
fn a_handler_that_never_returns_names_its_interrupt() {
    // the handler of the rise of pad 10 spins with no call to the chip: the watchdog of 0.5 s ends the run
    let report = StylesBench::of(McuFixtureLibrary::ECHO_INTERRUPT, [false, true]).failure();
    assert!(report.contains("the firmware made no HAL call for 0.5 s"), "the watchdog: {report}");
    assert!(report.contains("inside the handler of the interrupt Pin(PinId(10), Rising)"), "the interrupt: {report}");
}

#[test]
fn an_awaited_edge_wakes_at_its_crossing() {
    // pad 10 rises at 2.5 ms, in 10 ns, for a crossing that a jump makes is not located (§14), and again at 7.5 ms, past the
    // stop. The task is polled in the call that follows its wake, 1 µs of the generic chip, and prints: the line is after
    // 2.501 ms and before the poll that a later wake would give, at 2.502 ms
    let records = StylesBench::of(McuFixtureLibrary::ECHO_ASYNC, [false, true]).run(4e-3).unwrap_or_else(|report| panic!("{report}"));
    let lines: Vec<f64> = records.iter().filter(|record| record.stream == "serial").filter_map(|record| record.time).collect();
    let [at] = lines.as_slice() else { panic!("one line: {records:?}") };
    assert!((2.501e-3..2.502e-3).contains(at), "the line is written at {at:e} s");
}

#[test]
fn one_echo_in_three_styles_gives_the_same_bytes() {
    // a frame of ten bits lasts 10 µs, so each byte is back 20 µs and a few calls after it is sent, before the next: the four
    // bytes of the terminal, in order, each with its stop bit
    for library in [McuFixtureLibrary::ECHO_INTERRUPT, McuFixtureLibrary::ECHO_POLLED, McuFixtureLibrary::ECHO_ASYNC] {
        let records = StylesBench::of(library, [false, false]).run(250e-6).unwrap_or_else(|report| panic!("{library}: {report}"));
        let received: Vec<Vec<(String, RecordField)>> = records.into_iter().filter(|record| record.stream == "rx").map(|record| record.fields).collect();
        let good = |name: &str| (name.to_string(), RecordField::Bool(true));
        let expected = [0x55, 0xA3, 0xFF, 0x01].map(|byte| vec![("byte".to_string(), RecordField::Integer(byte)), good("framed"), good("parity_ok")]);
        assert_eq!(received, expected, "{library}");
    }
}

#[test]
fn a_watchdog_not_fed_starts_the_firmware_again() {
    // the watchdog of 1 ms starts within the first calls, of 1 µs each, and is fed 0.9 ms later: the restart is 1 ms after the
    // feed, at 1.9 ms and a few calls, and the second run feeds it at 2.8 ms. Not fed at all, it would restart at 1 ms
    let records = StylesBench::of(McuFixtureLibrary::ECHO_POLLED, [true, false]).run(3e-3).unwrap_or_else(|report| panic!("{report}"));
    let of = |stream: &str| -> Vec<&Record> { records.iter().filter(|record| record.stream == stream).collect() };
    let [reset] = of("reset")[..] else { panic!("one restart: {records:?}") };
    let at = reset.time.expect("a transient has a time");
    assert!((1.9e-3..1.92e-3).contains(&at), "the restart is at {at:e} s");
    let text = |name: &str| reset.fields.iter().find(|(field, _)| field == name).map(|(_, value)| value.clone());
    assert_eq!(text("cause"), Some(RecordField::Text("watchdog".into())));
    assert_eq!(text("statics"), Some(RecordField::Text("cleared".into())));
    let lines: Vec<(bool, &RecordField)> = of("serial").iter().map(|record| (record.time.is_some_and(|time| time > at), &record.fields[0].1)).collect();
    let line = |text: &str| RecordField::Text(text.into());
    assert_eq!(lines, [(false, &line("started")), (false, &line("fed")), (true, &line("started")), (true, &line("fed"))]);
}
