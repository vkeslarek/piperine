//! A fused unit's records and errors name its members (design.md §8.5): the pass chain placed as the unit `u` of one
//! member `c`, whose register net `c.registers` is a slot of the unit's state, against the chain placed as `c` alone. A
//! record keeps the member's stream and site, a fault the member's path, and `E0501` the member nets due at the bound.

use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_device_fixtures::fused::PassChain;
use piperine_digital_solver::engine::{EngineDigital, EngineHorizon, EngineMode};
use piperine_digital_solver::error::DigitalError;
use piperine_digital_solver::landing::TimePointRule;
use piperine_digital_solver::limits::DigitalLimits;
use piperine_digital_solver::observe::{ObserveObservation, WatchSet};
use piperine_digital_solver::plan::DigitalPlan;
use piperine_digital_solver::tick::{DigitalTick, TickResolution};

/// One run of the chain: where it ends, where it faults (0: nowhere), and the microstep bound.
#[derive(Clone, Copy)]
struct MemberRun {
    /// Where the chain ends.
    limit: u8,
    /// The `q` whose pass faults.
    fault_at: u8,
    /// The engine's microstep bound.
    bound: usize,
}

impl MemberRun {
    /// The chain: the unit `u` standing for the member `c` when `fused`, else the member `c` itself.
    fn plan(fused: bool) -> DigitalPlan {
        let pins = vec![("clk", "clk"), ("limit", "limit"), ("span", "span"), ("log", "c.log"), ("fault_at", "fault_at")];
        let path = if fused { "u" } else { "c" };
        let placed: Vec<Placed<'_>> = vec![(path, PassChain::handle(), pins)];
        if !fused {
            return PlanBinding::bind_by_name(placed, TickResolution::default()).expect("binds");
        }
        let units = |nets: &[_]| vec![(0, PassChain::member_table(nets, "u", "c"))];
        PlanBinding::bind_units(placed, PassChain::members("c"), units, TickResolution::default()).expect("binds")
    }

    /// The run, watching `c.registers` and the stream `c.log`: `limit`, `fault_at` and `span` (one pass a call
    /// unfused, many fused) written at tick 0, `clk` high at tick 3. How the instant at tick 3 ended, and what was seen.
    fn run(self, fused: bool) -> (Result<u32, DigitalError>, Vec<ObserveObservation>) {
        let limits = DigitalLimits { max_delta_cycles: self.bound, ..DigitalLimits::default() };
        let mut engine = EngineDigital::new(MemberRun::plan(fused), limits, TimePointRule::Declared);
        let watch = WatchSet::selecting(engine.plan().observation_names(), &["c.registers".to_string()], &["c.log".to_string()], false);
        engine.watch(watch);
        engine.start().expect("start");
        let span = if fused { 50 } else { 1 };
        for (name, byte, at) in [("limit", self.limit, 0), ("fault_at", self.fault_at, 0), ("span", span, 0), ("clk", 1, 3)] {
            let net = PlanBinding::net_named(engine.plan(), name);
            engine.host_commit(net, 0, &[byte], DigitalTick(at)).expect("host write");
        }
        let horizon = EngineHorizon::uniform(DigitalTick(100));
        engine.run_instant(DigitalTick(0), &[], horizon, EngineMode::default()).expect("the instant of tick 0");
        let ended = engine.run_instant(DigitalTick(3), &[], horizon, EngineMode::default()).map(|outcome| outcome.microsteps);
        (ended, engine.drain_observations())
    }
}

#[test]
fn a_fused_record_names_its_members_stream_and_site() {
    // DP-23: the unit's records are observed as the member's: the stream `c.log`, the member's reaction 0 and
    // statement 2, at the member's microsteps, with the member's register changes between them
    let chain = MemberRun { limit: 3, fault_at: 0, bound: 1000 };
    let fused = chain.run(true);
    let records: Vec<(String, u32, u32)> = fused
        .1
        .iter()
        .filter_map(|o| match o {
            ObserveObservation::Record { stream, reaction, statement, .. } => Some((stream.clone(), *reaction, *statement)),
            _ => None,
        })
        .collect();
    assert_eq!(records.len(), 4, "q = 1, 2, 3 and the record-only pass: {records:?}");
    assert!(records.iter().all(|record| *record == ("c.log".to_string(), 0, 2)), "{records:?}");
    assert_eq!(fused, chain.run(false));
}

#[test]
fn a_fault_of_a_member_is_reported_under_its_path() {
    // DP-36: the pass that faults is the first of a call at microstep 2; the unit commits the member's ordinal through
    // `fault`, and the fault is reported under `c`, the member's path, with the member's code and text
    let chain = MemberRun { limit: 9, fault_at: 3, bound: 1000 };
    let fused = chain.run(true);
    match &fused.0 {
        Err(DigitalError::Fault { code: 9, instance, tick: 3, .. }) => assert_eq!(instance, "c"),
        other => panic!("not the member's fault: {other:?}"),
    }
    assert_eq!(fused, chain.run(false));
}

#[test]
fn e0501_names_the_member_nets_due_at_the_bound() {
    // DP-23: at the bound the unit's `registers` commit is due; `E0501` names the member net of the mask bit it sets,
    // `c.registers`, as the chain alone names its own net, and not the unit's state net
    let chain = MemberRun { limit: 40, fault_at: 0, bound: 5 };
    let fused = chain.run(true);
    assert_eq!(fused.0, Err(DigitalError::NotQuiet { code: "E0501", tick: 3, nets: vec!["c.registers".to_string()] }));
    assert_eq!(fused, chain.run(false));
}
