//! Reading any path of a session, before the run and where it is suspended. A read is compared with the cell the
//! run's own table holds at that instant, with the value the design declares, or with Ohm's law over two other reads.

use piperine_api::{At, Failure, HostValue, Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// An RC low-pass of 1 kOhm and 1 nF charging from 0 toward 1 V, a resistor with a `let`, and a counter of the edges of a clock of period 0.2 us.
const DESIGN: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\n\
analog for Resistor { let g = 1.0 / r; i(p, n) +> g * v(p, n); }\n\
pub module Source(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\n\
analog for Source { v(p, n) +> if is_static() { 0.0 } else { dc }; }\n\
pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1n; }\n\
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n\
module Clock(out clk: Bit = false) {}\n\
digital for Clock { on clk.changed() { clk <- !clk after 100n; } }\n\
module Counter(in clk: Bit, out count: Bit<u8> = 0) {}\n\
digital for Counter { on clk.rise() { count <- count + 1; } }\n\
module Top(in level: Bit<u8> = 0) {\n signal a: Electrical;\n signal r#out: Electrical;\n signal clk: Bit;\n signal count: Bit<u8>;\n\
 let v1 = Source(a, gnd) { dc: 1.0 };\n let r1 = Resistor(a, r#out) { r: 1k };\n let c1 = Capacitor(r#out, gnd);\n\
 let osc = Clock(clk);\n let ctr = Counter(clk, count);\n}\n";

/// A stage whose param no device holds, only the resistor inside it does.
const STAGE: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\n\
analog for Resistor { i(p, n) +> v(p, n) / r; }\n\
pub module Source(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\n\
analog for Source { v(p, n) +> dc; }\n\
module Stage(p: Electrical, n: Electrical) { r: f64 = 1k; let inner = Resistor(p, n) { r: r }; }\n\
module Top() {\n signal a: Electrical;\n let v1 = Source(a, gnd);\n let stage = Stage(a, gnd);\n}\n";

/// The sessions of the tests.
struct ReadBench;

impl ReadBench {
    /// A transient of `DESIGN` to 2 us that prints `out` and `count`.
    fn open() -> Session {
        ReadBench::open_printing(DESIGN, &["out", "count"])
    }

    /// A transient of `design` to 2 us that prints `print`.
    fn open_printing(design: &str, print: &[&str]) -> Session {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, design).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(2e-6), max_step: Some(1e-8), print: print.iter().map(|path| path.to_string()).collect(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The value `path` holds.
    fn read(session: &Session, path: &str) -> TableCell {
        session.read(path).unwrap_or_else(|f| panic!("{path}: {f}"))
    }

    /// The code of the refusal of a read.
    fn refusal(session: &Session, path: &str) -> &'static str {
        match session.read(path) {
            Err(Failure::Host { code, .. }) => code,
            other => panic!("`{path}` is refused, found {other:?}"),
        }
    }
}

#[test]
fn a_read_gives_the_value_at_the_instant() {
    // HIII-08 AC 32: a read is the cell of the row at the instant, and reads what is not printed too
    let mut session = ReadBench::open();
    session.run_until(&[], Some(1e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let row = session.table().rows.last().expect("a row").clone();
    assert_eq!(ReadBench::read(&session, "out"), row[1]);
    assert_eq!(ReadBench::read(&session, "count"), row[2]);
    assert_eq!(ReadBench::read(&session, "r1.r"), TableCell::Real(1e3));
    let TableCell::Real(source) = ReadBench::read(&session, "a") else { panic!("a real") };
    ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("rc", "v(a)", Coordinate::Time(1e-6)), 1.0, source);
    // the current of the resistor, which the run does not print: (v(a) - v(out)) / R
    let (TableCell::Real(out), TableCell::Real(current)) = (ReadBench::read(&session, "out"), ReadBench::read(&session, "i(r1)")) else { panic!("two reals") };
    ToleranceContract::DC_CURRENT.assert(&Point::new("rc", "i(r1)", Coordinate::Time(1e-6)), (source - out) / 1e3, current);
    assert_eq!(ReadBench::refusal(&session, "r1.g"), "E0801", "a `let` the run does not print is computed by no one");
    let refused = session.read("r1.g").expect_err("refused").to_string();
    assert!(refused.contains("before the session opens") && refused.contains("--print r1.g") && refused.contains("RunSpec::print"), "the refusal says how to ask: {refused}");
    assert_eq!(ReadBench::refusal(&session, "nothing"), "E0801");
}

#[test]
fn reads_change_nothing() {
    // HIII-08 AC 33
    let run = |reads: bool| {
        let mut session = ReadBench::open();
        for stop in [5e-7, 1e-6, 1.5e-6] {
            session.run_until(&[], Some(stop), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
            if reads {
                for path in ["out", "a", "count", "clk", "r1.r", "i(r1)", "i(v1)", "out"] {
                    ReadBench::read(&session, path);
                }
            }
        }
        format!("{:?}", session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}")))
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn a_read_before_the_run_gives_params_and_carriers() {
    // HIII-08 AC 37: a param or a carrier has its value before the run; a node or a flow is `P0012`
    let mut session = ReadBench::open();
    assert_eq!(ReadBench::read(&session, "r1.r"), TableCell::Real(1e3));
    assert_eq!(ReadBench::read(&session, "count"), TableCell::Integer(0));
    assert_eq!(ReadBench::read(&session, "level"), TableCell::Integer(0));
    session.drive("level", HostValue::Integer(3), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(ReadBench::read(&session, "level"), TableCell::Integer(3));
    assert_eq!(ReadBench::refusal(&session, "out"), "P0012");
    assert_eq!(ReadBench::refusal(&session, "i(r1)"), "P0012");
}

#[test]
fn a_set_where_the_run_is_suspended_shows_after_the_instant_it_makes() {
    // HIII-08 AC 32: a read is of the instant `(t, n)`, and a `set` there is due at `(t, n + 1)`: the same for the param a
    // device holds and for the one of the stage around it, which no net holds, printed or not
    for print in [&["a"][..], &["a", "stage.r"][..]] {
        let mut session = ReadBench::open_printing(STAGE, print);
        session.set("stage.r", HostValue::Real(2e3), At::Time(5e-7)).unwrap_or_else(|f| panic!("{f}"));
        let both = |session: &Session| (ReadBench::read(session, "stage.r"), ReadBench::read(session, "stage.inner.r"));
        let resistance = |value: f64| (TableCell::Real(value), TableCell::Real(value));
        session.run_until(&[], Some(1e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(both(&session), resistance(2e3), "the timed set was done on the way");
        for value in [3e3, 4e3] {
            session.set("stage.r", HostValue::Real(value), At::Now).unwrap_or_else(|f| panic!("{f}"));
            assert_eq!(both(&session), resistance(2e3), "nothing happened since the stop");
        }
        session.run_until(&[], Some(1.5e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(both(&session), resistance(4e3));
        // 1 V over 4 kOhm
        let TableCell::Real(current) = ReadBench::read(&session, "i(stage.inner)") else { panic!("a real") };
        ToleranceContract::DC_CURRENT.assert(&Point::new("stage", "i(stage.inner)", Coordinate::Time(1.5e-6)), 2.5e-4, current);
    }
}

#[test]
fn a_read_of_a_let_that_panicked_is_e0105_and_nothing_else_of_the_run_fails() {
    // §21 rule 6: the index is 5 from 0.5 us to 1.5 us. 1.25 us is the product of its tick to the last bit, the time a wait is told at
    let source = "module Cell() { signal n: Bit<u8> = 1; let bad = [1.0, 2.0][n]; let good = n as f64 + 1.0; }\n\
digital for Cell { on at(0.5u) { n <- 5; } on at(1.5u) { n <- 0; } }\nmodule Top() { let cell = Cell(); }\n";
    let mut session = ReadBench::open_printing(source, &["cell.bad", "cell.good"]);
    session.run_until(&[], Some(1.25e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    match session.read("cell.bad") {
        Err(Failure::Host { code: "E0105", message }) => assert!(message.contains("Top.cell.bad") && message.contains("t = 1.25e-6 s") && message.contains("out of range"), "{message}"),
        other => panic!("expected E0105, found {other:?}"),
    }
    assert_eq!(session.read("cell.good").unwrap_or_else(|f| panic!("{f}")), TableCell::Real(6.0));
    session.run_until(&[], Some(1.8e-6), &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(session.read("cell.bad").unwrap_or_else(|f| panic!("{f}")), TableCell::Real(1.0));
}
