//! A watch of the host's on a net lands the analog step, and is no time point (feature `host-iii`).

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::digital;
use piperine_device_fixtures::mixed_design;

use piperine_solver::prelude::NetKey;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{
    AnalysisContext, CircuitBuilder, CircuitInstance, HostHands, HostPlace, HostWait, LiveOptions, LiveReason, LiveStop, LiveTransient, NetId, 
    SideObservation, Sink, StepObserver, StepView, TransientAnalysisOptions, TransientAnalysisResult, Until,
};
use piperine_solver::protocol::{SideLandingCause, StepEnd};

/// Half a period of the clock, seconds: it rises at 1 us and 3 us and falls at 2 us.
const HALF_PERIOD: f64 = 1.0e-6;

/// A host that reads nothing.
struct Deaf;

impl Sink for Deaf {
    fn observe(&mut self, _observation: &SideObservation) {}
}

impl StepObserver for Deaf {
    fn step(&mut self, _step: &StepView<'_>) {}
}

/// A clock no device reads beside an RC, and the runs of it.
struct WatchedClock;

impl WatchedClock {
    /// The circuit, with a listener of `settle` when `settles`.
    fn circuit(settles: bool) -> CircuitInstance {
        let mut b = CircuitBuilder::new("watched clock");
        let gnd = b.ground();
        let source = b.node("in");
        let out = b.node("out");
        CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &source, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &source, &out);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-9, &out, &gnd);
        b.device(digital::Timer::module(), "clock", &[("half", ParamValue::Real(HALF_PERIOD))], &[BindPort::Net("clk".into())]);
        if settles {
            b.device(mixed_design::SettleCount::module(), "settle", &[], &[]);
        }
        b.build().expect("build")
    }

    /// Runs `circuit` to its end, waiting for each rise of the clock when `watches`: where each wait stopped it, and the
    /// result.
    fn run(circuit: CircuitInstance, watches: bool) -> (Vec<LiveStop>, TransientAnalysisResult) {
        let clock = circuit.bound().names.nets[&NetKey::Wire("clk".into())];
        let waits = if watches { vec![HostWait::Rise(HostPlace { net: NetId(clock.0), element: None })] } else { Vec::new() };
        let until = Until { waits, stop: None };
        // a first step of 290 ns, then 35 ns at most: no step of the controller's own ends on an edge
        let options = TransientAnalysisOptions::new(3.5e-6, 0.29e-6);
        let mut live = LiveTransient::new(circuit, LiveOptions { options, context: AnalysisContext::default() }).expect("a transient");
        let mut stops = Vec::new();
        loop {
            let stop = live.advance(&until, HostHands { sink: Box::new(Deaf), observer: Box::new(Deaf) }).expect("the run goes on");
            if stop.reason == LiveReason::End {
                return (stops, live.finish().expect("a result"));
            }
            stops.push(stop);
        }
    }

    /// The accepted steps of `result` that ended on a landing, whatever its cause.
    fn landings(result: &TransientAnalysisResult) -> u64 {
        StepEnd::ALL.iter().filter(|end| matches!(end, StepEnd::Landing(_))).map(|end| result.statistics().ended(*end)).sum()
    }
}

#[test]
fn a_watch_lands_the_step_and_is_no_time_point() {
    let (none, unwatched) = WatchedClock::run(WatchedClock::circuit(false), false);
    assert_eq!((none.len(), WatchedClock::landings(&unwatched)), (0, 0), "no edge of the clock lands a step by itself");

    let (stops, watched) = WatchedClock::run(WatchedClock::circuit(false), true);
    let ticks: Vec<i64> = stops.iter().map(|stop| stop.at.tick).collect();
    assert_eq!(ticks, [1_000_000_000, 3_000_000_000], "each rise is reached on its own tick: {stops:?}");
    assert!(stops.iter().all(|stop| stop.reason == LiveReason::Wait { index: 0, record: None }), "{stops:?}");
    assert_eq!(watched.statistics().landings(SideLandingCause::HostWaiter), 2, "{:?}", watched.statistics());
    assert_eq!(WatchedClock::landings(&watched), 2, "the fall, which is not waited for, lands nothing");

    // `settle` runs at every accepted step but those, and once at the operating point
    digital::CallCounts::reset();
    let (stops, settled) = WatchedClock::run(WatchedClock::circuit(true), true);
    assert_eq!(stops.len(), 2);
    let time_points = settled.statistics().accepted() - settled.statistics().landings(SideLandingCause::HostWaiter);
    assert_eq!(u64::from(mixed_design::ReactionCounts::of("settle")), 1 + time_points, "{:?}", settled.statistics());
}
