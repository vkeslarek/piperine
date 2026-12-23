//! The passes of a fused unit land at their microsteps (design.md §8.4): the pass chain run as a unit hands back up to
//! `span` passes of one call as groups; group g of a call at microstep n is due at n + g, its records are observed at
//! n + g - 1, and the microsteps the call covers do not call the unit again. Every run is compared with the same chain
//! placed as a plain device that runs one pass per call, as the event engine runs its members.

use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_device_fixtures::digital::CallCounts;
use piperine_device_fixtures::fused::PassChain;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::host_watch::{EngineHostStop, HostWatch, WatchCondition};
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::net::DigitalNetSpec;
use piperine_digital_solver::observe::ObserveObservation;
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// One run of the chain: how far it counts, how many passes a call runs, and the microstep bound.
#[derive(Clone, Copy)]
struct ChainRun {
    /// Where the chain ends.
    limit: u8,
    /// The most passes one call runs: 1 is the event engine's rule.
    span: u8,
    /// The engine's microstep bound.
    bound: usize,
}

/// What a run gave: the microsteps the instant of the rising clock ran (or its failure), what the engine observed, and
/// how many times the chain's reaction was called.
#[derive(Debug, PartialEq)]
struct ChainOutcome {
    /// The microsteps of the instant at tick 3, or how it failed.
    microsteps: Result<u32, DigitalError>,
    /// Every observation of the run.
    seen: Vec<ObserveObservation>,
    /// The calls of the chain's reaction.
    calls: u32,
}

impl ChainRun {
    /// The chain at `c` on its nets, a unit of one member (itself) when `fused`.
    fn plan(fused: bool) -> DigitalPlan {
        ChainRun::plan_beside(fused, Vec::new())
    }

    /// The same, with `nets` on no pin of an instance.
    fn plan_beside(fused: bool, nets: Vec<DigitalNetSpec>) -> DigitalPlan {
        let pins = vec![("clk", "clk"), ("limit", "limit"), ("span", "span"), ("log", "c.log"), ("fault_at", "fault_at")];
        let placed: Vec<Placed<'_>> = vec![("c", PassChain::handle(), pins)];
        let units = |nets: &[_]| if fused { vec![(0, PassChain::table(nets, "c"))] } else { Vec::new() };
        PlanBinding::bind_units(placed, nets, units, TickResolution::default()).expect("binds")
    }

    /// An engine over the chain, started, with `limit` and `span` written at tick 0.
    fn engine(self, fused: bool) -> EngineDigital {
        let limits = DigitalLimits { max_delta_cycles: self.bound, ..DigitalLimits::default() };
        let mut engine = EngineDigital::new(ChainRun::plan(fused), limits, TimePointRule::Declared);
        engine.start().expect("start");
        self.write(&mut engine, 0);
        ChainRun::instant(&mut engine, 0).expect("the instant of tick 0");
        // what the instant of tick 0 saw differs by `span` alone; the runs compare from the rising clock on
        engine.drain_observations();
        engine
    }

    /// Writes `limit` and `span` at `tick`, and `clk` high at tick 3.
    fn write(self, engine: &mut EngineDigital, tick: i64) {
        for (name, byte, at) in [("limit", self.limit, tick), ("span", self.span, tick), ("clk", 1, 3)] {
            let net = PlanBinding::net_named(engine.plan(), name);
            engine.host_commit(net, 0, &[byte], DigitalTick(at)).expect("host write");
        }
    }

    /// Runs the instant at `tick`: the microsteps it ran.
    fn instant(engine: &mut EngineDigital, tick: i64) -> Result<u32, DigitalError> {
        engine.run_instant(DigitalTick(tick), &[], EngineHorizon::uniform(DigitalTick(100)), EngineMode::default()).map(|outcome| outcome.microsteps)
    }

    /// The run: the instant of tick 0, then the instant of the rising clock at tick 3.
    fn run(self, fused: bool) -> ChainOutcome {
        CallCounts::reset();
        let mut engine = self.engine(fused);
        let microsteps = ChainRun::instant(&mut engine, 3);
        ChainOutcome { microsteps, seen: engine.drain_observations(), calls: CallCounts::of("pass_chain").1 }
    }

    /// The instants and bytes of the records of the run.
    fn records(seen: &[ObserveObservation]) -> Vec<String> {
        seen.iter()
            .filter_map(|observation| match observation {
                ObserveObservation::Record { at, bytes, .. } => Some(format!("{at:?} {bytes:?}")),
                _ => None,
            })
            .collect()
    }

    /// The microsteps at which `c.registers` changed in the instant at tick 3.
    fn register_changes(seen: &[ObserveObservation]) -> Vec<u32> {
        seen.iter()
            .filter_map(|observation| match observation {
                ObserveObservation::Change { net, at, .. } if net == "c.registers" && at.0 == DigitalTick(3) => Some(at.1),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn group_g_of_a_call_at_n_lands_at_n_plus_g() {
    // DP-22: one call at microstep 0 hands back the passes q = 1..4; group g lands at microstep g, as the plain chain's
    // pass of microstep g - 1 lands, and every observation of the run is the plain chain's
    let chain = ChainRun { limit: 4, span: 10, bound: 1000 };
    let fused = chain.run(true);
    let plain = ChainRun { span: 1, ..chain }.run(false);
    assert_eq!(ChainRun::register_changes(&fused.seen), [1, 2, 3, 4]);
    assert_eq!((fused.microsteps.clone(), fused.seen.clone()), (plain.microsteps, plain.seen));
}

#[test]
fn a_record_of_group_g_is_observed_at_n_plus_g_minus_one() {
    // DP-23: the record of pass g is observed at microstep g - 1, where the plain chain makes it, and the record-only pass
    // that ends the chain at microstep 4
    let chain = ChainRun { limit: 4, span: 10, bound: 1000 };
    let fused = ChainRun::records(&chain.run(true).seen);
    let expected = ["(DigitalTick(3), 0) [1]", "(DigitalTick(3), 1) [2]", "(DigitalTick(3), 2) [3]", "(DigitalTick(3), 3) [4]", "(DigitalTick(3), 4) [255]"];
    assert_eq!(fused, expected);
    assert_eq!(fused, ChainRun::records(&ChainRun { span: 1, ..chain }.run(false).seen));
}

#[test]
fn a_covered_microstep_does_not_call_the_unit_again() {
    // DP-22: the trigger fires at microsteps 1 to 4, which the one call covers: the unit is called once where the plain
    // chain is called five times
    let chain = ChainRun { limit: 4, span: 10, bound: 1000 };
    assert_eq!(chain.run(true).calls, 1);
    assert_eq!(ChainRun { span: 1, ..chain }.run(false).calls, 5);
}

#[test]
fn after_its_last_group_a_unit_whose_trigger_fires_is_called() {
    // DP-22: with two passes a call, the call at microstep 0 covers microstep 1 only; at microstep 2 the trigger fires
    // and the unit is called on the store, and again at 4: three calls, the same run as the plain chain's
    let chain = ChainRun { limit: 5, span: 2, bound: 1000 };
    let fused = chain.run(true);
    let plain = ChainRun { span: 1, ..chain }.run(false);
    assert_eq!(fused.calls, 3);
    assert_eq!(ChainRun::register_changes(&fused.seen), [1, 2, 3, 4, 5]);
    assert_eq!((fused.microsteps, fused.seen), (plain.microsteps, plain.seen));
}

#[test]
fn a_rewound_instant_forgets_its_groups_and_held_records() {
    // DP-27: an instant that fails at the bound with groups and records still waiting is rewound; run again with a
    // shorter chain, it is the plain chain's run, nothing of the failed one left
    let long = ChainRun { limit: 20, span: 30, bound: 6 };
    let mut engine = long.engine(true);
    let mark = engine.mark();
    assert!(matches!(ChainRun::instant(&mut engine, 3), Err(DigitalError::NotQuiet { .. })));
    engine.rewind(&mark);
    engine.drain_observations();
    let limit = PlanBinding::net_named(engine.plan(), "limit");
    engine.host_commit(limit, 0, &[3], DigitalTick(3)).expect("host write");
    let microsteps = ChainRun::instant(&mut engine, 3);
    let seen = engine.drain_observations();
    let mut plain = ChainRun { span: 1, ..long }.engine(false);
    let limit = PlanBinding::net_named(plain.plan(), "limit");
    plain.host_commit(limit, 0, &[3], DigitalTick(3)).expect("host write");
    plain.drain_observations();
    assert_eq!((microsteps, seen), (ChainRun::instant(&mut plain, 3), plain.drain_observations()));
    engine.release(mark);
}

#[test]
fn a_pass_of_records_only_keeps_no_microstep_alive() {
    // DP-22: the last pass records and commits no register; its group opens with a zero-length commit that is never
    // queued, so the instant ends at the microstep the plain chain ends at
    let chain = ChainRun { limit: 3, span: 10, bound: 1000 };
    let fused = chain.run(true);
    assert_eq!(fused.microsteps, Ok(4), "microsteps 0 to 3: the record-only pass keeps none alive");
    assert_eq!(fused, ChainOutcome { calls: 1, ..ChainRun { span: 1, ..chain }.run(false) });
}

#[test]
fn a_unit_still_live_at_the_bound_is_e0501_at_the_engines_microstep() {
    // DP-27: a call whose groups run past the bound fails with E0501 at the microstep the plain chain fails at, naming
    // the same nets, after the same observations
    let chain = ChainRun { limit: 20, span: 30, bound: 6 };
    let fused = chain.run(true);
    let plain = ChainRun { span: 1, ..chain }.run(false);
    assert!(matches!(&fused.microsteps, Err(DigitalError::NotQuiet { code: "E0501", tick: 3, .. })), "{:?}", fused.microsteps);
    assert_eq!((fused.microsteps, fused.seen), (plain.microsteps, plain.seen));
}

#[test]
fn a_host_commit_past_a_pass_that_ran_is_refused() {
    // feature `host-iii`: the instant stops after microstep 0 at the time the host waits for; the one call of the unit
    // there ran the passes of the microsteps after it, so a commit due at microstep 1 would never be read by them
    let chain = ChainRun { limit: 4, span: 10, bound: 1000 };
    let whole = chain.run(true);
    CallCounts::reset();
    let mut engine = chain.engine(true);
    engine.watch_host(Vec::new(), Some(DigitalTick(3)));
    let limits = EngineHorizon::uniform(DigitalTick(100));
    let first = engine.run_instant(DigitalTick(3), &[], limits, EngineMode::default()).expect("microstep 0");
    assert_eq!(first.host_stop, Some(EngineHostStop { fired: Vec::new(), microstep: 0 }), "a stop at a time is allowed beside a unit");
    let limit = PlanBinding::net_named(engine.plan(), "limit");
    match engine.host_commit(limit, 0, &[2], DigitalTick(3)) {
        Err(DigitalError::HostWrite { net, reason }) => assert!(net == "limit" && reason.contains("fused unit already ran past"), "{net}: {reason}"),
        other => panic!("the commit was not refused: {other:?}"),
    }
    let microsteps = ChainRun::instant(&mut engine, 3);
    let resumed = ChainOutcome { microsteps, seen: engine.drain_observations(), calls: CallCounts::of("pass_chain").1 };
    assert_eq!(resumed, whole, "the refusal changed nothing: the instant is the one that never stopped");
    engine.host_commit(limit, 0, &[2], DigitalTick(3)).expect("the instant is over: no pass of it is ahead");
    engine.host_commit(limit, 0, &[2], DigitalTick(4)).expect("a later instant");
}

#[test]
fn a_net_on_no_pin_is_forced_beside_a_fused_unit() {
    // the net of a node the host holds: the analog side alone reads it, so no pass of a unit can miss its force
    let mut engine = EngineDigital::new(ChainRun::plan_beside(true, vec![DigitalNetSpec::discrete("held", 1, 1)]), DigitalLimits::default(), TimePointRule::Declared);
    engine.start().expect("start");
    ChainRun::instant(&mut engine, 0).expect("the instant of tick 0");
    let held = PlanBinding::net_named(engine.plan(), "held");
    engine.host_force(held, None, &[1], DigitalTick(1)).expect("no unit reads the net");
    ChainRun::instant(&mut engine, 1).expect("the instant runs");
    assert_eq!(engine.read(held), [1]);
    engine.host_release(held, None, DigitalTick(2)).expect("it is forced");
    ChainRun::instant(&mut engine, 2).expect("the instant runs");
    assert_eq!(engine.read(held), [0]);
}

#[test]
fn a_watch_and_a_force_beside_a_fused_unit_are_refused_by_name() {
    // feature `host-iii`: as a host waiter, neither runs beside a unit, whose members are not nets of the engine's
    let mut engine = ChainRun { limit: 4, span: 10, bound: 1000 }.engine(true);
    let clock = PlanBinding::net_named(engine.plan(), "clk");
    match engine.host_force(clock, None, &[1], DigitalTick(1)) {
        Err(DigitalError::HostWrite { net, reason }) => assert!(net == "clk" && reason.contains("fused units"), "{net}: {reason}"),
        other => panic!("the force was not refused: {other:?}"),
    }
    engine.watch_host(vec![(0, HostWatch { place: (clock, None), condition: WatchCondition::Change })], None);
    match ChainRun::instant(&mut engine, 1) {
        Err(DigitalError::Bind { rule: "wait", what }) => {
            let text = what.join(" | ");
            assert!(text.contains("`clk`") && text.contains("fused units c"), "{text}");
        }
        other => panic!("the watch was not refused: {other:?}"),
    }
}
