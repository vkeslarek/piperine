//! The mode and power-good sequence of the buck on a small design: waits, reads and drives in the default run (T29).
//!
//! A 10 MHz clock steps a sequencer from `Off` through `Ramp` to `Run` and raises `pgood` five edges later; while the
//! mode is not `Off` a 1 V source drives a 1 us RC. The host enables it, waits on the mode, on a crossing of the
//! capacitor and on `pgood`, forces the enable low as a fault and releases it. Every time is computed from the clock
//! and every voltage from the RC.

use piperine::{At, CrossDirection, HostValue, Project, Record, RequestOverrides, Session, SessionState, Stop, StopReason, TableCell, Wait};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Kept;

use crate::rc::{PiecewiseRc, RcSegment};

/// The clock, the sequencer, the source the mode switches and the RC it drives.
const DESIGN: &str = "#[derive(Repr, PartialEq)]\npub enum Mode { Off, Ramp, Run }\nmodule Clock(out clk: Bit = false) {\n    f: f64 = 1M where f > 0.0;\n}\ndigital for Clock {\n    on clk.changed() {\n        clk <- !clk after 0.5 / f;\n    }\n}\nmodule Sequencer(in clk: Bit, in en: Bit, out mode: Bit<Mode> = Mode::Off, out pgood: Bit = false, out energize: Bit) {\n    signal count: Bit<u8> = 0;\n    energize = mode != Mode::Off;\n}\ndigital for Sequencer {\n    on clk.rise() {\n        if !en {\n            mode <- Mode::Off;\n            pgood <- false;\n            count <- 0;\n        } else {\n            match mode {\n                Mode::Off => {\n                    mode <- Mode::Ramp;\n                },\n                Mode::Ramp => {\n                    if count == 3 {\n                        mode <- Mode::Run;\n                        count <- 0;\n                    } else {\n                        count <- count + 1;\n                    }\n                },\n                Mode::Run => {\n                    if count == 4 {\n                        pgood <- true;\n                    } else {\n                        count <- count + 1;\n                    }\n                },\n            }\n        }\n    }\n}\nmodule Source(p: Electrical, in high: Bit) {\n    let level = transition(if high { 1.0 } else { 0.0 }, 0.0, 1p, 1p);\n}\nanalog for Source { v(p) +> level; }\nmodule Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\nmodule Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c > 0.0; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\nmodule Start(in en: Bit = false, out mode: Bit<Mode>, out pgood: Bit) {\n    signal clk: Bit;\n    signal energize: Bit;\n    signal node: Electrical;\n    signal cap: Electrical;\n    let osc = Clock(clk) { f: 10M };\n    let sequencer = Sequencer(clk, en, mode, pgood, energize);\n    let source = Source(node, energize);\n    let feed = Resistor(node, cap) { r: 1k };\n    let storage = Capacitor(cap, gnd) { c: 1n };\n}\n";

/// The times of the sequence, as counts of ticks of 1 fs, and the voltage of the capacitor through it.
struct SmallStartUp;

impl SmallStartUp {
    /// The host's drive of `en`, seconds.
    const ENABLE: f64 = 1e-6;
    /// The time the host runs to with the enable forced low, seconds.
    const RELEASE: f64 = 3e-6;
    /// The end of the run, seconds.
    const STOP: f64 = 4.5e-6;
    /// Half a period of the 10 MHz clock, ticks: rising edge `k` (from 1) is at `2k - 1` of these.
    const HALF_PERIOD: i64 = 50_000_000;
    /// One period, ticks.
    const PERIOD: i64 = 2 * SmallStartUp::HALF_PERIOD;
    /// The RC time constant, 1 kOhm * 1 nF, seconds.
    const TAU: f64 = 1e-6;

    /// `seconds` in ticks.
    fn ticks(seconds: f64) -> i64 {
        (seconds / 1e-15).round() as i64
    }

    /// The first rising edge after `seconds`, ticks.
    fn rise_after(seconds: f64) -> i64 {
        let time = SmallStartUp::ticks(seconds);
        (0..).map(|k| SmallStartUp::HALF_PERIOD + k * SmallStartUp::PERIOD).find(|edge| *edge > time).expect("the clock does not end")
    }

    /// `Ramp` is entered at the edge `ramp`; `Run` four edges later: one to enter the count and three to reach 3.
    fn run_entry(ramp: i64) -> i64 {
        ramp + 4 * SmallStartUp::PERIOD
    }

    /// `pgood` rises five edges after `Run`: four to count to 4 and one to read it.
    fn power_good(ramp: i64) -> i64 {
        SmallStartUp::run_entry(ramp) + 5 * SmallStartUp::PERIOD
    }

    /// Ticks in seconds.
    fn seconds(ticks: i64) -> f64 {
        ticks as f64 * 1e-15
    }

    /// The capacitor: at rest, then towards 1 V from the first `Ramp`, towards 0 V from the edge that reads the forced
    /// enable and towards 1 V again from the `Ramp` after the release.
    fn capacitor(ramp: i64, off: i64, again: i64) -> PiecewiseRc {
        let segment = |start: i64, target: f64| RcSegment { start: SmallStartUp::seconds(start), target, tau: SmallStartUp::TAU };
        PiecewiseRc::new(0.0, vec![segment(0, 0.0), segment(ramp, 1.0), segment(off, 0.0), segment(again, 1.0)])
    }

    /// The design, opened for its transient.
    fn session() -> Session {
        let dir = tempfile::tempdir().expect("a directory");
        let file = dir.path().join("start.msl");
        std::fs::write(&file, DESIGN).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}"));
        let print = ["mode", "pgood", "cap"].map(String::from).to_vec();
        let overrides = RequestOverrides { top: Some("Start".into()), analysis: Some("transient".into()), stop: Some(SmallStartUp::STOP), max_step: Some(1e-8), print_step: Some(5e-8), print, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// `session` run to the first of `waits` or to `stop`.
    fn until(session: &mut Session, waits: &[Wait], stop: Option<f64>, records: &mut Kept) -> Stop {
        session.run_until(waits, stop, records).unwrap_or_else(|failure| panic!("{failure}"))
    }

    /// The first wait fired at the tick `at`, and the session is suspended there.
    fn assert_fired(session: &Session, stop: &Stop, at: i64) {
        assert_eq!(stop.reason, StopReason::Wait { index: 0, record: None }, "{stop:?}");
        assert_eq!(SmallStartUp::ticks(stop.at.time), at, "{stop:?}");
        assert_eq!(session.state(), SessionState::Suspended(stop.at));
    }

    /// The value of `path` where the session is.
    fn read(session: &Session, path: &str) -> TableCell {
        session.read(path).unwrap_or_else(|failure| panic!("`{path}`: {failure}"))
    }

    /// The real number of `cell`.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real number, found {other:?}"),
        }
    }

    /// `volts` is what `expected` gives at `time`, under TRAN_VOLTAGE.
    fn assert_volts(what: &str, time: f64, expected: f64, volts: f64) {
        let at = Point::new("integrated/mode_sequence", what, Coordinate::Time(time));
        ToleranceContract::TRAN_VOLTAGE.assert(&at, expected, volts);
    }
}

#[test]
fn a_small_start_up_is_sequenced_by_the_host() {
    // HIII-14 AC 72: the sequence of S1 in miniature, with a fault forced on the enable and released
    let ramp = SmallStartUp::rise_after(SmallStartUp::ENABLE);
    // the force is made where `pgood` rose, and the next edge reads it
    let off = SmallStartUp::power_good(ramp) + SmallStartUp::PERIOD;
    let again = SmallStartUp::rise_after(SmallStartUp::RELEASE);
    let capacitor = SmallStartUp::capacitor(ramp, off, again);
    let mode = |name: &str| Wait::Equals("mode".into(), HostValue::Text(name.into()));

    let mut session = SmallStartUp::session();
    let mut records = Kept::default();
    session.drive("en", HostValue::Bool(true), At::Time(SmallStartUp::ENABLE)).unwrap_or_else(|failure| panic!("{failure}"));

    let running = SmallStartUp::until(&mut session, &[mode("Run")], None, &mut records);
    SmallStartUp::assert_fired(&session, &running, SmallStartUp::run_entry(ramp));
    assert_eq!(SmallStartUp::read(&session, "mode"), TableCell::Text("Run".into()));
    assert_eq!(SmallStartUp::read(&session, "pgood"), TableCell::Bool(false));

    // half way up: 1 - exp(-(t - ramp) / tau) = 0.5, judged as the voltage at the instant the wait fired
    let half = Wait::Cross { probe: "v(cap)".into(), level: 0.5, direction: CrossDirection::Rising };
    let crossed = SmallStartUp::until(&mut session, &[half], None, &mut records);
    assert_eq!(crossed.reason, StopReason::Wait { index: 0, record: None }, "{crossed:?}");
    SmallStartUp::assert_volts("the closed form at the crossing", crossed.at.time, 0.5, capacitor.at(crossed.at.time));
    SmallStartUp::assert_volts("v(cap) at the crossing", crossed.at.time, 0.5, SmallStartUp::real(&SmallStartUp::read(&session, "cap")));

    let good = SmallStartUp::until(&mut session, &[Wait::Rise("pgood".into())], None, &mut records);
    SmallStartUp::assert_fired(&session, &good, SmallStartUp::power_good(ramp));

    // the fault: the enable is held low over the drive that keeps it high
    session.force("en", HostValue::Bool(false), At::Now).unwrap_or_else(|failure| panic!("{failure}"));
    let stopped = SmallStartUp::until(&mut session, &[mode("Off")], None, &mut records);
    SmallStartUp::assert_fired(&session, &stopped, off);
    assert_eq!(SmallStartUp::read(&session, "en"), TableCell::Bool(false));
    assert_eq!(SmallStartUp::read(&session, "pgood"), TableCell::Bool(false));

    let held = SmallStartUp::until(&mut session, &[], Some(SmallStartUp::RELEASE), &mut records);
    assert_eq!((held.reason, SmallStartUp::ticks(held.at.time)), (StopReason::StopTime, SmallStartUp::ticks(SmallStartUp::RELEASE)));
    assert_eq!(SmallStartUp::read(&session, "mode"), TableCell::Text("Off".into()));
    session.release("en", At::Now).unwrap_or_else(|failure| panic!("{failure}"));

    let recovered = SmallStartUp::until(&mut session, &[Wait::Rise("pgood".into())], None, &mut records);
    SmallStartUp::assert_fired(&session, &recovered, SmallStartUp::power_good(again));
    assert_eq!(SmallStartUp::read(&session, "en"), TableCell::Bool(true), "the drive under the force");

    let table = session.run(&mut records).unwrap_or_else(|failure| panic!("{failure}"));
    assert!(matches!(session.state(), SessionState::Finished(at) if SmallStartUp::ticks(at.time) == SmallStartUp::ticks(SmallStartUp::STOP)), "{:?}", session.state());
    assert_eq!(table.columns, ["time", "Start.mode", "Start.pgood", "Start.cap"]);
    assert_eq!(table.rows.len(), 91, "one row each 50 ns from 0 to 4.5 us");
    for row in &table.rows {
        let time = SmallStartUp::real(&row[0]);
        SmallStartUp::assert_volts("v(cap)", time, capacitor.at(time), SmallStartUp::real(&row[3]));
    }

    let simulator: Vec<&Record> = records.0.iter().filter(|record| record.stream == "sim").collect();
    let times: Vec<i64> = simulator.iter().map(|record| SmallStartUp::ticks(record.time.expect("a time"))).collect();
    assert_eq!(times, [SmallStartUp::power_good(ramp), SmallStartUp::ticks(SmallStartUp::RELEASE)], "one record for the force and one for the release: {simulator:?}");
}
