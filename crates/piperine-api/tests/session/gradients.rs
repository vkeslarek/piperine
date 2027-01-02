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

/// Two instances of one module that each write the stream `target` twice, on a ramp of `k` volts per second.
const ORDER: &str = "\
module Ramp(p: Electrical) { k: f64 = 1k; }
analog for Ramp { v(p) +> k * now(); }
module Judge(a: Electrical) {
    limit: f64 = 2.0;
    gain: f64 = 1.0;
    signal due: Bit = false;
}
digital for Judge {
    on at(100u) {
        emit(\"target\", margin: limit - gain * v(a), scale: gain);
        due <- true after 100u;
    }
    on due.rise() { emit(\"target\", margin: limit - gain * v(a), scale: gain); }
}
module Top() {
    signal a: Electrical;
    let source = Ramp(a);
    let first = Judge(a) { gain: 1.0 };
    let second = Judge(a) { gain: 3.0 };
}
";

/// A record of a struct, an `Option` that holds a real, one that holds nothing and an integer, and a trace of a real.
const SHAPES: &str = "\
struct Point { x: f64, name: u8 }
module Vdc(p: Electrical) { dc: f64 = 1.0; }
analog for Vdc { v(p) +> dc; emit(\"seen\", level: 2.0 * v(p)); }
module Top() {
    k: f64 = 2.0;
    signal a: Electrical;
    let source = Vdc(a);
}
digital for Top {
    on settle() {
        emit(\"mixed\", at: Point { x: k * v(a), name: 3 }, held: Some(k * k), gone: if k > 100.0 { Some(k) } else { None }, count: 7);
    }
}
";

/// Narrow floats in every place: `averager` keeps an `f32` of its own and commits a share of `b` through one, `follower` reads in `analog` a
/// struct that holds an `f16` beside its real, and `source` is of another circuit.
const NARROW: &str = "\
#[derive(Repr, PartialEq)]
struct Pair { level: f64, weight: f16 }
module Vdc(p: Electrical) { dc: f64 = 1.5; }
analog for Vdc { v(p) +> dc; }
module Follower(p: Electrical) {
    level: f64 = 2.0;
    signal pair: Bit<Pair> = Pair { level: 0.0, weight: 1.0 };
}
analog for Follower { v(p) +> pair.level * (pair.weight as f64); }
digital for Follower { on at(1u) { pair <- Pair { level: level, weight: 1.0 }; } }
module Averager(a: Electrical) {
    signal sum: Bit<f32> = 0.0;
    pub signal share: Bit<f64> = 0.0;
}
digital for Averager { on at(1u) { sum <- sum + 0.5; share <- ((v(a) as f32) * 0.25) as f64; } }
module Top() {
    signal a: Electrical;
    signal b: Electrical;
    signal c: Electrical;
    let source = Vdc(a);
    let apart = Vdc(b);
    let averager = Averager(b);
    let follower = Follower(c);
}
digital for Top {
    on at(2u) { emit(\"seen\", source: v(a)); }
    on at(2u) { emit(\"seen_follower\", follower: v(c)); }
    on at(2u) { emit(\"seen_share\", share: averager.share); }
}
";

/// One divider twice, `Narrow` standing for a float: the second reads its lower resistance through it, and its output is followed through it.
const CAST_DIVIDER: &str = "\
module Vdc(p: Electrical) { dc: f64 = 3.0; }
analog for Vdc { v(p) +> dc; }
module Resistor(p: Electrical, n: Electrical) { r: f64 = 1.0e3; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Rounded(p: Electrical) { r: f64 = 1.0e3; }
analog for Rounded { i(p) +> v(p) / ((r as Narrow) as f64); }
module Follower(sense: Electrical, p: Electrical) {}
analog for Follower { v(p) +> (v(sense) as Narrow) as f64; }
module Top() {
    load: f64 = 1234.5678;
    signal top: Electrical;
    signal plain: Electrical;
    signal rough: Electrical;
    signal cast: Electrical;
    let source = Vdc(top);
    let first = Resistor(top, plain);
    let lower = Resistor(plain, gnd) { r: load };
    let second = Resistor(top, rough);
    let rounded = Rounded(rough) { r: load };
    let follower = Follower(rough, cast);
}
digital for Top { on settle() { emit(\"seen\", plain: v(plain), cast: v(cast)); } }
";

/// A param derived through an `f16`, and one derived through an integer beside the param itself.
const DERIVED_BY_CASTS: &str = "\
module Vdc(p: Electrical) { dc: f64 = 1.0; beside: f64 = 0.0; }
analog for Vdc { v(p) +> dc + beside; }
module Top() {
    load: f64 = 2.0;
    whole: f64 = 2.5;
    signal a: Electrical;
    signal b: Electrical;
    let rounded = Vdc(a) { dc: (load as f16) as f64 };
    let counted = Vdc(b) { dc: (whole as u8) as f64, beside: whole };
}
digital for Top { on settle() { emit(\"seen\", counted: v(b)); } }
";

/// An instance of two params: a cast rounds `p1` on its way to a variable and `p1` is cast to an integer by a reaction; `p2` is the
/// resistance to ground, which with the 1k above it divides 3 V.
const CAST_BESIDE_A_PARAM: &str = "\
module Vdc(p: Electrical) { dc: f64 = 3.0; }
analog for Vdc { v(p) +> dc; }
module Resistor(p: Electrical, n: Electrical) { r: f64 = 1.0e3; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Two(p: Electrical) { p1: f64 = 2.5; p2: f64 = 1.0e3; signal counted: Bit<u8> = 0u8; }
analog for Two {
    let narrow = (p1 as f32) as f64;
    i(p) +> v(p) / p2;
}
digital for Two { on settle() { counted <- p1 as u8; } }
module Top() {
    signal a: Electrical;
    signal b: Electrical;
    let source = Vdc(a);
    let upper = Resistor(a, b);
    let two = Two(b);
}
";

/// A chain of defaults, `g = 1 / r` and `g2 = 2 g`, the conductance being `g2`: `fed` takes its `r` from `k`, `both` binds nothing, and 1 A
/// into `x` gives `v(x) = 1 / (2 / k + 2 / r)`.
const DEFAULTS: &str = "\
module R(a: Electrical) { r: f64 = 2.0; g: f64 = 1.0 / r; g2: f64 = 2.0 * g; }
analog for R { i(a, gnd) +> v(a, gnd) * g2; }
module Top() {
    k: f64 = 4.0;
    signal x: Electrical;
    let fed = R(x) { r: k };
    let both = R(x);
}
analog for Top { i(x, gnd) +> -1.0; }
digital for Top { on settle() { emit(\"seen\", x: v(x)); } }
";

/// A signal the `analog` block defines, for which the solver holds no unknown.
const DEFINED_SIGNAL: &str = "\
module Vdc(p: Electrical) { dc: f64 = 1.0; }
analog for Vdc { v(p) +> dc; }
module Top() {
    signal a: Electrical;
    signal square: VSignal;
    let source = Vdc(a) { dc: 1.5 };
}
analog for Top { v(square) +> 2.0 * v(a) * v(a); }
";

/// Signals that only the host reads, each over the past of a node of a filter that a ramp of `k` volts per second drives.
const DEFINED_HISTORIES: &str = "\
module Ramp(p: Electrical) { k: f64 = 1M; }
analog for Ramp { v(p) +> k * now(); }
module Top() {
    signal s: Electrical;
    signal a: Electrical;
    signal rate: VSignal;
    signal before: VSignal;
    signal smooth: VSignal;
    signal last: VSignal;
    let source = Ramp(s);
}
analog for Top {
    i(s, a) +> v(s, a) / 1k;
    i(a) +> 1e-10 * ddt(a);
    v(rate) +> ddt(a);
    v(before) +> delay(a, 0.1u);
    v(smooth) +> convolve(a, |lag| (lag - 0.05u).max(0.0), 1.0, |f| (1.0, 0.0));
    v(last) +> last_accepted(a).unwrap_or(0.0);
}
";

/// An array of nets no run can list, with one element written from a value that has a derivative.
const LONG_ARRAY: &str = "\
module Vdc(p: Electrical) { dc: f64 = 1.0; }
analog for Vdc { v(p) +> dc; }
module Top() {
    signal a: Electrical;
    signal bus: [Bit<f64>; 1 << 28] = [0.0; 1 << 28];
    let source = Vdc(a);
}
digital for Top { on at(1u) { bus[1000000] <- 3.0 * v(a); } }
";

/// A net written from a value with no derivative, and written again from one that has it.
const WRITTEN_AGAIN: &str = "\
module Vdc(p: Electrical) { dc: f64 = 1.0; }
analog for Vdc { v(p) +> dc; }
module Top() {
    signal a: Electrical;
    signal rough: Bit<f64> = 0.0;
    signal seen: Bit<f64> = 0.0;
    let source = Vdc(a) { dc: 2.0 };
}
digital for Top {
    on at(1u) { rough <- (v(a) as f32) as f64; }
    on at(2u) { seen <- 3.0 * rough; }
    on at(3u) { emit(\"doubted\", seen: seen); }
    on at(4u) { seen <- 5.0 * v(a); }
    on at(5u) { emit(\"written\", seen: seen); }
}
";

/// Two params derived by functions that refuse a value a fifth over the one the param has.
const REFUSES_FAR_VALUES: &str = "\
module Vdc(p: Electrical) { dc: f64 = 1.0; }
analog for Vdc { v(p) +> dc; }
fn near(x: f64) -> f64 { if x > 2.4 { panic(\"too far\") } else { 3.0 * x } }
fn still(x: f64) -> f64 { if x > 2.4 { panic(\"too far\") } else { 1.5 } }
module Top() {
    load: f64 = 2.0;
    signal a: Electrical;
    signal b: Electrical;
    let moves = Vdc(a) { dc: near(load) };
    let stands = Vdc(b) { dc: still(load) };
}
digital for Top { on settle() { emit(\"moves\", value: v(a)); emit(\"stands\", value: v(b)); } }
";

/// The margin of a drain that `c` moves by 4.36e-4 V/F, far under a rounding, beside a node that it moves by 1.3675e9 V/F.
const STILL_BESIDE_MOVING: &str = "\
module Level(p: Electrical) { at: f64 = 0.0; slope: f64 = 0.0; c: f64 = 0.0; }
analog for Level { v(p) +> at + slope * c; }
module Top() {
    c: f64 = 1p;
    signal drain: Electrical;
    signal early: Electrical;
    let first = Level(drain) { at: 1.404546, slope: 436u, c };
    let second = Level(early) { at: 0.62, slope: 1.3675e9, c };
}
digital for Top {
    on at(1u) { emit(\"margin\", gain: (1.415343 - v(drain)) / 1m / 10.0 - 1.0, speed: v(early)); }
}
";

/// Nodes at 1.5 V that `c` moves by under a rounding, on a corner and on a jump of what a reaction gives, alone and beside a node that `c`
/// moves plainly.
const STILL_ON_AN_EDGE: &str = "\
module Level(p: Electrical) { at: f64 = 0.0; slope: f64 = 0.0; c: f64 = 0.0; }
analog for Level { v(p) +> at + slope * c; }
module Top() {
    c: f64 = 1p;
    signal drain: Electrical;
    signal mate: Electrical;
    signal fixed: Electrical;
    signal early: Electrical;
    signal flag: Bit<f64> = 0.0;
    let first = Level(drain) { at: 1.5, slope: 436u, c };
    let second = Level(mate) { at: 1.5, slope: 436u, c };
    let third = Level(fixed) { at: 1.5 };
    let fourth = Level(early) { at: 0.62, slope: 1.3675e9, c };
}
digital for Top {
    on at(1u) { emit(\"alone\", corner: v(drain).max(v(fixed)), pair: v(drain).max(v(mate))); }
    on at(1u) { emit(\"beside\", corner: v(drain).max(v(fixed)), pair: v(drain).max(v(mate)), speed: v(early)); }
    on at(1u) { emit(\"jump\", level: if v(drain) > v(fixed) { 2.0 } else { 1.0 }); }
    on at(1u) { if v(drain) > v(fixed) { flag <- 1.0; } }
    on at(2u) { emit(\"flag\", flag: flag); }
}
";

/// The duty of a controller at `kd = 0`, inside its clamp, computed again once what it gave has moved a node by a little.
const DUTY_INSIDE_ITS_CLAMP: &str = "\
module Level(p: Electrical) { at: f64 = 0.0; }
analog for Level { v(p) +> at; }
module Follow(p: Electrical, in duty: Bit<f64>) { }
analog for Follow { v(p) +> 1u * duty; }
module Top() {
    kd: f64 = 0.0;
    signal rail: Electrical;
    signal output: Electrical;
    signal duty: Bit<f64> = 0.0;
    let supply = Level(rail) { at: 15.0 };
    let follow = Follow(output, duty);
}
digital for Top {
    on at(1u) || at(2u) {
        let next = (6.6m - kd * 1.85m).clamp(0.0, 0.9);
        emit(\"duty\", next: next);
        duty <- next;
    }
    on at(3u) { emit(\"corner\", next: (kd * 1.85m).clamp(0.0, 0.9)); }
}
";

/// A param no device reads at two levels: `Top` has no body and `Wrap` has none, and each hands its own to the instance below. The resistance
/// at the end is `200 k`.
const HANDED_DOWN: &str = "\
module Level(p: Electrical) { dc: f64 = 10.0; }
analog for Level { v(p) +> dc; }
module Resistor(a: Electrical, b: Electrical) { r: f64 = 1k; }
analog for Resistor { i(a, b) +> v(a, b) / r; }
module Wrap(a: Electrical, b: Electrical) { r: f64 = 1k; let inner = Resistor(a, b) { r: r * 2.0 }; }
module Top() {
    k: f64 = 2.0;
    signal x: Electrical;
    signal y: Electrical;
    let source = Level(x);
    let wrap = Wrap(x, y) { r: 100.0 * k };
    let low = Resistor(y, gnd) { r: 400.0 };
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

    /// The transient to `stop` with the gradients by `param`, run.
    fn transient(&self, stop: f64, param: &str) -> GradientRun {
        let spec = self.spec(RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), gradients: Written::list(&[param]), ..RequestOverrides::default() });
        GradientRun::of(Session::open(&self.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")))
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

    /// The value of the signal `name` in the table of an operating point.
    fn of_point(table: &Table, name: &str) -> f64 {
        let row = table.rows.iter().find(|row| matches!(&row[0], TableCell::Text(signal) if signal == name)).unwrap_or_else(|| panic!("no signal `{name}` in {:?}", table.rows));
        GradientRun::real(&row[1])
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
fn an_entry_per_record_field_and_param() {
    // GRD-06 on `gradient_divider`: v = dc r2 / (r1 + r2) at dc = 1 V, r1 = 1k, r2 = 3k, so dv/dr1 = -dc r2 / (r1 + r2)^2,
    // dv/dr2 = dc r1 / (r1 + r2)^2 and dv/ddc = r2 / (r1 + r2); the entries in the order of the key
    let run = GradientRun::by("divider", &["r1.r", "GradientDivider.r2.r", "source.dc"]);
    let want = [("GradientDivider.r1.r", -1.875e-4), ("GradientDivider.r2.r", 6.25e-5), ("GradientDivider.source.dc", 0.75)];
    assert_eq!(run.records.len(), 1, "{:?}", run.records);
    assert_eq!(run.entries().len(), want.len(), "{:?}", run.entries());
    for (entry, (param, expected)) in run.entries().iter().zip(want) {
        // a param relative to the top is given by its full path, and a record of the top by the top's name
        assert_eq!((entry.instance.as_str(), entry.stream.as_str(), entry.field.as_str(), entry.param.as_str()), ("GradientDivider", "ratio", "value", param));
        assert_eq!((entry.time, &entry.point), (run.records[0].time, &run.records[0].point));
        GradientRun::entry_holds(entry, expected);
    }
    // the row of the printed node has the same three
    let names: Vec<String> = want.iter().map(|(param, _)| format!("d(value)/d({param})")).collect();
    assert_eq!(run.table.columns[2..], names[..], "{:?}", run.table.columns);
    assert_eq!(run.gradients().signal_columns, names);
    for (name, (_, expected)) in names.iter().zip(want) {
        GradientRun::holds(expected, run.column(name)[0], name);
    }
}

#[test]
fn a_param_that_reaches_the_output_through_another_has_its_gradient() {
    // GRD-04 on `gradient_derived`: `half.unit` gives `half.upper.r = 2 unit`, so dv/d(unit) = -2k / (2 unit + 1k)^2 at 1k
    let run = GradientRun::by("derived", &["half.unit"]);
    GradientRun::holds(-2e3 / 9e6, run.column("d(value)/d(GradientDerived.half.unit)")[0], "half.unit");
}

#[test]
fn a_param_no_device_reads_has_the_gradient_of_what_it_hands_down() {
    // v(y) = 10 * 400 / (200 k + 400): -4000 * 200 / 800^2 at k = 2, and -4000 / 800^2 by the resistance, of which `wrap.r` is half
    let design = WrittenDesign::of(HANDED_DOWN);
    let settings = CompileCache::shared().settings();
    let open = |overrides| Session::open(&design.project, &design.spec(overrides), &settings).unwrap_or_else(|f| panic!("{f}"));
    let asked = |analysis: &str| RequestOverrides { analysis: Some(analysis.into()), print: vec!["y".into()], gradients: Written::list(&["Top.k", "Top.wrap.r", "Top.wrap.inner.r"]), ..RequestOverrides::default() };
    let point = GradientRun::of(open(asked("op")));
    let transient = GradientRun::of(open(RequestOverrides { stop: Some(1e-6), ..asked("transient") }));
    let swept = GradientRun::of(open(RequestOverrides { sweep: Some("Top.k".into()), from: Some(1.0), to: Some(2.0), step: Some(1.0), ..asked("dc") }));
    for (param, expected, first) in [("Top.k", -1.25, -4e3 * 200.0 / 3.6e5), ("Top.wrap.r", -0.0125, -8e3 / 3.6e5), ("Top.wrap.inner.r", -0.00625, -4e3 / 3.6e5)] {
        GradientRun::holds(expected, point.column(&format!("d(value)/d({param})"))[0], param);
        let column = format!("d(Top.y)/d({param})");
        transient.column(&column).iter().for_each(|found| GradientRun::holds(expected, *found, param));
        let sweep = swept.column(&column);
        GradientRun::holds(first, sweep[0], param);
        GradientRun::holds(expected, sweep[1], param);
    }
}

#[test]
fn the_param_a_request_gives_is_the_value_differentiated_at() {
    // D24 refuses a `set` during the run alone: a `param` of the request and a `set` before the run are the value the run starts
    // with. dv/dr1 = -dc r2 / (r1 + r2)^2 at r1 = 3k and dc = 2 V is -2 * 3k / (6k)^2
    let overrides = RequestOverrides { gradients: Written::list(&["r1.r"]), params: vec![("r1.r".into(), HostValue::Real(3e3))], ..RequestOverrides::default() };
    let mut session = GradientRun::open("divider", overrides);
    session.set("source.dc", HostValue::Real(2.0), At::Start).unwrap_or_else(|f| panic!("{f}"));
    let run = GradientRun::of(session);
    GradientRun::entry_holds(&run.entries()[0], -6e3 / 3.6e7);
}

#[test]
fn each_point_of_a_sweep_has_the_gradient_at_its_own_value() {
    // D40: the swept param may be one of `gradients`. dv/ddc = 0.75 and dv/dr1 = -1.875e-4 dc at each `dc`
    let overrides = RequestOverrides {
        analysis: Some("dc".into()),
        sweep: Some("source.dc".into()),
        from: Some(1.0),
        to: Some(3.0),
        step: Some(1.0),
        gradients: Written::list(&["source.dc", "r1.r"]),
        ..RequestOverrides::default()
    };
    let run = GradientRun::of(GradientRun::open("divider", overrides));
    let (by_source, by_resistor) = (run.column("d(GradientDivider.mid)/d(GradientDivider.source.dc)"), run.column("d(GradientDivider.mid)/d(GradientDivider.r1.r)"));
    assert_eq!(run.table.rows.len(), 3);
    assert_eq!(run.entries().len(), 6, "a record per point, by two params: {:?}", run.entries());
    for (point, volts) in [1.0, 2.0, 3.0].into_iter().enumerate() {
        GradientRun::holds(0.75, by_source[point], "by the swept param");
        GradientRun::holds(-1.875e-4 * volts, by_resistor[point], "by r1");
        let entries = &run.entries()[2 * point..2 * point + 2];
        for (entry, expected) in entries.iter().zip([0.75, -1.875e-4 * volts]) {
            assert_eq!((entry.time, entry.point.as_ref().map(|point| point.value)), (None, Some(volts)), "stamped with its point");
            GradientRun::entry_holds(entry, expected);
        }
    }
}

#[test]
fn each_margin_pairs_with_its_slope_by_position() {
    // the guarantee a search stands on: one entry per real field of each record and param, records first, then fields, then
    // params. margin = 2 - gain k t, so d(margin)/dk = -gain t = (margin - 2) / k, which only the record's own entry holds
    let design = WrittenDesign::of(ORDER);
    let params = ["source.k", "first.limit"];
    let overrides = RequestOverrides {
        analysis: Some("transient".into()),
        stop: Some(3e-4),
        max_step: Some(1.5e-6),
        print: Written::list(&["a"]),
        streams: Written::list(&["target"]),
        gradients: Written::list(&params),
        ..RequestOverrides::default()
    };
    let run = GradientRun::of(Session::open(&design.project, &design.spec(overrides), &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    assert_eq!(run.records.len(), 4, "a target written twice, by two instances: {:?}", run.records);
    assert_eq!(run.entries().len(), 4 * 2 * params.len());
    for (record, entries) in run.records.iter().zip(run.entries().chunks(4)) {
        let Some((_, RecordField::Real(margin))) = record.fields.iter().find(|(name, _)| name == "margin") else { panic!("a margin in {record:?}") };
        let by_limit = if record.instance == "Top.first" { 1.0 } else { 0.0 };
        let want = [("margin", "Top.source.k", (margin - 2.0) / 1e3), ("margin", "Top.first.limit", by_limit), ("scale", "Top.source.k", 0.0), ("scale", "Top.first.limit", 0.0)];
        for (entry, (field, param, expected)) in entries.iter().zip(want) {
            assert_eq!((entry.instance.as_str(), entry.stream.as_str(), entry.time), (record.instance.as_str(), record.stream.as_str(), record.time));
            assert_eq!((entry.field.as_str(), entry.param.as_str()), (field, param));
            GradientRun::entry_holds(entry, expected);
        }
    }
}

#[test]
fn a_part_of_a_field_has_its_own_entry_and_a_none_has_none() {
    // at.x = k v(a) and held = k^2 at k = 2, v(a) = 1: d/dk is v = 1 and 2 k = 4; `gone` holds nothing, `name` and `count` no float
    let design = WrittenDesign::of(SHAPES);
    let run = GradientRun::of(Session::open(&design.project, &design.point(&["k"], &[]), &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    let fields: Vec<&str> = run.entries().iter().map(|entry| entry.field.as_str()).collect();
    assert_eq!(fields, ["at.x", "held.Some.0"]);
    GradientRun::entry_holds(&run.entries()[0], 1.0);
    GradientRun::entry_holds(&run.entries()[1], 4.0);
}

#[test]
fn a_real_of_a_trace_is_not_carried() {
    // GRD-06: no reaction commits a trace, so its derivative (2, here) is not known: said with its code, never 0 and never left out
    let design = WrittenDesign::of(SHAPES);
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), streams: Written::list(&["seen"]), gradients: Written::list(&["source.dc"]), ..RequestOverrides::default() };
    let run = GradientRun::of(Session::open(&design.project, &design.spec(overrides), &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    let traces = run.records.iter().filter(|record| record.stream == "seen").count();
    assert!(traces > 0, "the stream the request names is traced");
    assert_eq!(run.entries().len(), traces, "one for the one real of each");
    for entry in run.entries() {
        assert_eq!(entry.value, Err(NoGradient::NotCarried { what: "Top.source.seen.level".into() }));
        assert_eq!(entry.value.as_ref().err().map(NoGradient::code), Some("P0010"));
    }
}

#[test]
fn a_transient_gains_columns_and_no_rows() {
    // GRD-12 on `gradient_edge`, whose printed node is v = k t: dv/dk = t, and the threshold of the detector moves nothing of it
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("edge.csv");
    let plain = GradientRun::by("edge", &[]);
    let session = GradientRun::open("edge", RequestOverrides { gradients: Written::list(&["source.k", "comparator.vth"]), table_file: Some(file.clone()), ..RequestOverrides::default() });
    let columns = ["time", "GradientEdge.rail", "d(GradientEdge.rail)/d(GradientEdge.source.k)", "d(GradientEdge.rail)/d(GradientEdge.comparator.vth)"];
    assert_eq!(session.table().columns, columns, "the header is known before the run");
    let run = GradientRun::by("edge", &["source.k", "comparator.vth"]);
    assert_eq!(run.table.columns, columns);
    assert_eq!(run.gradients().signal_columns, columns[2..]);
    // the rows of the run without the key, each with two cells more
    assert_eq!(plain.session.outcome().gradients, None);
    assert_eq!(plain.table.columns, columns[..2]);
    assert_eq!(run.table.rows.iter().map(|row| row[..2].to_vec()).collect::<Vec<_>>(), plain.table.rows.to_vec());
    assert_eq!(run.records, plain.records);
    for row in run.table.rows.iter() {
        let time = GradientRun::real(&row[0]);
        GradientRun::holds(time, GradientRun::real(&row[2]), "dv/dk = t");
        GradientRun::holds(0.0, GradientRun::real(&row[3]), "dv/dvth = 0");
    }
    // and the file of the table has them
    GradientRun::of(session);
    let text = std::fs::read_to_string(&file).expect("the file");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 1 + plain.table.rows.len());
    assert_eq!(lines[0].split(',').collect::<Vec<_>>(), columns);
    assert!(lines[1..].iter().all(|line| line.split(',').count() == columns.len()), "{text}");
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

#[test]
fn a_cast_costs_the_derivative_only_of_the_param_that_moves_what_it_rounds() {
    // the field `source` is `source.dc` itself, so d(source)/d(source.dc) = 1, and neither cast reads it: the two fields that go through one
    // stand still, 0. By `apart.dc` the share has no derivative (the true one is 1/4), by `follower.level` the potential of the follower
    // has none (the true one is the weight, 1); each param leaves the other fields their 0. A reaction that reads a value with no derivative
    // loses all it writes (part VIII, §23.3), so each field has a reaction of its own
    let design = WrittenDesign::of(NARROW);
    let params = ["source.dc", "apart.dc", "follower.level"];
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(3e-6), gradients: Written::list(&params), ..RequestOverrides::default() };
    let spec = design.spec(overrides);
    let run = GradientRun::of(Session::open(&design.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    let expected = [("source", [Some(1.0), Some(0.0), Some(0.0)]), ("follower", [Some(0.0), Some(0.0), None]), ("share", [Some(0.0), None, Some(0.0)])];
    let of = |field: &str| run.entries().iter().filter(|entry| entry.field == field).collect::<Vec<_>>();
    for (field, by_param) in expected {
        let entries = of(field);
        assert_eq!(entries.len(), params.len(), "{field}: {entries:?}");
        for (entry, expected) in entries.into_iter().zip(by_param) {
            match (expected, &entry.value) {
                (Some(expected), _) => GradientRun::entry_holds(entry, expected),
                (None, Err(missing)) => assert_eq!(missing.code(), "P0010", "{missing}"),
                (None, Ok(found)) => panic!("{field} by {} is lost in a cast, found {found:e}", entry.param),
            }
        }
    }
    let reason = |field: &str, at: usize| of(field)[at].value.as_ref().err().map(NoGradient::to_string).unwrap_or_default();
    assert!(reason("share", 1).contains("Top.averager") && reason("share", 1).contains("the commit to `share`"), "{}", reason("share", 1));
    assert!(reason("follower", 2).contains("carrier `pair` of `Top.follower`"), "{}", reason("follower", 2));
}

#[test]
fn a_gradient_through_a_cast_is_that_without_it_to_the_precision_of_the_cast() {
    // v = 3 R(load) / (1k + R(load)): the lower resistor of the second divider reads its resistance, and the source that follows it the
    // potential, through the cast. By hand dv/dload = 3 * 1k / (1k + load)^2 = 6.0087e-4 V/ohm at 1234.5678 ohm, which no `f32` holds
    let (load, exact) = (1234.5678_f64, |load: f64| 3e3 / ((1e3 + load) * (1e3 + load)));
    for (float, precision) in [("f32", 2.0_f64.powi(-24)), ("f128", 1e-12), ("f16", 2.0_f64.powi(-11))] {
        let design = WrittenDesign::of(&CAST_DIVIDER.replace("Narrow", float));
        let run = GradientRun::of(Session::open(&design.project, &design.point(&["load"], &[]), &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{float}: {f}")));
        let [plain, cast] = run.entries() else { panic!("one entry of each field: {:?}", run.entries()) };
        let slope = |entry: &GradientEntry| entry.value.clone().unwrap_or_else(|missing| panic!("{float} {}: {missing}", entry.field));
        let (plain, cast) = (slope(plain), slope(cast));
        assert!((plain / exact(load) - 1.0).abs() < 1e-9, "{float}: {plain:e} against {:e}", exact(load));
        assert!((cast / plain - 1.0).abs() < 4.0 * precision, "{float}: {cast:e} against {plain:e}");
    }
}

#[test]
fn a_cast_of_one_param_takes_no_derivative_by_another_param_of_the_instance() {
    // v(b) = 3 p2 / (1k + p2), so dv(b)/dp2 = 3k / (1k + p2)^2 = 7.5e-4 at 1k; `narrow` reads `p1` alone, so its derivative by `p2`
    // is 0, though a cast rounds what it reads
    let design = WrittenDesign::of(CAST_BESIDE_A_PARAM);
    let spec = design.spec(RequestOverrides { analysis: Some("op".into()), print: Written::list(&["b", "two.narrow"]), gradients: Written::list(&["two.p2"]), ..RequestOverrides::default() });
    let run = GradientRun::of(Session::open(&design.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    let slopes = run.column("d(value)/d(Top.two.p2)");
    assert_eq!(slopes.len(), 2, "{:?}", run.table.rows);
    GradientRun::holds(7.5e-4, slopes[0], "v(b) by p2");
    GradientRun::holds(0.0, slopes[1], "`narrow` by p2");
}

#[test]
fn a_param_defaults_follow_has_the_derivative_through_them() {
    // §8.1.16, §23.3: `v(x) = 1 / (2 / k + 2 / r)`, so with k = 4 and r = 2 the conductance is 3/2, `dv/dr = (2 / r^2) / (3/2)^2 = 2/9`
    // and `dv/dk = (2 / k^2) / (3/2)^2 = 1/18`: `r` itself is in no contribution, and all of it goes through `g` and `g2`. With `g` itself
    // the conductance is `1/2 + 2 g`, so `dv/dg = -2 / (3/2)^2 = -8/9`
    let design = WrittenDesign::of(DEFAULTS);
    let settings = CompileCache::shared().settings();
    let open = |spec: &RunSpec| Session::open(&design.project, spec, &settings).unwrap_or_else(|f| panic!("{f}"));
    for (param, slope) in [("both.r", 2.0 / 9.0), ("k", 1.0 / 18.0), ("both.g", -8.0 / 9.0)] {
        let run = GradientRun::of(open(&design.point(&[param], &[])));
        GradientRun::entry_holds(&run.entries()[0], slope);
    }
    // the host's `g` follows `r` no more: the same value of `v(x)`, and nothing of it moves with `r`
    let given = design.spec(RequestOverrides { analysis: Some("op".into()), gradients: Written::list(&["both.r"]), params: vec![("both.g".into(), HostValue::Real(0.5))], ..RequestOverrides::default() });
    let run = GradientRun::of(open(&given));
    GradientRun::entry_holds(&run.entries()[0], 0.0);
}

#[test]
fn a_param_derived_through_a_narrower_float_is_refused_and_one_through_an_integer_adds_zero() {
    // at 2.0 the step of a difference is far under the spacing of an `f16`, 2^-9, so a difference alone would say 0; the code says the
    // cast. `v(b) = (whole as u8) + whole` at 2.5: the integer stands still, and the derivative is that of the other term, 1
    let design = WrittenDesign::of(DERIVED_BY_CASTS);
    let open = |param: &str| {
        let spec = design.point(&[param], &[]);
        Session::open(&design.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    };
    let (code, message) = Written::coded(open("load").run(&mut Ignore));
    assert_eq!(code, "P0010", "{message}");
    assert!(message.contains("`Top.rounded.dc`") && message.contains("`Top.load`") && message.contains("`f16`"), "{message}");
    let run = GradientRun::of(open("whole"));
    GradientRun::entry_holds(&run.entries()[0], 1.0);
}

#[test]
fn a_net_whose_commits_are_never_delayed_has_a_derivative_again_once_it_is_written() {
    // `seen` is 3 v(a) through an `f32`, so it has none at 3 us; from 4 us on it is 5 v(a), 5 by the source. Nothing but the code says that
    // the commit at 2 us, which may have been another, landed before the one at 4 us
    let design = WrittenDesign::of(WRITTEN_AGAIN);
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(6e-6), gradients: Written::list(&["source.dc"]), ..RequestOverrides::default() };
    let spec = design.spec(overrides);
    let run = GradientRun::of(Session::open(&design.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    let [doubted, written] = run.entries() else { panic!("one entry of each record: {:?}", run.entries()) };
    assert_eq!(doubted.value.as_ref().err().map(NoGradient::code), Some("P0010"), "{doubted:?}");
    GradientRun::entry_holds(written, 5.0);
}

#[test]
fn a_printed_signal_with_no_unknown_has_its_derivative() {
    // square = 2 v^2 at v = dc = 1.5: d/d(dc) = 4 v = 6 in an operating point and in every row of a transient at rest
    let design = WrittenDesign::of(DEFINED_SIGNAL);
    let at_rest = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), gradients: Written::list(&["source.dc"]), ..RequestOverrides::default() };
    let open = |spec: &RunSpec| GradientRun::of(Session::open(&design.project, spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    for value in open(&design.spec(at_rest)).column("d(Top.square)/d(Top.source.dc)") {
        GradientRun::holds(6.0, value, "a row of the transient");
    }
    let point = open(&design.point(&["source.dc"], &[]));
    let row = point.table.rows.iter().find(|row| row[0] == TableCell::Text("Top.square".into())).unwrap_or_else(|| panic!("no row of the signal in {:?}", point.table));
    GradientRun::holds(6.0, GradientRun::real(&row[2]), "the operating point");
}

#[test]
fn a_printed_past_only_the_host_reads_has_its_derivative() {
    // every signal is linear in the slope `k` of the ramp, so in every row its derivative is its value over `k`
    let design = WrittenDesign::of(DEFINED_HISTORIES);
    let names = ["rate", "before", "smooth", "last"];
    let request = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), print: Written::list(&names), gradients: Written::list(&["source.k"]), ..RequestOverrides::default() };
    let run = GradientRun::of(Session::open(&design.project, &design.spec(request), &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    for name in names {
        let (values, slopes) = (run.column(&format!("Top.{name}")), run.column(&format!("d(Top.{name})/d(Top.source.k)")));
        assert!(values.last().is_some_and(|value| *value > 0.5), "{name}: {:?}", values.last());
        for (row, (value, slope)) in values.into_iter().zip(slopes).enumerate() {
            GradientRun::holds(value / 1e6, slope, &format!("`{name}` in row {row}"));
        }
    }
}

#[test]
fn an_element_of_an_array_too_long_to_list_has_its_own_column() {
    // bus[1000000] is 0 until 1 us and 3 v(a) after it, 3 by the source; no other element of the 2^28 is looked at
    let design = WrittenDesign::of(LONG_ARRAY);
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), print: Written::list(&["bus[1000000]"]), gradients: Written::list(&["source.dc"]), ..RequestOverrides::default() };
    let run = GradientRun::of(Session::open(&design.project, &design.spec(overrides), &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    let column = run.column("d(Top.bus[1000000])/d(Top.source.dc)");
    assert_eq!(column.first(), Some(&0.0));
    GradientRun::holds(3.0, *column.last().expect("a row"), "the last row");
}

#[test]
fn an_array_too_long_to_list_is_refused_whole_by_its_name() {
    // one column for each of the 2^28 elements is no table: refused before anything compiles, as the default table leaves it out
    let design = WrittenDesign::of(LONG_ARRAY);
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), print: Written::list(&["bus"]), gradients: Written::list(&["source.dc"]), ..RequestOverrides::default() };
    let (code, message) = design.refusal(&design.spec(overrides));
    assert_eq!(code, "P0010", "{message}");
    assert!(message.contains("`Top.bus`") && message.contains("268435456 elements"), "{message}");
    // with no `print` the array is left out, with its warning, and the rest of the table has its columns
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(2e-6), gradients: Written::list(&["source.dc"]), ..RequestOverrides::default() };
    let session = Session::open(&design.project, &design.spec(overrides), &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    assert!(session.warnings().iter().any(|warning| warning.contains("`Top.bus`")), "{:?}", session.warnings());
    let run = GradientRun::of(session);
    assert_eq!(run.table.columns, ["time", "Top.a", "d(Top.a)/d(Top.source.dc)"]);
}

#[test]
fn a_derived_param_whose_function_refuses_far_values_keeps_its_derivative() {
    // `load` is 2 and both functions panic over 2.4: d(3 load) = 3, and the other stands still, 0, which a step to 2.52 would confirm
    let design = WrittenDesign::of(REFUSES_FAR_VALUES);
    let run = GradientRun::of(Session::open(&design.project, &design.point(&["load"], &[]), &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    let [moves, stands] = run.entries() else { panic!("one entry of each record: {:?}", run.entries()) };
    GradientRun::entry_holds(moves, 3.0);
    GradientRun::entry_holds(stands, 0.0);
}

/// A ramp `a` of `s` volts per second, a node `x` of `k * v(a)` that `g` drives, and a second node `y` that a slew drives, whose
/// output leaves its operand at once. `SlewDesign::design` says what the slew reads, which says which params move its event.
struct SlewDesign;

impl SlewDesign {
    /// The design whose slew reads the node `reads`, with `between` placed before it.
    fn design(between: &str, reads: &str) -> WrittenDesign {
        SlewDesign::of(between, reads, "")
    }

    /// The design whose slew reads the ramp, with a crossing of `seen - 1.5` that records `x` and `a`.
    fn watched(seen: &str) -> WrittenDesign {
        let watch = format!(
            "signal over: Tracked; }} analog for Top {{ let seen = {seen}; potential(over) +> seen - 1.5; }}
            digital for Top {{ on cross(over) {{ emit(\"hit\", x: v(x), a: v(a)); }} "
        );
        SlewDesign::of("", "a", &watch)
    }

    /// The design of the two nodes, `between` before the slew of the node `reads` and `after` behind it, in the body of `Top`.
    fn of(between: &str, reads: &str, after: &str) -> WrittenDesign {
        WrittenDesign::of(&format!(
            "module Res(p: Electrical, n: Electrical) {{ r: f64 = 1.0; }} analog for Res {{ i(p, n) +> v(p, n) / r; }}
            module Ramp(p: Electrical) {{ s: f64 = 1M; }} analog for Ramp {{ v(p) +> s * now(); }}
            module Gain(a: Electrical, o: Electrical) {{ k: f64 = 2.0; }} analog for Gain {{ i(o) +> -k * v(a); }}
            module Slewing(a: Electrical, o: Electrical) {{}} analog for Slewing {{ let z = slew(3.0 * v(a), Some(0.5M)); i(o) +> -z; }}
            module Top() {{
                signal a: Electrical; let source = Ramp(a);
                signal x: Electrical; let rx = Res(x, gnd); let g = Gain(a, x);
                {between}
                signal y: Electrical; let ry = Res(y, gnd); let l = Slewing({reads}, y);
                {after}
            }}"
        ))
    }

    /// What the last row of the column of d(`signal`)/d(`param`) holds: the derivative, or the code in its place.
    fn last(design: &WrittenDesign, signal: &str, param: &str) -> Result<f64, String> {
        let request = RequestOverrides {
            analysis: Some("transient".into()),
            stop: Some(2e-6),
            gradients: Written::list(&[param]),
            print: Written::list(&[signal]),
            ..RequestOverrides::default()
        };
        let spec = design.spec(request);
        let run = GradientRun::of(Session::open(&design.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
        let column = format!("d(Top.{signal})/d(Top.{param})");
        let at = run.table.columns.iter().position(|name| *name == column).unwrap_or_else(|| panic!("no column `{column}` in {:?}", run.table.columns));
        match &run.table.rows.last().expect("a row")[at] {
            TableCell::Real(value) => Ok(*value),
            TableCell::Text(code) => Err(code.clone()),
            other => panic!("a derivative or a code, found {other:?}"),
        }
    }
}

#[test]
fn an_event_takes_the_derivative_only_by_a_param_that_moves_what_it_reads() {
    // §23.3. `k` moves `x` alone, so an event that reads the ramp keeps every derivative by `k`: d(x)/dk is v(a) = 2 at 2 us. It
    // does so whether the event reads the ramp itself or through a second module
    let copy = "signal w: Electrical; let rw = Res(w, gnd); let c = Gain(a, w);";
    for (between, reads) in [("", "a"), (copy, "w")] {
        let found = SlewDesign::last(&SlewDesign::design(between, reads), "x", "g.k").unwrap_or_else(|code| panic!("`{reads}`: {code}"));
        GradientRun::holds(2.0, found, reads);
    }
    // an event that reads `x`, or a copy of it in a second module, is one `k` moves: its output has no derivative by `k`
    let of_x = "signal w: Electrical; let rw = Res(w, gnd); let c = Gain(x, w);";
    for (between, reads) in [("", "x"), (of_x, "w")] {
        let found = SlewDesign::last(&SlewDesign::design(between, reads), "y", "g.k");
        assert!(matches!(&found, Err(code) if code == "E0807" || code == "E0808"), "`{reads}`: {found:?}");
    }
    // the slope of the ramp moves what the event reads and `x` both: neither output keeps a derivative by it
    let design = SlewDesign::design("", "a");
    for signal in ["x", "y"] {
        let found = SlewDesign::last(&design, signal, "source.s");
        assert!(matches!(&found, Err(code) if code == "E0807" || code == "E0808"), "d({signal})/d(source.s): {found:?}");
    }
}

#[test]
fn a_crossing_read_through_a_let_moves_with_the_params_that_move_the_let() {
    // the crossing of `seen - 1.5`, beside a slew of the ramp. Of the ramp, `seen = 3 v(a)` fires at v(a) = 0.5 whatever `k` is,
    // where d(x)/dk is that 0.5 and d(a)/dk is 0. Of `x`, `seen = v(x)` fires where k v(a) = 1.5: d(x)/dk is 0 there and
    // d(a)/dk is -1.5 / k^2
    for (seen, of_x, of_a) in [("3.0 * v(a)", 0.5, 0.0), ("v(x)", 0.0, -0.375)] {
        let design = SlewDesign::watched(seen);
        let run = design.transient(2e-6, "g.k");
        let [x, a] = run.entries() else { panic!("one entry of each field: {:?}", run.entries()) };
        GradientRun::entry_holds(x, of_x);
        GradientRun::entry_holds(a, of_a);
    }
}

#[test]
fn a_margin_of_a_node_that_stands_still_has_a_gradient_beside_one_that_moves() {
    let run = WrittenDesign::of(STILL_BESIDE_MOVING).transient(3e-6, "c");
    let [gain, speed] = run.entries() else { panic!("one entry of each field: {:?}", run.entries()) };
    GradientRun::entry_holds(speed, 1.3675e9);
    // by hand -4.36e-4 / 1e-3 / 10 = -0.0436, told to 8 times the 1e-6 two steps agree to
    let found = gain.value.as_ref().unwrap_or_else(|missing| panic!("{missing}"));
    assert!((found + 0.0436).abs() <= 0.0436 * 8e-6, "{found:e}");
}

#[test]
fn a_node_that_stands_still_on_a_corner_or_a_jump_has_no_gradient() {
    let run = WrittenDesign::of(STILL_ON_AN_EDGE).transient(3e-6, "c");
    let [corner, pair, corner_beside, pair_beside, speed, level, flag] = run.entries() else { panic!("one entry of each field: {:?}", run.entries()) };
    for refused in [corner, corner_beside, level] {
        assert_eq!(refused.value.as_ref().err().map(NoGradient::code), Some("P0010"), "{refused:?}");
    }
    // two nodes that move alike never part: the larger moves as each
    GradientRun::entry_holds(pair, 4.36e-4);
    GradientRun::entry_holds(pair_beside, 4.36e-4);
    GradientRun::entry_holds(speed, 1.3675e9);
    // the reaction commits nothing at 1.5 V and would above it
    assert_eq!(flag.value.as_ref().err().map(NoGradient::code), Some("E0808"), "{flag:?}");
}

#[test]
fn a_clamp_that_a_param_of_zero_does_not_reach_is_no_corner() {
    // the duty is 6.6e-3 - 1.85e-3 kd until it is clamped at `kd = 3.57`: -1.85e-3 at both instants. At the second the param has moved the
    // output alone, by 1.85e-9 V, so a change of 8e9 would move a node by the 15 V of the rail
    let run = WrittenDesign::of(DUTY_INSIDE_ITS_CLAMP).transient(4e-6, "kd");
    let [first, second, corner] = run.entries() else { panic!("one entry of each record: {:?}", run.entries()) };
    GradientRun::entry_holds(first, -1.85e-3);
    GradientRun::entry_holds(second, -1.85e-3);
    // where the clamp is at 0 it is a corner
    assert_eq!(corner.value.as_ref().err().map(NoGradient::code), Some("P0010"), "{corner:?}");
}

/// A BSIM3 v3.2 of the default `acm` 0 in conduction, its drain behind 1 kOhm.
const WIDTH: &str = "\
use std::spice::bsim::Bsim3V32;
use std::spice::passive::Resistor;
use std::spice::source::VoltageSource;
module Top() {
    signal supply: Electrical;
    signal d: Electrical;
    signal g: Electrical;
    let v1 = VoltageSource { dc: Some(1.0) }(supply, gnd);
    let v2 = VoltageSource { dc: Some(3.0) }(g, gnd);
    let r1 = Resistor { r: 1000.0 }(supply, d);
    let m0 = Bsim3V32 { w: 1e-6, l: 1e-6 }(d, g, gnd, gnd);
}
";

#[test]
fn the_width_of_a_bsim3v32_of_acm_0_is_written_and_has_a_gradient() {
    // §11 rule 3: under `acm` 0 no selector reads `w`, so a host writes it and takes a gradient by it
    let design = WrittenDesign::of(WIDTH);
    let drain = |width: f64| {
        let spec = design.spec(RequestOverrides { analysis: Some("op".into()), print: Written::list(&["d"]), ..RequestOverrides::default() });
        let mut session = Session::open(&design.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.set("m0.w", HostValue::Real(width), At::Start).unwrap_or_else(|f| panic!("{f}"));
        GradientRun::of_point(&session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}")), "Top.d")
    };
    let spec = design.spec(RequestOverrides { analysis: Some("op".into()), print: Written::list(&["d"]), gradients: Written::list(&["m0.w"]), ..RequestOverrides::default() });
    let run = GradientRun::of(Session::open(&design.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}")));
    let step = 1e-10;
    let difference = (drain(1e-6 + step) - drain(1e-6 - step)) / (2.0 * step);
    assert_ne!(difference, 0.0, "the width moves the drain");
    GradientRun::holds(difference, GradientRun::real(&run.table.rows[0][2]), "by the width");
}
