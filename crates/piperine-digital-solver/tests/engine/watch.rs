//! What the engine observes (DP-P3 AC 6, OQ2(a)): a net that is not watched builds no observation, what is watched is
//! the subsequence of the whole, and what the engine itself needs (the analog boundary, a host waiter) never reads
//! an observation.

use super::engine_binding::EngineBinding;
use piperine_abi::layout::HIGH;
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_device_fixtures::digital::{Inverter, MultiRecorder};
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode, EngineOutcome};
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::net::DigitalNetSpec;
use piperine_digital_solver::observe::{ObserveObservation, WatchSet};
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// The two-device design the tests run: a recorder that logs eight records on `go`, and an inverter `a` to `y`, with `y`
/// read by the analog side.
struct WatchedDesign;

impl WatchedDesign {
    /// The engine over the design, `selecting` the nets and streams it watches (`None`: everything).
    fn engine(selecting: Option<(&[&str], &[&str], bool)>) -> EngineDigital {
        let devices: Vec<Placed<'_>> = vec![
            ("r", MultiRecorder::handle(), vec![("go", "go"), ("log", "log")]),
            ("inv", Inverter::handle(), vec![("a", "a"), ("y", "y")]),
        ];
        let plan = PlanBinding::bind_by_name_with(devices, TickResolution::default(), |nets: &mut Vec<DigitalNetSpec>| {
            for net in nets.iter_mut().filter(|net| net.name == "y") {
                net.analog_reads = true;
            }
        })
        .expect("binds");
        let mut engine = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::Declared);
        if let Some((nets, streams, commits)) = selecting {
            let strings = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
            let watch = WatchSet::selecting(engine.plan().observation_names(), &strings(nets), &strings(streams), commits);
            engine.watch(watch);
        }
        engine
    }

    /// Runs the design: starts, fires `go` and writes `a` high at tick 3, and runs that instant. What the instant reports and
    /// what the engine observed are returned.
    fn run(mut engine: EngineDigital) -> (EngineOutcome, Vec<ObserveObservation>) {
        engine.start().unwrap();
        EngineBinding::instant(&mut engine, DigitalTick(0));
        engine.drain_observations();
        engine.fire(EngineBinding::net(&engine, "go"), DigitalTick(3)).unwrap();
        engine.host_commit(EngineBinding::net(&engine, "a"), 0, &HIGH, DigitalTick(3)).unwrap();
        let outcome = EngineBinding::instant(&mut engine, DigitalTick(3));
        let seen = engine.drain_observations();
        (outcome, seen)
    }

    /// Whether `observation` is of a net named `y` or a stream `r.log`.
    fn is_wanted(observation: &ObserveObservation) -> bool {
        match observation {
            ObserveObservation::Change { net, .. } => net == "y",
            ObserveObservation::Record { stream, .. } => stream == "r.log",
            ObserveObservation::Fire { .. } | ObserveObservation::Commit { .. } | ObserveObservation::Force { .. } | ObserveObservation::Release { .. } => false,
        }
    }
}

#[test]
fn an_unwatched_net_builds_no_observation() {
    let (_, whole) = WatchedDesign::run(WatchedDesign::engine(None));
    assert!(whole.iter().any(|o| matches!(o, ObserveObservation::Change { net, .. } if net == "a")), "the whole run observes `a`");
    assert!(whole.iter().any(|o| matches!(o, ObserveObservation::Commit { .. })), "and the commits");

    let (_, seen) = WatchedDesign::run(WatchedDesign::engine(Some((&["y"], &["r.log"], false))));
    assert!(!seen.is_empty());
    assert!(seen.iter().all(WatchedDesign::is_wanted), "only `y` and the stream `r.log` are observed: {seen:?}");

    let (_, nothing) = WatchedDesign::run(WatchedDesign::engine(Some((&[], &[], false))));
    assert!(nothing.is_empty(), "nothing watched, nothing observed: {nothing:?}");
}

#[test]
fn the_watched_sequence_is_the_subsequence_of_the_whole() {
    let (_, whole) = WatchedDesign::run(WatchedDesign::engine(None));
    let (_, seen) = WatchedDesign::run(WatchedDesign::engine(Some((&["y"], &["r.log"], false))));
    let kept: Vec<ObserveObservation> = whole.into_iter().filter(WatchedDesign::is_wanted).collect();
    assert_eq!(seen, kept, "the watched observations are those of the whole, in its order");
}

#[test]
fn the_analog_boundary_and_a_host_waiter_are_always_seen() {
    let (whole_outcome, _) = WatchedDesign::run(WatchedDesign::engine(None));
    let (outcome, seen) = WatchedDesign::run(WatchedDesign::engine(Some((&[], &[], false))));
    assert!(seen.is_empty());
    assert!(!whole_outcome.boundary.is_empty(), "the instant changes `y`, which the analog side reads");
    assert_eq!(outcome.boundary, whole_outcome.boundary, "the boundary is the whole run's");

    let mut engine = WatchedDesign::engine(Some((&[], &[], false)));
    engine.start().unwrap();
    EngineBinding::instant(&mut engine, DigitalTick(0));
    let go = EngineBinding::net(&engine, "go");
    EngineBinding::watch(&mut engine, &[go]);
    engine.fire(go, DigitalTick(5)).unwrap();
    let first = engine.run_instant(DigitalTick(5), &[], EngineHorizon::uniform(DigitalTick(10)), EngineMode::default()).unwrap();
    assert_eq!(EngineBinding::suspended(&first), [0], "the host's event is seen with no other net watched");
}
