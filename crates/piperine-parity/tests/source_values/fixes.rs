//! Correctness fixes run from MSL source (feature `msl-fixes`): one test per
//! criterion, each module written in `tests/fixes/`, elaborated by the front end, compiled
//! and run on the solver. Every expected value is written from the criterion
//! it cites, never read back from the model.
#![cfg(unix)]

use piperine_parity::source::bytes::CarrierBytes;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::project::ParityProject;
use piperine_ir::Ir;
use piperine_solver::prelude::{AnalysisContext, DcAnalysisResult, NodeIdentifier};
use piperine_solver::protocol::{ObservationKind, SideObservation};

use piperine_parity::mixed_design;

use mixed_design::Seen;
use piperine_parity::buck_fixture::{NetChanges, HIGH, LOW};
use piperine_parity::mixed_design::BuiltDesign;
use piperine_parity::host::HostRun;
use piperine_api::{Project, Failure, RequestOverrides, Session};
use piperine_parity::sinks::Ignore;

/// One nanosecond in ticks.
const NS: i64 = 1_000_000;

/// The model files of `tests/fixes/`, loaded as projects.
struct FixesModels;

impl FixesModels {
    fn project(file: &str) -> ParityProject {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixes").join(file);
        ParityProject::new(&path)
    }
}

/// What a design gives, made once a process for each file and top however many rows of however many tests read it: a
/// run of a design is deterministic, so a second one would repeat the first at the cost of a load of the standard library.
struct OncePerDesign<V> {
    made: Mutex<BTreeMap<(String, String), Arc<OnceLock<V>>>>,
}

impl<V> OncePerDesign<V> {
    const fn new() -> OncePerDesign<V> {
        OncePerDesign { made: Mutex::new(BTreeMap::new()) }
    }

    /// The place of what `top` of `file` gives; the lock on the table is released before it is made.
    fn of(&self, file: &str, top: &str) -> Arc<OnceLock<V>> {
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        made.entry((file.to_string(), top.to_string())).or_default().clone()
    }
}

/// The operating points solved, each with the design its nodes are named by.
static POINTS: OncePerDesign<(Arc<Ir>, DcAnalysisResult)> = OncePerDesign::new();

/// What the 10 ns transients observed.
static COMMITS: OncePerDesign<Vec<SideObservation>> = OncePerDesign::new();

/// What the benches of `tests/fixes/` commit, record and settle to, read back from a run.
struct FixesReadings;

impl FixesReadings {
    /// What `top` of `file` commits to the carrier `path` in a 10 ns transient: the one change at
    /// the first rising edge (2.5 ns).
    fn first_commit(file: &str, top: &str, path: &str) -> Vec<(i64, Vec<u8>)> {
        let run = COMMITS.of(file, top);
        let observed = run.get_or_init(|| BuiltDesign::of(&FixesModels::project(file), top).run(10e-9, 1e-9).all().to_vec());
        NetChanges::transient(&Seen::from_observations(observed.clone()), path)
    }

    /// The operating point of `top` of `literal_sources.msl`: `v(a)`.
    fn literal_source_op(top: &str) -> f64 {
        Self::source_op("literal_sources.msl", top)
    }

    /// The operating point of `top` of `file`: `v(a)`.
    fn source_op(file: &str, top: &str) -> f64 {
        Self::node_op(file, top, "a")
    }

    /// The operating point of `top` of `file`: the potential of the node `node` of the top.
    fn node_op(file: &str, top: &str, node: &str) -> f64 {
        let point = POINTS.of(file, top);
        let (ir, solved) = point.get_or_init(|| {
            let mut running = FixesModels::project(file).compile(top).unwrap_or_else(|r| panic!("{r}"));
            let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
            (running.ir.clone(), solved)
        });
        let found = ir.node_at(&format!("{top}.{node}")).unwrap_or_else(|| panic!("node {node}"));
        solved.get_node(&NodeIdentifier::Anonymous(found.id().index())).unwrap_or_else(|| panic!("v({node})"))
    }

    /// The instants of every record of the transient of `top` of `file`, in order.
    fn record_times(file: &str, top: &str, stop: f64, step: f64) -> Vec<f64> {
        let seen = BuiltDesign::of(&FixesModels::project(file), top).run(stop, step);
        seen.all()
            .iter()
            .filter(|o| matches!(o.kind, ObservationKind::Record { .. }))
            .map(|o| o.time)
            .collect()
    }

    /// The instant (seconds) of the one change of `hit` in `top` of `cross_tol.msl`, run to 3 us.
    fn rc_crossing(top: &str) -> f64 {
        let seen = BuiltDesign::of(&FixesModels::project("cross_tol.msl"), top).run(3e-6, 0.05e-6);
        let changes = NetChanges::transient(&seen, &format!("{top}.hit"));
        assert_eq!(changes.len(), 1, "{top}: one crossing: {changes:?}");
        changes[0].0 as f64 * 1e-15
    }

    /// The instant of the last step of the transient of `top` of `finish.msl`, run to 4 ns.
    fn last_step(top: &str) -> (Seen, f64) {
        let (seen, result) = BuiltDesign::of(&FixesModels::project("finish.msl"), top).run_with(4e-9, 0.5e-9);
        let last = result.iter().last().expect("a time point").time();
        (seen, last)
    }

    /// The instants of every record the run observed.
    fn all_record_instants(seen: &Seen) -> Vec<f64> {
        seen.all().iter().filter(|o| matches!(o.kind, ObservationKind::Record { .. })).map(|o| o.time).collect()
    }

    /// The failure the host library gives for the operating point of `top` of `file`, opened as a project as `piperine run`
    /// does: a run that must fail.
    fn op_failure(file: &str, top: &str) -> Failure {
        let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixes").join(file);
        let project = Project::file(&path).unwrap_or_else(|f| panic!("{file}: project: {f}"));
        let overrides = RequestOverrides { top: Some(top.to_string()), analysis: Some("op".to_string()), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{file}: request: {f}"));
        let mut session = Session::open(&project, &spec, &HostRun::settings()).unwrap_or_else(|f| panic!("{file}: open: {f}"));
        session.run(&mut Ignore).expect_err("the run of this design must fail")
    }
}

#[test]
fn an_enum_deriving_partial_ord_orders_its_variants_in_a_reaction() {
    let seen = BuiltDesign::of(&FixesModels::project("enum_order.msl"), "OrderBench").run(10e-9, 1e-9);
    // FIX-07 AC 1: for `enum Md { Lo, Hi }`, `Lo < Hi` is true (`lt` goes false to true) and
    // `Hi <= Lo` is false (`le` goes true to false), at the first rising edge, 2.5 ns.
    assert_eq!(NetChanges::transient(&seen, "OrderBench.lt"), vec![(5 * NS / 2, HIGH.to_vec())]);
    assert_eq!(NetChanges::transient(&seen, "OrderBench.le"), vec![(5 * NS / 2, LOW.to_vec())]);
}

#[test]
fn two_analog_blocks_act_as_one() {
    // FIX-08 AC 1: two blocks each a 0.5 mA source into 1 kΩ: v(a) = 2 · 0.5 mA · 1 kΩ. The sources
    // read a param (`ia`) because the literal `0.5m` is B1, FIX-04 (T22).
    let mut running = FixesModels::project("two_blocks.msl").compile("Bench").unwrap_or_else(|r| panic!("{r}"));
    let a = running.ir.node_at("Bench.a").expect("node a");
    let id = NodeIdentifier::Anonymous(a.id().index());
    let solved = running.circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
    let actual = solved.get_node(&id).expect("v(a)");
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("two analog blocks", "v(a)", Coordinate::OperatingPoint), 1.0, actual);
}

#[test]
fn left_out_optional_arguments_are_none() {
    // FIX-06 AC 1: `f(1.0)` is 1 + 10 + 100.
    assert_eq!(FixesReadings::first_commit("optional_args.msl", "LeftOutBench", "LeftOutBench.r"), vec![(5 * NS / 2, CarrierBytes::real(111.0))]);
}

#[test]
fn a_named_optional_argument_binds_by_name() {
    let seen = BuiltDesign::of(&FixesModels::project("optional_args.msl"), "NamedBench").run(10e-9, 1e-9);
    // FIX-06 AC 2: `f(1.0, z: 3.0)` is 1 + 10 + 3; the edge case `f(1.0, z: 3.0, y: 2.0)`
    // binds both by name, in any order: 1 + 2 + 3.
    assert_eq!(NetChanges::transient(&seen, "NamedBench.r"), vec![(5 * NS / 2, CarrierBytes::real(14.0))]);
    assert_eq!(NetChanges::transient(&seen, "NamedBench.both"), vec![(5 * NS / 2, CarrierBytes::real(6.0))]);
}

#[test]
fn a_plain_value_for_an_option_is_some() {
    // FIX-06 AC 3: `f(1.0, 2.0)` is 1 + 2 + 100.
    assert_eq!(FixesReadings::first_commit("optional_args.msl", "PlainBench", "PlainBench.r"), vec![(5 * NS / 2, CarrierBytes::real(103.0))]);
}

#[test]
fn none_and_some_pass_positionally() {
    // FIX-06 AC 4: `f(1.0, None, Some(3.0))` is 1 + 10 + 3.
    assert_eq!(FixesReadings::first_commit("optional_args.msl", "PositionalBench", "PositionalBench.r"), vec![(5 * NS / 2, CarrierBytes::real(14.0))]);
}

#[test]
fn a_literal_flow_source_builds_and_runs() {
    // FIX-04 AC 1: `i(gnd, a) +> 1m;` into 1 kΩ is 1.0 V.
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("literal flow source", "v(a)", Coordinate::OperatingPoint), 1.0, FixesReadings::literal_source_op("FlowBench"));
}

#[test]
fn a_literal_potential_source_builds_and_runs() {
    // FIX-04 AC 2: `v(a, gnd) +> 2.0;` is 2.0 V.
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("literal potential source", "v(a)", Coordinate::OperatingPoint), 2.0, FixesReadings::literal_source_op("PotentialBench"));
}

#[test]
fn float_remainder_folds_like_the_run() {
    // SM-16 (§1.5.22): `%` of two `f64` is the remainder of the division truncated toward zero, with the sign of the
    // dividend, whether the const evaluator folds it or the run computes it from parameters: 7.5 % 2.0 is 1.5,
    // -7.5 % 2.0 is -1.5, 7.5 % -2.0 is 1.5. The wanted values are written from the rule, not read back.
    for (computed, folded, wanted) in [
        ("ComputedPositiveBench", "FoldedPositiveBench", 1.5),
        ("ComputedNegativeBench", "FoldedNegativeBench", -1.5),
        ("ComputedNegativeDivisorBench", "FoldedNegativeDivisorBench", 1.5),
    ] {
        let run = FixesReadings::source_op("float_remainder.msl", computed);
        let fold = FixesReadings::source_op("float_remainder.msl", folded);
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("remainder in the run", "v(a)", Coordinate::OperatingPoint), wanted, run);
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("remainder folded", "v(a)", Coordinate::OperatingPoint), wanted, fold);
        assert_eq!(run, fold, "{computed} and {folded} agree");
    }
}

#[test]
fn float_remainder_of_every_width_folds_like_the_run() {
    // SM-16 (§1.5.22): `-10.5 % 3.25` is `-0.75` in `f16`, `f32`, `f64` and `f128`: the quotient truncates to -3 and
    // `-10.5 + 3 * 3.25` is exact in every width. The folded constant and the remainder computed in the run commit the
    // bytes of -0.75, written from the format (sign, exponent field, fraction).
    let quad = 1u128 << 127 | 0x3FFE << 112 | 1 << 111;
    for (width, top, wanted) in [
        ("f16", "RemainderF16Bench", (0xBA00u16).to_le_bytes().to_vec()),
        ("f32", "RemainderF32Bench", (-0.75f32).to_le_bytes().to_vec()),
        ("f64", "RemainderF64Bench", (-0.75f64).to_le_bytes().to_vec()),
        ("f128", "RemainderF128Bench", quad.to_le_bytes().to_vec()),
    ] {
        let seen = BuiltDesign::of(&FixesModels::project("float_remainder_widths.msl"), top).run(3e-9, 0.5e-9);
        for net in ["folded", "computed"] {
            let committed = NetChanges::transient(&seen, &format!("{top}.{net}")).pop().unwrap_or_else(|| panic!("{width}: `{net}` commits")).1;
            assert_eq!(&committed[..wanted.len()], &wanted[..], "{width}: `{net}` is -0.75: {committed:?}");
        }
    }
}

#[test]
fn sm16_ac1_b_computed_f64_analog_reaction_const_context() {
    // SM-16 AC 1: `-10.5 % 3.25` is -0.75 in `analog` (computed from params), in a reaction and in a const context, the
    // same value, and under `ddx` the derivative `da - db * trunc(a / b)`: of `x % 3.25` against `x` it is 1, of
    // `-10.5 % (x + 1.0)` it is `-trunc(-10.5 / (x + 1.0))`, 3 at x = 2.0, so 4 together. The wanted values are written from the rule.
    let seen = BuiltDesign::of(&FixesModels::project("float_remainder_widths.msl"), "RemainderF64Bench").run(3e-9, 0.5e-9);
    let reaction = NetChanges::transient(&seen, "RemainderF64Bench.computed").pop().expect("the reaction commits").1;
    assert_eq!(&reaction[..8], &(-0.75f64).to_le_bytes()[..], "the reaction computes -0.75");
    let derivative = FixesReadings::node_op("float_remainder.msl", "RemainderDerivativeBench", "o");
    let computed = FixesReadings::node_op("float_remainder.msl", "RemainderDerivativeBench", "q");
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("remainder in analog", "v(q)", Coordinate::OperatingPoint), -0.75, computed);
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("remainder folded", "v(a)", Coordinate::OperatingPoint), -0.75, FixesReadings::source_op("float_remainder.msl", "FoldedWidthBench"));
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("derivative of the remainder", "v(o)", Coordinate::OperatingPoint), 4.0, derivative);
}

#[test]
fn a_zero_argument_function_builds_and_runs() {
    // A function called with no argument has nothing to fix its `Real` type: `fn two() -> f64 { 2.0 }`
    // in `v(a, gnd) +> two();` is 2.0 V (it was a `rustc` E0283), and in a reaction commits 2.0.
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("zero-argument function", "v(a)", Coordinate::OperatingPoint), 2.0, FixesReadings::literal_source_op("FnBench"));
    let seen = BuiltDesign::of(&FixesModels::project("literal_sources.msl"), "FnReactionBench").run(3e-9, 0.5e-9);
    let last = NetChanges::transient(&seen, "FnReactionBench.lv").pop().expect("a commit").1;
    assert_eq!(&last[..8], &2.0f64.to_le_bytes(), "{last:?}");
}

#[test]
fn a_carrier_driven_current_builds_and_runs() {
    // FIX-04 AC 3: `lv` committed to 2.0 at 1 ns gives 2 mA into 1 kΩ: 2.0 V after 1 ns.
    let built = BuiltDesign::of(&FixesModels::project("literal_sources.msl"), "CarrierBench");
    let a = NodeIdentifier::Anonymous(built.ir.node_at("CarrierBench.a").expect("node a").id().index());
    let (_, result) = built.run_with(3e-9, 0.1e-9);
    let last = result.iter().last().expect("a time point");
    assert!(last.time() > 1.5e-9, "the run passes 1 ns: {}", last.time());
    ToleranceContract::TRAN_VOLTAGE.assert(&Point::new("carrier driven current", "v(a)", Coordinate::OperatingPoint), 2.0, last.get_node(&a).expect("v(a)"));
}

#[test]
fn a_cross_over_a_maybe_unknown_carrier_builds() {
    // FIX-05 AC 1: a `cross` argument that reads a carrier that may be unknown (`absdelta`'s
    // `last`, unknown until its first commit) builds: `build` compiles the
    // generated source and fails on any rustc error or warning.
    let built = BuiltDesign::of(&FixesModels::project("absdelta.msl"), "AbsdeltaBench");
    assert!(built.compiled.circuit().is_ok(), "the compiled design makes a circuit");
}

#[test]
fn absdelta_fires_every_two_tenths_of_a_volt() {
    // FIX-05 AC 2: `v(a)` = 1 V/µs · t; `absdelta(a, 0.2)` writes `hit` at 0 (`init()`) and at
    // 0.2, 0.4, 0.6 and 0.8 µs, each within the solver's default `ttol` (1 ps, `SeenSink` docs of
    // `TransientAnalysisOptions::ttol`) of the exact time.
    let times = FixesReadings::record_times("absdelta.msl", "AbsdeltaBench", 0.9e-6, 0.05e-6);
    let exact = [0.0, 0.2e-6, 0.4e-6, 0.6e-6, 0.8e-6];
    assert_eq!(times.len(), exact.len(), "five records: {times:?}");
    for (t, want) in times.iter().zip(exact) {
        assert!((t - want).abs() <= 1e-12, "a record at {t}, wanted {want} within 1 ps: {times:?}");
    }
}

#[test]
fn a_cross_over_a_nan_of_known_values_warns_and_the_run_goes_on() {
    // DIAG-03 AC 4 (§17.3, ABI §9.5): `ln` of a negative number at every solution is no failure: the crossing never fires,
    // the transient completes, and each accepted solution raises `W0501` under the instance.
    let seen = BuiltDesign::of(&FixesModels::project("cross_nan.msl"), "NanBench").run(0.5e-6, 0.1e-6);
    let warnings: Vec<_> = seen.all().iter().filter(|o| matches!(o.kind, ObservationKind::Warning { .. })).cloned().collect();
    assert!(!warnings.is_empty(), "the run warns");
    assert!(warnings.iter().all(|o| o.path == "NanBench.w" && matches!(o.kind, ObservationKind::Warning { code: "W0501", .. })), "{warnings:?}");
    assert!(NetChanges::transient(&seen, "NanBench.hit").is_empty(), "the crossing never fires");
}

#[test]
fn cross_with_tolerances_runs() {
    // FIX-12 AC 1: `cross(a, ttol: 1p)`, `cross(a, etol: 1u)` and `cross(a, gnd, 1p, 1u)` type-check, build
    // and run: each fires once, at the 0.5 V of a 1 V/µs ramp (0.5 µs), within the solver's default
    // `ttol` (1 ps).
    let seen = BuiltDesign::of(&FixesModels::project("cross_tol.msl"), "SpellingsBench").run(0.8e-6, 0.05e-6);
    for net in ["one", "two", "three"] {
        let changes = NetChanges::transient(&seen, &format!("SpellingsBench.{net}"));
        assert_eq!(changes.len(), 1, "{net} fires once: {changes:?}");
        let at = changes[0].0 as f64 * 1e-15;
        assert!((at - 0.5e-6).abs() <= 1e-12, "{net} at {at}, wanted 0.5 µs within 1 ps");
    }
}

#[test]
fn a_cross_with_ttol_fires_within_it() {
    // FIX-12 AC 2 and 3: R = 1 kΩ, C = 1 nF charged by a 1 V step crosses 0.5 V at RC · ln 2;
    // with `ttol` = 1 ns the watch fires within 1 ns of it.
    let seen = BuiltDesign::of(&FixesModels::project("cross_tol.msl"), "RcBench").run(3e-6, 0.05e-6);
    let changes = NetChanges::transient(&seen, "RcBench.hit");
    assert_eq!(changes.len(), 1, "one crossing: {changes:?}");
    let at = changes[0].0 as f64 * 1e-15;
    let wanted = 1e3 * 1e-9 * std::f64::consts::LN_2;
    assert!((at - wanted).abs() <= 1e-9, "fired at {at}, wanted {wanted} within 1 ns");
}

#[test]
fn the_ttol_given_to_a_cross_reaches_the_solver() {
    // FIX-12 AC 2 and 3, end to end: the tolerance is written to the watch's pin, so a 300 ns
    // `ttol` locates the same crossing (RC · ln 2) at a different instant than a 1 ps one, and a
    // `ttol` that is not positive fails the run with E0510 (§17.3).
    let tight = FixesReadings::rc_crossing("TightBench");
    let loose = FixesReadings::rc_crossing("LooseBench");
    let exact = 1e3 * 1e-9 * std::f64::consts::LN_2;
    assert!((tight - exact).abs() <= 1e-9, "the 1 ps ttol locates {tight}, exact {exact}");
    assert!((loose - tight).abs() > 1e-9, "the 300 ns ttol locates {loose}, no different from {tight}");
    assert!((loose - exact).abs() <= 300e-9, "the 300 ns ttol locates {loose}, within 300 ns of {exact}");
}

#[test]
fn a_cross_ttol_that_is_not_positive_is_e0510() {
    // FIX-12 AC 4: a `ttol` of -1 ns fails the run with E0510, naming the watch.
    let built = BuiltDesign::of(&FixesModels::project("cross_tol.msl"), "NegativeTolBench");
    let circuit = built.compiled.circuit().unwrap_or_else(|e| panic!("{e}"));
    let mut options = piperine_solver::prelude::TransientAnalysisOptions::new(1e-6, 0.1e-6);
    options.max_time_step = 0.1e-6;
    let mut solver = piperine_solver::prelude::Solver::new(circuit).with_tran_opts(options).build();
    let err = solver.tran().and_then(|mut t| t.solve()).err().expect("the run fails").to_string();
    assert!(err.contains("E0510") && err.contains("ttol"), "{err}");
}

#[test]
fn above_with_an_emit_writes_one_record_at_its_crossing() {
    // FIX-13 AC 1: `on above(over) { emit("hit", x: 1); }` with `over` 0.5 V below a 1 V/µs ramp to 1 µs writes
    // exactly one record, within the default `ttol` (1 ps) of 0.5 µs.
    let times = FixesReadings::record_times("fired.msl", "RampBench", 1e-6, 0.05e-6);
    assert_eq!(times.len(), 1, "one record: {times:?}");
    assert!((times[0] - 0.5e-6).abs() <= 1e-12, "at {}, wanted 0.5 µs within 1 ps", times[0]);
}

#[test]
fn above_true_from_the_start_writes_one_record_at_zero() {
    // FIX-13 AC 2: the same reaction on `v(a)` = 1 V from the start writes one record, at time 0.
    let times = FixesReadings::record_times("fired.msl", "HeldBench", 1e-7, 0.05e-6);
    assert_eq!(times, vec![0.0], "one record at 0");
}

#[test]
fn two_disjuncts_of_one_microstep_run_the_body_once() {
    // FIX-13 AC 3: `(init() && v(a) > 0.0) || (init() && v(a) > -1.0)` at 1 V: both disjuncts fire
    // in the first microstep and the body runs once.
    let times = FixesReadings::record_times("fired.msl", "TwiceBench", 1e-7, 0.05e-6);
    assert_eq!(times, vec![0.0], "one record");
}

#[test]
fn finish_ends_the_transient_at_its_instant() {
    // FIX-01 AC 1: `on at(1n) { finish(); } on at(3n) { k <- 9; emit("late", x: 1); }` run to
    // 4 ns: the last step is at 1 ns, there is no `late` record and `k` is still 0.
    let (seen, last) = FixesReadings::last_step("FinishBench");
    assert!((last - 1e-9).abs() <= 1e-15, "last step at {last}, wanted 1 ns");
    assert!(FixesReadings::all_record_instants(&seen).iter().all(|t| *t <= 1e-9 + 1e-15), "no record after 1 ns (`late` is at 3 ns)");
    assert!(NetChanges::transient(&seen, "FinishBench.k").iter().all(|(_, b)| b[..8] != 9f64.to_le_bytes()), "k stays 0");
}

#[test]
fn fatal_ends_the_transient_at_its_instant() {
    // FIX-01 AC 2: `fatal("boom")` ends the transient at 1 ns as `finish` does.
    let (seen, last) = FixesReadings::last_step("FatalBench");
    assert!((last - 1e-9).abs() <= 1e-15, "last step at {last}, wanted 1 ns");
    assert!(FixesReadings::all_record_instants(&seen).iter().all(|t| *t <= 1e-9 + 1e-15), "no record after 1 ns (`late` is at 3 ns)");
}

#[test]
fn a_run_that_never_calls_finish_runs_to_stop() {
    // A model that never calls `finish` leaves the run to its `stop` (4 ns), and the reaction at 3 ns
    // still writes `k`. (FIX-01 AC 3's `finish` false case is no longer writable in MSL, `finish` always
    // raising the field since code-clarity T119; the host's reading of a false `finish` is proved by
    // `a_false_finish_field_does_not_end_the_run` in `piperine-api`.)
    let (seen, last) = FixesReadings::last_step("IdleBench");
    assert!((last - 4e-9).abs() <= 1e-15, "last step at {last}, wanted 4 ns");
    assert!(NetChanges::transient(&seen, "IdleBench.k").iter().any(|(_, b)| b[..8] == 9f64.to_le_bytes()), "k reaches 9");
}

#[test]
fn finish_ends_an_operating_point() {
    // FIX-01 AC 4: `finish()` on the first instant (`init()`) ends the analysis at 0 and the
    // reaction of 3 ns never runs.
    let (seen, last) = FixesReadings::last_step("EarlyBench");
    assert!(last <= 1e-15, "last step at {last}, wanted 0");
    assert!(NetChanges::transient(&seen, "EarlyBench.k").iter().all(|(_, b)| b[..8] != 9f64.to_le_bytes()), "k stays 0");
}

#[test]
fn a_const_that_calls_sin_equals_the_run_bit_for_bit() {
    // SM-17: `shaped(x) = x.sin() + x.ln()` read by a `const` is folded at elaboration; the same call in a reaction is computed
    // in the run. The wanted bits are the platform's `sin(2.5) + ln(2.5)`, the function the runtime's `Ieee754` path forwards to.
    let wanted = (2.5f64.sin() + 2.5f64.ln()).to_le_bytes();
    let seen = BuiltDesign::of(&FixesModels::project("method_values.msl"), "ShapedConstBench").run(3e-9, 0.5e-9);
    for net in ["folded", "computed"] {
        let committed = NetChanges::transient(&seen, &format!("ShapedConstBench.{net}")).pop().unwrap_or_else(|| panic!("`{net}` commits")).1;
        assert_eq!(&committed[..8], &wanted[..], "`{net}` is sin(2.5) + ln(2.5) bit for bit");
    }
}

#[test]
fn sm17_ac1_value_bound_param_placed_module_const_calls() {
    // SM-17 AC 1: the value bound to a param of a placed module calls the same function: evaluated at elaboration, the bits are those
    // of the call in a run.
    let wanted = (2.5f64.sin() + 2.5f64.ln()).to_le_bytes();
    let seen = BuiltDesign::of(&FixesModels::project("method_values.msl"), "ShapedParamBench").run(3e-9, 0.5e-9);
    let committed = NetChanges::transient(&seen, "ShapedParamBench.held").pop().expect("the holder commits").1;
    assert_eq!(&committed[..8], &wanted[..], "the bound param is sin(2.5) + ln(2.5) bit for bit");
}

#[test]
fn a_trait_function_with_no_receiver_runs_for_the_expected_type() {
    // §1.4.4: `let q: Q = Default::default();` is the `default` of `impl Default for Q`, as `Q::default()` is: 0.75 V in a
    // function body, written by either spelling, and in a param value
    for top in ["BodyBench", "WrittenBench", "ParamBench"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 0.75, FixesReadings::source_op("expected_type_trait_function.msl", top));
    }
    // `let d: f64? = Default::default();` is the `None` of std's `impl Default for Option`
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("OptionBench", "v(a)", Coordinate::OperatingPoint), 0.25, FixesReadings::source_op("expected_type_trait_function.msl", "OptionBench"));
}

#[test]
fn an_argument_that_may_be_lifted_is_typed_once() {
    // §3.2.3: the argument is typed once and its type decides. `wrap(Some(3u8), 3u8)` takes `T = u8` from its own arguments, so it
    // is lifted once: `chk` sees `Some(Some(3))`, 1.0, and `gg` of it is 3; `gg(Some(3u8))` lifts once: 3; `ff(1.0, c.m)` reads
    // the child's `let` (0.5) and lifts it: 1.5 (a second reading of the argument once refused it); the parts of a block, an
    // `if`, a `match`, a tuple and an array argument are typed at its position: one digit each, 3, 1, 4, 3, 14, 5, 7, 6
    // (they were inferred as `i32` and refused, E0180); a generic call at the position learns from its own arguments first, in
    // any order, and a literal with no suffix or `None` takes the first type of the position it may become: one digit each
    // (`ff(1.0, idt(2.0))` and `gg(wrap(Some(3u8), Some(4u8)))` were refused, E0180, and `gg(idt(None))` E0181)
    // A literal in one branch or arm and a written type in another narrow the impls together, in either order: the `f64` impl
    // is left, one digit each in a param value and in a body (a later branch did not narrow: E0181)
    // A generic call that one impl accepts, its type written on one argument, takes that impl in either order: 226.5
    // A waiting argument whose own parameter is `T?` also fits the `T` it lifts from, and a generic call whose arguments wait
    // waits too (`ff(1.0, sole(2.0))`, `h(wrap(5, 6))`, `gg(sole(6u8))`, `h(idt(idt(7)))`): one digit each in a param value and
    // in a body (they were E0181 or E0180)
    for (top, wanted) in [("CheckBench", 1.0), ("GetBench", 3.0), ("LiftBench", 3.0), ("ChildLetBench", 1.5), ("PartsBench", 67_643_413.0), ("LearntBench", 79_333.0), ("OrderBench", 91_337.0), ("LearntBodyBench", 333.0), ("LiftedFormBench", 76_543.0), ("LiftedFormBodyBench", 7_543.0), ("BranchBench", 192_876_543.0), ("BranchBodyBench", 19_286_543.0), ("OneImplBench", 226.5)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), wanted, FixesReadings::source_op("argument_typed_once.msl", top));
    }
}

#[test]
fn a_trait_function_through_a_bound_runs_per_instance() {
    // §3.8.6, §1.4.4: `Default::default()` where a `T: Default` is wanted, and `T::default()`, run the impl the type of each
    // instance has: a model's own (0.75), std's `None` for `Option` (0.25), a derived one (its `None` field, 0.25) and the one a
    // generic impl reaches through its own parameter (`Bx<Q>`, 0.75); in a body and in a param value
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("BodyBench", "v(a)", Coordinate::OperatingPoint), 333.25, FixesReadings::source_op("trait_function_through_bound.msl", "BodyBench"));
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("ParamBench", "v(a)", Coordinate::OperatingPoint), 828.25, FixesReadings::source_op("trait_function_through_bound.msl", "ParamBench"));
    // `opt(mk::<f64?>())` in a body: std's `None` (0.25), beside a `Some` of the model's own default (10 * 0.75): 7.75
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("OptionBodyBench", "v(a)", Coordinate::OperatingPoint), 7.75, FixesReadings::source_op("trait_function_through_bound.msl", "OptionBodyBench"));
    // H.8 rule 4: the default of a tuple, an array and a derived struct is the default of each part through its own impl, in a
    // body and in a param value: 1.0, 1.0, 1.0, 0.75 (it was the IR's zero, 0.25 and 0.0, or an internal error)
    for top in ["PartsBodyBench", "PartsParamBench"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 861.0, FixesReadings::source_op("trait_function_through_bound.msl", top));
    }
    // H.8 rule 4: `()` implements `Default`, alone and as a part, in a body and in a param value: 0.5 (it was an internal error,
    // P0004, and P0001 in a param value)
    for top in ["UnitBodyBench", "UnitParamBench"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 0.5, FixesReadings::source_op("trait_function_through_bound.msl", top));
    }
}

#[test]
fn a_default_of_a_named_or_expected_type_is_built_from_its_parts() {
    // H.8 rule 4, §1.4.4: the twin of `a_trait_function_through_a_bound_runs_per_instance` with the type named or expected.
    // `S::default()` of a struct that derives `Default` builds each field through its own impl: `D2(Q)`, `D3 { q: Q }` and
    // `DQ(Q, (Q, Q))` read `Q`'s 0.75 per field, and `D4(Q?, Q)` std's `None` and then 0.75: 1583.25 in a body and in a param
    // value (the param value read the fields as zero, 1.0, 1.0 and 0.0; the body was P0004, and `D4` P0004 in both)
    for top in ["NamedBodyBench", "NamedParamBench"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 1583.25, FixesReadings::source_op("default_by_named_type.msl", top));
    }
    // `Default::default()` where a derived struct, `(Q, Q)`, `[Q; 2]`, `()` and, in a generic, `(T, T)` is expected: 5840.75 in a
    // body and in a param value (each was E0187)
    for top in ["ExpectedBodyBench", "ExpectedParamBench"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 5840.75, FixesReadings::source_op("default_by_named_type.msl", top));
    }
}

#[test]
fn a_closure_parameter_placeholder_is_filled_by_its_first_call() {
    // §1.2.12, §1.4.4: `let g = |x: (_, u8)| x.0;` waits for its first call, `g((0.5, 1u8))`, which fills the `_` with `f64`: 0.5
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("PlaceholderBench", "v(a)", Coordinate::OperatingPoint), 0.5, FixesReadings::source_op("closure_placeholder_parameter.msl", "PlaceholderBench"));
    // §3.5.4: a local closure with no parameter type hides the function of its name and its first call types it: 0.25 (it was
    // read as a value before that call, E0181)
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("HiddenBench", "v(a)", Coordinate::OperatingPoint), 0.25, FixesReadings::source_op("closure_placeholder_parameter.msl", "HiddenBench"));
}

#[test]
fn a_call_whose_result_is_a_function_runs_in_a_param_value() {
    // §8.1.16: a call whose result is a function value is a const expression; in a param value it runs as in a body, and the
    // function it gives is called (`idt(|q: f64| q)(2.0)`, a call two deep, a closure reading an earlier param) or bound by
    // `let`: 23 428 in both (the param value was E0321)
    for top in ["ParamBench", "BodyBench"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 23_428.0, FixesReadings::source_op("function_result.msl", top));
    }
}

#[test]
fn a_unit_field_runs_in_every_position() {
    // NAME-08 AC 3, §2: a `()` field of a `#[derive(Repr)]` struct, of a tuple and of a generic argument (`G<()>`) gives the digits
    // 3000 + 700 + 40 + 2 + 0.5 + 0.09 and 10000 for `==`: 13 742.59 in a param value, in an analog body and in a digital
    // reaction (each was a rustc error, `(): Carried` not satisfied)
    for top in ["ParamBench", "BodyBench"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 13_742.59, FixesReadings::source_op("unit_fields.msl", top));
    }
    let committed = FixesReadings::first_commit("unit_fields.msl", "DigitalBench", "DigitalBench.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(13_742.59))], "the reaction commits the same value at the first rising edge");
    // the same structs carried (`Bit<W>`, `Bit<G<()>>`, `Bit<()>`, `Bit<(u8, ())>`) and read in an analog body: 3457.2
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("CarrierBench", "v(a)", Coordinate::OperatingPoint), 3_457.2, FixesReadings::source_op("unit_fields.msl", "CarrierBench"));
}

#[test]
fn the_derivative_of_a_float_remainder_follows_the_truncated_quotient() {
    // NAME-07 AC 4: `ddx` of `x % y` is `dx - dy * trunc(x / y)`: with `a` at 7.3 V, `a % 2.0` has 1, `30.0 % (a + 2.0)` has
    // `-trunc(30 / 9.3)` = -3 and `(a + 1.0) % (a * 0.5 + 2.0)` has `1 - 0.5 * trunc(8.3 / 5.65)` = 0.5
    for (top, derivative) in [("B1", 1.0), ("B2", -3.0), ("B3", 0.5)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(o)", Coordinate::OperatingPoint), derivative, FixesReadings::node_op("remainder_derivative.msl", top, "o"));
    }
}

#[test]
fn bound_float_literals_take_the_f64_alternative_in_a_param_and_a_body() {
    // §1.4.2, §1.4.4: a local a `let`, a destructuring `let`, a `match` arm or an `if let` binds to a float literal is an
    // `f64`, so of two `Lift` impls, two impls of a method's trait or of an operator the `f64` one takes it, in either order;
    // a literal pattern and a range pattern meet the scrutinee's width, and `table_model` takes a table of literals. Each row
    // reads 1 (1001 for the `f32` impl or the other arm): 24 in a param value, 27 in a body with the operators and
    // `table_model` (round 1 of T528 refused them: E0181, P0001 and E0180). The same rule holds where the binding is one part
    // of a lifted argument beside a literal (`td((x, 2.5))`, `e(match .. { 0 => 2.5, _ => x })`; round 2 was E0181, and some
    // were E0180 or E0181 on the base) and at a bound two impls meet (`gw(x)`, `gr(x)`, `x.wd()`)
    for (top, wanted) in [("ParamBench", 24.0), ("BodyBench", 27.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), wanted, FixesReadings::source_op("float_bindings.msl", top));
    }
}

#[test]
fn a_user_logical_impl_runs_in_a_param_value_and_an_analog_body() {
    // NAME-11 AC 7: `||` and `&&` of a `Flag` call its `impl LogicalOr` and `impl LogicalAnd`, the right operand a closure that runs
    // only where the impl calls it: weights 1 + 8 + 48 + 64 and 1000 for the `lit` of `c` give 1121, in a param value and in an analog
    // body, with the impls written before the functions that use them and after
    for file in ["logical_impls.msl", "logical_impls_after.msl"] {
        for top in ["BenchP", "BenchB"] {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 1_121.0, FixesReadings::source_op(file, top));
        }
    }
}

#[test]
fn a_logical_operator_through_a_bound_runs_the_impl_the_instance_picks() {
    // NAME-11 AC 7 with §3.8 (merge point 4g): `a || b` and `a && b` on a `T: LogicalOr<T, T>` / `T: LogicalAnd<T, T>` run the `impl`
    // of the instance's type, the right operand a closure that runs only where the impl calls it: weights 1 + 8 + 48 + 64 for `Flag`
    // and 1000 for `bool`'s own `||` through `T: LogicalOr`, 1121 in a param value, an analog body and a reaction (the checker
    // lane typed it, the elaboration lane lowered `||` of a concrete struct; through a bound it was P0001 at the merge)
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 1_121.0, FixesReadings::source_op("logical_bounds.msl", top));
    }
    let committed = FixesReadings::first_commit("logical_bounds.msl", "BenchD", "BenchD.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(1_121.0))], "the reaction commits the same value at the first rising edge");
}

#[test]
fn an_operator_on_an_open_float_receiver_runs_the_impl_the_operands_choose() {
    // §1.4.2, §1.5 (merge point 4g round 2): the impl an operator's operands choose settles the open float width of its receiver
    // in the one write of a choice, as a method's does: `G { v: 1.0 } + G { v: 2.0f32 }` runs `Add for G<f32>` with the left
    // field an `f32` (it read 0 in a param value and was ill-formed IR in a body). Each row in a param value (node `a<k>` of
    // BenchP), an analog body (BenchB) and a reaction (`lv<k>` of BenchD), the impls written before the functions and after
    // the modules; the negation row has no param instance (a written unary operator in a param value is T558). With one impl
    // for `G<f32>`: the right operand fixes the receiver (1 003), both open take the impl's `f32` (the sum rounded in `f32`),
    // a scalar right operand (6), the receiver fixes the right operand (1 003), `||` (1 001), `==` through `T: PartialEq` (the
    // reversed impl: 1), `?` through the `Try` impl (its payload an `f32`) and `-` (999).
    let both_open = ((0.1f32 + 0.2f32 + 1000.0f32) as f64 - 1000.3) * 1_000_000.0;
    let tried = ((0.1f32 + 1000.0f32) as f64 - 1000.1) * 1_000_000.0;
    let one = [1_003.0, both_open, 6.0, 1_003.0, 1_001.0, 1.0, tried, 999.0];
    // with impls for `G<f32>` and `G<f64>` too (`+ 2 000`, a factor 2 for `G<f64>`): the right operand chooses (1 003 and 2 003),
    // the receiver chooses (1 003), a fixed scalar (6), `||` (1 001 and 2 001), `==` (1), `?` (2 000.5) and `-` (999)
    let two = [1_003.0, 2_003.0, 1_003.0, 6.0, 1_001.0, 2_001.0, 1.0, 2_000.5, 999.0];
    for (files, values) in [(["operator_choice_one.msl", "operator_choice_one_after.msl"], &one[..]), (["operator_choice_two.msl", "operator_choice_two_after.msl"], &two[..])] {
        for file in files {
            for (row, value) in values.iter().enumerate() {
                let node = format!("a{}", row + 1);
                let tops: &[&str] = if row + 1 == values.len() { &["BenchB"] } else { &["BenchP", "BenchB"] };
                for top in tops {
                    ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, &format!("v({node})"), Coordinate::OperatingPoint), *value, FixesReadings::node_op(file, top, &node));
                }
                let committed = FixesReadings::first_commit(file, "BenchD", &format!("BenchD.lv{}", row + 1));
                assert_eq!(committed, vec![(NS, CarrierBytes::real(*value))], "{file} row {}: the reaction commits the same value", row + 1);
            }
        }
    }
}

#[test]
fn a_bound_chooses_after_every_argument_meets_its_parameter() {
    // §1.4.2, §3.8 (merge point 4g round 3): `PartialEq` and `Add` written for `G<f32>` (the `f32` `eq` reversed, `+ 1 000`) and
    // `G<f64>` (`+ 2 000`); the bound of `T` chooses its impl only after every argument has met `T`, so an argument fixed after an
    // open one fixes the width as a first one does (it was `E0181` for `T: PartialEq` and `T: Add`): a later parameter (1), a
    // later literal (2), a later `let` (2), the first argument (1), `plus` with the later (1 003) and the first (2 003) fixed, in
    // a param value, an analog body and a reaction, the items before the functions and after the modules
    let values = [1.0, 2.0, 2.0, 1.0, 1_003.0, 2_003.0];
    for file in ["bound_choice_order.msl", "bound_choice_order_after.msl"] {
        for (row, value) in values.iter().enumerate() {
            let node = format!("a{}", row + 1);
            for top in ["BenchP", "BenchB"] {
                ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, &format!("v({node})"), Coordinate::OperatingPoint), *value, FixesReadings::node_op(file, top, &node));
            }
            let committed = FixesReadings::first_commit(file, "BenchD", &format!("BenchD.lv{}", row + 1));
            assert_eq!(committed, vec![(NS, CarrierBytes::real(*value))], "{file} row {}: the reaction commits the same value", row + 1);
        }
    }
}

#[test]
fn every_call_form_chooses_after_its_arguments_meet_their_parameters() {
    // §1.4.2, §3.7.8, §3.8.7 (merge point 4g round 4): one check of a call's bounds for every call form. With `PartialEq` and
    // `Add` written for `G<f32>` (the `f32` `eq` reversed, `+ 1 000`) and for `G<f64>` too (`call_check_two`) or not
    // (`call_check_one`), an argument fixed after an open one chooses the `f32` impl: a generic method with the later (2) and
    // the first (2) argument fixed, `T: Add` (1 003), a method of a generic `impl` whose receiver is open (2), `PartialEq::eq`
    // (2) and `Add::add` (1 003) by their paths, and `.eq` by the dot (2); each was `E0181` (and `P0001` in a param value for a
    // generic method or a trait path), in a param value, an analog body and a reaction, the items before and after the modules
    let values = [2.0, 2.0, 1_003.0, 2.0, 2.0, 1_003.0, 2.0];
    for file in ["call_check_two.msl", "call_check_two_after.msl", "call_check_one.msl", "call_check_one_after.msl"] {
        for (row, value) in values.iter().enumerate() {
            let node = format!("a{}", row + 1);
            for top in ["BenchP", "BenchB"] {
                ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, &format!("v({node})"), Coordinate::OperatingPoint), *value, FixesReadings::node_op(file, top, &node));
            }
            let committed = FixesReadings::first_commit(file, "BenchD", &format!("BenchD.lv{}", row + 1));
            assert_eq!(committed, vec![(NS, CarrierBytes::real(*value))], "{file} row {}: the reaction commits the same value", row + 1);
        }
    }
}

#[test]
fn a_derived_option_chooses_through_its_parts() {
    // §1.4.2, H.8 (merge point 4g round 4): `Option<G<_>>` derives `PartialEq`, so a bound on it chooses among the impls of `G`:
    // with impls for `G<f32>` (reversed) and `G<f64>`, `same(Some(G { v: 0.1 }), b)` with `b` an `Option<G<f32>>` is 2; with the
    // `f32` impl alone, that row and `same(Some(G { v: 0.1 }), Some(G { v: 0.1 }))` are 2 (it was 1, the structural `==` of an
    // `f64`, silent); in a param value, both item orders (an `Option` through a generic parameter in a body is T545's)
    for (file, values) in [("option_choice_two.msl", vec![2.0]), ("option_choice_two_after.msl", vec![2.0]), ("option_choice_one.msl", vec![2.0, 2.0]), ("option_choice_one_after.msl", vec![2.0, 2.0])] {
        for (row, value) in values.iter().enumerate() {
            let node = format!("a{}", row + 1);
            ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchP", &format!("v({node})"), Coordinate::OperatingPoint), *value, FixesReadings::node_op(file, "BenchP", &node));
        }
    }
}

#[test]
fn a_method_parameter_and_a_closure_wait_their_turn_in_the_one_check() {
    // §1.4.2, §1.5.14, §3.8.5 (merge point 4g round 5): `tie<U>(self, p: P2<T, U>)` of `impl<T: PartialEq> W<T>`, its `U` a
    // fresh variable when `P2 { a: G { v: 0.1f32 }, b: 3.0 }` meets it, fixes the open receiver's `T` as `G<f32>`: 2 (it was
    // `E0181`) in a param value, an analog body and a reaction; a closure passed to `put(self, x: T)` waits for the `T` the
    // receiver gives: 3 (it was `E0181`) in an analog body and a reaction
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchP", "v(a1)", Coordinate::OperatingPoint), 2.0, FixesReadings::node_op("call_fresh.msl", "BenchP", "a1"));
    for (row, value) in [(1, 2.0), (2, 3.0)] {
        let node = format!("a{row}");
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchB", &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("call_fresh.msl", "BenchB", &node));
        let committed = FixesReadings::first_commit("call_fresh.msl", "BenchD", &format!("BenchD.lv{row}"));
        assert_eq!(committed, vec![(NS, CarrierBytes::real(value))], "row {row}: the reaction commits the same value");
    }
}

#[test]
fn a_carrier_starts_at_the_default_its_own_type_chooses() {
    // H.8 rule 4 (merge point 4g round 3): with `impl Default` written for `G<u8>` (7) and `G<f64>` (2.5), a `Bit<G<f64>>` and a
    // `Bit<G<u8>>` with no initial value each start at their own impl's value, never at the first impl of the head `G`:
    // 2.5 * 10 + 7 = 32 at the first rising edge, the impls before and after the modules
    for file in ["carrier_default_choice.msl", "carrier_default_choice_after.msl"] {
        let committed = FixesReadings::first_commit(file, "BenchD", "BenchD.lv");
        assert_eq!(committed, vec![(NS, CarrierBytes::real(32.0))], "{file}: each carrier starts at its own default");
    }
}

#[test]
fn a_user_try_impl_runs_in_a_param_value_an_analog_body_and_a_reaction() {
    // NAME-12 AC 4: `?` on a `Reading` calls its `impl Try`: `Continue` gives the payload, `Break` makes the function return the
    // `Failed` it holds, so `twice` gives 10 for 5 and 7 for a failed 7, and `pick` reads 10 * 100 + 7 = 1 007, in a param value, an
    // analog body and a digital reaction, with the impl written before the functions that use it and after
    for file in ["try_impls.msl", "try_impls_after.msl"] {
        for top in ["BenchP", "BenchB"] {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 1_007.0, FixesReadings::source_op(file, top));
        }
        let committed = FixesReadings::first_commit(file, "BenchD", "BenchD.lv");
        assert_eq!(committed, vec![(NS, CarrierBytes::real(1_007.0))], "{file}: the reaction commits the same value at the first rising edge");
    }
}

#[test]
fn a_closure_exit_runs_in_every_position() {
    // NAME-12: a `return`, a `?` of an `Option` and a `?` of a model's own `impl Try` inside a closure leave the closure alone, so
    // `pick` reads 10 + 0.5 + 100 (2 - 1) + 1000 (3 + 3.25) = 6 360.5 in a param value, an analog body and a reaction; a closure
    // with a `return` in the analog block carries its derivative, so 0.36 A settles v(a) where v^2 + v = 0.36, at (sqrt(2.44) - 1) / 2;
    // the items written before the modules and after
    let settled = (2.44_f64.sqrt() - 1.0) / 2.0;
    for file in ["closure_exits.msl", "closure_exits_after.msl"] {
        for top in ["BenchP", "BenchB"] {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 6_360.5, FixesReadings::source_op(file, top));
        }
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchN", "v(a)", Coordinate::OperatingPoint), settled, FixesReadings::source_op(file, "BenchN"));
        let committed = FixesReadings::first_commit(file, "BenchD", "BenchD.lv");
        assert_eq!(committed, vec![(NS, CarrierBytes::real(6_360.5))], "{file}: the reaction commits the same value at the first rising edge");
    }
}

#[test]
fn table_model_reads_the_table_a_param_of_its_instance_holds() {
    // §22.2.15 (T303): the line of the default table gives 1 at 0.5 and that of the table one instance is given 2
    for (node, value) in [("a", 1.0), ("b", 2.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchT", &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("table_models.msl", "BenchT", node));
    }
}

#[test]
fn table_model_runs_in_a_param_value_and_a_reaction() {
    // §22.2.15: `table_model` reads the one interpolant in a param value, an analog body and a reaction: a line at 0.5 gives 1, the
    // not-a-knot cubic through the squares gives 6.25 at 2.5 and a constant end gives 1 below the table, so 1 + 10 * 6.25 + 1000 =
    // 1 063.5 in each
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 1_063.5, FixesReadings::source_op("table_models.msl", top));
    }
    let committed = FixesReadings::first_commit("table_models.msl", "BenchD", "BenchD.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(1_063.5))], "the reaction commits the same value at the first rising edge");
}

#[test]
fn option_values_run_through_a_bound_and_in_bodies() {
    // §1.4.4, §3.8.5: an `Option` through a generic parameter and its bound (`idt`, `same`, `less`), `None` on the left of `==`
    // taking the right operand's type, `Some(())`, `Option`s inside a tuple and an array, `None::<f64>` writing its enum's
    // argument and `Option<Self>` left `None`: each at its own weight, 33 212 114 312.5 in a param value, an analog body and a
    // reaction
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 33_212_114_312.5, FixesReadings::source_op("option_values.msl", top));
    }
    let committed = FixesReadings::first_commit("option_values.msl", "BenchD", "BenchD.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(33_212_114_312.5))], "the reaction commits the same value at the first rising edge");
}

#[test]
fn a_struct_let_and_a_trait_path_call_run_in_a_param_value() {
    // §1.4.4, §3.7.8: a `let` of a struct in the block of a param value is a binding of its own, not the placement that holds
    // the block, and a call by a trait's path runs there as in its analog twin: 478 in both
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 478.0, FixesReadings::source_op("param_lets.msl", top));
    }
}

#[test]
fn casts_encodings_and_unit_options_run_in_every_position() {
    // §2, §22.1.3: `cast`, `same` and `encode` of derived layouts, a `()` field with no level, `Option`s cast to and from levels,
    // an `Option<()>` local and `G::<[(); 3]>::WIDTH` give the same values in a param value, an analog body and a reaction
    for (top, value) in [("BenchP1", 31_510_271_027.0), ("BenchP2", -6_393_388_840.0), ("BenchB1", 31_510_271_027.0), ("BenchB2", -6_393_388_840.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), value, FixesReadings::source_op("levels.msl", top));
    }
    let committed = FixesReadings::first_commit("levels.msl", "BenchD", "BenchD.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(25_116_882_187.0))], "the reaction commits both sums at the first rising edge");
}

#[test]
fn every_function_form_runs_in_a_param_value() {
    // CALL-01, §8.1.16: a function value written as an `if` tail, a `match` tail, a call of a generic function in tail position
    // (`same(chosen(c))`, `keep(true, |q| q * 3.0)`) or `return f;` with a tail after it runs in a param value as in an analog body:
    // 10 + 600 + 60 000 + 4 000 000 + 30 000 000 + 800 000 000 + 6 000 000 000 (each was a fault of the const evaluator)
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 6_834_060_610.0, FixesReadings::source_op("function_forms.msl", top));
    }
}

#[test]
fn a_literal_lifted_into_a_generic_struct_runs_in_an_analog_body() {
    // CALL-02, §3.2.3: a literal passed where `Box<f64>`, `Box<u8>`, `Box<bool>` or `Pair<u8, u8>` is wanted goes through the generic `Lift`
    // impl in an analog body as in a param value: -16 586 493 in both (the body was P0001, a composite where a scalar is required)
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), -16_586_493.0, FixesReadings::source_op("generic_lift.msl", top));
    }
}

#[test]
fn a_derived_encode_and_decode_with_a_unit_field_run_in_a_body_and_a_reaction() {
    // §2: `()` adds no level, so `W { a: u8, u: (), b: u8 }.encode()` is the 16 levels of `V { a: u8, b: u8 }`: 1027 for both (3 + 4 * 256),
    // `W::decode` gives 3 and 9 back (309) and `W::WIDTH` is 16: 16 * 10^12 + 309 * 10^9 + 1027 * 1000 + 1027, in an analog body and
    // in a reaction (the cast was an ill-formed IR). A param value refuses `encode` by name for `V` as for `W`.
    let expected = 16_309_001_028_027.0;
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchB", "v(a)", Coordinate::OperatingPoint), expected, FixesReadings::source_op("unit_encode.msl", "BenchB"));
    let committed = FixesReadings::first_commit("unit_encode.msl", "BenchD", "BenchD.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(expected))], "the reaction commits the same value at the first rising edge");
}

#[test]
fn a_float_width_a_choice_takes_is_settled_in_a_param_and_a_body() {
    // §1.4.4, §3.2.3 (T528/T534 round 4): of the impls of a method, of a bound or of a trait called by its path, the one float
    // type an impl takes for a literal's open width settles it, so the literal and the struct literal around it run in that
    // type: `Gen { v: 0.1 }.gb()` with the one impl for `Gen<f32>` reads the `f32` `0.1` (round 3 read the `f64` bits as an
    // `f32`: 0 in a param value, ill-formed IR in a body), two literals take the mixed `P2<f64, f32>`, a written `f32` leaves
    // one impl of two, and `{ let x = 0.1; Wd::wd(x) }` takes the binding's `f64` (round 3: E0187). Each row reads 1 (1001 for
    // the other width). Round 5 (ruling f, the alternatives are impls): one generic impl over `P2<T, T>` is taken (round 4:
    // E0181), and the one impl for the mixed `P5<f64, f32, f32, f32, f32>` takes five literals. 8 in a param value (a param
    // default does not run a call by a trait's path yet, P0001 as on the base) and 10 in a body
    for (top, wanted) in [("ParamBench", 8.0), ("BodyBench", 10.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), wanted, FixesReadings::source_op("float_choices.msl", top));
    }
}

#[test]
fn a_float_literal_receiver_keeps_its_width_in_a_reaction() {
    // §1.4.4 (merge point 4g round 6): `(0.5).min(0.25)` is 0.25 and `(-0.5).abs()` is 0.5, `(0.5f32).min(0.25)` is the `f32` 0.25, in a param
    // value, an analog body and a reaction (the reaction printed the receiver with no width: rustc `E0689`): 250 + 50 + 0.25
    let expected = 0.25 * 1000.0 + 0.5 * 100.0 + 0.25;
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), expected, FixesReadings::source_op("float_receiver.msl", top));
    }
    let committed = FixesReadings::first_commit("float_receiver.msl", "BenchD", "BenchD.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(expected))], "the reaction commits the same value at the first rising edge");
}

#[test]
fn a_suffixed_float_literal_receiver_runs_in_a_reaction() {
    // §1.4.4 (merge point 4h item 14): `4.0f32.sqrt()` is 2 and `2.25f64.sqrt()` is 1.5 in a param value, an analog body and a reaction
    // (a reaction was rustc `E0689`): 2 * 100 + 1.5
    let expected = 2.0 * 100.0 + 1.5;
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), expected, FixesReadings::source_op("suffixed_receiver.msl", top));
    }
    let committed = FixesReadings::first_commit("suffixed_receiver.msl", "BenchD", "BenchD.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(expected))], "the reaction commits the same value at the first rising edge");
}

#[test]
fn a_path_qualified_struct_literal_runs_in_a_param_value() {
    // NAME-07: `a::S { x: 5.0 }.x + b::S { x: 5.0 }.x` as the argument of a param is 10 as it is in a body (it was E0161 "cannot find `S`")
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchL", "v(n)", Coordinate::OperatingPoint), 10.0, FixesReadings::node_op("owner_paths.msl", "BenchL", "n"));
}

#[test]
fn items_of_one_name_in_two_owners_run_their_own_in_every_position() {
    // NAME-07: `a::S` and `b::S` each give `k` (1 and 2), the generic `kk` runs both, and `W<T>::get` and `U<T>::get` (3 and 4) are
    // called at one `u8`: 1 + 2 * 10 + 1 * 100 + 2 * 1000 + 3 * 10^4 + 4 * 10^5, in a param value, an analog body and a reaction
    let expected = 1.0 + 20.0 + 100.0 + 2000.0 + 30_000.0 + 400_000.0;
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), expected, FixesReadings::source_op("owner_paths.msl", top));
    }
    let committed = FixesReadings::first_commit("owner_paths.msl", "BenchD", "BenchD.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(expected))], "the reaction commits the same value at the first rising edge");
}

#[test]
fn functions_of_one_name_in_two_modules_and_a_generic_over_their_types_run_in_every_position() {
    // `a::f`, `b::f` and `a::inner::f` (1, 2, 3) are three functions, and `W<a::S>` with `W<b::S>` (fields 4 and 5) two instances of one
    // generic struct, each in a param value, an analog body and a reaction: 1 + 2 * 10 + 3 * 100 + 4 * 1000 + 5 * 10^4
    let expected = 1.0 + 20.0 + 300.0 + 4000.0 + 50_000.0;
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(n)", Coordinate::OperatingPoint), expected, FixesReadings::node_op("owner_names.msl", top, "n"));
    }
    let committed = FixesReadings::first_commit("owner_names.msl", "BenchD", "BenchD.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(expected))], "the reaction commits the same value at the first rising edge");
}

#[test]
fn a_derive_over_a_generic_part_reads_the_part_at_the_instance() {
    // H.8 rules 4 and 6: `#[derive(Default)] struct Wrap<T> { g: G<T> }` has `Default` at an instance when each part, read at that
    // instance, has it: `Wrap<f64>` has `Wrap { g: G::<f64>::default() }` by the `impl Default for G<f64>` written (`f64` itself
    // has none), so `x.g.v + Wrap::<f64>::default().g.v * 10` is 2.5 + 25 = 27.5 in a param value, an analog body and a reaction,
    // the items written before the modules and after; `Wrap<u8>` is one `E0187` naming the part `G<u8>` and `Default`
    for file in ["derive_generic_part.msl", "derive_generic_part_after.msl"] {
        for top in ["BenchP", "BenchB"] {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 27.5, FixesReadings::source_op(file, top));
        }
        let committed = FixesReadings::first_commit(file, "BenchD", "BenchD.lv");
        assert_eq!(committed, vec![(NS, CarrierBytes::real(27.5))], "{file}: the reaction commits the same value at the first rising edge");
    }
    let refused = FixesModels::project("derive_generic_part_refused.msl").elaborate("BenchP").err().expect("`Wrap<u8>` has no default");
    let found: Vec<(String, String)> = refused.diagnostics.iter().map(|found| (found.diagnostic.code.to_string(), found.diagnostic.message.clone())).collect();
    assert_eq!(found, [("E0187".to_string(), "`Wrap<u8>` does not implement `Default`: its field `g` has the type `G<u8>`, which does not implement `Default` (H.8 rule 4)".to_string())]);
}

#[test]
fn a_fixed_receiver_narrows_by_the_arguments_that_have_a_type() {
    // §3.7.8 (merge point 4g round 6): with `impl Tr<f32> for G<f32>` and `impl Tr<f64> for G<f32>`, a fixed receiver's two
    // impls are narrowed by the arguments that have a type of their own, as every choice among impls weighs them: a `None`
    // or a closure takes its type from the choice and vetoes nothing. `.m(1.0f32, None) + .m(1.0f64, None) * 10` is
    // 32 + 640 = 672 and `.n(1.0f32, |a| a + 1.0) + .n(1.0f64, |a| a) * 10` is 33 + 640 = 673: 672 * 1000 + 673 = 672 673, in a
    // param value, an analog body and a reaction, the two impls in either order and the items before and after the modules
    let files = ["fixed_receiver_narrowing.msl", "fixed_receiver_narrowing_after.msl", "fixed_receiver_narrowing_swapped.msl", "fixed_receiver_narrowing_swapped_after.msl"];
    for file in files {
        for top in ["BenchP", "BenchB"] {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 672_673.0, FixesReadings::source_op(file, top));
        }
        let committed = FixesReadings::first_commit(file, "BenchD", "BenchD.lv");
        assert_eq!(committed, vec![(NS, CarrierBytes::real(672_673.0))], "{file}: the reaction commits the same value at the first rising edge");
    }
}

#[test]
fn a_generic_default_over_a_blanket_impl_reads_its_arguments() {
    // §3.7.4, §3.8.10 (merge point 4g round 6): the default `m(self, o: R)` of `trait Tr<R>`, given by the blanket
    // `impl<T> Tr<T> for G<T>`, reads `R` as the impl's arguments once its own `T` is solved from the receiver: `f32` for a
    // `G<f32>`, `f64` for a `G<f64>`, `u8` for a `G<u8>`, each 5: 5 + 50 + 500 = 555 by the dot and 555 by the path
    // (`Tr::m(g, r)`), 555 * 1000 + 555 = 555 555, in a param value, an analog body and a reaction, the items before and after
    for file in ["blanket_default_arguments.msl", "blanket_default_arguments_after.msl"] {
        for top in ["BenchP", "BenchB"] {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 555_555.0, FixesReadings::source_op(file, top));
        }
        let committed = FixesReadings::first_commit(file, "BenchD", "BenchD.lv");
        assert_eq!(committed, vec![(NS, CarrierBytes::real(555_555.0))], "{file}: the reaction commits the same value at the first rising edge");
    }
}

impl FixesReadings {
    /// Asserts each row `a<k>` of BenchP and BenchB and `lv<k>` of BenchD of every file in `files` has the value `values[k - 1]`.
    fn assert_rows(files: &[&str], values: &[f64]) {
        let every: Vec<usize> = (1..=values.len()).collect();
        Self::assert_rows_in(files, values, &every);
    }

    /// Asserts each row `a<k>` of BenchB and `lv<k>` of BenchD of every file in `files` has the value `values[k - 1]`, and the
    /// rows `in_param` the same as a node of BenchP.
    fn assert_rows_in(files: &[&str], values: &[f64], in_param: &[usize]) {
        for file in files {
            for (row, value) in values.iter().enumerate() {
                let node = format!("a{}", row + 1);
                let tops: &[&str] = if in_param.contains(&(row + 1)) { &["BenchP", "BenchB"] } else { &["BenchB"] };
                for top in tops {
                    ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, &format!("v({node})"), Coordinate::OperatingPoint), *value, Self::node_op(file, top, &node));
                }
                let committed = Self::first_commit(file, "BenchD", &format!("BenchD.lv{}", row + 1));
                assert_eq!(committed, vec![(NS, CarrierBytes::real(*value))], "{file} row {}: the reaction commits the same value", row + 1);
            }
        }
    }
}

#[test]
fn a_written_repr_is_the_layout_wherever_its_values_go() {
    // §2 rules 2 and 4. `rank` numbers `Gray` from 1 at `A`; `read` is `a`, plus 10 where `b`; `read_both` is `read(h)` plus 100 times the
    // rank of `g` plus 1000 times `k`. The defaults: 4, 3 + 10, and 12 + 300 + 5000. The values given: 2, 1, and 0 + 400 + 1000. The
    // carriers: the same `Both` as the default, 2 + 40 + 300 of three elements, and 3 + 90 of a pair. The levels: `[0, 1, 1]` of the type no
    // carrier holds is 2 + 4; `Both` is `[0, 0, 1, 0, 1, 0]`, `[1, 1]` and 5 at level 8, 4 + 16 + 64 + 128 + 5 * 256, of 6 + 2 + 4 levels
    let rows = [("p1", 4.0), ("q1", 13.0), ("r1", 5312.0), ("p2", 2.0), ("q2", 1.0), ("r2", 1400.0), ("c1", 5312.0), ("c2", 342.0), ("c3", 93.0), ("s1", 6.0), ("s2", 1492.0), ("s3", 12.0)];
    for (node, value) in rows {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("Top", &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("hand_written_repr.msl", "Top", node));
    }
}

#[test]
fn integer_literals_take_the_impl_their_width_settles() {
    // §1.4.9 (T539): an unsuffixed integer literal is an inference variable weighed by every integer type its value fits, in a
    // param value, an analog body and a reaction, the items before and after the modules. With `Lift<u8>` and `Lift<i64>` (the
    // `i64` impl adds 100): `-3` (97), `3 + 1` (104, an `Int<_>`) and `300` (400) take the `i64` impl; `-3` as the amount of a
    // shift with `Shl<u8>` and `Shl<i64>` (97); `1u8 << 9` is 0 (5); a `fold` over `u8` with a literal `init` (6); `-3` into the
    // one `Lift<i8>` (-3); a `let` the later use settles at `u8` (200) and at `u32` by `+=` (5); and with `Tk<u8>` and `Tk<i32>`
    // the default `i32` decides `7` and `300` fits it alone (32 + 3 200); a literal in a bound's arguments (`T: Tb<N>`) takes the
    // one impl `Tb<u8>` (8), and a float literal the one `Tf<f32>` (32; both were `P0004`, the literal defaulted past the impl)
    let values = [97.0, 104.0, 400.0, 97.0, 5.0, 6.0, -3.0, 200.0, 5.0, 3_232.0, 8.0, 32.0];
    FixesReadings::assert_rows(&["integer_literals.msl", "integer_literals_after.msl"], &values);
}

#[test]
fn an_integer_literal_is_weighed_by_every_type_it_fits() {
    // §1.4.9 (T539, the six rows of merge point 4g round 6): beside an open float receiver, an integer literal is weighed by every
    // integer type its value fits. `7` fits `u8` and `i32`, so with `Sp<u8> for G<f32>` and `Sp<i32> for G<f64>` the default
    // `i32` decides (64), by a written method, a trait default and the operator `+` alike; one impl with an `n: u8` takes `7`
    // (7) and the tuple `(7, 2.5)` (2.5); two impls whose `n` is `u8` both are chosen by the other argument (32 + 640). In a
    // param value, an analog body and a reaction, the impls in both orders
    let values = [64.0, 64.0, 64.0, 7.0, 2.5, 672.0];
    FixesReadings::assert_rows(&["integer_weighing.msl", "integer_weighing_reversed.msl"], &values);
}

#[test]
fn an_impl_on_a_tuple_is_chosen_by_its_item_types() {
    // §3.7.6 (merge point 4g round 6): an impl on a tuple is matched by the tuple's item types, as an impl on a generic type by
    // its arguments, never by its arity alone. `Sa` for `(f64, f64)` (the sum) and `(f32, f32)` (100 + the first), `Sb` for
    // `(f64, f64)` and `(u8, u8)`: each form gives 101 + 7 * 1 000 by the method, by the trait path and through a bound (they
    // were `E0164` and `E0180` by the method, `E0164` by the path, `P0004` through a bound in a body and `P0001` in a param
    // value), and `(1, 2)` of integer literals takes the `(u8, u8)` impl alone (101). In a param value, an analog body and a
    // reaction, the impls in both orders
    let values = [7_101.0, 7_101.0, 7_101.0, 7_101.0, 7_101.0, 101.0];
    FixesReadings::assert_rows(&["tuple_impls.msl", "tuple_impls_reversed.msl"], &values);
}

#[test]
fn an_enum_tag_is_read_at_one_width_everywhere() {
    // §2 rule 5: the tag of `#[repr(u3)] E { A = 3, B = 7 }` and of `#[repr(u3)] F { A, B = 5, C }` is 3 levels, the `repr` (T257: sparse discriminants need one),
    // and `decode`, `encode` and `WIDTH` read that one width. `decode([true, true, true])` is `B` (it was `E0180` "expected
    // `[bool; 1]`", the width the variant count gave), so 7 + 3 * 10 + 3 * 100; through a parameter `[bool; 3]` (7); `F`'s `C`
    // (6 + 300); `WIDTH` through a bound (3) and of both (33); `encode` of `B` and `A` (111). In an analog body and a reaction,
    // and the `WIDTH` rows in a param value too (in a param value a derived `decode` is `P0004` and `encode` `P0001`
    // today, at the base as at head: a find for a later task), the items before and after the modules
    let values = [337.0, 7.0, 306.0, 3.0, 33.0, 111.0];
    FixesReadings::assert_rows_in(&["enum_tag_width.msl", "enum_tag_width_after.msl"], &values, &[4, 5]);
}

#[test]
fn a_literal_binds_the_const_width_of_its_parameter() {
    // §1.4.9 (v4h-checker2, R1 and P2): a literal given to `Int<M>` binds `M` to its own width, which the end of the body settles
    // at 32, and an impl that writes `Int<M>` takes part in the choice of the literal beside `u8` as every impl does: each
    // form gives `100 * M + n` (the function, the dot, the trait path, the operator, the lift and a bound were `E0181` "cannot
    // infer the const parameter `M`", or `P0004` and `P0001` in a body). A default of a generic trait called by its path is
    // chosen by its arguments, as by the dot (`E0164` "`Tg::td` and `Tg::td`"). In a param value, an analog body and a
    // reaction, the impls in both orders
    let values = [3_207.0, 3_193.0, 3_207.0, 3_207.0, 3_207.0, 3_207.0, 3_207.0, 3_264.0];
    FixesReadings::assert_rows(&["const_width_literals.msl", "const_width_literals_reversed.msl"], &values);
}

#[test]
fn literals_given_to_one_const_width_are_one_width() {
    // §1.4.9 (v4h-checker3, N1): two literals given to one `Int<M>` are one width, so the use that fixes either fixes `M` and
    // the other with it. Each row gives `100 * M` and its arguments: two `let`s, the second fixed as `i8` later (803; it was
    // 3 203 in a param value, `M` read as the first literal's 32, and `P0004` "argument of a call must be i32, found i8" in a
    // body and a reaction), a literal and such a `let` (803), the first one fixed (803), `Int<M>` returned at `i8` (100 + 100
    // wraps to -56; it was 200), the dot of an impl over `Int<M>` (803), `3000000000` with a `let` fixed as `i64` later
    // (3 000 006 402; it was `E0909`, the second one alone settling `M` at 32), a suffixed `7i16` and a `let` fixed as `i16`
    // (1 609), three `let`s (1 606), `UInt<M>` fixed as `u8` (803) and two open literals (3 203). In a param value, an analog
    // body and a reaction, the items before and after the modules
    let values = [803.0, 803.0, 803.0, -56.0, 803.0, 3_000_006_402.0, 1_609.0, 1_606.0, 803.0, 3_203.0];
    FixesReadings::assert_rows(&["literals_sharing_a_width.msl", "literals_sharing_a_width_after.msl"], &values);
}

#[test]
fn a_const_width_ties_the_width_of_its_literals_not_the_sign() {
    // §1.4.9 (T589, v4h-checker4 F1): a const parameter ties the widths of the literals given to it and never their signs; each
    // literal takes the sign of its own position. Over `hu(x: Int<M>) -> UInt<M>`, `hs(x: UInt<M>) -> Int<M>` and
    // `gx(a: Int<M>, b: UInt<M>)`: `hu(1) + 2` (3), `gx(1, 2u8)` (3 + 800), `hu(1) + 2u32` (3), `hu(-1)` read as `u8` (255) and
    // `hs(1) + 2` (3); each was `E0180` "expected `u32`, found `u32`" (or `i32`). In a param value, an analog body and a
    // reaction, the items before and after the modules
    let values = [3.0, 803.0, 3.0, 255.0, 3.0];
    FixesReadings::assert_rows(&["const_width_signs.msl", "const_width_signs_after.msl"], &values);
}

#[test]
fn an_integer_of_a_generic_function_lifts_through_a_const_width_impl() {
    // §1.4.9, §3.2.3 (v4h-checker3 Q2): in `fn w<const N: usize>(x: Int<N>) -> f64 { lf(x) }` the lift weighs `Int<N>` against
    // `Lift<Int<M>>` with `M` a fresh variable, which takes `N`, and `u8` is no `Int<N>`: the one impl left gives `100 * M + x`,
    // so `w(7i8) + w(7) * 1000` is 807 + 3 207 000 (it was `E0180` "expected `L`, found `Int<N>`"). In a param value (the
    // instance of the lift for `M = N`, `P0001` before T584), an analog body and a reaction, the items before and after the modules
    let values = [3_207_807.0];
    FixesReadings::assert_rows_in(&["generic_int_lift.msl", "generic_int_lift_after.msl"], &values, &[1]);
}

#[test]
fn a_const_generic_impl_runs_in_a_param_value_inside_a_generic_function() {
    // §3.8.5, §3.7.8 (T584, v4h-checker3 Q3): in `fn w<const N: usize>(x: Int<N>)` the instance of `impl<const M: usize> Tk<Int<M>>`
    // for `M = N` runs, through a bound and by the dot beside `Tk<u8>` (352 778 877), and so does the operator row of
    // `impl<const M: usize> Add<Int<M>, f64>` beside `Add<u8, f64>` (32 070 807). In a param value, where the evaluator read `M` as a
    // param with no value (`P0001` "a param value that reads a param"), as in an analog body and a reaction, the items before and
    // after the modules
    let values = [352_778_877.0, 32_070_807.0];
    FixesReadings::assert_rows(&["const_generic_impl_in_fn.msl", "const_generic_impl_in_fn_after.msl"], &values);
}

#[test]
fn a_closure_with_a_unit_result_is_called_in_a_param_value() {
    // §1.5.14, §3.2.16 (T578, v4h-elab PRE-4): a closure whose result is `()` is called for its effects and gives `()`, its `return;`
    // leaving it early: `f(1.0) + f(-1.0) - 5.0` is 5 in a param value (it was `P0001` "a function body with no value in a param
    // value"), an analog body and a reaction. A panic in its body is a panic of the call: `E0104` in the param value
    FixesReadings::assert_rows(&["unit_closure.msl"], &[5.0]);
    let refused = FixesModels::project("unit_closure_panic.msl").elaborate("BenchP").err().expect("the closure's body panics");
    let codes: Vec<&str> = refused.diagnostics.iter().map(|found| found.diagnostic.code.as_ref()).collect();
    assert_eq!(codes, ["E0104"], "{:?}", refused.diagnostics);
    assert!(refused.diagnostics[0].diagnostic.message.contains("division by zero"), "{:?}", refused.diagnostics);
}

#[test]
fn self_in_a_generic_impl_calls_the_item_of_its_instance() {
    // §3.7.9, §3.7.8 (v4h-elab3, v4h-elab6 L3): `Self` in `impl<T> G<T>` is `G<T>`, so `Self::k()` is the `k` of the instance the
    // method runs for (8; it was `E0181` "cannot infer the type parameter `T` of `G::k`"); beside `impl Nm for Gn<f32>` (7),
    // which the inherent `k` covers, `Gn<f64>` and `Gn<f32>` both run the inherent `k` (88); `Self::k()` in an `impl<T> Gr<T>`
    // that does not write `k` reaches `impl Nm for Gr<f32>` (7). In a param value, an analog body and a reaction, both item
    // orders. `G::k()` with neither an argument nor an expected type that gives `T` stays one `E0181` (§1.4.4)
    FixesReadings::assert_rows(&["self_generic_impl.msl", "self_generic_impl_after.msl"], &[8.0, 88.0, 7.0]);
    let refused = FixesModels::project("self_generic_impl_refused.msl").elaborate("BenchP").err().expect("nothing gives `T`");
    let found: Vec<(String, String)> = refused.diagnostics.iter().map(|found| (found.diagnostic.code.to_string(), found.diagnostic.message.clone())).collect();
    assert_eq!(found, [("E0181".to_string(), "cannot infer the type parameter `T` of `G::k`: no argument or expected type gives it; write it as `G::<..>::k` (§3.8.7)".to_string())]);
}

#[test]
fn a_literal_beside_a_callers_generic_width_shares_it() {
    // §1.4.9 (v5c B1): in `fn cw<const N: usize>(b: UInt<N>) -> f64 { gx(1, b) }` the `1` takes the width `M` takes from `b`,
    // `N`, in each instance (it was the default 32 in a param value, 32 021, and `P0004` in a body): `cw(2u8)` is 8021 and
    // `cw(2u8) + cw(2u16) * 1e5` 1 602 108 021; the literal second (`gy(b, 1)`), and the same sign (`g2(1, b)`, `g2(b, 1)`) alike.
    // In a param value, an analog body and a reaction, both item orders. A literal no instance's width holds (`g2(300, b)`
    // with `N = 8`) is one `E0909` where that instance is made
    FixesReadings::assert_rows(&["caller_width_literals.msl", "caller_width_literals_after.msl"], &[8021.0, 1_602_108_021.0, 1_602_108_021.0, 1_602_108_021.0, 1_601_208_012.0, 16_023.0]);
    let refused = FixesModels::project("caller_width_literals_refused.msl").elaborate("BenchP").err().expect("`300` is no `i8`");
    let found: Vec<(String, String)> = refused.diagnostics.iter().map(|found| (found.diagnostic.code.to_string(), found.diagnostic.message.clone())).collect();
    assert_eq!(found, [("E0909".to_string(), "`300` is out of range: an integer literal beyond the range of `i8` in this instance".to_string())]);
}

/// The forms of `tests/fixes/caller_width_conflicts.tsv`: a body that gives `Int<N>` or `UInt<N>` of its own `N` where an `i8`
/// or a `u8` is wanted, through a literal joined to `N` or directly, each written into a design of its own.
struct CallerWidthConflicts;

impl CallerWidthConflicts {
    /// The items every form shares: `gx` over `Int<M>` and `UInt<M>`, and `h` over `i8`.
    const SHARED: &'static str = "fn gx<const M: usize>(a: Int<M>, b: UInt<M>) -> f64 { (M as f64) * 1000.0 + (a as f64) + (b as f64) * 10.0 }\nfn h(x: i8) -> f64 { x as f64 }\n";

    /// The benches that call `cw(2u16)`: a param value (`BenchP`), an analog body (`BenchB`) and a reaction (`BenchD`).
    const BENCHES: &'static str = "module P(p: Electrical) { level: f64 = 0.0; }\nanalog for P { v(p, gnd) +> level; }\nmodule B(p: Electrical) {}\nanalog for B { v(p, gnd) +> cw(2u16); }\nmodule D(out lv: Bit<f64> = 0.0) {}\ndigital for D { on at(1n) { lv <- cw(2u16); } }\nmodule BenchP() { signal a: Electrical; let s = P { level: cw(2u16) }(a); }\nmodule BenchB() { signal a: Electrical; let s = B(a); }\nmodule BenchD() { signal lv: Bit<f64>; let d = D(lv); }\n";

    /// Each form of the table: its name, the caller `cw` it writes, and the type wanted and found where it is refused.
    fn forms() -> Vec<[String; 4]> {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixes/caller_width_conflicts.tsv")).expect("the table is readable");
        text.lines().skip(1).map(|line| {
            let fields: Vec<String> = line.split('\t').map(str::to_string).collect();
            fields.try_into().unwrap_or_else(|fields: Vec<String>| panic!("a row of four columns: {fields:?}"))
        }).collect()
    }

    /// The design of the caller `caller` with the items before the benches (`items_first`) or after them, written under
    /// `CARGO_TARGET_TMPDIR` as `name`.
    fn project(name: &str, caller: &str, items_first: bool) -> ParityProject {
        let items = format!("{}{caller}\n", Self::SHARED);
        let source = if items_first { format!("{items}{}", Self::BENCHES) } else { format!("{}{items}", Self::BENCHES) };
        let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("caller_width_conflicts");
        std::fs::create_dir_all(&directory).expect("a directory for the sources");
        let path = directory.join(format!("{name}_{}.msl", if items_first { "first" } else { "after" }));
        std::fs::write(&path, source).expect("the source is written");
        ParityProject::new(&path)
    }
}

#[test]
fn a_caller_width_is_never_a_fixed_width() {
    // §1.4.9, §3 rule 9 (v5c2 B2): a literal joined to the caller's `N` is an `Int<N>`, and `N` is opaque in its body, so the
    // same literal used as an `i8` is one `E0180` where it is so used, the use after the call or before it (`k + 1i8`, `let z:
    // i8 = k`, `h(k)`), and `UInt<N>` given where `u8` is wanted is one `E0180` too (it ran: an `i8` held 128 in an instance
    // with `N = 16`, or `P0004` in a body). Each form in a param value, an analog body and a reaction, both item orders
    let mut misses: Vec<String> = Vec::new();
    for [name, caller, wanted, found] in CallerWidthConflicts::forms() {
        let expected = vec![("E0180".to_string(), format!("mismatched types: expected `{wanted}`, found `{found}`"))];
        for items_first in [true, false] {
            let project = CallerWidthConflicts::project(&name, &caller, items_first);
            for top in ["BenchP", "BenchB", "BenchD"] {
                let refused: Vec<(String, String)> = match project.elaborate(top) {
                    Ok(_) => Vec::new(),
                    Err(rejection) => rejection.diagnostics.iter().map(|found| (found.diagnostic.code.to_string(), found.diagnostic.message.clone())).collect(),
                };
                if refused != expected {
                    misses.push(format!("{name} ({top}, items first: {items_first}): {refused:?}"));
                }
            }
        }
    }
    assert!(misses.is_empty(), "{} forms miss the rule:\n{}", misses.len(), misses.join("\n"));
}

#[test]
fn self_in_a_generic_impl_reaches_the_trait_impl_of_its_instance() {
    // §3.7.8, §3.7.9 (v5c later item 2): `Self::k()` in `impl<T> G<T>`, `k` written only by `impl Nm for G<f32>` (32) and
    // `impl Nm for G<f64>` (64), is chosen by each instance's `Self`: 32 + 64 * 100 = 6432 (it was 3232, the first `impl` for
    // both), in a param value, an analog body and a reaction, both item orders. With only `G<f32>`'s, the instance for `G<f64>`
    // is one `E0161` (it was 7)
    FixesReadings::assert_rows(&["self_rank_two.msl", "self_rank_two_after.msl"], &[6432.0]);
    let refused = FixesModels::project("self_rank_two_refused.msl").elaborate("BenchP").err().expect("`G<f64>` has no `k`");
    let found: Vec<(String, String)> = refused.diagnostics.iter().map(|found| (found.diagnostic.code.to_string(), found.diagnostic.message.clone())).collect();
    assert_eq!(found, [("E0161".to_string(), "struct `G<f64>` has no `impl` that writes `k` (§3.7.8)".to_string())]);
}

#[test]
fn a_closure_a_method_returns_is_called_in_a_param_value() {
    // §3.9.2: `((Y { g: |a: f64| a * 2.0 }).put(|a| a * 3.0))(1.0)` calls the closure `put` returns, which reads no carrier, so
    // row 2 of `call_fresh.msl` is 3 in a param value, as in an analog body and a reaction
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchP", "v(a2)", Coordinate::OperatingPoint), 3.0, FixesReadings::node_op("call_fresh.msl", "BenchP", "a2"));
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchB", "v(a2)", Coordinate::OperatingPoint), 3.0, FixesReadings::node_op("call_fresh.msl", "BenchB", "a2"));
    assert_eq!(FixesReadings::first_commit("call_fresh.msl", "BenchD", "BenchD.lv2"), vec![(NS, CarrierBytes::real(3.0))], "the reaction commits 3");
}

#[test]
fn a_compound_assignment_over_a_struct_runs_in_a_param_value() {
    // §1.5: `x += G { v: 0.5 }` is the call of the `impl Add` the operands pick and the assignment of its result, for a local of a
    // fixed width (1.5), an open local (2.0, `G<f64>` adding twice) and a field of a local (11.0), the same in a param value, an
    // analog body and a reaction
    for (row, value) in [(1, 1.5), (2, 2.0), (3, 11.0)] {
        let node = format!("a{row}");
        for top in ["BenchP", "BenchB"] {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("compound_struct.msl", top, &node));
        }
        let committed = FixesReadings::first_commit("compound_struct.msl", "BenchD", &format!("BenchD.lv{row}"));
        assert_eq!(committed, vec![(NS, CarrierBytes::real(value))], "row {row}: the reaction commits the same value");
    }
}

#[test]
fn a_wide_index_saturates_at_run_time() {
    // EVAL-01 AC 3, §1.5.25 (T716): `a[i]` with `i: UInt<100>` computed in the run indexes as a narrow index does: `i = 1` is the
    // element 20, and `i = 2^90`, past the length of 3, is the run's `E0105` panic naming that index (it was a transpiler
    // `Unsupported`, and before that a `rustc` error)
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("InRangeBench", "v(a)", Coordinate::OperatingPoint), 20.0, FixesReadings::source_op("wide_index.msl", "InRangeBench"));
    let failure = FixesReadings::op_failure("wide_index.msl", "PastBench");
    let text = failure.to_string();
    assert!(matches!(failure, Failure::Host { code: "E0105", .. }), "{text}");
    assert!(text.contains("the index 1237940039285380274899124224 is out of range for a length of 3"), "the index 2^90 and the length: {text}");
}

#[test]
fn a_project_function_named_like_a_library_function_runs_its_own() {
    // NAME-07: the project's `vt()` (3) and `std::analog::vt(300.0)` (k 300 / q) are two functions, in a param value, an analog
    // body and a reaction
    let expected = 3.0 + 1.380649e-23 * 300.0 / 1.602176634e-19;
    for top in ["BenchP", "BenchB"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), expected, FixesReadings::source_op("library_names.msl", top));
    }
    let committed = FixesReadings::first_commit("library_names.msl", "BenchD", "BenchD.lv");
    assert_eq!(committed.len(), 1, "one commit: {committed:?}");
    let value = f64::from_le_bytes(committed[0].1.clone().try_into().expect("eight bytes of an `f64`"));
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchD", "lv", Coordinate::OperatingPoint), expected, value);
}

#[test]
fn a_generic_function_is_held_as_a_function_value() {
    // T599: `idf` at the type the annotation or the first call gives, in a param value, an analog body and a reaction:
    // `g(2.0) * 10 + h(2.0) + h(3.0)` is 25
    for top in ["ParamBench", "BodyBench"] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), 25.0, FixesReadings::source_op("generic_function_value.msl", top));
    }
    let committed = FixesReadings::first_commit("generic_function_value.msl", "DigitalBench", "DigitalBench.lv");
    assert_eq!(committed, vec![(NS, CarrierBytes::real(25.0))], "the reaction commits the same value at the first rising edge");
}

#[test]
fn the_width_of_an_option_of_a_repr_enum_is_read_through_a_bound() {
    // T582 (§2 rules 2 to 6): the tag bit of `Option` and the three bits of `E`
    for node in ["a", "b"] {
        let found = FixesReadings::node_op("option_widths.msl", "OptionWidthBench", node);
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("option width", &format!("v({node})"), Coordinate::OperatingPoint), 4.0, found);
    }
    assert_eq!(FixesReadings::first_commit("option_widths.msl", "OptionWidthBench", "OptionWidthBench.hit"), [(2_500_000, vec![4])]);
}

#[test]
fn rest_stands_for_the_parts_a_pattern_leaves_out() {
    // §8.3 (T264): `..` in a tuple (first, middle, last), a tuple struct, a variant, an array (with and without a name) and an
    // `Option`, in a param value as in an analog body and a reaction
    FixesReadings::assert_rows(&["rest_patterns.msl"], &[13_301.0, 13.0, 13.0, 14.0, 134.0, 7.0, 123.0]);
}

#[test]
fn a_closure_reads_the_generics_of_where_it_was_written() {
    // §1.5.14 (T752): a closure written in one instance and called in another reads the generic arguments of the one that wrote
    // it, in a param value as in an analog body and a reaction: 4 * 10 + 3, 5 * 10 + 2 and 43 + 100 * 4
    FixesReadings::assert_rows(&["closure_generics.msl"], &[43.0, 52.0, 443.0]);
}

#[test]
fn min_and_max_order_the_signed_zeros_in_every_float() {
    // H.2 rule 3 (T264): `-0.0` is below `+0.0` in either order of `min` and `max`, in `f64`, `f32`, `f16` and `f128`, in a
    // param value as in an analog body and a reaction: -2 * 10 + 2
    FixesReadings::assert_rows(&["signed_zeros.msl"], &[-18.0, -18.0, -18.0, -18.0]);
}

#[test]
fn a_wide_integer_has_its_layout_in_a_const() {
    // §2 rule 8 (T264): `encode` of an integer wider than 64 bits and `decode` of one with the top bit set give the run's
    // value in a param value and a `const` item
    FixesReadings::assert_rows(&["wide_levels.msl"], &[3.0, 3.0, 14.0, 1.0]);
}

#[test]
fn a_template_value_takes_a_const_expression_argument() {
    // §8.4.3 (T264): `R::<{N + 1}>` held in a `let` places `R::<3>`: 1 mA into 1 ohm over 3
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("Bench", "v(a)", Coordinate::OperatingPoint), 1.0e-3 / 3.0, FixesReadings::source_op("template_value.msl", "Bench"));
}

#[test]
fn a_const_takes_the_forms_a_run_takes() {
    // §1.5 (T264): `sum` over `f32`, `f16` and `f128`, a function value returned from a loop, a `match` or a `break`, called
    // where it is returned or bound first, and `T::WIDTH` in a closure another `fn` calls
    FixesReadings::assert_rows(&["const_forms.msl"], &[335.75, 666.0, 16.0, 666.0]);
}

#[test]
fn a_const_computes_over_wide_ranges_and_written_sums() {
    // §1.5, H.7 rule 9 (T264): ranges and `for` over integers wider than 64 bits (5 + 60 + 600 + 1000), and `sum` through a
    // written `impl Add` from its `impl Zero` (0.5 + 1 + 2), in a param value
    for (node, value) in [("a1", 1665.0), ("a2", 3.5)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("BenchP", &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("const_only_forms.msl", "BenchP", node));
    }
}

#[test]
fn a_sum_through_a_written_add_and_a_cast_to_a_const_width_run() {
    // §1.3, H.7 rule 9 (T753): a `sum` through a written `impl Add` from its `impl Zero` (0.5 + 1 + 2 and 0.5 + 1 + 4 + 8) and
    // casts to `UInt<{N + 1}>`, `Int<{N + 1}>` and `UInt<{two() + N}>` (200 and 13 in 4 bits: 8, -3, 8), in a param value, an
    // analog body and a reaction
    FixesReadings::assert_rows(&["written_forms.msl"], &[3.5, 13.5, 8.0, -3.0, 8.0]);
}

#[test]
fn an_enum_tag_of_128_levels_is_read_at_one_width_everywhere() {
    // §1.3.7, §2 rule 5 (T715): `#[repr(u128)]` with `A` all ones: `E::A as u8` is 255 written in a body, held in a record,
    // in a const and in a param, `B` is 0, and a signal that takes `A` is read as 255
    FixesReadings::assert_rows(&["wide_tags.msl"], &[255.0, 256.0, 255.0, 1.0, 255.0, 0.0]);
    assert_eq!(FixesReadings::first_commit("wide_tags.msl", "BenchS", "BenchS.s1"), vec![(NS, CarrierBytes::real(255.0))], "the reader of the signal");
}

#[test]
fn an_enum_tag_is_whole_at_the_limits_of_its_widths() {
    // §1.3.7, §2 rule 5: tags of 63 to 128 levels whose variants differ in the highest level alone, negative
    // discriminants, and enums of 127 to 257 variants, held in a register, read through a port by a `match`, a comparison,
    // `prev()` and two casts, and in `analog`. Each
    // row: the enum, the tag of `L` and the tag of `M`, modulo 2^16. The register is A, then M, L, A, M, L at the rising edges
    let bench = BuiltDesign::of(&FixesModels::project("tag_limits.msl"), "Bench");
    let seen = bench.run(10e-9, 1e-9);
    for (name, last, middle) in [
        ("wide63", 65535.0, 0.0),
        ("wide64", 65535.0, 0.0),
        ("wide65", 65535.0, 0.0),
        ("wide127", 65535.0, 0.0),
        ("wide128", 65535.0, 0.0),
        ("below5", 65535.0, 65520.0),
        ("below8", 65535.0, 65408.0),
        ("below64", 65535.0, 0.0),
        ("below70", 65535.0, 0.0),
        ("count127", 126.0, 1.0),
        ("count128", 127.0, 1.0),
        ("count129", 128.0, 1.0),
        ("count255", 254.0, 1.0),
        ("count256", 255.0, 1.0),
        ("count257", 256.0, 1.0),
    ] {
        let (at_a, at_m, at_l) = (1.0, 2.0 + 10.0 + 100.0 + 1000.0 * middle, 3.0 + 20.0 + 1000.0 * last);
        let expected: Vec<_> = [(1, at_m), (3, at_l), (5, at_a), (7, at_m), (9, at_l)].map(|(at, value)| (at * NS, CarrierBytes::real(value))).to_vec();
        assert_eq!(NetChanges::transient(&seen, &format!("Bench.lv_{name}")), expected, "{name}: what the reader of the register commits");
        let node = format!("a_{name}");
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("Bench", &format!("v({node})"), Coordinate::OperatingPoint), at_l, FixesReadings::node_op("tag_limits.msl", "Bench", &node));
    }
}

#[test]
fn a_parser_through_a_generic_fn_runs_in_a_body() {
    // §22.6.4 rule 1 (T751): `parse_hex` and `parse_table` in a generic `fn` give the array of the instance's length in an
    // analog body and a reaction, as in a param value: 0xff, and 1.5 + 4.5 * 10
    FixesReadings::assert_rows(&["generic_parsers.msl"], &[255.0, 46.5]);
}

#[test]
fn every_pattern_binds_in_a_closure_and_a_let() {
    // §1.5.14, §1.6.11, §1.8.6 and H.6 rule 2 (T298, T302): a param value, an analog body and a reaction give one value.
    // 17 + 120 + 4; 10 + 30 + 1 + 2 + 400 + 5 000 + 60 000; 8 + 2 * 10; 1 + 2 + 20
    FixesReadings::assert_rows(&["pattern_forms.msl"], &[141.0, 65_443.0, 28.0, 23.0]);
}

#[test]
fn a_function_takes_an_array_of_carriers_or_of_nodes() {
    // §3 rule 7 and §5.1.3 (T300): an array of carriers is a handle, as each of its elements is, at a length written or
    // generic: 6 + 6 * 10; and 5 - 2 over an array of nodes
    for (top, value) in [("CarrierBench", 66.0), ("NodeBench", 3.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), value, FixesReadings::source_op("hardware_forms.msl", top));
    }
}

#[test]
fn a_break_after_a_continue_of_the_run_leaves_the_runs_that_reach_it() {
    // §1.8.10: the first pass `v(x)` does not skip gives 1 + k through 1 ohm and ends the loop: k = 0 at 0, k = 1 at 0.5, k = 2 at
    // 1.5; at 5 every pass is skipped
    for (node, value) in [("a1", 1.0), ("a2", 2.0), ("a3", 3.0), ("a4", 0.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("Bench", &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("unrolled_break_after_continue.msl", "Bench", node));
    }
}

#[test]
fn an_assigned_loop_variable_and_a_text_in_a_constant_run() {
    // §1.5.12: the variable of an unrolled loop is a local of its pass, 1 + 2 into 1 ohm; §1.2.9: a constant that holds a `str`
    // read in a function, 9 + 4 * 10, and a closure that captured one, 8 (T298, T301)
    for (top, value) in [("LoopBench", 3.0), ("TextBench", 49.0), ("CaptureBench", 8.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), value, FixesReadings::source_op("hardware_forms.msl", top));
    }
}

#[test]
fn a_trait_implemented_for_a_bundle_is_called_on_a_carrier_of_it() {
    // §3.1.9 (T300): twice the 3 V the pair is held at
    ToleranceContract::DC_VOLTAGE.assert(&Point::new("GapBench", "v(a)", Coordinate::OperatingPoint), 6.0, FixesReadings::source_op("hardware_forms.msl", "GapBench"));
}

#[test]
fn a_module_placed_in_an_expression_reads_its_inflow() {
    // §6 rule 5 (T300): the ammeter stands between the caller's node and the instance: 6 / 2 + 10 * 6 / 3, and per element of an
    // array of ports 2 / 2 - 5
    for (top, value) in [("InflowBench", 23.0), ("InflowArrayBench", -4.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new(top, "v(a)", Coordinate::OperatingPoint), value, FixesReadings::source_op("hardware_forms.msl", top));
    }
}

#[test]
fn a_generation_over_a_range_wider_than_64_bits_places_each_item() {
    // conductances 1 + 2 + 3 = 6 S and 1 + 2 = 3 S under 1 A; an empty range leaves the 2 ohm load alone
    for (node, value) in [("a1", 1.0 / 6.0), ("a2", 1.0 / 3.0), ("a3", 2.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("Bench", &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("wide_generation_range.msl", "Bench", node));
    }
}

#[test]
fn an_event_waits_for_an_instant_computed_over_locals() {
    // §13 rule 4 (T301): the argument of `at` is an expression like any other, a loop and an assignment included
    for (path, instant) in [("TimeBench.s", 3 * NS), ("TimeBench.t", 2 * NS)] {
        assert_eq!(FixesReadings::first_commit("hardware_forms.msl", "TimeBench", path), vec![(instant, CarrierBytes::real(1.0))], "{path}");
    }
}

#[test]
fn the_closures_of_a_loop_over_a_sequence_capture_by_value() {
    // §1.5.14, §1.8.15: `map(|x| x * g)` over 1 and 2 with `g` 1 is 1 + 2, whatever the body assigns to `g` (it was 1 + 20 in a run);
    // `filter(|x| x < g)` keeps 1 and 2 of 3; a closure that leaves early gives 2 + 4 + 0; the second sequence of a `zip`, 4 + 8
    FixesReadings::assert_rows(&["loop_captures.msl"], &[3.0, 3.0, 6.0, 12.0]);
}

#[test]
fn the_operands_of_get_and_contains_are_evaluated_once_in_their_order() {
    // §1.5.18: `get({ n += 1; n })` of 1, 2, 3 is 2 with `n` 1; `(0..1).contains({ n += 1; n })` is false with `n` 1; `0..=n` is
    // 0..=5 before the argument leaves `n` 0; a value below `7` still counts 1; `a.get` reads 2 of the old array and 7 of the new
    FixesReadings::assert_rows(&["operands_once.msl"], &[12.0, 1.0, 100.0, 1.0, 9.0]);
}

#[test]
fn a_guard_that_assigns_the_scrutinee_leaves_the_later_tests_what_it_was() {
    // the second arm binds 1 while `w` is 5: 1 + 50; the literal `1` still matches after `w = 2`; a guard that holds binds 4, not 9
    FixesReadings::assert_rows(&["guard_assigns.msl"], &[51.0, 3.0, 4.0]);
}

#[test]
fn a_loop_of_the_run_counts_integers_wider_than_64_bits() {
    // §1.8.9: 1, 2, 3 as digits; an empty range and 5; 1 and 3 past a `continue`; -2, -1, 0 as 1, 2, 3 and a `break` at 1; the sum of
    // a `map`; the two last values of `u128`
    FixesReadings::assert_rows(&["wide_loops.msl"], &[123.0, 5.0, 13.0, 123.0, 6.0, 2.0]);
}

#[test]
fn a_loop_that_unrolls_goes_over_a_range_wider_than_64_bits() {
    // 1 + 2 + 3 A into 1 ohm; the element at 0 takes 1 A and the one at 2 takes 3 A
    for (node, value) in [("a1", 6.0), ("a2", 1.0), ("a3", 3.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("Bench", &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("wide_unrolled_loop.msl", "Bench", node));
    }
}

#[test]
fn an_iteration_of_an_unrolled_loop_assigns_its_own_variable() {
    // §1.5.12, §1.8.9: `k += 1` over 0 and 1 gives 1 + 2; `k = 10` in the second of three iterations gives 0 + 10 + 2
    for (node, value) in [("a1", 3.0), ("a2", 12.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("Bench", &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("unrolled_variable_assigned.msl", "Bench", node));
    }
}

#[test]
fn the_constant_of_any_trait_is_a_length() {
    // §1.2.5, §3.7.1: the levels of 5, of the pair 5 and 3 (5 + 8 * 3), 2 * 3 high levels (2^6 - 1), 6 there and back, and 2 * 7 high
    // levels of a type whose layout is written by hand (2^14 - 1), where its one field alone would give 2 * 2
    FixesReadings::assert_rows(&["associated_lengths.msl"], &[5.0, 29.0, 63.0, 6.0, 16383.0]);
}

#[test]
fn a_length_is_any_const_expression_and_its_whole_meaning() {
    // §1.2.3, §3.8.5, §3.9.2: `area(a: Some(3))` is 32 and `area(b: Some(3))` 13; `T::WIDTH + 1` and `U::WIDTH + 1` are 9 and 17, as the
    // arguments of a function and as the fields of a struct; an `if` gives 2 and 5; `T::COUNT + N` and `T::COUNT + 1` are 4; a call that
    // names a type gives 8 and 16; a block with a `let` 8; a function called through `Self` 2 * 2 + 1; a
    // lone `N`, a lone `T::WIDTH` and `2 + 1` as counts 5, 8 and 3
    FixesReadings::assert_rows(&["const_lengths.msl"], &[32_013.0, 9_017.0, 9_017.0, 25.0, 44.0, 816.0, 8.0, 5.0, 5_083.0]);
    // over the param of a module, the braces and the call of a plain function: 4 and 6 elements at 3, 6 and 10 at 5; over a `let` of the
    // module, by its name alone or inside an expression: 2, 4 and 7 elements, then 2, 6 and 11; over a param and a `let` of an instance,
    // whatever the order they are written in (§8.2.8): 3, 4, 6 and 9 elements, then 4, 6, 8 and 12
    for (node, value) in [("a1", 406.0), ("a2", 610.0), ("a3", 20_407.0), ("a4", 20_611.0), ("a5", 3_040_609.0), ("a6", 4_060_812.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("Bench", &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("const_lengths.msl", "Bench", node));
    }
}

#[test]
fn a_local_written_beside_a_flow_reaches_the_contributions_that_read_it() {
    // §11 rule 1: every node stands at 1 less the sum of the contributions to it. An inner `if` that closes the arm: 2 and 1; an arm that
    // reads `n` and then gives it the flow: 4 and 4; the same in the `else`: 3 and 6; a condition that assigns: 2 and 5
    for (node, value) in [("a1", -1.0), ("o1", 0.0), ("a2", -3.0), ("o2", -3.0), ("a3", -2.0), ("o3", -5.0), ("a4", -1.0), ("o4", -4.0)] {
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("Bench", &format!("v({node})"), Coordinate::OperatingPoint), value, FixesReadings::node_op("nested_flow_versions.msl", "Bench", node));
    }
}
