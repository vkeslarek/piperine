//! Scope: a number given to an `Option<f64>` param is `Some(number)` at every door of a Rust host: the request's numbers and
//! texts, the values of a run on a compiled design, `set` before a run and on a live one, and a sweep; `None` is `none`, and an
//! `Option` of a composite takes no number. A source of `dc.unwrap_or(1.0)` volts shows what the param holds.

use std::path::Path;

use piperine_api::batch::{BatchOptions, Sweep, SweepAxis, Unwatched};
use piperine_api::{At, CompiledDesign, Failure, HostValue, Project, RequestOverrides, RunSpec, Session, Table, TableCell, Wait};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The source across a resistor; `Pair` holds an `Option` of a bundle.
const DESIGN: &str = "\
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Source(p: Electrical, n: Electrical) { dc: Option<f64>; }
analog for Source { v(p, n) +> dc.unwrap_or(1.0); }
struct Gains { low: f64, high: f64 }
pub module Pair(p: Electrical, n: Electrical) { g: Option<Gains>; }
analog for Pair { i(p, n) +> v(p, n) * 0.0; }
module Top() {
    signal a: Electrical;
    let v1 = Source(a, gnd);
    let r1 = Resistor(a, gnd) { r: 1k };
    let pair = Pair(a, gnd);
}
";

/// The design of this module on disk, and what a host reads of it.
struct Sources {
    /// The project of the file.
    project: Project,
    /// Where the file is, held while the project is read.
    _directory: tempfile::TempDir,
}

impl Sources {
    /// The design written to a temporary file.
    fn open() -> Sources {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("sources.msl");
        std::fs::write(&file, DESIGN).expect("write");
        let project = Project::file(Path::new(&file)).unwrap_or_else(|f| panic!("{f}"));
        Sources { project, _directory: directory }
    }

    /// The request of an operating point of `Top` printing `a`, with `overrides`.
    fn request(&self, overrides: RequestOverrides) -> RunSpec {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: overrides.analysis.clone().or(Some("op".into())), print: vec!["a".into()], ..overrides };
        self.project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The session of `spec`.
    fn session(&self, spec: &RunSpec) -> Result<Session, Failure> {
        Session::open(&self.project, spec, &CompileCache::shared().settings())
    }

    /// The volts of `a` in the operating point of `session`.
    fn volts(mut session: Session) -> f64 {
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        Sources::of_node(&table)
    }

    /// The volts of `a` in `table`.
    fn of_node(table: &Table) -> f64 {
        let row = table.rows.iter().find(|row| row[0] == TableCell::Text("Top.a".into())).unwrap_or_else(|| panic!("no `Top.a` in {table:?}"));
        Sources::real(&row[1])
    }

    /// The real `cell` holds.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// `got` is `wanted`, as the door `door` gave it.
    fn assert_volts(got: f64, wanted: f64, door: &str) {
        assert!((got - wanted).abs() < 1e-9, "{door}: {got} V, wanted {wanted} V");
    }
}

/// The numbers and the texts of a request.
#[test]
fn a_number_of_a_request_is_some_and_the_text_none_is_none() {
    let sources = Sources::open();
    let numbers = sources.request(RequestOverrides { params: vec![("v1.dc".into(), 2.5)], ..RequestOverrides::default() });
    Sources::assert_volts(Sources::volts(sources.session(&numbers).unwrap_or_else(|f| panic!("{f}"))), 2.5, "a number of the request");
    for (text, wanted) in [("2.5", 2.5), ("Some(2.5)", 2.5), ("None", 1.0)] {
        let texts = sources.request(RequestOverrides { param_texts: vec![("v1.dc".into(), text.into())], ..RequestOverrides::default() });
        Sources::assert_volts(Sources::volts(sources.session(&texts).unwrap_or_else(|f| panic!("{f}"))), wanted, text);
    }
}

/// The values of a run on a compiled design and of a `set` before the run.
#[test]
fn a_value_of_a_compiled_design_and_of_a_set_is_some() {
    let sources = Sources::open();
    let spec = sources.request(RequestOverrides::default());
    let design = CompiledDesign::build(&sources.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    for (value, wanted) in [(HostValue::Real(2.5), 2.5), (HostValue::Integer(3), 3.0), (HostValue::Text("None".into()), 1.0)] {
        let given = spec.with_values(&design, &[("v1.dc".to_string(), value.clone())]).unwrap_or_else(|f| panic!("{f}"));
        let variant = design.variant(&given).unwrap_or_else(|f| panic!("{f}"));
        let session = variant.session(&given).unwrap_or_else(|f| panic!("{f}"));
        Sources::assert_volts(Sources::volts(session), wanted, &format!("a run of {value:?}"));
        let mut session = sources.session(&spec).unwrap_or_else(|f| panic!("{f}"));
        session.set("v1.dc", value.clone(), At::Start).unwrap_or_else(|f| panic!("{f}"));
        Sources::assert_volts(Sources::volts(session), wanted, &format!("a set of {value:?}"));
    }
}

/// A `set` of a suspended transient, at once and at a later time.
#[test]
fn a_set_of_a_live_run_takes_a_number_now_and_later() {
    let sources = Sources::open();
    let spec = sources.request(RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), max_step: Some(5e-8), print_step: Some(1e-7), ..RequestOverrides::default() });
    let mut session = sources.session(&spec).unwrap_or_else(|f| panic!("{f}"));
    session.run_until(&[Wait::Time(2e-7)], None, &mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    session.set("v1.dc", HostValue::Real(2.0), At::Now).expect("a set now");
    session.set("v1.dc", HostValue::Real(3.0), At::Time(6e-7)).expect("a set later");
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    for row in table.rows.iter() {
        let (time, volts) = (Sources::real(&row[0]), Sources::real(&row[1]));
        let wanted = match time {
            early if early < 1.5e-7 => 1.0,
            middle if middle > 2.5e-7 && middle < 5.5e-7 => 2.0,
            late if late > 6.5e-7 => 3.0,
            _ => continue,
        };
        Sources::assert_volts(volts, wanted, &format!("at {time:e} s"));
    }
}

/// The values of a sweep's axis.
#[test]
fn a_sweep_takes_numbers_and_none() {
    let sources = Sources::open();
    let spec = sources.request(RequestOverrides::default());
    let design = CompiledDesign::build(&sources.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let values = vec![HostValue::Text("None".into()), HostValue::Real(2.0), HostValue::Real(3.0)];
    let axis = SweepAxis::Values { param: "v1.dc".into(), values };
    let table = Sweep { axes: vec![axis] }.run(&design, &spec, &BatchOptions::default(), &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
    let volts: Vec<f64> = table.rows.iter().filter(|row| row[1] == TableCell::Text("Top.a".into())).map(|row| Sources::real(&row[2])).collect();
    assert_eq!(volts.len(), 3, "{table:?}");
    for (got, wanted) in volts.into_iter().zip([1.0, 2.0, 3.0]) {
        Sources::assert_volts(got, wanted, "a point of the sweep");
    }
}

/// An `Option` of a bundle is set by its leaves.
#[test]
fn a_number_given_to_an_option_of_a_composite_is_refused() {
    let sources = Sources::open();
    let mut session = sources.session(&sources.request(RequestOverrides::default())).unwrap_or_else(|f| panic!("{f}"));
    match session.set("pair.g", HostValue::Real(2.0), At::Start) {
        Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("composite param"), "{message}"),
        other => panic!("a refusal with E0802, found {other:?}"),
    }
}
