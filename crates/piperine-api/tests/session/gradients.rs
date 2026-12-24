//! The gradients of a session: which params have one, what a request refuses, the entries of the records and the columns of the table.

use std::path::{Path, PathBuf};

use piperine_api::{
    Advanced, At, CompileStage, Failure, GradientAvailability, GradientEntry, Gradients, HostValue, Metadata, NoGradient, NoGradientReason, Project, Record, RecordField,
    RequestAnalysis, RequestGrid, RequestOverrides, RunSpec, Session, SessionBuilt, Table, TableCell,
};
use piperine_api::fusion::FusionOff;
use piperine_parity::compile_cache::{CompileCache, FreshCache};
use piperine_parity::contract::ToleranceContract;
use piperine_parity::sinks::{Ignore, Kept};
use piperine_transpile::{Settings, Transpiler};

/// A param for each reason a param has no gradient: `r` has one; `mode` only selects; `rating` is read by its `where` alone; `size` is
/// structural; `copies` is no `f64`; `watchdog` is of a foreign library, which is not there, so that a design that opened it
/// would fail; `spare.r` is the one a request excludes.
const REASONS: &str = "\
struct Pins {
    out drive: Bit = false,
}
#[link(\"/nonexistent/libnothing.so\", model = \"core\")]
extern \"cosim\" module Core(io: Pins) { watchdog: f64 = 10.0; }
module Vdc(p: Electrical) { dc: f64 = 1.0; }
analog for Vdc { v(p) +> dc; }
module Load(p: Electrical) {
    r: f64 = 1k where r > 0.0;
    mode: f64 = 1.0;
    rating: f64 = 5.0 where rating > 0.0;
    copies: u32 = 1;
}
analog for Load {
    if mode > 0.5 { i(p, gnd) +> v(p) * (copies as f64) / r; } else { i(p, gnd) +> v(p) / 2k; }
}
module Bank(p: Electrical) {
    size: u32 = 2;
    for k in 0..size { let load = Load(p); }
}
module Top() {
    signal a: Electrical;
    signal io: Pins;
    let source = Vdc(a);
    let load = Load(a);
    let spare = Load(a);
    let bank = Bank(a);
    let core = Core(io);
}
";

/// A design written to a directory of its own, and a request of it.
struct WrittenDesign {
    /// The directory, removed when the test ends.
    _directory: tempfile::TempDir,
    /// The project of the file.
    project: Project,
}

impl WrittenDesign {
    /// The design `text`, whose top is `Top`.
    fn of(text: &str) -> WrittenDesign {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        WrittenDesign { _directory: directory, project }
    }

    /// The request `overrides` of `Top`.
    fn spec(&self, overrides: RequestOverrides) -> RunSpec {
        self.project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The operating point of `Top` with `gradients` and `excluded`.
    fn point(&self, gradients: &[&str], excluded: &[&str]) -> RunSpec {
        self.spec(RequestOverrides { analysis: Some("op".into()), gradients: Written::list(gradients), exclude_gradients: Written::list(excluded), ..RequestOverrides::default() })
    }

    /// The metadata of the design for `spec`, for which nothing may compile.
    fn metadata(&self, spec: &RunSpec) -> Result<Metadata, Failure> {
        Session::describe(&self.project, spec, &|| panic!("nothing compiles")).map(|(_, metadata)| metadata)
    }

    /// The refusal of `spec`, which comes before anything compiles: the compiler named is not there.
    fn refusal(&self, spec: &RunSpec) -> (String, String) {
        let settings = Settings::new(Some(PathBuf::from("/nonexistent/bin/rustc")), PathBuf::from("/nonexistent/cache"));
        Written::coded(Session::open(&self.project, spec, &settings).map(|_| "a session"))
    }
}

/// What the tests write by hand.
struct Written;

impl Written {
    /// `entries` as a request holds them.
    fn list(entries: &[&str]) -> Vec<String> {
        entries.iter().map(|entry| entry.to_string()).collect()
    }

    /// The code and the message of the refusal `found` is.
    fn coded<T>(found: Result<T, Failure>) -> (String, String) {
        match found {
            Err(Failure::Host { code, message }) => (code.to_string(), message),
            Err(other) => panic!("a refusal of the host, found {other}"),
            Ok(_) => panic!("a refusal, found a result"),
        }
    }
}

/// A run of the project `tests/e2e/gradients`, whose designs state their derivatives.
struct GradientRun {
    /// The session, which has run.
    session: Session,
    /// Its table.
    table: Table,
    /// Its records.
    records: Vec<Record>,
}

impl GradientRun {
    /// The project.
    fn project() -> Project {
        Project::at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/gradients")).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The run `name` with `overrides`, opened.
    fn open(name: &str, overrides: RequestOverrides) -> Session {
        let project = GradientRun::project();
        let spec = project.request(Some(name), &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The run `name` by `params`, run.
    fn by(name: &str, params: &[&str]) -> GradientRun {
        GradientRun::of(GradientRun::open(name, RequestOverrides { gradients: Written::list(params), ..RequestOverrides::default() }))
    }

    /// `session`, run.
    fn of(mut session: Session) -> GradientRun {
        let mut kept = Kept(Vec::new());
        let table = session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        GradientRun { session, table, records: kept.0 }
    }

    /// The gradients of the run.
    fn gradients(&self) -> &Gradients {
        self.session.outcome().gradients.as_ref().expect("a run with `gradients`")
    }

    /// The entries of the run.
    fn entries(&self) -> &[GradientEntry] {
        &self.gradients().entries
    }

    /// The column `name` of the table.
    fn column(&self, name: &str) -> Vec<f64> {
        let at = self.table.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column `{name}` in {:?}", self.table.columns));
        self.table.rows.iter().map(|row| GradientRun::real(&row[at])).collect()
    }

    /// The real a cell holds.
    fn real(cell: &TableCell) -> f64 {
        match cell {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// Holds `found` to `expected` under the contract of a gradient, and to 0 exactly where the closed form is 0.
    fn holds(expected: f64, found: f64, what: &str) {
        if expected == 0.0 {
            assert_eq!(found, 0.0, "{what}");
        } else {
            assert!(ToleranceContract::GRADIENT.holds(expected, found), "{what}: {found:e} is not {expected:e}");
        }
    }

    /// Holds `entry` to the derivative `expected`.
    fn entry_holds(entry: &GradientEntry, expected: f64) {
        let what = format!("d({}.{}.{})/d({}) at {}", entry.instance, entry.stream, entry.field, entry.param, entry.stamp());
        match &entry.value {
            Ok(found) => GradientRun::holds(expected, *found, &what),
            Err(missing) => panic!("{what}: {missing}"),
        }
    }
}

#[test]
fn each_param_says_whether_it_has_a_gradient_and_why_not() {
    // GRD-02: one param per reason, and the words a host prints; nothing compiles for it
    let design = WrittenDesign::of(REASONS);
    let metadata = design.metadata(&design.point(&[], &["spare.r"])).unwrap_or_else(|f| panic!("{f}"));
    let none = GradientAvailability::None;
    let want = [
        ("Top.load.r", GradientAvailability::Available, "yes"),
        ("Top.load.mode", none(NoGradientReason::Selects), "selects"),
        ("Top.load.rating", none(NoGradientReason::DiscreteOnly), "discrete only"),
        ("Top.bank.size", none(NoGradientReason::Structural), "structural"),
        ("Top.load.copies", none(NoGradientReason::NotFloat), "not f64"),
        ("Top.spare.r", none(NoGradientReason::Excluded), "excluded"),
        ("Top.core.watchdog", none(NoGradientReason::Foreign), "foreign"),
    ];
    for (path, gradient, words) in want {
        let found = metadata.params.iter().find(|param| param.path == path).unwrap_or_else(|| panic!("no param `{path}`"));
        assert_eq!(found.gradient, gradient, "{path}");
        assert_eq!(found.gradient.to_string(), words, "{path}");
    }
}

#[test]
fn an_excluded_param_has_no_gradient() {
    // GRD-03 AC 1: the exclusion is of the param named alone, in the metadata, and a request for it is refused with that reason
    let design = WrittenDesign::of(REASONS);
    let metadata = design.metadata(&design.point(&[], &["load.r"])).unwrap_or_else(|f| panic!("{f}"));
    let gradient = |path: &str| metadata.params.iter().find(|param| param.path == path).expect("the param").gradient;
    assert_eq!(gradient("Top.load.r"), GradientAvailability::None(NoGradientReason::Excluded));
    assert_eq!(gradient("Top.spare.r"), GradientAvailability::Available, "the same param of another instance keeps its own");
    let (code, message) = design.refusal(&design.point(&["load.r"], &["Top.load.r"]));
    assert_eq!(code, "E0809");
    assert!(message.contains("`Top.load.r`") && message.contains("`exclude_gradients`"), "{message}");
    // and the metadata of a session says what `describe` says
    let session = GradientRun::open("divider", RequestOverrides { exclude_gradients: Written::list(&["r1.r"]), ..RequestOverrides::default() });
    let found = session.metadata().params.into_iter().find(|param| param.path == "GradientDivider.r1.r").expect("the param");
    assert_eq!(found.gradient, GradientAvailability::None(NoGradientReason::Excluded));
}

#[test]
fn an_exclusion_that_names_no_param_is_e0801() {
    // GRD-03 AC 2: in the listing as in the run
    let design = WrittenDesign::of(REASONS);
    let spec = design.point(&[], &["load.ohms"]);
    let (code, message) = Written::coded(design.metadata(&spec));
    assert_eq!(code, "E0801");
    assert!(message.contains("load.ohms"), "{message}");
    let (code, message) = design.refusal(&spec);
    assert_eq!(code, "E0801");
    assert!(message.contains("load.ohms"), "{message}");
    // a path of `gradients` that names no param is the same mistake
    assert_eq!(design.refusal(&design.point(&["load.ohms"], &[])).0, "E0801");
}

#[test]
fn a_param_with_no_gradient_is_e0809_with_its_reason() {
    // GRD-10: the param by its full path and the reason in words, before anything compiles
    let design = WrittenDesign::of(REASONS);
    for (entry, path, reason) in [
        ("load.mode", "`Top.load.mode`", "only selects"),
        ("load.rating", "`Top.load.rating`", "only discrete values"),
        ("bank.size", "`Top.bank.size`", "structural"),
        ("load.copies", "`Top.load.copies`", "no `f64`"),
        ("core.watchdog", "`Top.core.watchdog`", "instance `Top.core` is a foreign library"),
    ] {
        // a param before it that has one does not hide it
        let spec = design.point(&["load.r", entry], &[]);
        let (code, message) = design.refusal(&spec);
        assert_eq!(code, "E0809", "{entry}: {message}");
        assert!(message.contains(path) && message.contains(reason), "{entry}: {message}");
        // the timed build refuses what the session does
        let settings = CompileCache::shared().settings();
        assert_eq!(Written::coded(Session::open_until(&design.project, &spec, &settings, CompileStage::Plan)).0, "E0809", "{entry}");
    }
}

#[test]
fn an_analysis_with_no_gradient_is_refused_by_name() {
    // GRD-12 AC 3: a host may write the request itself, so the session refuses what the keys of a manifest do
    let design = WrittenDesign::of(REASONS);
    let grid = || RequestGrid::PerDecade(10);
    let (node, source) = (|| "a".to_string(), || "source".to_string());
    let analyses = [
        RequestAnalysis::Ac { from: 1.0, to: 10.0, grid: grid() },
        RequestAnalysis::Tf { input: source(), output: node() },
        RequestAnalysis::Pz { input: source(), output: node() },
        RequestAnalysis::Sensitivity { with_respect_to: vec!["load.r".into()] },
        RequestAnalysis::Noise { output: node(), input: None, from: 1.0, to: 10.0, grid: grid() },
        RequestAnalysis::Pss { period: 1e-3, tstab: 0.0, max_step: None, print_step: None },
        RequestAnalysis::Sp { ports: vec![node()], z0: vec![50.0], from: 1.0, to: 10.0, grid: grid() },
    ];
    for analysis in analyses {
        let name = analysis.name();
        let mut spec = design.point(&["load.r"], &[]);
        spec.analysis = analysis;
        let (code, message) = design.refusal(&spec);
        assert_eq!(code, "P0010", "{name}: {message}");
        assert!(message.contains(&format!("`{name}`")) && message.contains("`gradients`"), "{message}");
    }
}

#[test]
fn a_run_without_the_key_builds_the_design_of_today() {
    // GRD-11: the source of a run with no gradient, by which the cache is keyed, is what a build that knows of none prints; an
    // exclusion alone changes nothing of it, and a request does
    let cache = FreshCache::seeded();
    let project = GradientRun::project();
    let build = |gradients: &[&str], excluded: &[&str]| {
        let overrides = RequestOverrides { gradients: Written::list(gradients), exclude_gradients: Written::list(excluded), ..RequestOverrides::default() };
        let spec = project.request(Some("divider"), &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &cache.settings()).unwrap_or_else(|f| panic!("{f}"))
    };
    let plain = build(&[], &[]);
    let SessionBuilt::Compiled { source } = plain.built() else { panic!("a fresh cache holds no design: {:?}", plain.built()) };
    let transpiler = Transpiler::new(std::sync::Arc::new(Advanced::ir(&plain).clone())).unwrap_or_else(|e| panic!("{e}"));
    let compiled = transpiler.compile(&cache.settings()).unwrap_or_else(|e| panic!("{e}"));
    assert!(compiled.report().cache_hit, "the key of a build with no gradient");
    assert!(matches!(build(&[], &["r1.r"]).built(), SessionBuilt::Cached { source: found } if found == source), "an exclusion is no request");
    assert_eq!(plain.outcome().fusion.decision.reasons(), &[FusionOff::SettleEvent], "the design's own reason alone");
    let asked = build(&["r1.r"], &[]);
    assert!(matches!(asked.built(), SessionBuilt::Compiled { .. }), "partials by a param are another source");
    assert_eq!(asked.outcome().fusion.decision.reasons(), &[FusionOff::SettleEvent, FusionOff::Gradients]);
}

#[test]
fn what_changes_a_param_or_holds_a_value_is_refused_in_a_run_with_gradients() {
    // D24, D39: refused by name with the session as it was, and taken by the same run without the key
    let mut session = GradientRun::open("edge", RequestOverrides { gradients: Written::list(&["source.k"]), ..RequestOverrides::default() });
    let late = Written::coded(session.set("source.k", HostValue::Real(2e3), At::Time(1e-4)));
    let force = Written::coded(session.force("late", HostValue::Bool(true), At::Start));
    let release = Written::coded(session.release("late", At::Start));
    for ((code, message), action) in [(late, "the set of `source.k`"), (force, "the force of `late`"), (release, "the release of `late`")] {
        assert_eq!(code, "P0010", "{message}");
        assert!(message.contains(action) && message.contains("`gradients`"), "{message}");
    }
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let mut plain = GradientRun::open("edge", RequestOverrides::default());
    plain.set("source.k", HostValue::Real(2e3), At::Time(1e-4)).unwrap_or_else(|f| panic!("{f}"));
}
