//! The least delay a commit promises (ABI §7.5, Part V §17.2): `after 0.5 / f` gives the run the time points `after 50n`
//! gives it, and the promise follows `f` when a host sets it during the run. A delay read from a signal promises nothing.
#![cfg(unix)]

use piperine_api::{At, HostValue, Project, RecordField, RequestOverrides, Session, Table, TableCell};
use piperine_digital_solver::landing::TimePointRule;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A clock of the delay `DELAY`, whose rising edges toggle a switch on an RC: a rising edge may change the analog side, a
/// falling one cannot.
const SOURCE: &str = "\
module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Capacitor(p: Electrical, n: Electrical) { c: f64 where c > 0.0; signal q: Charge; }
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }
module Vdc(p: Electrical) { dc: f64 = 1.0; }
analog for Vdc { v(p) +> dc; }
module RSwitch(a: Electrical, b: Electrical, in ctl: Bit) { ron: f64 = 50.0; roff: f64 = 1M; }
analog for RSwitch { i(a, b) +> v(a, b) / if ctl { ron } else { roff }; }
module Osc(out clk: Bit = false) { f: f64 = 10M where f > 0.0; signal half: Bit<f64> = 50n; }
digital for Osc { on clk.changed() { clk <- !clk after DELAY; } }
module Drive(in clk: Bit, out q: Bit = false) {}
digital for Drive { on clk.rise() { q <- !q; emit(\"rise\", t: now()); } }
module Top() {
    f: f64 = 10M;
    signal vin: Electrical;
    pub signal vo: Electrical;
    signal clk: Bit;
    signal q: Bit;
    let supply = Vdc(vin) { dc: 1.0 };
    let osc = Osc(clk) { f };
    let drive = Drive(clk, q);
    let switch = RSwitch(vin, vo, q);
    let load = Resistor(vo, gnd) { r: 1000.0 };
    let cap = Capacitor(vo, gnd) { c: 20p };
}
";

/// The seconds of the run.
const STOP: f64 = 690e-9;

/// A transient over [`SOURCE`] with one delay.
struct Clock {
    /// The session, before its run.
    session: Session,
}

impl Clock {
    /// The session whose clock waits `delay`.
    fn delayed_by(delay: &str) -> Clock {
        Clock::of(&SOURCE.replace("DELAY", delay))
    }

    /// The session of the design `source`.
    fn of(source: &str) -> Clock {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("clock.msl");
        std::fs::write(&file, source).expect("write the design");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(STOP), max_step: Some(73e-9), print: vec!["vo".into()], ..RequestOverrides::default() };
        let mut spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        // the rule that lands on what may be reached is the one the promise is told by
        spec.options.time_point_rule = Some(TimePointRule::Declared);
        Clock { session: Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report())) }
    }

    /// The run with `f` set to `value` at `time`.
    fn setting_f(mut self, value: f64, time: f64) -> Clock {
        self.session.set("f", HostValue::Real(value), At::Time(time)).unwrap_or_else(|f| panic!("{f}"));
        self
    }

    /// The table of the run and the instants of its rising edges, in seconds.
    fn run(mut self) -> (Table, Vec<f64>) {
        let mut kept = Kept::default();
        let table = self.session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        let edges = kept.0.iter().filter(|record| record.stream == "rise").map(|record| match record.fields.iter().find(|(name, _)| name == "t") {
            Some((_, RecordField::Real(time))) => *time,
            other => panic!("a real `t`, found {other:?}"),
        });
        (table, edges.collect())
    }

    /// The times of the points of `table`, in nanoseconds to the femtosecond.
    fn points(table: &Table) -> Vec<String> {
        table.rows.iter().map(|row| match row[0] {
            TableCell::Real(time) => format!("{:.6}", time * 1e9),
            ref other => panic!("a time, found {other:?}"),
        }).collect()
    }

    /// How many of the falling edges, every 100 ns, are time points of `table`.
    fn falling_edges_landed(table: &Table) -> usize {
        let points = Clock::points(table);
        (1..7).filter(|k| points.contains(&format!("{}.000000", 100 * k))).count()
    }

    /// Asserts that `edges` are `wanted`, in nanoseconds.
    fn assert_edges(edges: &[f64], wanted: &[f64]) {
        let same = edges.len() == wanted.len() && edges.iter().zip(wanted).all(|(edge, wanted)| (edge - wanted * 1e-9).abs() < 1e-12);
        assert!(same, "rising edges at {edges:?}, wanted {wanted:?} ns");
    }
}

#[test]
fn a_delay_of_a_param_lands_where_the_literal_delay_lands() {
    let (literal, literal_edges) = Clock::delayed_by("50n").run();
    let (computed, computed_edges) = Clock::delayed_by("0.5 / f").run();
    let (read, _) = Clock::delayed_by("if clk { 50n } else { 50n }").run();
    Clock::assert_edges(&literal_edges, &[50.0, 150.0, 250.0, 350.0, 450.0, 550.0, 650.0]);
    Clock::assert_edges(&computed_edges, &[50.0, 150.0, 250.0, 350.0, 450.0, 550.0, 650.0]);
    assert_eq!(Clock::points(&computed), Clock::points(&literal), "the promise of `0.5 / f` is the literal's");
    // a falling edge changes nothing the analog side reads: with a promise no point is put there. A delay read from a
    // signal promises nothing, and every one is landed on
    assert_eq!(Clock::falling_edges_landed(&literal), 0);
    assert_eq!(Clock::falling_edges_landed(&computed), 0);
    assert_eq!(Clock::falling_edges_landed(&read), 6);
}

#[test]
fn a_delay_read_through_a_let_of_params_lands_where_the_direct_delay_lands() {
    let (direct, _) = Clock::delayed_by("0.5 / f").run();
    let in_reaction = SOURCE.replace("clk <- !clk after DELAY;", "let h = 0.5 / f; let d = 1.0 * h; clk <- !clk after d;");
    let of_the_module = SOURCE.replace("signal half: Bit<f64> = 50n;", "let d = 0.5 / f;").replace("after DELAY", "after d");
    for source in [in_reaction, of_the_module] {
        let (table, _) = Clock::of(&source).run();
        assert_eq!(Clock::points(&table), Clock::points(&direct), "{source}");
        assert_eq!(Clock::falling_edges_landed(&table), 0, "{source}");
    }
}

#[test]
fn the_promise_follows_a_param_set_to_twice_its_value() {
    // the commit pending at the set, made at 500 ns for 550 ns, keeps its due time; from then on a half period is 25 ns
    let (_, edges) = Clock::delayed_by("0.5 / f").setting_f(20e6, 520e-9).run();
    Clock::assert_edges(&edges, &[50.0, 150.0, 250.0, 350.0, 450.0, 550.0, 600.0, 650.0]);
}

#[test]
fn the_promise_follows_a_param_set_to_half_its_value() {
    // from 550 ns a half period is 100 ns
    let (_, edges) = Clock::delayed_by("0.5 / f").setting_f(5e6, 520e-9).run();
    Clock::assert_edges(&edges, &[50.0, 150.0, 250.0, 350.0, 450.0, 550.0]);
}
