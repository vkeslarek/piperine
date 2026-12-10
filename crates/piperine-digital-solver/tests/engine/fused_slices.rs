//! The changes of a fused slice (design.md §8.5): the two-slot unit holds the nets `ff.q` and `inv.nq` of a flip-flop
//! and an inverter in its state; a watched slice is observed under its member net's own name, with the instants and
//! bytes the two devices placed one by one give, and an unwatched one builds no observation.

use piperine_abi::layout::{HIGH, LOW};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_device_fixtures::digital::{DataFlipFlop, Inverter};
use piperine_device_fixtures::fused::TwoSlotUnit;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::observe::{ObserveObservation, WatchSet};
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// The flip-flop and the inverter, fused into the two-slot unit or placed one by one, and the run the tests make.
struct SliceDesign;

impl SliceDesign {
    /// The unit at `u` on `clk` and `d`, its slots the member nets `ff.q` and `inv.nq`.
    fn fused() -> DigitalPlan {
        let placed: Vec<Placed<'_>> = vec![("u", TwoSlotUnit::handle(), vec![("clk", "clk"), ("d", "d")])];
        PlanBinding::bind_units(placed, TwoSlotUnit::members(), |nets| vec![(0, TwoSlotUnit::table(nets, "u"))], TickResolution::default()).expect("binds")
    }

    /// The flip-flop `ff` (`q` on `ff.q`) and the inverter `inv` (`ff.q` to `inv.nq`), placed one by one.
    fn unfused() -> DigitalPlan {
        let placed: Vec<Placed<'_>> = vec![
            ("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "ff.q")]),
            ("inv", Inverter::handle(), vec![("a", "ff.q"), ("y", "inv.nq")]),
        ];
        PlanBinding::bind_by_name(placed, TickResolution::default()).expect("binds")
    }

    /// Runs `plan` watching the nets `watched`: `d` and `clk` high at tick 3, `clk` low at 5, `d` low at 7 and `clk`
    /// high at 9. The changes observed, by instant.
    fn run(plan: DigitalPlan, watched: &[&str]) -> Vec<ObserveObservation> {
        let mut engine = EngineDigital::new(plan, DigitalLimits::default(), TimePointRule::Declared);
        let names: Vec<String> = watched.iter().map(|name| name.to_string()).collect();
        engine.watch(WatchSet::selecting(engine.plan().observation_names(), &names, &[], false));
        engine.start().expect("start");
        let net = |engine: &EngineDigital, name: &str| PlanBinding::net_named(engine.plan(), name);
        let writes = [(3, "d", HIGH), (3, "clk", HIGH), (5, "clk", LOW), (7, "d", LOW), (9, "clk", HIGH)];
        let mut tick = 0;
        for (at, name, bytes) in writes.into_iter().chain([(11, "d", LOW)]) {
            if at != tick {
                SliceDesign::instant(&mut engine, tick);
                tick = at;
            }
            let target = net(&engine, name);
            engine.host_commit(target, 0, &bytes, DigitalTick(at)).expect("host write");
        }
        engine.drain_observations()
    }

    /// Runs the instant at `tick`.
    fn instant(engine: &mut EngineDigital, tick: i64) {
        engine.run_instant(DigitalTick(tick), &[], EngineHorizon::uniform(DigitalTick(100)), EngineMode::default()).expect("instant");
    }

    /// The changes of the net `name` among `seen`: their instants and bytes.
    fn changes_of(seen: &[ObserveObservation], name: &str) -> Vec<String> {
        seen.iter()
            .filter_map(|observation| match observation {
                ObserveObservation::Change { net, at, bytes } if net == name => Some(format!("{at:?} {bytes:?}")),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn a_watched_slice_is_observed_under_its_own_name() {
    // DP-26: watched, `ff.q` and `inv.nq` are observed by name, at the instants and microsteps and with the bytes the
    // flip-flop and the inverter placed one by one give, in the same order
    let fused = SliceDesign::run(SliceDesign::fused(), &["ff.q", "inv.nq"]);
    let unfused = SliceDesign::run(SliceDesign::unfused(), &["ff.q", "inv.nq"]);
    assert_eq!(fused, unfused, "the fused run observes the member nets as the per-instance run does");
    let q = SliceDesign::changes_of(&fused, "ff.q");
    assert!(q.len() >= 3 && q[1].contains("[1]") && q[2].contains("[0]"), "low, high at 3, low at 9: {q:?}");
}

#[test]
fn an_unwatched_slice_builds_no_observation() {
    // DP-17: a slice no one watches is not observed, while the watched one beside it in the unit's state still is; with
    // nothing watched the run observes nothing
    let only_q = SliceDesign::run(SliceDesign::fused(), &["ff.q"]);
    assert!(SliceDesign::changes_of(&only_q, "inv.nq").is_empty(), "{only_q:?}");
    assert_eq!(only_q, SliceDesign::run(SliceDesign::unfused(), &["ff.q"]));
    assert!(SliceDesign::run(SliceDesign::fused(), &[]).is_empty(), "nothing watched, nothing observed");
}

#[test]
fn the_initial_write_reports_each_watched_slice_with_an_initial_value() {
    // DP-26: at the start `ff.q` (initial low) is observed with its initial value, as the flip-flop's initial commit
    // is, and `inv.nq` (no initial value, a definition writes it) with the value its first evaluation gives
    let fused = SliceDesign::run(SliceDesign::fused(), &["ff.q", "inv.nq"]);
    let at_start = |seen: &[ObserveObservation], name: &str| SliceDesign::changes_of(seen, name).into_iter().next();
    let unfused = SliceDesign::run(SliceDesign::unfused(), &["ff.q", "inv.nq"]);
    assert_eq!(at_start(&fused, "ff.q"), at_start(&unfused, "ff.q"));
    assert_eq!(at_start(&fused, "inv.nq"), at_start(&unfused, "inv.nq"));
    let q = at_start(&fused, "ff.q").expect("ff.q is observed at the start");
    assert!(q.starts_with("(DigitalTick(0), 0)") && q.ends_with("[0]"), "{q}");
    let nq = at_start(&fused, "inv.nq").expect("inv.nq is observed at the start");
    assert!(nq.starts_with("(DigitalTick(0), 0)") && nq.ends_with("[1]"), "{nq}");
}
