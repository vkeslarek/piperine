//! Reading any path of a session, before the run and where it is suspended (T25). A read is compared with the cell the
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
pub module Capacitor(p: Electrical, n: Electrical) { c: f64 = 1n; }\n\
analog for Capacitor { i(p, n) +> ddt(c * v(p, n)); }\n\
module Clock(out clk: Bit = false) {}\n\
digital for Clock { on clk.changed() { clk <- !clk after 100n; } }\n\
module Counter(in clk: Bit, out count: Bit<u8> = 0) {}\n\
digital for Counter { on clk.rise() { count <- count + 1; } }\n\
module Top(in level: Bit<u8> = 0) {\n signal a: Electrical;\n signal out: Electrical;\n signal clk: Bit;\n signal count: Bit<u8>;\n\
 let v1 = Source(a, gnd) { dc: 1.0 };\n let r1 = Resistor(a, out) { r: 1k };\n let c1 = Capacitor(out, gnd);\n\
 let osc = Clock(clk);\n let ctr = Counter(clk, count);\n}\n";

/// The sessions of the tests.
struct ReadBench;

impl ReadBench {
    /// A transient of `DESIGN` to 2 us that prints `out` and `count`.
    fn open() -> Session {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, DESIGN).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(2e-6), max_step: Some(1e-8), print: vec!["out".into(), "count".into()], ..RequestOverrides::default() };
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
