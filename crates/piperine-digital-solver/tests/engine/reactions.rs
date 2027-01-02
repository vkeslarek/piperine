//! Running the reactions of one microstep and taking their commits (ABI §8.5, §8.6, §4.3): once per fired event, one snapshot, a commit due at
//! the next microstep or at a tick, a commit that breaks its statement's range
//! or `LATER` bound is a fault, `FINISH`, and a device fault with its site.

use piperine_device_fixtures::digital::{CallCounts, ClockWatch, DataFlipFlop, Lagged, Odd, Rogue, Stub, Timer};
use piperine_device_fixtures::binding::{Placed, PlanBinding};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, F64, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex};
use piperine_abi::shape::specification::{CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, Linkage, ReactionSpecification};
use piperine_digital_solver::observe::{ObservationBuffer, ObserveObservation};
use piperine_digital_solver::queue::Queue;
use piperine_digital_solver::settle::SettleCommits;
use piperine_digital_solver::run::{InstantEnvironment, DirtyOrder, FunctionRun, Phase, ReactionRun};
use piperine_digital_solver::store::Store;
use piperine_digital_solver::tick::{TickResolution, DigitalTick};
use crate::microstep_environment::MicrostepEnvironment;
use piperine_digital_solver::error::DigitalError;

use std::sync::OnceLock;

/// The instant of the microstep the test that builds its own run is at.
const AT: (DigitalTick, u32) = (DigitalTick(5), 0);

#[test]
fn a_reaction_runs_once_when_its_event_fired() {
    // C19
    CallCounts::reset();
    let mut e = MicrostepEnvironment::of_devices(vec![("ff", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "d"), ("q", "q")])]);
    e.write("d", &HIGH);
    let fired = e.react().unwrap();
    assert_eq!((CallCounts::of("dff").1, fired.ran), (0, 0), "no event fired, no reaction");
    e.fire("ff.rise");
    let fired = e.react().unwrap();
    assert_eq!((CallCounts::of("dff").1, fired.ran), (1, 1));
    assert_eq!(e.pending(), [("q".to_string(), HIGH.to_vec(), (DigitalTick(5), 1))]);

    // two of its events in one microstep still run the reaction once
    CallCounts::reset();
    let mut e = MicrostepEnvironment::of_devices(vec![("t", Timer::handle(), vec![("out", "clk")])]);
    e.write("t.half", &1e-8f64.to_le_bytes());
    e.fire("global:11");
    e.fire("t.tick");
    e.react().unwrap();
    assert_eq!(CallCounts::of("timer").1, 1, "start and tick fired together: one run");
}

#[test]
fn reactions_of_one_microstep_read_one_snapshot() {
    // C20: a ring of two flip-flops swaps its values
    let mut e = MicrostepEnvironment::of_devices(vec![
        ("a", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "qb"), ("q", "qa")]),
        ("b", DataFlipFlop::handle(), vec![("clk", "clk"), ("d", "qa"), ("q", "qb")]),
    ]);
    e.write("qa", &HIGH);
    e.write("qb", &LOW);
    e.fire("a.rise");
    e.fire("b.rise");
    e.react().unwrap();
    let mut got = e.pending();
    got.sort();
    assert_eq!(
        got,
        [("qa".to_string(), LOW.to_vec(), (DigitalTick(5), 1)), ("qb".to_string(), HIGH.to_vec(), (DigitalTick(5), 1))],
        "each read the other's value from before the microstep"
    );
}

#[test]
fn a_zero_delay_commit_applies_at_the_next_microstep() {
    // C21: after <= 0, and a delay that rounds to no advance
    for half in [0.0f64, -1e-9, 0.4e-15] {
        let mut e = MicrostepEnvironment::of_devices(vec![("t", Timer::handle(), vec![("out", "clk")])]);
        e.write("t.half", &half.to_le_bytes());
        e.fire("t.tick");
        e.react().unwrap();
        let due: Vec<_> = e.pending().into_iter().map(|p| p.2).collect();
        assert_eq!(due, [(DigitalTick(5), 1), (DigitalTick(5), 1)], "half = {half}");
    }
    // a positive delay is due at the nearest tick, at microstep 0
    let mut e = MicrostepEnvironment::of_devices(vec![("t", Timer::handle(), vec![("out", "clk")])]);
    e.write("t.half", &3e-9f64.to_le_bytes());
    e.fire("t.tick");
    e.react().unwrap();
    let due: Vec<_> = e.pending().into_iter().map(|p| p.2).collect();
    assert_eq!(due, [(DigitalTick(5 + 3_000_000), 0), (DigitalTick(5 + 3_000_000), 0)]);
}

#[test]
fn an_infinite_delay_is_never_stored_and_a_nan_delay_is_e0435() {
    let mut e = MicrostepEnvironment::of_devices(vec![("t", Timer::handle(), vec![("out", "clk")])]);
    e.write("t.half", &f64::INFINITY.to_le_bytes());
    e.fire("t.tick");
    e.react().unwrap();
    assert!(e.queue.is_empty(), "+inf never comes due");
    let commits = e.observation.list().iter().filter(|o| matches!(o, ObserveObservation::Commit { due: None, .. })).count();
    assert_eq!(commits, 2, "but the commits were made, and observed");

    let mut e = MicrostepEnvironment::of_devices(vec![("t", Timer::handle(), vec![("out", "clk")])]);
    e.write("t.half", &f64::NAN.to_le_bytes());
    e.fire("t.tick");
    match e.react() {
        Err(DigitalError::NanDelay { code, instance, statement }) => assert_eq!((code, instance.as_str(), statement), ("E0435", "t", 0)),
        other => panic!("expected E0435, got {other:?}"),
    }
}

#[test]
fn a_commit_outside_its_statement_range_is_a_fault() {
    // C22: three bytes through a two-byte statement
    let mut e = MicrostepEnvironment::of_devices(vec![("o", Rogue::handle(), vec![])]);
    e.fire("o.go0");
    match e.react() {
        Err(DigitalError::Fault { message, instance, tick, .. }) => {
            assert_eq!((instance.as_str(), tick), ("o", 5));
            assert!(message.contains("statement 0") && message.contains("reaction 0"), "{message}");
        }
        other => panic!("expected a fault, got {other:?}"),
    }
    // a statement the reaction does not have
    let mut e = MicrostepEnvironment::of_devices(vec![("o", Rogue::handle(), vec![])]);
    e.fire("o.go1");
    match e.react() {
        Err(DigitalError::Fault { message, .. }) => assert!(message.contains("statement 9"), "{message}"),
        other => panic!("expected a fault, got {other:?}"),
    }
}

#[test]
fn a_later_commit_below_its_bound_is_a_fault() {
    // C22: the statement promised 1 ns and committed after 0.5 ns
    let mut e = MicrostepEnvironment::of_devices(vec![("o", Odd::handle(), vec![])]);
    e.fire("o.e0");
    match e.react() {
        Err(DigitalError::Fault { message, instance, .. }) => {
            assert_eq!(instance, "o");
            assert!(message.contains("statement 0") && message.contains("LATER"), "{message}");
        }
        other => panic!("expected a fault, got {other:?}"),
    }
    // at a resolution of 1 us the flag is dropped at bind, and the same commit is no fault
    let plan = PlanBinding::bind_by_name(vec![("o", Odd::handle(), vec![])], TickResolution { seconds_per_tick: 1e-6, discrete_alone: false }).unwrap();
    let mut store = Store::new(&plan.nets);
    let (mut queue, mut obs, mut dirty, mut calls) = (Queue::new(), ObservationBuffer::new(), DirtyOrder::none(&plan), 0);
    let mut plan = plan;
    let id = PlanBinding::net_named(&plan, "o.e0");
    FunctionRun::new(&plan, &mut store, &mut dirty, &mut obs).fire_net(id, AT);
    let amb = InstantEnvironment::at(AT.0, 1e-6);
    ReactionRun { plan: &mut plan, store: &store, samples: &[], ambient: &amb, at: AT, queue: &mut queue, observer: &mut obs, call: &mut calls, settle_commits: &mut SettleCommits::default() }.run(Phase::Microstep).expect("no LATER, no bound");
}

#[test]
fn finish_marks_the_instant_final() {
    // C26
    let mut e = MicrostepEnvironment::of_devices(vec![("o", Odd::handle(), vec![])]);
    e.fire("o.e1");
    let fired = e.react().unwrap();
    assert!(fired.finish);
    let mut e = MicrostepEnvironment::of_devices(vec![("o", Odd::handle(), vec![])]);
    assert!(!e.react().unwrap().finish, "nothing fired");
}

#[test]
fn a_reaction_fault_carries_code_tick_and_instance() {
    let mut e = MicrostepEnvironment::of_devices(vec![("o", Odd::handle(), vec![])]);
    e.fire("o.e2");
    match e.react() {
        Err(DigitalError::Fault { code, message, tick, instance }) => {
            assert_eq!((code, message.as_str(), tick, instance.as_str()), (9, "bang", 5, "o"));
        }
        other => panic!("expected a fault, got {other:?}"),
    }
}

#[test]
fn an_irreversible_reaction_is_reported() {
    let mut e = MicrostepEnvironment::of_devices(vec![("s", Stub::handle(), vec![])]);
    e.fire("s.go");
    let fired = e.react().unwrap();
    assert!(fired.irreversible);
    assert_eq!(e.pending(), [("s.out".to_string(), HIGH.to_vec(), (DigitalTick(5), 1))]);
}

/// `count` reactions of `Lagged` listening to one net `go`, each committing its own net `out<k>` 2 ns on: a group of reactions on one event.
struct LaggedGroup;

/// A horizon far past every commit the group makes.
const FAR: DigitalTick = DigitalTick(1_000_000_000);

impl LaggedGroup {
    /// The names of the instances and the nets they are placed on.
    fn names(count: usize) -> Vec<(String, String)> {
        (0..count).map(|k| (format!("l{k}"), format!("out{k}"))).collect()
    }

    /// A reaction environment of `count` lagged devices on `go`, `go` fired, and with a clockwatch on `go` when `reader` is set.
    fn environment(names: &[(String, String)], reader: bool) -> MicrostepEnvironment {
        let mut devices: Vec<Placed<'_>> =
            names.iter().map(|(instance, out)| (instance.as_str(), Lagged::handle(), vec![("go", "go"), ("out", out.as_str())])).collect();
        if reader {
            devices.push(("cw", ClockWatch::handle(), vec![("go", "go")]));
        }
        let mut e = MicrostepEnvironment::of_devices(devices);
        e.fire("go");
        e
    }
}

#[test]
fn only_the_reactions_that_read_horizon_are_called_again() {
    // DP-P2 AC 9: J reactions that do not read HORIZON are called J times, whatever commits are due before their horizon
    let names = LaggedGroup::names(6);
    CallCounts::reset();
    let mut e = LaggedGroup::environment(&names, false);
    assert_eq!(e.react_in(Phase::Microstep, FAR).unwrap().ran, 6);
    assert_eq!(CallCounts::of("lagged").1, 6, "no reader: one call each");

    // one reader: the J reactions once, the reader once more for each cut of its horizon (the first call, then the cap the scan gave)
    CallCounts::reset();
    let mut e = LaggedGroup::environment(&names, true);
    assert_eq!(e.react_in(Phase::Microstep, FAR).unwrap().ran, 7);
    assert_eq!((CallCounts::of("lagged").1, CallCounts::of("clockwatch").1), (6, 2), "J calls, and the reader's one re-call");
}

#[test]
fn a_reader_reads_the_cap_the_scan_gave() {
    let names = LaggedGroup::names(3);
    let mut e = LaggedGroup::environment(&names, true);
    e.react_in(Phase::Microstep, FAR).unwrap();
    let pending = e.pending();
    let due = pending.iter().find(|(net, ..)| net == "out0").expect("a lagged commit is pending").2;
    let seen = &pending.iter().find(|(net, ..)| net == "cw.seen").expect("the reader committed").1;
    assert_eq!(i64::from_le_bytes(seen[8..].try_into().unwrap()), due.0.0 - 1, "the tick before the earliest commit of the others");
}

/// A device that commits three times and looks at no status: a good commit, one earlier than its site allows, and a good one.
/// pins: out=0 (PORT BIT), least (private F64, 1 ns); go=0 (PORT event)
/// reaction 0 on [go], sites [S0 {out}, S1 {out, minimum delay 1 ns}]
struct IgnoresStatus;

impl IgnoresStatus {
    /// The shape of `IgnoresStatus`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(0)));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(1)));
        let mut react = ReactionSpecification::new("ignores_status");
        react.triggered_by(go);
        react.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        let nanosecond = 1e-9_f64.to_le_bytes();
        let least = builder.discrete_pin(DiscretePinSpecification::new("least", &F64, Linkage::private()).initial_value(&nanosecond));
        react.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1).minimum_delay(least));
        builder.reaction(react);
        builder.freeze().expect("the shape of the device freezes")
    }

    /// An instance of the device.
    fn handle() -> DeviceHandle {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        DeviceHandle::create(ShapeParts::module_of::<IgnoresStatus>(&MODULE, "ignores_status"), &[]).expect("the device creates")
    }
}

impl DeviceImplementation for IgnoresStatus {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, IgnoresStatus::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((IgnoresStatus, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        for (site, after) in [(0, 0.0), (1, 0.5e-9), (0, 0.0)] {
            let _ignored = frame.commit_site(CommitSiteIndex::at(site)).commit(&HIGH[0], after);
        }
        Ok(ReactionOutcome::Continue)
    }
}

#[test]
fn a_refused_commit_fails_the_reaction_that_ignores_it() {
    // ABI §8.6: the reaction fails with the reason of the commit refused, whatever the device returns
    let mut e = MicrostepEnvironment::of_devices(vec![("h", IgnoresStatus::handle(), vec![])]);
    e.fire("h.go");
    match e.react() {
        Err(DigitalError::Fault { message, instance, .. }) => {
            assert_eq!(instance, "h");
            assert!(message.contains("statement 1") && message.contains("LATER"), "{message}");
        }
        other => panic!("expected a fault, got {other:?}"),
    }
}
