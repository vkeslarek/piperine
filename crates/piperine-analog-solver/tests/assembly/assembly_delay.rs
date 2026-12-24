//! `DELAY` terms: in a
//! transient stage a term reads its accepted history at `t − td` (C9), and,
//! inside the current step, interpolates toward the current value; in an
//! equilibrium solve it is its value; a `td` beyond `max` fails naming
//! instance and term (C10); a restore returns the history.

use piperine_device_fixtures::analog::{FixtureModules};
use piperine_device_fixtures::assembly::Circuits;
use piperine_device_fixtures::assembly::{AssemblySolves};
use piperine_analog_solver::device::AnalogBinding::Discrete;
use piperine_analog_solver::device::{AnalogPlan, Assembly, JumpPosition, DdtStage};
use piperine_analog_solver::math::integration::TrBdf2Phase;

const US: f64 = 1e-6;
const STAGE: DdtStage = DdtStage { phase: TrBdf2Phase::Bdf2, time_step: 0.5 * US, prev_time_step: 0.5 * US, jump: JumpPosition::None };

#[test]
fn a_delay_term_reads_its_history_at_time_minus_delay() {
    // At 4 µs with td = 1.5 µs: t − td = 2.5 µs, between two accepted
    // points, so v = 2.5 from history and the current value weighs 0.
    let mut assembly = DelayCircuits::ramp(1.5 * US, 10.0 * US);
    let stamps = assembly.assemble_tran(&[4.0, 0.0], AssemblySolves::at_time(4.0 * US), STAGE).expect("assemble");
    let (a, b) = AssemblySolves::dense(&stamps, 2);
    AssemblySolves::close(b[1], -2.5, 1e-12, "rhs(o) = −v(a)(2.5 µs)");
    assert_eq!(a[1][0], 0.0, "no dependence on the current v(a)");
    assert_eq!(AssemblySolves::matrix_positions(&stamps), [(1, 0)].into(), "the position stays declared");

    // At 3.5 µs with td = 0.25 µs: t − td = 3.25 µs lies in the current step,
    // halfway from the last accepted point (3 µs, 3) to now (3.5 µs, v(a)).
    let mut assembly = DelayCircuits::ramp(0.25 * US, 10.0 * US);
    let stamps = assembly.assemble_tran(&[3.5, 0.0], AssemblySolves::at_time(3.5 * US), STAGE).expect("assemble");
    let (a, b) = AssemblySolves::dense(&stamps, 2);
    AssemblySolves::close(a[1][0], 0.5, 1e-12, "the current value's weight");
    // Value 0.5·3 + 0.5·3.5 = 3.25; Norton right side −(3.25 − 0.5·3.5).
    AssemblySolves::close(b[1], -1.5, 1e-12, "rhs(o)");
}

#[test]
fn a_delay_term_is_its_value_in_an_equilibrium_solve() {
    let mut assembly = DelayCircuits::ramp(1.5 * US, 10.0 * US);
    let stamps = assembly.assemble_dc(&[0.7, 0.0], AssemblySolves::at_rest()).expect("assemble");
    let (a, b) = AssemblySolves::dense(&stamps, 2);
    assert_eq!(a[1][0], 1.0, "∂v/∂v(a) at full weight");
    assert_eq!(b[1], 0.0, "−(v − 1·v(a)) with v = v(a)");
}

#[test]
fn a_delay_beyond_its_max_fails_naming_the_term() {
    let mut assembly = DelayCircuits::ramp(2.0 * US, 1.0 * US);
    let err = assembly.assemble_tran(&[4.0, 0.0], AssemblySolves::at_time(4.0 * US), STAGE).expect_err("td > max").to_string();
    for part in ["top.dl", "term `d`", "fixture:delay:T0", "max"] {
        assert!(err.contains(part), "`{err}` does not name {part}");
    }
    let mut assembly = DelayCircuits::ramp(1.0 * US, 1.0 * US);
    let stamps = assembly.assemble_tran(&[4.0, 0.0], AssemblySolves::at_time(4.0 * US), STAGE).expect("td = max is allowed");
    AssemblySolves::close(AssemblySolves::dense(&stamps, 2).1[1], -3.0, 1e-12, "v(a)(3 µs), kept by the pruning");
}

#[test]
fn the_matrix_pattern_reads_no_delay() {
    // the pattern of a term whose delay exceeds its max is its positions: only a stage reads the delay, and refuses it
    let mut beyond = DelayCircuits::ramp(3.0 * US, 2.0 * US);
    let mut within = DelayCircuits::ramp(1.0 * US, 2.0 * US);
    let wanted = within.assemble_dc(&[1.0, 0.0], AssemblySolves::at_rest()).expect("an equilibrium");
    let pattern = beyond.pattern(&[1.0, 0.0], AssemblySolves::at_time(0.0)).expect("a pattern");
    assert_eq!(AssemblySolves::matrix_positions(&pattern), AssemblySolves::matrix_positions(&wanted));
    let error = beyond.assemble_tran(&[1.0, 0.0], AssemblySolves::at_time(4.0 * US), STAGE).expect_err("a stage reads the delay");
    assert!(error.to_string().contains("exceeds its max"), "{error}");
}

#[test]
fn a_restore_returns_the_delay_history() {
    let mut assembly = DelayCircuits::ramp(1.5 * US, 10.0 * US);
    let x = [4.5, 0.0];
    let before = assembly.assemble_tran(&x, AssemblySolves::at_time(4.5 * US), STAGE).expect("assemble");
    let snap = assembly.snapshot();
    // A rejected step: its accepted point must not stay in the history.
    assembly.accept(&[100.0, 0.0], AssemblySolves::at_time(3.5 * US)).expect("accept");
    let moved = assembly.assemble_tran(&x, AssemblySolves::at_time(5.0 * US), STAGE).expect("assemble");
    assert_ne!(AssemblySolves::dense(&moved, 2).1, AssemblySolves::dense(&before, 2).1);
    assembly.restore(&snap);
    let after = assembly.assemble_tran(&x, AssemblySolves::at_time(4.5 * US), STAGE).expect("assemble");
    assert_eq!(AssemblySolves::dense(&after, 2), AssemblySolves::dense(&before, 2));
}

/// The circuits the delay tests build.
pub struct DelayCircuits;

impl DelayCircuits {
    /// A delay line from unknown 0 (`a`) to the row of unknown 1 (`o`), with a
    /// ramp `v(a) = t/µs` accepted at 0, 1, 2 and 3 µs.
    fn ramp(td: f64, max: f64) -> Assembly {
        let m = FixtureModules::all();
        let (net, n) = Circuits::netlist(2, &[]);
        let d = Circuits::instance("top.dl", m.delay_line, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0), Discrete(1)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![d], &net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(td));
        assembly.set_discrete(1, &Circuits::real_bytes(max));
        for k in 0..4 {
            let t = k as f64 * US;
            assembly.accept(&[k as f64, 0.0], AssemblySolves::at_time(t)).expect("accept");
        }
        assembly
    }
}
