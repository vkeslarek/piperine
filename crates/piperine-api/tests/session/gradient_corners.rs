//! A gradient through a corner or a jump of an `analog` block (§23.3): refused with `P0010` where the two sides have different derivatives, and a
//! number everywhere else, which a finite difference of runs without gradients confirms.

use piperine_api::{Failure, Project, RequestAnalysis, RequestGrid, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The five forms of a corner or a jump at `k = 2`, a node beside them, and one that adds what stands on a corner times 0.
const FORMS: &str = "\
module Top() {
    k: f64 = 2.0;
    signal x: Electrical;
    signal size: Electrical;
    signal larger: Electrical;
    signal held: Electrical;
    signal chosen: Electrical;
    signal node: Electrical;
    signal unread: Electrical;
}
analog for Top {
    v(x) +> 3.0 * k;
    v(size) +> (k - 2.0).abs();
    v(larger) +> k.max(2.0);
    v(held) +> k.clamp(0.0, 2.0);
    v(chosen) +> if k > 2.0 { 10.0 * k } else { k };
    v(node) +> (v(x) - 6.0).abs();
    v(unread) +> 5.0 * k + 0.0 * (k - 2.0).abs();
}
";

/// Comparisons that stand exactly where they turn at `k = 2`, and part no derivative: two sides that meet smoothly, a tie of a param and of a
/// node that `k` does not move, two values that meet and move alike, and one held by `max` from both.
const TIES: &str = "\
module Top() {
    k: f64 = 2.0;
    other: f64 = 1.0;
    signal x: Electrical;
    signal still: Electrical;
    signal seam: Electrical;
    signal fixed: Electrical;
    signal beside: Electrical;
    signal alike: Electrical;
}
analog for Top {
    v(x) +> 3.0 * k;
    v(still) +> other;
    v(seam) +> if k > 2.0 { k * k } else { 4.0 * k - 4.0 };
    v(fixed) +> (other - 1.0).max(0.0) + 3.0 * k;
    v(beside) +> (v(still) - 1.0).abs() + (v(still) - 1.0).max(0.0) + 7.0 * k;
    v(alike) +> v(x).max(3.0 * k);
}
";

/// The row of a node as an equation: `z = z / 2 + |k - 2| / 2`, what follows it, a node whose own equation has the corner, and one apart.
const IMPLICIT: &str = "\
module Top() {
    k: f64 = 2.0;
    signal z: Electrical;
    signal y: Electrical;
    signal far: Electrical;
    signal bent: Electrical;
    signal apart: Electrical;
}
analog for Top {
    i(z) +> 0.5 * v(z) - 0.5 * (k - 2.0).abs();
    v(y) +> 0.5 * v(z);
    v(far) +> 2.0 * v(y);
    i(bent) +> v(bent) + v(bent).max(0.0) - (k - 2.0);
    i(apart) +> 0.5 * v(apart) - k;
}
";

/// In a transient: a node on a corner at the start alone, another with a filter that keeps what it was there, a node on a corner at every time, and one
/// that never is on one.
const TRANSIENT: &str = "\
module Top() {
    k: f64 = 2.0;
    signal once: Electrical;
    signal source: Electrical;
    signal kept: Electrical;
    signal always: Electrical;
    signal never: Electrical;
}
analog for Top {
    v(once) +> ((k - 2.0) + 1M * now()).abs();
    v(source) +> ((k - 2.0) + 1M * now()).abs();
    i(source, kept) +> v(source, kept) / 1k;
    i(kept) +> 1n * ddt(kept);
    v(always) +> (k - 2.0).abs() + 1M * now();
    v(never) +> (k - 1.0).abs() + 1M * now();
}
";

/// The three large models with their default cards, in a circuit that sets each at a point of its own.
const MODELS: &str = "\
use std::spice::bipolar::Bjt;
use std::spice::bsim::Bsim4;
use std::spice::diode::Diode;
module Level(p: Electrical) { dc: f64 = 1.0; }
analog for Level { v(p) +> dc; }
module Load(p: Electrical, n: Electrical) { r: f64 = 1k; }
analog for Load { i(p, n) +> v(p, n) / r; }
module Top() {
    supply: f64 = 1.2;
    bias: f64 = 0.9;
    load: f64 = 5k;
    signal vdd: Electrical;
    signal gate: Electrical;
    signal base: Electrical;
    signal drain: Electrical;
    signal collector: Electrical;
    signal anode: Electrical;
    let high = Level(vdd) { dc: supply };
    let drive = Level(gate) { dc: bias };
    let r1 = Load(vdd, drain) { r: load };
    let m1 = Bsim4(drain, gate, gnd, gnd) { l: 100n, w: 1u };
    let rb = Load(gate, base) { r: 100k };
    let r2 = Load(vdd, collector) { r: load };
    let q1 = Bjt(collector, base, gnd, gnd);
    let r3 = Load(vdd, anode) { r: load };
    let d1 = Diode(anode, gnd);
}
digital for Top { on settle() { emit(\"drain\", value: v(drain)); } }
";

/// A design written to a directory of its own.
struct CornerDesign {
    /// The directory, removed when the test ends.
    _directory: tempfile::TempDir,
    /// The project of the file.
    project: Project,
}

impl CornerDesign {
    /// The design `text`, whose top is `Top`.
    fn of(text: &str) -> CornerDesign {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        CornerDesign { _directory: directory, project }
    }

    /// The table of the run `overrides` asks for.
    fn run(&self, overrides: RequestOverrides) -> CornerTable {
        let spec = self.project.request(None, &RequestOverrides { top: Some("Top".into()), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&self.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        CornerTable(session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}")))
    }

    /// The operating point with `params` set, and the derivatives by `by`.
    fn point(&self, params: &[(&str, f64)], by: &[&str]) -> CornerTable {
        let params = params.iter().map(|(name, value)| (format!("Top.{name}"), piperine_api::HostValue::Real(*value))).collect();
        let gradients = by.iter().map(|name| format!("Top.{name}")).collect();
        self.run(RequestOverrides { analysis: Some("op".into()), params, gradients, ..RequestOverrides::default() })
    }

    /// The finite difference of the operating point of each of `signals` by `param` at `value`, over a relative step of 1e-4 to either side.
    fn differences<const N: usize>(&self, signals: [&str; N], (param, value): (&str, f64)) -> [f64; N] {
        let step = 1e-4 * value;
        let [high, low] = [value + step, value - step].map(|value| self.point(&[(param, value)], &[]));
        signals.map(|signal| (high.value(signal) - low.value(signal)) / (2.0 * step))
    }
}

/// The table of a run.
struct CornerTable(Table);

impl CornerTable {
    /// The cell of the operating point of `signal` in the column `column`.
    fn cell(&self, signal: &str, column: usize) -> &TableCell {
        let name = TableCell::Text(format!("Top.{signal}"));
        let row = self.0.rows.iter().find(|row| row[0] == name).unwrap_or_else(|| panic!("no row of `{signal}` in {:?}", self.0));
        &row[column]
    }

    /// The value of `signal` at the operating point.
    fn value(&self, signal: &str) -> f64 {
        CornerTable::real(self.cell(signal, 1)).unwrap_or_else(|| panic!("a value of `{signal}`"))
    }

    /// Its derivative by the first param asked; `None` where the table holds `P0010`.
    fn slope(&self, signal: &str) -> Option<f64> {
        CornerTable::real(self.cell(signal, 2))
    }

    /// The column `d(Top.<signal>)/d(Top.k)` of a sweep or a transient.
    fn slopes(&self, signal: &str) -> Vec<Option<f64>> {
        self.column(&format!("d(Top.{signal})/d(Top.k)"))
    }

    /// The column `name`.
    fn column(&self, name: &str) -> Vec<Option<f64>> {
        let at = self.0.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column `{name}` in {:?}", self.0.columns));
        self.0.rows.iter().map(|row| CornerTable::real(&row[at])).collect()
    }

    /// The real of `cell`; `None` of the code of a missing derivative, which is `P0010`.
    fn real(cell: &TableCell) -> Option<f64> {
        match cell {
            TableCell::Real(value) => Some(*value),
            TableCell::Text(code) if code == "P0010" => None,
            other => panic!("a real or `P0010`, found {other:?}"),
        }
    }

    /// Holds the derivative of `signal` to `expected`, to `tolerance` of it.
    fn holds(&self, signal: &str, expected: f64, tolerance: f64) {
        let found = self.slope(signal).unwrap_or_else(|| panic!("`{signal}` has no derivative"));
        assert!((found - expected).abs() <= tolerance * expected.abs(), "`{signal}`: {found:e} is not {expected:e}");
    }
}

#[test]
fn a_corner_or_a_jump_the_param_stands_on_is_refused() {
    let table = CornerDesign::of(FORMS).point(&[], &["k"]);
    for signal in ["size", "larger", "held", "chosen", "node"] {
        assert_eq!(table.slope(signal), None, "`{signal}`");
    }
    // the node the corner reads, and what the corner does not reach
    table.holds("x", 3.0, 1e-12);
    table.holds("unread", 5.0, 1e-12);
}

#[test]
fn beside_the_corner_each_side_has_its_own_number() {
    let design = CornerDesign::of(FORMS);
    let sides = [(1.99, [-1.0, 0.0, 1.0, 1.0, -3.0]), (2.01, [1.0, 1.0, 0.0, 10.0, 3.0])];
    for (at, slopes) in sides {
        let table = design.point(&[("k", at)], &["k"]);
        let signals = ["size", "larger", "held", "chosen", "node"];
        for ((signal, expected), difference) in signals.into_iter().zip(slopes).zip(design.differences(signals, ("k", at))) {
            table.holds(signal, expected, 1e-12);
            assert!((difference - expected).abs() <= 1e-8 * expected.abs().max(1.0), "`{signal}` at {at}: the difference is {difference:e}");
        }
    }
}

#[test]
fn a_corner_whose_sides_agree_or_that_nothing_moves_keeps_its_number() {
    let design = CornerDesign::of(TIES);
    let table = design.point(&[], &["k"]);
    let signals = ["seam", "fixed", "beside", "alike", "still"];
    for ((signal, expected), difference) in signals.into_iter().zip([4.0, 3.0, 7.0, 3.0, 0.0]).zip(design.differences(signals, ("k", 2.0))) {
        table.holds(signal, expected, 1e-12);
        assert!((difference - expected).abs() <= 1e-3, "`{signal}`: the difference is {difference:e}");
    }
    // by the param that does move the ties
    let table = design.point(&[], &["other"]);
    assert_eq!([table.slope("fixed"), table.slope("beside")], [None, None]);
}

#[test]
fn a_corner_in_an_implicit_equation_takes_what_it_reaches_and_no_more() {
    let design = CornerDesign::of(IMPLICIT);
    let table = design.point(&[], &["k"]);
    assert_eq!(["z", "y", "far", "bent"].map(|signal| table.slope(signal)), [None; 4]);
    table.holds("apart", 2.0, 1e-12);
    let table = design.point(&[("k", 2.01)], &["k"]);
    for (signal, expected) in [("z", 1.0), ("y", 0.5), ("far", 1.0), ("bent", 0.5)] {
        table.holds(signal, expected, 1e-9);
    }
}

#[test]
fn a_sweep_is_refused_at_the_point_on_the_corner_alone() {
    let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("Top.k".into()), from: Some(1.0), to: Some(3.0), step: Some(1.0), ..RequestOverrides::default() };
    let table = CornerDesign::of(FORMS).run(RequestOverrides { gradients: vec!["Top.k".into()], ..sweep });
    assert_eq!(table.slopes("size"), [Some(-1.0), None, Some(1.0)]);
    assert_eq!(table.slopes("chosen"), [Some(1.0), None, Some(10.0)]);
    assert_eq!(table.slopes("node"), [Some(-3.0), None, Some(3.0)]);
    assert_eq!(table.slopes("x"), [Some(3.0); 3]);
}

#[test]
fn a_transient_loses_a_row_on_a_corner_and_what_keeps_it_loses_the_rest() {
    let run = RequestOverrides { analysis: Some("transient".into()), stop: Some(3e-6), gradients: vec!["Top.k".into()], ..RequestOverrides::default() };
    let table = CornerDesign::of(TRANSIENT).run(run);
    let always = table.slopes("always");
    assert!(always.len() > 2 && always.iter().all(Option::is_none), "{always:?}");
    assert!(table.slopes("never").iter().all(|slope| slope.is_some_and(|slope| (slope - 1.0).abs() < 1e-12)));
    assert!(table.slopes("kept").iter().all(Option::is_none), "the charge remembers the corner");
    let once = table.slopes("once");
    assert_eq!(once[0], None);
    assert!(once[1..].iter().all(|slope| slope.is_some_and(|slope| (slope - 1.0).abs() < 1e-12)), "{once:?}");
}

#[test]
fn a_small_signal_run_has_no_gradient_on_a_corner_or_off_it() {
    let design = CornerDesign::of(FORMS);
    let grid = || RequestGrid::PerDecade(10);
    let analyses = [RequestAnalysis::Ac { from: 1.0, to: 10.0, grid: grid() }, RequestAnalysis::Noise { output: "size".into(), input: None, from: 1.0, to: 10.0, grid: grid() }];
    for analysis in analyses {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), gradients: vec!["Top.k".into()], ..RequestOverrides::default() };
        let mut spec = design.project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        spec.analysis = analysis;
        match Session::open(&design.project, &spec, &CompileCache::shared().settings()).map(|_| "a session") {
            Err(Failure::Host { code, message }) => assert_eq!(code, "P0010", "{message}"),
            other => panic!("a refusal, found {:?}", other.map_err(|failure| failure.to_string())),
        }
    }
}

#[test]
fn the_large_models_keep_their_numbers() {
    let design = CornerDesign::of(MODELS);
    for (param, value) in [("load", 5e3), ("bias", 0.9)] {
        // three points of one sweep: the middle one has the derivative, and the outer two its difference, solved far below it
        let step = 1e-4 * value;
        let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some(format!("Top.{param}")), from: Some(value - step), to: Some(value + step), step: Some(step), reltol: Some(1e-9), ..RequestOverrides::default() };
        let table = design.run(RequestOverrides { gradients: vec![format!("Top.{param}")], ..sweep });
        for signal in ["drain", "collector", "anode"] {
            let volts = table.column(&format!("Top.{signal}"));
            let slopes = table.column(&format!("d(Top.{signal})/d(Top.{param})"));
            let [Some(low), Some(_), Some(high)] = volts[..] else { panic!("three points: {volts:?}") };
            let expected = (high - low) / (2.0 * step);
            let found = slopes[1].unwrap_or_else(|| panic!("`{signal}` has no derivative by `{param}`"));
            assert!((found - expected).abs() <= 1e-3 * expected.abs() + 1e-9 / value, "`{signal}` by `{param}`: {found:e} is not {expected:e}");
        }
    }
    // no bias: every junction and channel at rest, where a model has most of its ties
    let table = design.point(&[("bias", 0.0), ("supply", 0.0)], &["load"]);
    for signal in ["drain", "collector", "anode"] {
        assert!(table.slope(signal).is_some(), "`{signal}` at rest");
    }
}

/// The head of an event binds its locals in a table of its own: an `at` time written through a `let` follows its param as the same
/// time written out does (§8.3.13), where the body has no local of its own to share the number with.
#[test]
fn an_at_time_written_through_a_let_has_the_gradient_of_the_time_written_out() {
    let run = |time: &str| {
        let design = CornerDesign::of(&format!(
            "module Res(p: Electrical, n: Electrical) {{}} analog for Res {{ i(p, n) +> v(p, n) / 1.0e3; }}
             module Cap(p: Electrical, n: Electrical) {{ signal q: Tracked; }} analog for Cap {{ potential(q) +> 1.0e-9 * v(p, n); i(p, n) +> ddt(q); }}
             module Det(y: Electrical) {{ vth: f64 = 0.5; signal hit: Bit = false; }}
             digital for Det {{ on at({time}) {{ hit <- true; }} }}
             analog for Det {{ v(y) +> if hit {{ 1.0 }} else {{ 0.0 }}; }}
             module Top() {{ signal y: Electrical; signal z: Electrical; let d = Det(y); let r = Res(y, z); let c = Cap(z, gnd); }}
"
        ));
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(30e-6), print_step: Some(5e-6), print: vec!["Top.z".into()], gradients: vec!["Top.d.vth".into()], ..RequestOverrides::default() };
        design.run(overrides).0
    };
    let written = run("vth * 1.0e-5");
    let through = run("{ let t = vth * 1.0e-5; t }");
    assert!(written.rows.len() > 1, "{written:?}");
    assert_eq!(through.columns, written.columns);
    assert_eq!(through.rows, written.rows);
}
