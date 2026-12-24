//! Time and timers from MSL source (checks C110, C115, C162): the stdlib `every(t0, period)` placed in an `on` head, a timer whose next time is the one it fired for, a
//! reaction that commits `now()` and `is_static()`, and `rise()`/`fall()` over transitions, from `tests/digital/time.msl`. Times are compared in ticks (one femtosecond) or
//! with the exact tick product, `now()` being `tick * resolution` (ABI §7.1).
#![cfg(unix)]

use piperine_parity::source::bytes::CarrierBytes;
use piperine_parity::project::ParityProject;
use piperine_solver::protocol::{SideAnalysisKind, ObservationKind};

use piperine_ir_fixtures::mixed_design::TopDesign;

use std::path::Path;
use piperine_parity::buck_fixture::{NetChanges, HIGH, LOW};
use piperine_parity::mixed_design::BuiltDesign;

/// One nanosecond and one microsecond in ticks.
const NS: i64 = 1_000_000;
const US: i64 = 1_000 * NS;
/// A solver tick in seconds (the default resolution of one femtosecond).
const TICK: f64 = 1e-15;

/// The model file `tests/digital/time.msl`, loaded as a project.
struct TimeModels;

impl TimeModels {
    fn project() -> ParityProject {
        ParityProject::new(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/digital/time.msl"))
    }
}

#[test]
fn every_from_the_standard_library_fires_once_per_period() {
    let seen = BuiltDesign::of(&TimeModels::project(), "TimerBench").run(10e-6, 1e-7);
    // DIG-12 AC 1: `every(1u, 2u)` fires at t0 = 1 us and every 2 us after: 1, 3, 5, 7 and 9 us
    // in 10 us, and at no other time; the reaction toggles `hit`, so each firing is one change
    let wanted = vec![
        (US, HIGH.to_vec()),
        (3 * US, LOW.to_vec()),
        (5 * US, HIGH.to_vec()),
        (7 * US, LOW.to_vec()),
        (9 * US, HIGH.to_vec()),
    ];
    assert_eq!(NetChanges::transient(&seen, "TimerBench.hit"), wanted);
}

#[test]
fn a_timer_fires_once_for_each_time() {
    let seen = BuiltDesign::of(&TimeModels::project(), "StillTimerBench").run(30e-9, 1e-9);
    let hits = |net: &str| NetChanges::transient(&seen, &format!("StillTimerBench.{net}"));
    // §22.1.7: with a period of 0 the next time is that of the instant, which is not armed again: one firing, no E0501
    assert_eq!(hits("zero"), [(4 * NS, vec![1])]);
    // the period becomes 0 at the first firing, and at the second: 4 ns is then the time of the instant, and a past one
    assert_eq!(hits("zeroed"), [(4 * NS, vec![1])]);
    assert_eq!(hits("later"), [(4 * NS, vec![1]), (8 * NS, vec![2])]);
    // §13 rule 4: a time moved to that of the instant, which the timer did not fire for, fires at the next microstep
    assert_eq!(hits("moved"), [(6 * NS, vec![1])]);
}

#[test]
fn every_with_a_first_time_before_the_run_fires_at_each_time_not_past() {
    let seen = BuiltDesign::of(&TimeModels::project(), "EarlyTimerBench").run(1.55e-6, 1e-7);
    let hits = |net: &str| NetChanges::transient(&seen, &format!("EarlyTimerBench.{net}"));
    // §22.1.7 rule 1: -0.5 us is past; 0.5 and 1.5 us are not
    assert_eq!(hits("half"), [(US / 2, vec![1]), (3 * US / 2, vec![2])]);
    // a time that is 0 but for the rounding of the quotient is the start of the run, whichever side it rounds to: that firing is
    // part of the start, no change of the transient, so the change at 0.1 us is the second
    let tenths: Vec<(i64, Vec<u8>)> = (1..=15_u8).map(|n| (i64::from(n) * US / 10, vec![n + 1])).collect();
    assert_eq!(hits("under"), tenths);
    assert_eq!(hits("over"), tenths);
    // with a period of 0 every time is the past one
    assert_eq!(hits("still"), []);
}

#[test]
fn a_reaction_reads_now_and_static_from_source() {
    let seen = BuiltDesign::of(&TimeModels::project(), "StampBench").run(20e-9, 1e-9);
    // part IV §12.1.12 and ABI §7.1: `now()` in a reaction is the time of its instant, a tick
    // of the session's resolution, so the reaction fired by the clock's change at 15 ns commits
    // the exact tick product `15e6 * 1e-15` (which is not the literal 15e-9)
    let t = NetChanges::transient(&seen, "StampBench.t");
    let fifteen = t.iter().find(|(at, _)| *at == 15 * NS);
    assert_eq!(fifteen, Some(&(15 * NS, CarrierBytes::real((15 * NS) as f64 * TICK))), "t at 15 ns: {t:?}");
    // `is_static()` is true in the equilibrium solve and false at a transient instant: `s`
    // starts at its initial value, false, and the clock's initial value is a change at (0, 0), so
    // the reaction commits true there; its first change in the transient (2.5 ns) commits false
    let at_rest: Vec<Vec<u8>> = seen
        .all()
        .into_iter()
        .filter(|o| o.path == "StampBench.s" && o.analysis == SideAnalysisKind::OperatingPoint)
        .filter_map(|o| match o.kind {
            ObservationKind::Change { bytes } => Some(bytes),
            _ => None,
        })
        .collect();
    assert_eq!(at_rest, [LOW.to_vec(), HIGH.to_vec()], "s at the operating point: its initial value, then true");
    assert_eq!(NetChanges::transient(&seen, "StampBench.s").first(), Some(&(5 * NS / 2, LOW.to_vec())), "s at the first transient instant");
}

#[test]
fn rise_and_fall_fire_on_transitions() {
    // `q` starts false and is committed false, true, false, ... (odd edges false) at the rising edges 1 to 8 of the
    // oscillator in the 40 ns run (explicit-unknowns T27: a Bit passes through no unknown; the earlier name was
    // `rise_and_fall_fire_on_edges_to_and_from_unknown`). `rise()` is a change that ends true: false to true at edges
    // 2, 4, 6 and 8; `fall()` a change that ends false: true to false at edges 3, 5 and 7; the commit of false at edge 1
    // is no change. Each run commits once to its counter, at its instant.
    let seen = BuiltDesign::of(&TimeModels::project(), "EdgeBench").run(40e-9, 1e-9);
    assert_eq!(seen.commits("EdgeBench.rises"), vec![TopDesign::rising_edge(2), TopDesign::rising_edge(4), TopDesign::rising_edge(6), TopDesign::rising_edge(8)], "rise() runs");
    assert_eq!(seen.commits("EdgeBench.falls"), vec![TopDesign::rising_edge(3), TopDesign::rising_edge(5), TopDesign::rising_edge(7)], "fall() runs");
}
