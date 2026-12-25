//! Initial values over params (§5.1.5, §6 rule 6; Appendix B.2.1 row 10): a value of a param, so a host's write of the param before a
//! run moves what the carrier starts at, in a session, in each point of a batch and in a fused unit, with one body for every instance.
//! Each expected value is a closed form of the design.
#![cfg(unix)]

use piperine_api::{At, BatchOptions, CompiledDesign, Failure, HostValue, Project, RequestOverrides, Session, Sweep, SweepAxis, Table, TableCell, Unwatched};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `kept = seed + (3 * twice + 1)` with `twice = 2 * seed` unless given: `7 * seed + 1`, so 15 for `a` and 36 for `b`.
const HELD: &str = "\
module Holder(out kept: Bit<f64>) {
    seed: f64 = 2.0;
    twice: f64 = 2.0 * seed;
    signal held: Bit<f64> = seed;
    signal more: Bit<f64> = 3.0 * twice + 1.0;
    kept = held + more;
}
module Top() {
    signal x: Bit<f64>;
    signal y: Bit<f64>;
    let a = Holder(x);
    let b = Holder(y) { seed: 5.0 };
}
";

/// A counter of the rises of a 100 MHz clock that starts at `first`, and a step that reads it: one fused domain. The first rise is at 5 ns,
/// so 10 rises are past at 100 ns.
const COUNTED: &str = "\
module Osc(out clk: Bit = false) { f: f64 = 100M where f > 0.0; }
digital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }
module Src(in clk: Bit, out q: Bit<u32> = first) { first: u32 = 7; }
digital for Src { on clk.rise() { q <- q + 1; } }
module Step(in a: Bit<u32>, out y: Bit<u32>) { y = a + 1000; }
module Top() {
    signal clk: Bit;
    signal n: Bit<u32>;
    signal m: Bit<u32>;
    let osc = Osc(clk);
    let src = Src(clk, n);
    let step = Step(n, m);
}
";

/// `seed` is the length of an array as well as an initial value.
const SHAPED: &str = "\
module Top() {
    seed: i32 = 2;
    signal held: Bit<i32> = seed;
    signal taps: [Bit<u8>; seed] = [0; seed];
}
";

/// The designs of these tests, opened as `Top`.
struct Started;

impl Started {
    /// The project of `design`, in a directory of its own.
    fn project(design: &str) -> (tempfile::TempDir, Project) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("starts.msl");
        std::fs::write(&file, design).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        (directory, project)
    }

    /// A session of `design` for the request of `overrides`.
    fn open(design: &str, overrides: RequestOverrides) -> Session {
        let (_directory, project) = Started::project(design);
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()))
    }

    /// The analysis `analysis` of `Top` that prints `print`.
    fn request(analysis: &str, print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some(analysis.into()), top: Some("Top".into()), print: print.iter().map(|path| path.to_string()).collect(), ..RequestOverrides::default() }
    }

    /// The values of the operating point of `session`, in the order printed.
    fn values(session: &mut Session) -> Vec<TableCell> {
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        table.rows.iter().map(|row| row[1].clone()).collect()
    }

    /// The rows of the transient of `COUNTED` to 100 ns with the writes `writes` of `src.first` before it.
    fn counted(writes: &[i128]) -> Table {
        let request = RequestOverrides { stop: Some(1e-7), max_step: Some(1e-8), print_step: Some(1e-7), ..Started::request("transient", &["n", "m"]) };
        let mut session = Started::open(COUNTED, request);
        for value in writes {
            session.set("src.first", HostValue::Integer(*value), At::Start).unwrap_or_else(|f| panic!("{f}"));
        }
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        assert!(session.outcome().fusion.decision.is_fused(), "{}", session.outcome().fusion.text());
        table
    }
}

#[test]
fn a_set_before_the_run_moves_what_a_carrier_starts_at() {
    let request = || Started::request("op", &["x", "y"]);
    assert_eq!(Started::values(&mut Started::open(HELD, request())), [TableCell::Real(15.0), TableCell::Real(36.0)]);
    let mut session = Started::open(HELD, request());
    session.set("a.seed", HostValue::Real(3.0), At::Start).unwrap_or_else(|f| panic!("{f}"));
    // `7 * 3 + 1`; `b` keeps its own
    assert_eq!(Started::values(&mut session), [TableCell::Real(22.0), TableCell::Real(36.0)]);
    let mut session = Started::open(HELD, request());
    session.set("b.twice", HostValue::Real(1.0), At::Start).unwrap_or_else(|f| panic!("{f}"));
    // `5 + 3 * 1 + 1`
    assert_eq!(Started::values(&mut session), [TableCell::Real(15.0), TableCell::Real(9.0)]);
}

#[test]
fn each_point_of_a_batch_starts_at_its_own_value() {
    // the points run on one compiled design, the later ones on a circuit that ran the earlier
    let seeds = [1.0, 4.0, 2.0];
    let (_directory, project) = Started::project(HELD);
    let spec = project.request(None, &Started::request("op", &["x"])).unwrap_or_else(|f| panic!("{f}"));
    let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let sweep = Sweep { axes: vec![SweepAxis::Values { param: "Top.a.seed".into(), values: seeds.iter().map(|seed| HostValue::Real(*seed)).collect() }] };
    let table = sweep.run(&design, &spec, &BatchOptions::default(), &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
    let swept: Vec<TableCell> = table.rows.iter().map(|row| row.last().expect("a cell").clone()).collect();
    assert_eq!(swept, [TableCell::Real(8.0), TableCell::Real(29.0), TableCell::Real(15.0)], "{table:?}");
    for (seed, point) in seeds.iter().zip(&swept) {
        let cold = RequestOverrides { params: vec![("a.seed".into(), *seed)], ..Started::request("op", &["x"]) };
        assert_eq!(&Started::values(&mut Started::open(HELD, cold))[0], point, "a cold run at {seed}");
    }
}

#[test]
fn a_fused_unit_starts_at_the_value_written() {
    // 7 + 10 rises; with the last write, 20 + 10
    let last = |table: Table| table.rows.last().expect("a row")[1..].to_vec();
    assert_eq!(last(Started::counted(&[])), [TableCell::Integer(17), TableCell::Integer(1017)]);
    assert_eq!(last(Started::counted(&[40, 20])), [TableCell::Integer(30), TableCell::Integer(1030)]);
}

#[test]
fn a_param_that_also_fixes_a_structure_is_still_refused() {
    let mut session = Started::open(SHAPED, Started::request("op", &["held"]));
    match session.set("seed", HostValue::Integer(3), At::Start) {
        Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("structural"), "{message}"),
        other => panic!("E0803, found {other:?}"),
    }
}

#[test]
fn the_metadata_lists_the_params_of_the_source_alone() {
    let session = Started::open(HELD, Started::request("op", &["x"]));
    let params = session.metadata().params;
    assert_eq!(params.iter().map(|param| param.path.as_str()).collect::<Vec<_>>(), ["Top.a.seed", "Top.a.twice", "Top.b.seed", "Top.b.twice"]);
    assert!(params.iter().all(|param| !param.structural), "{params:?}");
}

#[test]
fn a_sensitivity_to_a_param_a_carrier_starts_at_is_refused() {
    // the run does not carry the derivative of a start (§23.3 rule 6), by `sens` as by `gradients`: the number would be a silent zero
    let design = format!("{}analog for Top {{ v(e, gnd) +> x; }}\n", HELD.replace("    signal x:", "    signal e: Electrical;\n    signal x:"));
    let request = RequestOverrides { with_respect_to: vec!["a.seed".into()], ..Started::request("sens", &["e"]) };
    let (_directory, project) = Started::project(&design);
    let spec = project.request(None, &request).unwrap_or_else(|f| panic!("{f}"));
    let outcome = Session::open(&project, &spec, &CompileCache::shared().settings()).and_then(|mut session| session.run(&mut Ignore).map(|_| ()));
    match outcome {
        Err(Failure::Host { code: "E0809", message }) => assert!(message.contains("`Top.a.seed` has no gradient: an initial value reads it"), "{message}"),
        other => panic!("E0809, found {other:?}"),
    }
}
