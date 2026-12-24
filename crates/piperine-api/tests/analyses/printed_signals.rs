//! What a run prints changes nothing the design computes or records (Part II §6 rule 19, Part VI §21): each design is run with no
//! `print`, with each entry of its list alone and with all of them, in `op`, `dc`, a transient, `ac`, `noise` and the analyses at the
//! transient's last instant, and every run has the same records with the same iterations, the same steps, and the same value, bit for
//! bit, of every signal two runs share.
//!
//! A `let` over a `ddt`, a `delay`, a `convolve` or a `last_accepted` that nothing of the model reads is among the entries: its value is
//! worked out after each step from the accepted history, with no unknown and no part in the truncation test (Part V §17.2 rule 1).

use std::collections::BTreeMap;

use piperine_api::{Project, RequestAnalysis, RequestGrid, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A design and the entries a run may print of it.
struct Printed {
    /// The source, its top `Top`.
    source: &'static str,
    /// The entries, each a path relative to the top.
    entries: &'static [&'static str],
    /// Those of the entries that a `noise` run prints: the operating-point variables that are no signal.
    held: &'static [&'static str],
    /// Whether the design has the source `v1` and the node `a`, which the runs that need an input and an output name.
    has_source: bool,
}

/// Two signals of a design with no unknown, one over the other, and a `let`.
const WITHOUT_UNKNOWN: Printed = Printed {
    source: "module Top() { signal x: VSignal; signal y: VSignal; }
analog for Top { let half = 1.5; v(x) +> 2.0 * half; v(y) +> v(x) * v(x); emit(\"t\", v: v(x) + v(y)); }
",
    entries: &["x", "y", "half"],
    held: &["half"],
    has_source: false,
};

/// A diode clamp driven through a resistor beside a capacitor, whose solve takes several iterations and whose transient steps are the
/// controller's. The signals are a scalar over a node, one over a value the block holds, one over a rate, one over a carrier, the elements of an array, one of a
/// child and one of an operator. `slope` is a `let` over a `ddt` the block contributes, whose state the design holds printed or not.
const DIODE_CLAMP: Printed = Printed {
    source: "module Vsource(p: Electrical, n: Electrical) { dc: f64 = 0.7; mag: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc + 2e5 * now() + ac_stim(mag); }
module Resistor(p: Electrical, n: Electrical) { r: f64 = 1.0k; }
analog for Resistor { i(p, n) +> v(p, n) / r + white_noise(1.0e-18); }
module Diode(p: Electrical, n: Electrical) { signal level: VSignal; }
analog for Diode { v(level) +> 3.0 * v(p, n); i(p, n) +> 1e-14 * ((v(p, n) / 0.02585).exp() - 1.0) + 1e-12 * ddt(p, n); emit(\"t\", v: v(p, n)); }
module scaled(node: Electrical) -> f64 { signal inner: VSignal; v(inner) + 1.0 }
analog for scaled { v(inner) +> 3.0 * v(node); }
module Top() {
    signal s: Electrical;
    signal a: Electrical;
    signal twice: VSignal;
    signal held: VSignal;
    signal k: VSignal;
    signal rate: VSignal;
    signal counted: VSignal;
    signal w: [VSignal; 2];
    signal n: Bit<u8> = 1;
    let v1 = Vsource(s, gnd);
    let r1 = Resistor(s, a);
    let d1 = Diode(a, gnd);
    let of = scaled(a);
    let slope = ddt(a);
}
analog for Top {
    let square = v(a) * v(a);
    v(twice) +> 2.0 * v(a);
    v(held) +> 5.0 * square;
    v(k) +> 1u * v(a);
    v(rate) +> v(a) + ddt(k);
    i(a) +> 1e-12 * slope;
    v(counted) +> n as f64 * v(a);
    for i in 0..2 { v(w[i]) +> (i as f64 + 2.0) * v(s, a); }
    emit(\"block\", v: square);
}
digital for Top { on at(0.4u) { n <- 2; } on settle() { emit(\"point\", t: now()); } }
",
    entries: &["a", "twice", "held", "rate", "counted", "w", "w[1]", "d1.level", "of.inner", "square", "slope", "n"],
    held: &["square", "slope"],
    has_source: true,
};

/// The past of one source, read by `let`s nothing of the model reads, in a design with no unknown.
const PAST_WITHOUT_UNKNOWN: Printed = Printed {
    source: "module M(a: Electrical) {
    let rate = ddt(a);
    let before = delay(a, 0.1u);
    let smooth = convolve(a, |lag| (lag - 0.05u).max(0.0), 1.0, |f| (1.0, 0.0));
    let last = last_accepted(a).unwrap_or(0.0);
}
analog for M { v(a) +> (10M * now()).sin(); emit(\"t\", v: v(a)); }
module Top() { signal a: Electrical; let m = M(a); }
",
    entries: &["a", "m.rate", "m.before", "m.smooth", "m.last"],
    held: &["m.rate", "m.before", "m.smooth", "m.last"],
    has_source: false,
};

/// The same past of a node a solve finds, beside a rate the model reads in a transient alone.
const PAST_OF_A_NODE: Printed = Printed {
    source: "module Vsource(p: Electrical, n: Electrical) { dc: f64 = 0.7; mag: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc + (10M * now()).sin() + ac_stim(mag); }
module Top() {
    signal s: Electrical;
    signal a: Electrical;
    let v1 = Vsource(s, gnd);
    let rate = ddt(a);
    let twice = 2.0 * ddt(s, a);
    let before = delay(a, 0.1u);
    let smooth = convolve(a, |lag| (lag - 0.05u).max(0.0), 1.0, |f| (1.0, 0.0));
    let last = last_accepted(a).unwrap_or(0.0);
}
analog for Top {
    i(s, a) +> v(s, a) / 1k + white_noise(1.0e-18);
    i(a) +> 1e-10 * ddt(a) + v(a) / 1k;
    emit(\"t\", v: v(a));
}
",
    entries: &["a", "rate", "twice", "before", "smooth", "last"],
    held: &["rate", "twice", "before", "smooth", "last"],
    has_source: true,
};

/// Derivatives whose leaves are a node a solve gives and a signal of a child, beside one that follows a signal-flow node: what is printed
/// changes which signals hold an unknown, and no slope.
const DERIVATIVES: Printed = Printed {
    source: "module Vsource(p: Electrical, n: Electrical) { dc: f64 = 0.7; mag: f64 = 1.0; }
analog for Vsource { v(p, n) +> dc + ac_stim(mag); }
module Held(p: Electrical) { pub signal w: Electrical; pub signal z: VSignal; }
analog for Held { v(w) +> 2.0 * v(p); v(z) +> 5.0 * v(p); }
module Top() {
    signal a: Electrical;
    signal x: Electrical;
    signal e: VSignal;
    signal instance: Electrical;
    signal own: Electrical;
    signal result: Electrical;
    signal f: Electrical;
    let v1 = Vsource(a, gnd);
    let held = Held(a);
}
analog for Top {
    v(x) +> 7.0 * v(a);
    v(instance) +> ddx(v(held.w) + v(a), v(a));
    v(own) +> ddx(v(x) + v(a), v(a));
    v(result) +> ddx(v(held.z) + v(a), v(a));
    v(e) +> 11.0 * v(a);
    v(f) +> ddx(v(e), v(a));
    emit(\"t\", instance: v(instance), own: v(own), result: v(result), f: v(f));
}
",
    entries: &["a", "x", "e", "instance", "own", "result", "f", "held.w", "held.z"],
    held: &[],
    has_source: true,
};

/// What one run gave.
#[derive(Debug, PartialEq)]
struct Given {
    /// Its records, in order, each as its debug text, which tells two numbers of different bits apart.
    records: Vec<String>,
    /// The first column of its table when that is no list of signals: the steps, the sweep points or the frequencies.
    rows: Vec<String>,
    /// The cells of each column, or of each signal of an `op`, by name.
    values: BTreeMap<String, Vec<String>>,
}

impl Given {
    /// What `table` and `kept` hold.
    fn of(table: &Table, kept: &Kept) -> Given {
        let records = kept.0.iter().map(|record| format!("{record:?}")).collect();
        let cells = |at: usize| table.rows.iter().map(|row| format!("{:?}", row[at])).collect::<Vec<_>>();
        if table.columns.first().is_some_and(|column| column == "signal") {
            let values = table.rows.iter().map(|row| (format!("{:?}", row[0]), vec![format!("{:?}", row[1])])).collect();
            return Given { records, rows: Vec::new(), values };
        }
        let values = table.columns.iter().enumerate().skip(1).map(|(at, column)| (column.clone(), cells(at))).collect();
        Given { records, rows: cells(0), values }
    }

    /// Asserts that this run and `other` recorded the same, stepped the same, and agree on every signal both name.
    fn assert_same(&self, other: &Given, what: &str) {
        assert_eq!(self.records, other.records, "{what}: the records");
        assert_eq!(self.rows, other.rows, "{what}: the steps");
        for (name, cells) in &self.values {
            if let Some(found) = other.values.get(name) {
                assert_eq!(cells, found, "{what}: `{name}`");
            }
        }
    }
}

impl Printed {
    /// The prints a run is given: none, each entry of `entries` alone, all of them.
    fn prints(entries: &[&str]) -> Vec<Vec<String>> {
        let alone = entries.iter().map(|entry| vec![entry.to_string()]);
        let all = entries.iter().map(|entry| entry.to_string()).collect();
        std::iter::once(Vec::new()).chain(alone).chain([all]).collect()
    }

    /// Runs `analysis` under `overrides` once for each print of `entries`, and asserts that every run gives what the one that prints
    /// all of them gives.
    fn assert_one_run(&self, analysis: &str, overrides: &RequestOverrides, entries: &[&str]) {
        let directory = tempfile::tempdir().expect("a temporary directory");
        let file = directory.path().join("printed.msl");
        std::fs::write(&file, self.source).expect("write the design");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let prints = Self::prints(entries);
        let runs: Vec<Vec<Given>> = prints.iter().map(|print| self.given(&project, analysis, overrides, print)).collect();
        let (all, others) = runs.split_last().expect("the run that prints every entry");
        assert!(entries.is_empty() || all[0].values.len() >= entries.len(), "{analysis}: {:?}", all[0].values.keys());
        for (print, run) in prints.iter().zip(others) {
            assert_eq!(run.len(), all.len());
            for (at, (one, whole)) in run.iter().zip(all).enumerate() {
                one.assert_same(whole, &format!("{analysis}, printing {print:?}, part {at}"));
            }
        }
    }

    /// What the run of `analysis` that prints `print` gives, and after a transient what each analysis at its last instant gives.
    fn given(&self, project: &Project, analysis: &str, overrides: &RequestOverrides, print: &[String]) -> Vec<Given> {
        let streams = ["t", "block", "point"].into_iter().filter(|stream| self.source.contains(&format!("\"{stream}\""))).map(String::from).collect();
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), print: print.to_vec(), streams, ..overrides.clone() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{analysis} {print:?}: {f}"));
        let mut kept = Kept::default();
        let table = session.run(&mut kept).unwrap_or_else(|f| panic!("{analysis} {print:?}: {f}"));
        let mut given = vec![Given::of(&table, &kept)];
        if analysis == "transient" {
            for request in self.at_the_last_instant() {
                let mut kept = Kept::default();
                // the table takes the entries of the run's `print` the analysis can give; a carrier alone leaves it none
                let table = session.analyze_here(request.clone(), &[], &mut kept).unwrap_or_else(|f| panic!("{request:?} {print:?}: {f}"));
                given.push(Given::of(&table, &kept));
            }
        }
        given
    }

    /// The analyses run at the last instant of a transient.
    fn at_the_last_instant(&self) -> Vec<RequestAnalysis> {
        if !self.has_source {
            return vec![RequestAnalysis::Op];
        }
        let grid = || RequestGrid::Points(3);
        vec![
            RequestAnalysis::Op,
            RequestAnalysis::Dc { sweep: "v1.dc".into(), from: 0.4, to: 0.8, step: 0.2 },
            RequestAnalysis::Ac { from: 1.0, to: 1e9, grid: grid() },
            RequestAnalysis::Noise { output: "a".into(), input: Some("v1".into()), from: 1.0, to: 1e9, grid: grid() },
        ]
    }

    /// Three frequencies from 1 Hz to 1 GHz, about the pole.
    fn frequencies() -> RequestOverrides {
        RequestOverrides { from: Some(1.0), to: Some(1e9), points: Some(3), ..RequestOverrides::default() }
    }
}

#[test]
fn a_print_changes_no_operating_point() {
    for design in [&WITHOUT_UNKNOWN, &DIODE_CLAMP, &PAST_WITHOUT_UNKNOWN, &PAST_OF_A_NODE, &DERIVATIVES] {
        design.assert_one_run("op", &RequestOverrides::default(), design.entries);
    }
}

#[test]
fn a_print_changes_no_sweep() {
    let sweep = RequestOverrides { sweep: Some("v1.dc".into()), from: Some(0.2), to: Some(0.8), step: Some(0.2), ..RequestOverrides::default() };
    for design in [&DIODE_CLAMP, &PAST_OF_A_NODE, &DERIVATIVES] {
        design.assert_one_run("dc", &sweep, design.entries);
    }
}

#[test]
fn a_print_changes_no_transient_and_no_analysis_at_its_last_instant() {
    for design in [&WITHOUT_UNKNOWN, &DIODE_CLAMP, &PAST_WITHOUT_UNKNOWN, &PAST_OF_A_NODE, &DERIVATIVES] {
        design.assert_one_run("transient", &RequestOverrides { stop: Some(1e-6), ..RequestOverrides::default() }, design.entries);
    }
}

#[test]
fn a_print_changes_no_small_signal_analysis() {
    // a carrier has no phasor, and a `noise` run prints no signal
    let continuous: Vec<&str> = DIODE_CLAMP.entries.iter().copied().filter(|entry| *entry != "n").collect();
    DIODE_CLAMP.assert_one_run("ac", &Printed::frequencies(), &continuous);
    for output in ["a", "twice"] {
        let noise = RequestOverrides { input: Some("v1".into()), output: Some(output.into()), ..Printed::frequencies() };
        DIODE_CLAMP.assert_one_run("noise", &noise, DIODE_CLAMP.held);
    }
    PAST_OF_A_NODE.assert_one_run("ac", &Printed::frequencies(), PAST_OF_A_NODE.entries);
    let noise = RequestOverrides { input: Some("v1".into()), output: Some("a".into()), ..Printed::frequencies() };
    PAST_OF_A_NODE.assert_one_run("noise", &noise, PAST_OF_A_NODE.held);
}

#[test]
fn a_printed_past_of_a_ramp_is_that_of_the_ramp() {
    const RAMP: &str = "module Top() { signal a: Electrical; let rate = ddt(a); let before = delay(a, 0.1u); let last = last_accepted(a).unwrap_or(-1.0); }
analog for Top { v(a) +> 1M * now(); }
";
    let directory = tempfile::tempdir().expect("a temporary directory");
    let file = directory.path().join("ramp.msl");
    std::fs::write(&file, RAMP).expect("write the design");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let prints: Vec<String> = ["a", "rate", "before", "last"].map(String::from).to_vec();
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(1e-6), print: prints, ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut Kept::default()).unwrap_or_else(|f| panic!("{f}"));
    let run: BTreeMap<String, Vec<TableCell>> = table.columns.iter().enumerate().map(|(at, column)| (column.clone(), table.rows.iter().map(|row| row[at].clone()).collect())).collect();
    let last = |name: &str| match run[name].last() {
        Some(TableCell::Real(value)) => *value,
        other => panic!("{name}: {other:?}"),
    };
    assert!((last("Top.rate") / 1e6 - 1.0).abs() < 1e-12, "the rate of the ramp: {}", last("Top.rate"));
    assert!((last("Top.before") - 0.9).abs() < 1e-12, "the ramp a tenth of a microsecond before: {}", last("Top.before"));
    // the row before the last one is the point accepted last
    let accepted = run["Top.a"].iter().rev().nth(1);
    assert_eq!(run["Top.last"].last(), accepted, "the ramp at the point accepted before");
}

#[test]
fn a_print_changes_no_solve_of_a_design_whose_signal_is_no_number() {
    // `root` is the root of a negative number at the solution: only the run that prints it reads it
    const NOT_A_NUMBER: Printed = Printed {
        source: "module Top() { signal a: Electrical; signal root: VSignal; }
analog for Top { v(a) +> -1.0; v(root) +> v(a).sqrt(); emit(\"t\", v: v(a)); }
",
        entries: &["a", "root"],
        held: &[],
        has_source: false,
    };
    NOT_A_NUMBER.assert_one_run("op", &RequestOverrides::default(), NOT_A_NUMBER.entries);
}
