//! Scope: the session options of a run: the keys `reltol`,
//! `abstol`, `vntol`, `trtol`, `temp`, `resolution`, `maxrounds`, `maxmicro` and `nodeset` reach
//! the context and the binding of every session, and a run that gives none keeps the solver's
//! defaults; and the order in which a param takes its value, the host last. Each fixture is MSL
//! written by the test; expected values come from the circuit's closed form or from the option's own
//! definition. Sessions build into a cache directory of this target.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use piperine_api::{TableCell, Failure, RequestOverrides, ApiProject, Record, Session, Table};
use piperine_solver::prelude::{AnalysisContext, TimePointRule};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// A source across a resistor, the modules the fixtures share.
const PARTS: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n";

/// A session of a lone file with options, and its run.
struct OptionsSession;

impl OptionsSession {
    /// The session of `text` (a lone file, top `Top`) with `overrides`.
    fn open(text: &str, overrides: RequestOverrides) -> Result<Session, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, text).expect("write");
        OptionsSession::open_file(&file, overrides)
    }

    fn open_file(path: &Path, overrides: RequestOverrides) -> Result<Session, Failure> {
        let project = ApiProject::file(path).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), ..overrides };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// The table of one run of `text`, and the records it delivered.
    fn run(text: &str, overrides: RequestOverrides) -> Result<(Table, Vec<Record>), Failure> {
        let mut session = OptionsSession::open(text, overrides)?;
        let kept = Rc::new(RefCell::new(Kept::default()));
        let table = session.run(kept.clone())?;
        let records = kept.borrow().0.clone();
        Ok((table, records))
    }

    fn op(print: &[&str]) -> RequestOverrides {
        RequestOverrides { analysis: Some("op".into()), print: print.iter().map(|s| s.to_string()).collect(), ..RequestOverrides::default() }
    }
}

/// Design texts the options tests put around a body.
struct OptionsSource;

impl OptionsSource {
    fn with_parts(rest: &str) -> String {
        format!("{PARTS}{rest}")
    }

    /// `Top`: the analog part, and the placements of a digital module `m`.
    fn mixed(modules: &str, placements: &str) -> String {
        format!("{PARTS}\n{modules}\nmodule Top() {{\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: 1.0 }};\n    let r1 = Resistor(a, gnd) {{ r: 1k }};\n{placements}}}\n")
    }
}

/// A value of an operating point's table.
struct OperatingPointReading;

impl OperatingPointReading {
    /// The value of the row named `signal` of an operating point.
    fn value(table: &Table, signal: &str) -> f64 {
        let row = table.rows.iter().find(|r| r[0] == TableCell::Text(signal.into())).unwrap_or_else(|| panic!("no row `{signal}` in {table:?}"));
        match &row[1] {
            TableCell::Real(v) => *v,
            other => panic!("a real, found {other:?}"),
        }
    }
}

/// A transient on a step budget and the time-point rule it is bound by.
struct StepBudget;

impl StepBudget {
    /// The transient of `tran_rc` to 10 us at `trtol = 0.001` (3241 steps, `a_smaller_trtol_takes_more_steps`)
    /// with the budget `max_steps`.
    fn tran_rc_with_budget(max_steps: Option<u32>) -> Result<Table, Failure> {
        let twin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins/tran_rc.msl");
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(10e-6), trtol: Some(0.001), max_steps, top: Some("TranRc".into()), ..RequestOverrides::default() };
        let project = ApiProject::file(&twin).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings())?.run(Rc::new(RefCell::new(Kept::default())))
    }

    /// The rule the digital engine of the session of `THERMOMETER` was bound with, the host having set
    /// `rule` on the request (`None` leaves the solver's own).
    fn bound_rule(rule: Option<TimePointRule>) -> TimePointRule {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        std::fs::write(&file, OptionsSource::with_parts(THERMOMETER)).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), ..OptionsSession::op(&["a"]) };
        let mut spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        spec.options.time_point_rule = rule;
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.circuit().expect("a circuit").bound().digital.time_point_rule()
    }
}

/// `Top`: a source of `temperature()` volts over a resistor.
const THERMOMETER: &str = "pub module Thermometer(p: Electrical, n: Electrical) {}\nanalog for Thermometer { v(p, n) +> temperature().unwrap_or(AMBIENT_TEMPERATURE); }\nmodule Top() {\n    signal a: Electrical;\n    let t = Thermometer(a, gnd);\n    let r = Resistor(a, gnd) { r: 1k };\n}\n";

/// `Top`: one node and a cubic conductance with the three roots 1, 2 and 3, so the operating
/// point it converges to depends on where Newton starts.
const CUBIC: &str = "pub module Cubic(p: Electrical, n: Electrical) {}\nanalog for Cubic { i(p, n) +> (v(p, n) - 1.0) * (v(p, n) - 2.0) * (v(p, n) - 3.0); }\nmodule Top() {\n    signal a: Electrical;\n    let c = Cubic(a, gnd);\n}\n";

#[test]
fn no_option_gives_the_default_context() {
    // HII-02 AC 1: a run with no option key builds the solver's own default context
    let session = OptionsSession::open(&OptionsSource::with_parts(THERMOMETER), OptionsSession::op(&["a"])).unwrap_or_else(|f| panic!("{f}"));
    let (got, want) = (session.context(), AnalysisContext::default());
    assert_eq!(got.tolerances.reltol, want.tolerances.reltol);
    assert_eq!(got.tolerances.abstol, want.tolerances.abstol);
    assert_eq!(got.tolerances.vntol, want.tolerances.vntol);
    assert_eq!(got.tolerances.trtol, want.tolerances.trtol);
    assert_eq!(got.tolerances.temperature, want.tolerances.temperature);
    assert_eq!(got.max_rounds, 20);
    assert_eq!(got.max_rounds, want.max_rounds);
}

#[test]
fn tolerance_keys_reach_the_context() {
    // HII-02 AC 2: each given tolerance replaces the default in the context, the others stay
    let overrides = RequestOverrides { reltol: Some(1e-5), abstol: Some(1e-14), vntol: Some(2e-7), trtol: Some(3.0), ..OptionsSession::op(&["a"]) };
    let session = OptionsSession::open(&OptionsSource::with_parts(THERMOMETER), overrides).unwrap_or_else(|f| panic!("{f}"));
    let got = &session.context().tolerances;
    assert_eq!((got.reltol, got.abstol, got.vntol, got.trtol), (1e-5, 1e-14, 2e-7, 3.0));
    let only = RequestOverrides { reltol: Some(1e-5), ..OptionsSession::op(&["a"]) };
    let session = OptionsSession::open(&OptionsSource::with_parts(THERMOMETER), only).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(session.context().tolerances.abstol, AnalysisContext::default().tolerances.abstol, "an option not given keeps its default");
}

#[test]
fn temp_is_celsius_read_by_temperature() {
    // HII-02 AC 3: `temp = 75` makes `temperature()` read 75 + 273.15 kelvin; a design whose source
    // is `temperature()` volts shows it
    let hot = OperatingPointReading::value(&OptionsSession::run(&OptionsSource::with_parts(THERMOMETER), RequestOverrides { temp: Some(75.0), ..OptionsSession::op(&["a"]) }).unwrap_or_else(|f| panic!("{f}")).0, "Top.a");
    let default = AnalysisContext::default().tolerances.temperature;
    let cold = OperatingPointReading::value(&OptionsSession::run(&OptionsSource::with_parts(THERMOMETER), OptionsSession::op(&["a"])).unwrap_or_else(|f| panic!("{f}")).0, "Top.a");
    // The operating point stops Newton when the update is within `reltol * |x| + vntol` (the
    // solver's convergence criterion, `Tolerances::has_converged`), so a reading is exact only
    // to that bound: with `--reltol 1e-9 --vntol 1e-12` the same run reads 300.15 exactly. Each
    // reading is held to that bound at its own value, and the two to the sum of their bounds.
    let t = AnalysisContext::default().tolerances;
    let bound = |x: f64| t.reltol * x.abs() + t.vntol;
    assert!((hot - 348.15).abs() <= bound(348.15), "temp = 75 reads 348.15 K: {hot}");
    assert!((cold - default).abs() <= bound(default), "no `temp` leaves the default {default} K: {cold}");
    assert!((hot - cold - (348.15 - default)).abs() <= bound(348.15) + bound(default), "the two runs differ by the 75 C step: {hot} against {cold}");
    // tightened, the same run converges to the exact value: the bound above is the criterion, not a defect
    let tight = RequestOverrides { temp: Some(75.0), reltol: Some(1e-9), vntol: Some(1e-12), ..OptionsSession::op(&["a"]) };
    let exact = OperatingPointReading::value(&OptionsSession::run(&OptionsSource::with_parts(THERMOMETER), tight).unwrap_or_else(|f| panic!("{f}")).0, "Top.a");
    assert!((exact - 348.15).abs() < 1e-6, "{exact}");
}

#[test]
fn a_nodeset_seeds_the_operating_point_and_keeps_its_solution() {
    // HII-02 AC 4: the cubic's operating point is one of its roots 1, 2, 3; a seed near 3 starts
    // Newton there and converges to 3, a seed near 1 to 1, and each answer is still a root of the
    // circuit's own equation (the seed moved the start, not the equation)
    let at = |seed: f64| {
        let overrides = RequestOverrides { nodeset: vec![("a".into(), seed)], ..OptionsSession::op(&["a"]) };
        OperatingPointReading::value(&OptionsSession::run(&OptionsSource::with_parts(CUBIC), overrides).unwrap_or_else(|f| panic!("{f}")).0, "Top.a")
    };
    let high = at(3.4);
    assert!((high - 3.0).abs() < 1e-6, "seeded at 3.4: {high}");
    let low = at(0.6);
    assert!((low - 1.0).abs() < 1e-6, "seeded at 0.6: {low}");
    for root in [high, low] {
        assert!(((root - 1.0) * (root - 2.0) * (root - 3.0)).abs() < 1e-5, "{root} is a root of the circuit");
    }
    // the full path names the same node as the relative one
    let full = RequestOverrides { nodeset: vec![("Top.a".into(), 3.4)], ..OptionsSession::op(&["a"]) };
    assert!((OperatingPointReading::value(&OptionsSession::run(&OptionsSource::with_parts(CUBIC), full).unwrap_or_else(|f| panic!("{f}")).0, "Top.a") - 3.0).abs() < 1e-6);
}

#[test]
fn a_nodeset_naming_nothing_is_e0801() {
    // HII-01 AC 6: an entry that names no node is `E0801` naming it, before any analysis
    let overrides = RequestOverrides { nodeset: vec![("nowhere".into(), 1.0)], ..OptionsSession::op(&["a"]) };
    let error = OptionsSession::open(&OptionsSource::with_parts(CUBIC), overrides).err().expect("the entry names nothing");
    assert!(matches!(&error, Failure::Host { code: "E0801", message } if message.contains("nowhere")), "{error:?}");
}

#[test]
fn resolution_rounds_an_at_to_its_tick() {
    // HII-02 AC 5: with `resolution = 1u` a timer written at 1.4 us fires on the tick, 1 us; with
    // the default tick it fires at 1.4 us
    let m = "module M() {}\ndigital for M { on at(1.4u) { emit(\"s\", k: 1); } }\n";
    let design = OptionsSource::mixed(m, "    let m = M();\n");
    let time_of = |overrides: RequestOverrides| {
        // a `max_step` of zero ticks is refused, so the coarse run takes one tick
        let max_step = overrides.resolution.unwrap_or(1e-7);
        let (_, records) = OptionsSession::run(&design, RequestOverrides { top: Some("Top".into()), max_step: Some(max_step), ..overrides }).unwrap_or_else(|f| panic!("{f}"));
        assert_eq!(records.len(), 1, "{records:?}");
        records[0].time.expect("a time")
    };
    let stop = RequestOverrides { analysis: Some("transient".into()), stop: Some(3e-6), ..RequestOverrides::default() };
    let rounded = time_of(RequestOverrides { resolution: Some(1e-6), ..stop.clone() });
    assert!((rounded - 1e-6).abs() < 1e-12, "{rounded}");
    let exact = time_of(stop);
    assert!((exact - 1.4e-6).abs() < 1e-12, "{exact}");
}

/// `Top`: a driver raises `d` when the analysis starts and a converter turns it into a voltage the operating
/// point reads, so the point needs a second round after the first instant.
const TWO_ROUNDS: &str = "module Drv(out d: Bit = false) {}\ndigital for Drv { on init() { d <- true; } }\nmodule Top() {\n    signal d: Bit;\n    signal a: Electrical;\n    signal vdd: Electrical;\n    let v = Vsource(vdd, gnd) { dc: 1.0 };\n    let drv = Drv(d);\n    let conv = D2A(d, a, vdd);\n}\n";

#[test]
fn maxrounds_bounds_the_operating_point() {
    // HII-02 AC 6: with the default bound the point settles with the converter at 1 V; with
    // `maxrounds = 1` the second round it needs is past the bound and the run fails with E0506
    // naming 1
    let design = OptionsSource::with_parts(TWO_ROUNDS);
    let (table, _) = OptionsSession::run(&design, OptionsSession::op(&["a"])).unwrap_or_else(|f| panic!("{f}"));
    assert!((OperatingPointReading::value(&table, "Top.a") - 1.0).abs() < 2e-3, "{table:?}");
    let error = OptionsSession::run(&design, RequestOverrides { maxrounds: Some(1), ..OptionsSession::op(&["a"]) }).err().expect("one round is not enough");
    let text = error.to_string();
    assert!(text.contains("E0506"), "{text}");
    assert!(text.contains("1 rounds"), "{text}");
}

/// `Top`: a net that toggles itself with no delay once armed, so an instant never goes quiet.
const TOGGLER: &str = "module Flip(out q: Bit = false) {}\ndigital for Flip {\n    on init() || q.changed() { q <- !q; }\n}\n";

#[test]
fn maxmicro_bounds_an_instant() {
    // HII-02 AC 7: with `maxmicro = 5` the zero-delay toggle fails naming 5; with no key it
    // fails naming the engine's 1000
    let design = OptionsSource::mixed(TOGGLER, "    signal q: Bit;\n    let f = Flip(q);\n");
    let bounded = OptionsSession::run(&design, RequestOverrides { maxmicro: Some(5), ..OptionsSession::op(&["a"]) }).err().expect("5 microsteps are not enough");
    let text = bounded.to_string();
    assert!(text.contains("E0501") && text.contains("5 microsteps"), "{text}");
    let default = OptionsSession::run(&design, OptionsSession::op(&["a"])).err().expect("an instant that never goes quiet fails");
    assert!(default.to_string().contains("1000 microsteps"), "{default}");
}

#[test]
fn a_smaller_trtol_takes_more_steps() {
    // HII-02 AC 8 (amended): `trtol` reaches the solver's step assessment; the RC charging curve of
    // `tran_rc` to 10 us with `trtol = 0.001` rejects steps the default (7) accepts, and the
    // retries make the accepted grid finer: more accepted steps than with no `trtol`
    let twin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins/tran_rc.msl");
    let steps = |trtol: Option<f64>| {
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(10e-6), trtol, top: Some("TranRc".into()), ..RequestOverrides::default() };
        let project = ApiProject::file(&twin).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(Rc::new(RefCell::new(Kept::default()))).unwrap_or_else(|f| panic!("{f}")).rows.len()
    };
    let (default, tight) = (steps(None), steps(Some(0.001)));
    assert!(tight > default, "trtol = 0.001 took {tight} steps, the default {default}");
}

#[test]
fn a_run_past_max_steps_fails_and_succeeds_when_raised() {
    // HII-02 AC 9: a transient that needs about 3300 attempts fails at a budget of 1000 with the
    // solver's own message naming it, and succeeds with the budget raised to 100000
    let error = StepBudget::tran_rc_with_budget(Some(1000)).err().expect("1000 attempts are not enough");
    assert!(error.to_string().contains("exceeded the 1000 step budget"), "{error}");
    let table = StepBudget::tran_rc_with_budget(Some(100_000)).unwrap_or_else(|f| panic!("{f}"));
    assert!(table.rows.len() > 1000, "{} rows", table.rows.len());
}

#[test]
fn max_steps_defaults_to_two_million() {
    // HII-02 AC 9: with no `max_steps` the run gives the solver no budget of its own, and the
    // solver's default is 2,000,000 (the value before this feature)
    let session = OptionsSession::open(&OptionsSource::with_parts(THERMOMETER), OptionsSession::op(&["a"])).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(session.spec().options.max_steps, None);
    assert_eq!(piperine_solver::prelude::TransientAnalysisOptions::new(1.0, 1e-3).max_steps, 2_000_000);
}

/// A manifest with one run `[run.a]`, as the host reads it.
struct Manifest;

impl Manifest {
    /// The run `[run.a]` of `keys` (`analysis = "op"` is given).
    fn run(keys: &str) -> Result<piperine_api::RunSpec, Vec<Failure>> {
        let text = format!("[run.a]\nanalysis = \"op\"\n{keys}");
        piperine_api::RunSpec::read(&text, Path::new("Piperine.toml")).map(|runs| runs.into_iter().next().expect("one run"))
    }
}

#[test]
fn simparam_flag_is_repeatable_and_a_non_number_is_p0010() {
    // AO-07 AC 5: the table `simparam = { gain = 2, bias = 0.5 }` gives entries in source order; a
    // flag entry of the same name wins and one of a new name is added after them; a value that is
    // not a number is a P0010.
    let table = Manifest::run("simparam = { gain = 2, bias = 0.5 }\n").unwrap_or_else(|f| panic!("{f:?}"));
    assert_eq!(table.options.session_parameters, [("gain".to_string(), 2.0), ("bias".to_string(), 0.5)]);
    let flags = RequestOverrides { simparam: vec![("gain".into(), 9.0), ("extra".into(), 1.0)], ..RequestOverrides::default() };
    let merged = table.merged(&flags).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(merged.options.session_parameters, [("gain".to_string(), 9.0), ("bias".to_string(), 0.5), ("extra".to_string(), 1.0)]);
    let faults = Manifest::run("simparam = { gain = \"two\" }\n").expect_err("a string is no number");
    assert!(format!("{faults:?}").contains("P0010") && format!("{faults:?}").contains("`gain`"), "{faults:?}");
}

#[test]
fn a_simparam_entry_naming_an_option_is_p0010() {
    // AO-07 AC 5 (D13): `reltol`, `abstol`, `vntol`, `trtol` and `temp` have their own
    // keys, so a `simparam` entry of one of those names is a P0010 naming it, from the table or a flag.
    for name in ["reltol", "abstol", "vntol", "trtol", "temp"] {
        let faults = Manifest::run(&format!("simparam = {{ {name} = 1 }}\n")).expect_err(name);
        assert!(format!("{faults:?}").contains("P0010") && format!("{faults:?}").contains(name), "{name}: {faults:?}");
        let flags = RequestOverrides { analysis: Some("op".into()), simparam: vec![(name.into(), 1.0)], ..RequestOverrides::default() };
        let fault = piperine_api::RunSpec::from_flags("a", &flags).expect_err(name);
        assert!(format!("{fault:?}").contains("P0010"), "{name}: {fault:?}");
    }
}

#[test]
fn a_run_key_tnom_is_refused() {
    // AO-08 AC 1 (withdrawn run `tnom`): the nominal temperature is a per-instance param, so a run
    // table that gives `tnom` is a P0010 naming the key and listing what a run takes.
    let faults = Manifest::run("tnom = 50\n").expect_err("tnom is no run key");
    let report = format!("{faults:?}");
    assert!(report.contains("P0010") && report.contains("unknown key `tnom`"), "{report}");
}

/// A half-second clock beside a one-hertz sine that a comparator watches: the digital side has a
/// periodic event of its own and the analog side a located crossing, both on the tick grid.
const SLOW_DESIGN: &str = "pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c > 0.0; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\nmodule Tick(out clk: Bit = false) { }\ndigital for Tick { on clk.changed() { clk <- !clk after 0.5; emit(\"clock\", t: now()); } }\nmodule Sine(p: Electrical) { }\nanalog for Sine { v(p) +> (6.283185307179586 * now()).sin(); }\nmodule Top() { signal over: Tracked;\n    signal a: Electrical;\n    signal clk: Bit;\n    let s = Sine(a);\n    let c1 = Capacitor(a, gnd) { c: 1u };\n    let m = Tick(clk);\n}\nanalog for Top { potential(over) +> v(a) - 0.5; }\ndigital for Top { on above(over) { emit(\"rise\", t: now()); } }\n";

/// A `seconds`-long transient of `SLOW_DESIGN` at the default resolution, and what it must show.
struct LongRun {
    /// The run's length, in whole seconds.
    seconds: usize,
    /// How far past `seconds` the stop is asked for: a stop is an `f64` of seconds, which past
    /// about a quarter of an hour cannot name the tick of an edge exactly at it.
    past: f64,
}

impl LongRun {
    /// The instants of the `stream` records of the run.
    fn instants(&self, stream: &str) -> Vec<f64> {
        let overrides = RequestOverrides { top: Some("Top".into()), max_step: Some(0.25), analysis: Some("transient".into()), stop: Some(self.seconds as f64 + self.past), ..RequestOverrides::default() };
        let (_, records) = OptionsSession::run(SLOW_DESIGN, overrides).unwrap_or_else(|f| panic!("{f}"));
        records.iter().filter(|r| r.stream == stream).map(|r| r.time.expect("a time")).collect()
    }

    /// Asserts that every instant of `stream` lies within `tolerance` seconds of `want`'s.
    fn assert_on_time(&self, stream: &str, want: &[f64], tolerance: f64) {
        let got = self.instants(stream);
        assert_eq!(got.len(), want.len(), "{stream}: {got:?}");
        for (got, want) in got.iter().zip(want) {
            assert!((got - want).abs() <= tolerance, "`{stream}` at {got} s, due at {want} s");
        }
    }

    /// Runs and checks the digital clock (every half second, from 0) lands within `clock` seconds
    /// of its edges and the sine's rising crossing of one half (at `k + 1/12` s) within `crossing`.
    fn assert_events_on_time(&self, clock: f64, crossing: f64) {
        let edges: Vec<f64> = (0..=2 * self.seconds).map(|k| k as f64 / 2.0).collect();
        self.assert_on_time("clock", &edges, clock);
        let crossings: Vec<f64> = (0..self.seconds).map(|k| k as f64 + 1.0 / 12.0).collect();
        self.assert_on_time("rise", &crossings, crossing);
    }
}

#[test]
fn a_twenty_second_transient_runs_at_the_default_resolution() {
    // §15 T1-T4: at 1 fs a tick is finer than an f64 second past 2^52 ticks (4.5 s); the analog
    // side counts its time from a tick epoch (T25), so a run past 8 s still lands its events
    LongRun { seconds: 20, past: 0.0 }.assert_events_on_time(1e-9, 1e-6);
}

#[test]
fn a_hundred_second_transient_runs_at_the_default_resolution() {
    LongRun { seconds: 100, past: 0.0 }.assert_events_on_time(1e-9, 1e-6);
}

#[test]
fn an_hour_long_transient_runs_at_the_default_resolution() {
    // T25 (TP-11): the analog time is a tick epoch plus a small offset, so 3.6e18 ticks (an hour at
    // 1 fs) land every clock edge on its tick, to the 4.5e-13 s an `f64` of 3600 s can say (the
    // stopgap this replaced moved a step by 0.1 ns and fails it), and every crossing where a
    // located crossing may lie: its value under the default `etol` (the 1 uV `vntol`) on the
    // sine's slope at one half, or within the default `ttol` of 1 ps, plus a tick
    let slope = 2.0 * std::f64::consts::PI * (std::f64::consts::PI / 6.0).cos();
    let crossing = 1e-6 / slope + 1e-12 + 1e-15;
    LongRun { seconds: 3600, past: 1e-6 }.assert_events_on_time(1e-12, crossing);
}

#[test]
fn the_time_point_rule_is_a_host_option_with_no_run_key() {
    // TP-06 AC 3 and D8: a session lands by the observable rule unless the host sets the reference
    // mode on its request; a run table cannot name it (no key), and `every_run_key_has_its_flag` in
    // the CLI pins that no flag does either
    assert_eq!(StepBudget::bound_rule(None), TimePointRule::Observable);
    assert_eq!(StepBudget::bound_rule(Some(TimePointRule::Declared)), TimePointRule::Declared);
    let faults = Manifest::run("time_point_rule = \"declared\"\n").expect_err("no such key");
    assert!(format!("{faults:?}").contains("unknown key `time_point_rule`"), "{faults:?}");
}

#[test]
fn own02_ac10_give_param_last_value_bound_order_default() {
    // §8.1.17: a param holds the last value that bound it, in the order default, alias, placement, host. Each level drives a node at
    // the value its `Level` holds
    let source = "module Level(p: Electrical) { volts: f64 = 1.0; }\nanalog for Level { v(p, gnd) +> volts; }\nalias Two = Level { volts: 2.0 };\n\
                  module Top() {\n    g: f64;\n    signal a: Electrical; signal b: Electrical; signal c: Electrical; signal d: Electrical; signal e: Electrical;\n\
                  let by_default = Level(a); let by_alias = Two(b); let by_block = Two(c) { volts: 3.0 }; let by_host = Two(d) { volts: 3.0 };\n    let of_top = Level(e) { volts: g };\n}\n";
    let bound = |params: &[(&str, f64)]| RequestOverrides { params: params.iter().map(|(name, value)| (name.to_string(), *value)).collect(), ..OptionsSession::op(&["a", "b", "c", "d", "e"]) };
    let (table, _) = OptionsSession::run(source, bound(&[("by_host.volts", 4.0), ("Top.g", 5.0)])).unwrap_or_else(|f| panic!("{f}"));
    let volts: Vec<f64> = ["Top.a", "Top.b", "Top.c", "Top.d", "Top.e"].iter().map(|signal| OperatingPointReading::value(&table, signal)).collect();
    assert_eq!(volts, [1.0, 2.0, 3.0, 4.0, 5.0]);
    // `g` has no default and no placement binds the top: with no host value the design has none
    match OptionsSession::open(source, bound(&[("by_host.volts", 4.0)])) {
        Err(Failure::Diagnostics { found, .. }) => {
            assert_eq!(found.iter().map(|found| found.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0319"]);
            assert!(found[0].diagnostic.message.contains("`g`"), "{}", found[0].diagnostic.message);
        }
        Err(other) => panic!("the elaboration's diagnostic, found {other}"),
        Ok(_) => panic!("a session of a top with an unbound required param"),
    }
}
