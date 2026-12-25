//! Scope: a number given to an `Option<f64>` param is `Some(number)` at every door of a Rust host: the request's numbers and
//! texts, the values of a run on a compiled design, `set` before a run and on a live one, and a sweep; `None` is `none`, and an
//! `Option` of a composite takes no number. A source of `dc.unwrap_or(1.0)` volts shows what the param holds. An `Option`
//! takes the numbers its value type takes; a distribution and a search move an `Option<f64>` that holds a value, and it has
//! no gradient.

use std::path::Path;

use piperine_api::batch::{BatchOptions, BatchSink, PointResult, Sweep, SweepAxis, Unwatched};
use piperine_api::{Distribution, DrawScope, Method, MonteCarlo, Optimize, Spread, Vary};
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
    /// The design of the sources, written to a temporary file.
    fn open() -> Sources {
        Sources::of(DESIGN)
    }

    /// The design `design`, written to a temporary file.
    fn of(design: &str) -> Sources {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("sources.msl");
        std::fs::write(&file, design).expect("write");
        let project = Project::file(Path::new(&file)).unwrap_or_else(|f| panic!("{f}"));
        Sources { project, _directory: directory }
    }

    /// The request of an operating point of `Top` printing `a`, with `overrides`.
    fn request(&self, overrides: RequestOverrides) -> RunSpec {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: overrides.analysis.clone().or(Some("op".into())), print: if overrides.print.is_empty() { vec!["a".into()] } else { overrides.print.clone() }, ..overrides };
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
    let numbers = sources.request(RequestOverrides { params: vec![("v1.dc".into(), HostValue::Real(2.5))], ..RequestOverrides::default() });
    Sources::assert_volts(Sources::volts(sources.session(&numbers).unwrap_or_else(|f| panic!("{f}"))), 2.5, "a number of the request");
    for (text, wanted) in [("2.5", 2.5), ("Some(2.5)", 2.5), ("None", 1.0)] {
        let texts = sources.request(RequestOverrides { params: vec![("v1.dc".into(), HostValue::Text(text.into()))], ..RequestOverrides::default() });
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

/// An `Option` and a plain param of a flag and of a count, each behind a source.
const TYPES: &str = "\
pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Flag(p: Electrical, n: Electrical) { armed: bool = false; }
analog for Flag { v(p, n) +> if armed { 2.0 } else { 1.0 }; }
pub module MaybeFlag(p: Electrical, n: Electrical) { armed: Option<bool>; }
analog for MaybeFlag { v(p, n) +> if armed.unwrap_or(false) { 2.0 } else { 1.0 }; }
pub module Count(p: Electrical, n: Electrical) { count: u8 = 0; }
analog for Count { v(p, n) +> if count == 3 { 2.0 } else { 1.0 }; }
pub module MaybeCount(p: Electrical, n: Electrical) { count: Option<u8>; }
analog for MaybeCount { v(p, n) +> if count.unwrap_or(0) == 3 { 2.0 } else { 1.0 }; }
module Top() {
    signal a: Electrical;
    signal b: Electrical;
    signal c: Electrical;
    signal d: Electrical;
    let flag = Flag(a, gnd);
    let maybe_flag = MaybeFlag(b, gnd);
    let count = Count(c, gnd);
    let maybe_count = MaybeCount(d, gnd);
    let r1 = Resistor(a, gnd) { r: 1k };
    let r2 = Resistor(b, gnd) { r: 1k };
    let r3 = Resistor(c, gnd) { r: 1k };
    let r4 = Resistor(d, gnd) { r: 1k };
}
";

/// Half of an `Option<f64>` source, judged at 1 us: the margin is largest at 1.5 V out, a source of 3 V.
const DRAWN: &str = "\
pub module Resistor(p: Electrical, n: Electrical) { r: f64 = 1e3 where r > 0.0; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
pub module Source(p: Electrical, n: Electrical) { dc: Option<f64>; }
analog for Source { v(p, n) +> dc.unwrap_or(1.0); }
module Top() {
    signal vin: Electrical;
    signal mid: Electrical;
    let v1 = Source(vin, gnd);
    let r1 = Resistor(vin, mid);
    let r2 = Resistor(mid, gnd);
}
digital for Top {
    on at(1u) {
        target(\"near_margin\", 0.1 - (v(mid) - 1.5).abs());
    }
}
";

/// The values and the output voltage of each point a batch handed its sink.
#[derive(Default)]
struct Outputs(Vec<(f64, f64)>);

impl BatchSink for Outputs {
    /// Takes the value the point gave and the last `Top.mid` of its transient.
    fn point(&mut self, _index: u32, values: &[(String, HostValue)], result: &Result<PointResult, Failure>) {
        let table = &result.as_ref().unwrap_or_else(|f| panic!("{f}")).table;
        let last = table.rows.iter().last().expect("a row");
        let given = match values.first() {
            Some((_, HostValue::Real(value))) => *value,
            other => panic!("a real value, found {other:?}"),
        };
        self.0.push((given, Sources::real(&last[1])));
    }
}

/// A design of one of the texts of this module, and a transient of it that prints `mid`.
struct Drawn {
    /// The design on disk.
    sources: Sources,
    /// Its request.
    spec: RunSpec,
    /// The design built.
    design: CompiledDesign,
}

impl Drawn {
    /// The source `v1.dc` given `params`, built.
    fn of(params: &[(&str, f64)]) -> Drawn {
        let sources = Sources::of(DRAWN);
        let params = params.iter().map(|(path, value)| (path.to_string(), piperine_api::HostValue::Real(*value))).collect();
        let spec = sources.request(RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), print: vec!["mid".into()], params, ..RequestOverrides::default() });
        let design = CompiledDesign::build(&sources.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        Drawn { sources, spec, design }
    }

    /// Two draws of `v1.dc` around its value with no spread.
    fn draws() -> MonteCarlo {
        let vary = Vary { param: "v1.dc".into(), distribution: Distribution::Normal { spread: Spread::Absolute(0.0) }, per: DrawScope::Instance };
        MonteCarlo { draws: 2, seed: 1, vary: vec![vary], constraints: Vec::new() }
    }

    /// The search of `v1.dc` for the largest margin.
    fn search(method: Method) -> Optimize {
        Optimize {
            vary: vec!["v1.dc".into()],
            objectives: vec!["near_margin".into()],
            constraints: Vec::new(),
            combine: Default::default(),
            method,
            objective: Default::default(),
            max_iterations: 0,
        }
    }
}

/// The refusals the tests read.
struct Refusal;

impl Refusal {
    /// The message of the refusal of `result`, which has `code`.
    fn of<T>(result: Result<T, Failure>, code: &str) -> String {
        match result {
            Err(Failure::Host { code: found, message }) if found == code => message,
            Err(other) => panic!("{code}, found {other}"),
            Ok(_) => panic!("{code}, found a result"),
        }
    }
}

/// A flag and a count: `set`, the request and a `dc` sweep take and refuse the same numbers.
#[test]
fn an_option_takes_the_numbers_its_value_type_takes() {
    let sources = Sources::of(TYPES);
    let spec = sources.request(RequestOverrides { print: vec!["a".into(), "b".into(), "c".into(), "d".into()], ..RequestOverrides::default() });
    let cases: [(&str, &str, &[f64], &[f64]); 2] = [("flag.armed", "maybe_flag.armed", &[0.0, 1.0], &[2.0, 0.5]), ("count.count", "maybe_count.count", &[3.0, 0.0], &[1.5, 256.0, -1.0])];
    for (plain, optional, taken, refused) in cases {
        for (param, value) in [plain, optional].iter().flat_map(|param| taken.iter().map(move |value| (*param, *value))) {
            let mut session = sources.session(&spec).unwrap_or_else(|f| panic!("{f}"));
            session.set(param, HostValue::Real(value), At::Start).unwrap_or_else(|f| panic!("set {param} = {value}: {f}"));
            session.run(&mut Ignore).unwrap_or_else(|f| panic!("run {param} = {value}: {f}"));
        }
        for (param, value) in [plain, optional].iter().flat_map(|param| refused.iter().map(move |value| (*param, *value))) {
            let mut session = sources.session(&spec).unwrap_or_else(|f| panic!("{f}"));
            let set = session.set(param, HostValue::Real(value), At::Start).and_then(|()| session.run(&mut Ignore).map(drop));
            Refusal::of(set, "E0802");
            let numbers = RequestOverrides { params: vec![(param.into(), HostValue::Real(value))], print: vec!["a".into()], ..RequestOverrides::default() };
            let request = sources.session(&sources.request(numbers)).and_then(|mut session| session.run(&mut Ignore));
            Refusal::of(request, "E0802");
            let swept = RequestOverrides { analysis: Some("dc".into()), sweep: Some(param.into()), from: Some(value), to: Some(value), step: Some(1.0), print: vec!["a".into()], ..RequestOverrides::default() };
            let sweep = sources.session(&sources.request(swept)).and_then(|mut session| session.run(&mut Ignore));
            Refusal::of(sweep, "E0802");
        }
    }
}

/// A draw with no spread is the value itself, half of which is out.
#[test]
fn a_draw_is_centred_on_the_value_of_the_option() {
    let drawn = Drawn::of(&[("v1.dc", 3.0)]);
    let mut outputs = Outputs::default();
    let report = Drawn::draws().run(&drawn.design, &drawn.spec, &BatchOptions::default(), &mut outputs).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(report.draws.len(), 2);
    assert_eq!(outputs.0.len(), 2);
    for (given, out) in outputs.0 {
        assert_eq!(given, 3.0);
        Sources::assert_volts(out, 1.5, "half of the drawn source");
    }
}

/// The search ends at the source of 3 V.
#[test]
fn a_search_moves_the_value_of_the_option() {
    let drawn = Drawn::of(&[("v1.dc", 2.0)]);
    let report = Drawn::search(Method::default()).run(&drawn.design, &drawn.spec, &BatchOptions::default(), &mut Unwatched).unwrap_or_else(|f| panic!("{f}"));
    let (path, best) = &report.best[0];
    assert_eq!(path, "Top.v1.dc");
    assert!((best - 3.0).abs() < 1e-3, "{best}");
}

/// `none` is no centre and no start.
#[test]
fn an_option_that_holds_no_value_is_neither_drawn_nor_searched() {
    let drawn = Drawn::of(&[]);
    let drawing = Drawn::draws().run(&drawn.design, &drawn.spec, &BatchOptions::default(), &mut Unwatched);
    assert_eq!(Refusal::of(drawing, "P0010"), "`Top.v1.dc` is `none` and has no value to draw around");
    let search = Drawn::search(Method::default()).run(&drawn.design, &drawn.spec, &BatchOptions::default(), &mut Unwatched);
    assert_eq!(Refusal::of(search, "P0010"), "`vary` names `Top.v1.dc`, which is `none` and has no value to start from");
}

/// A gradient with respect to an `Option` is refused by name.
#[test]
fn an_option_has_no_gradient() {
    let drawn = Drawn::of(&[("v1.dc", 2.0)]);
    let asked = RequestOverrides { gradients: vec!["v1.dc".into()], print: vec!["mid".into()], params: vec![("v1.dc".into(), HostValue::Real(2.0))], ..RequestOverrides::default() };
    let session = drawn.sources.session(&drawn.sources.request(asked));
    assert!(Refusal::of(session, "E0809").contains("Top.v1.dc"));
    let search = Drawn::search(Method::Gradient).run(&drawn.design, &drawn.spec, &BatchOptions::default(), &mut Unwatched);
    assert!(Refusal::of(search, "E0809").contains("Top.v1.dc"));
}
