//! The time-point rule as a solver option: an open-loop mixed design, a 200 MHz oscillator, a counter that commits on
//! every edge and a flip-flop that hands a once-per-400-edges change to a D2A into an RC, runs
//! under `Observable` (the default) and under `Declared` (the reference mode) with every
//! observation equal field for field and in time order; the declared rule lands on every clock
//! edge and the observable one only where the D2A's input changes; a located `cross` and a
//! `bound_step` cap behave the same under both.

use piperine_device_fixtures::circuit;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::mixed_design;
use piperine_device_fixtures::digital;
use piperine_device_fixtures::scripted::{Call, ScriptedAnalog, ScriptedDiscrete, ScriptedLog};
use std::cell::RefCell;
use std::rc::Rc;

use piperine_solver::prelude::NetKey;
use piperine_solver::device_authoring::{ParamValue, BindPort};
use piperine_solver::prelude::{CircuitBuilder, AnalysisContext, ExactStop, Solver, TimePointRule, TransientAnalysisOptions, TransientAnalysisResult, TransientStep};
use piperine_solver::protocol::{Ended, Protocol, ProtocolOptions, SideObservation, ObservationKind, Sink, StepEnd, StepStatistics};

/// Half a period of the 200 MHz oscillator, seconds.
const HALF_PERIOD: f64 = 2.5e-9;
/// The oscillator's edges between two changes of the D2A's input.
const EDGES_PER_CHANGE: f64 = 400.0;
/// The run: 1400 oscillator edges, a millisecond-scale RC step and a margin of one nanosecond.
const STOP: f64 = 3.5e-6 + 1.0e-9;

/// Keeps every observation in the order the sink is handed them.
struct Collect(Rc<RefCell<Vec<SideObservation>>>);

impl Sink for Collect {
    fn observe(&mut self, observation: &SideObservation) {
        self.0.borrow_mut().push(observation.clone());
    }
}

/// The circuits of this target.
struct Circuits;

impl Circuits {
    /// The port of the net called `name`.
    fn net(name: &str) -> BindPort {
        BindPort::Net(name.to_string())
    }

    /// The open-loop fixture: `osc` (200 MHz) clocks a counter and a flip-flop; `slow` toggles every
    /// 400 edges and the flip-flop passes it on at the next rising edge to a D2A that charges an RC.
    fn open_loop() -> CircuitBuilder {
        let mut b = CircuitBuilder::new("open loop");
        let gnd = b.ground();
        let o = b.node("o");
        let c = b.node("c");
        b.device(digital::Timer::module(), "osc", &[("half", ParamValue::Real(HALF_PERIOD))], &[Circuits::net("clk")]);
        b.device(digital::Counter::module(), "cnt", &[], &[Circuits::net("clk"), Circuits::net("n")]);
        b.device(digital::Timer::module(), "slow", &[("half", ParamValue::Real(HALF_PERIOD * EDGES_PER_CHANGE))], &[Circuits::net("d")]);
        b.device(digital::DataFlipFlop::module(), "ff", &[], &[Circuits::net("clk"), Circuits::net("d"), Circuits::net("q")]);
        b.device(mixed_design::BitDigitalToAnalog::module(), "dac", &[("vref", ParamValue::Real(1.0))], &[Circuits::net("q"), BindPort::Node(o.clone())]);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &o, &c);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-9, &c, &gnd);
        b
    }

    /// A ramp of 1 kV per second across 1 kΩ, watched by a comparator against 2 mV: it crosses at 2 us.
    fn crossing() -> CircuitBuilder {
        let mut b = CircuitBuilder::new("crossing");
        let gnd = b.ground();
        let ramp = b.node("ramp");
        let reference = b.node("ref");
        b.device(circuit::RampSource::module(), "ramp", &[], &[BindPort::Node(ramp.clone()), BindPort::Node(gnd.clone())]);
        CircuitBuilding::add_resistor(&mut b, "load", 1.0e3, &ramp, &gnd);
        CircuitBuilding::add_voltage_source(&mut b, "vr", 2.0e-3, &reference, &gnd);
        b.device(mixed_design::Comparator::module(), "cmp", &[], &[BindPort::Node(ramp), BindPort::Node(reference), Circuits::net("above")]);
        b
    }
}

/// What one run of a circuit under one rule gave.
struct Run {
    result: TransientAnalysisResult,
    seen: Vec<SideObservation>,
}

impl Run {
    /// The run's step statistics.
    fn statistics(&self) -> &StepStatistics {
        self.result.statistics()
    }

    /// The accepted steps that ended on a landing, whatever its cause.
    fn landings(&self) -> u64 {
        StepEnd::ALL.iter().filter(|end| matches!(end, StepEnd::Landing(_))).map(|end| self.statistics().ended(*end)).sum()
    }

    /// The transient of `builder`'s circuit to `stop` under `rule`, its observations kept.
    fn under(mut builder: CircuitBuilder, rule: TimePointRule, stop: f64, max_step: f64) -> Run {
        builder.time_point_rule(rule);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let mut solver = Solver::new(builder.build().expect("build"))
            .with_context(AnalysisContext::default())
            .with_tran_opts(TransientAnalysisOptions::new(stop, max_step))
            .with_sink(Box::new(Collect(Rc::clone(&seen))))
            .build();
        let result = solver.tran().expect("tran").solve().expect("solve");
        drop(solver);
        let seen = seen.borrow().clone();
        Run { result, seen }
    }
}

#[test]
fn the_open_loop_fixture_gives_the_same_observations_in_both_rules() {
    // TP-09 AC 1: every change, commit and fire, instant for instant and byte for byte
    let observable = Run::under(Circuits::open_loop(), TimePointRule::Observable, STOP, 1.0e-7);
    let declared = Run::under(Circuits::open_loop(), TimePointRule::Declared, STOP, 1.0e-7);
    assert!(observable.seen.len() > 1000, "the oscillator and the counter were observed");
    assert_eq!(observable.seen.len(), declared.seen.len());
    for (index, (a, b)) in observable.seen.iter().zip(&declared.seen).enumerate() {
        assert_eq!(a, b, "observation {index} differs between the rules");
    }
}

#[test]
fn the_observations_of_both_rules_come_in_time_order() {
    // TP-09 AC 3: instants run in increasing order whichever rule decides the landings
    for rule in [TimePointRule::Observable, TimePointRule::Declared] {
        let run = Run::under(Circuits::open_loop(), rule, STOP, 1.0e-7);
        let times: Vec<f64> = run.seen.iter().map(|o| o.time).collect();
        assert!(times.windows(2).all(|w| w[0] <= w[1]), "{rule:?}: observations are out of time order");
    }
}

#[test]
fn the_declared_rule_lands_on_every_clock_edge_and_the_observable_rule_on_the_input_changes() {
    // TP-06 AC 3: 1400 edges; the D2A's input changes at the first rising edge after 1, 2 and 3 us
    let declared = Run::under(Circuits::open_loop(), TimePointRule::Declared, STOP, 1.0e-7);
    let observable = Run::under(Circuits::open_loop(), TimePointRule::Observable, STOP, 1.0e-7);
    assert_eq!(declared.landings(), 1400, "{:?}", declared.statistics());
    assert_eq!(observable.landings(), 3, "{:?}", observable.statistics());
    assert!(observable.result.len() < declared.result.len() / 10, "the skipped landings are skipped steps");
}

#[test]
fn the_counter_counts_every_edge_in_both_rules() {
    // the instants nothing observes still run: the counter sees all 700 rising edges
    for rule in [TimePointRule::Observable, TimePointRule::Declared] {
        let mut builder = Circuits::open_loop();
        builder.time_point_rule(rule);
        let mut circuit = builder.build().expect("build");
        circuit.transient(TransientAnalysisOptions::new(STOP, 1.0e-7), AnalysisContext::default()).expect("tran").solve().expect("solve");
        let bound = circuit.bound();
        let n = mixed_design::MixedParts::count_of(bound.digital.read(bound.names.nets[&NetKey::Wire("n".into())]));
        assert_eq!(n, 700, "{rule:?}");
    }
}

#[test]
fn capped_steps_that_add_up_to_a_due_time_end_on_it() {
    // seven thousand steps of 500 ps add up to the edge at 3.5 us but for 5e-19 s: the last one ends on the edge, and no step of
    // that size is left between them, which no Newton solve of a charge settles
    let mut b = CircuitBuilder::new("one edge");
    let gnd = b.ground();
    let (top, out) = (b.node("top"), b.node("out"));
    b.device(digital::Timer::module(), "osc", &[("half", ParamValue::Real(3.5e-6))], &[Circuits::net("clk")]);
    b.device(mixed_design::BitDigitalToAnalog::module(), "dac", &[("vref", ParamValue::Real(1.0))], &[Circuits::net("clk"), BindPort::Node(top.clone())]);
    CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &out);
    CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-9, &out, &gnd);
    b.time_point_rule(TimePointRule::Declared);
    let mut circuit = b.build().expect("build");
    let mut options = TransientAnalysisOptions::new(3.6e-6, 5.0e-10);
    options.time_step = 5.0e-10;
    options.max_time_step = 5.0e-10;
    let result = circuit.transient(options, AnalysisContext::default()).expect("tran").solve().expect("solve");
    let times: Vec<f64> = result.iter().map(|step| step.time()).collect();
    let shortest = times.windows(2).map(|pair| pair[1] - pair[0]).fold(f64::INFINITY, f64::min);
    assert!(times.len() > 7000, "{} steps", times.len());
    assert!(shortest > 1.0e-15, "a step of {shortest:e} s");
}

#[test]
fn a_cross_is_located_in_both_rules() {
    let times = |rule| {
        let run = Run::under(Circuits::crossing(), rule, 4.0e-6, 1.0e-6);
        run.seen.iter().filter(|o| o.kind == ObservationKind::Crossing && o.path == "cmp.up").map(|o| o.time).collect::<Vec<_>>()
    };
    let observable = times(TimePointRule::Observable);
    assert_eq!(observable.len(), 1);
    assert!((observable[0] - 2.0e-6).abs() < 1.0e-9, "{observable:?}");
    assert_eq!(observable, times(TimePointRule::Declared));
}

#[test]
fn a_bound_step_cap_applies_in_both_rules() {
    let cap = 1.0e-7;
    for rule in [TimePointRule::Observable, TimePointRule::Declared] {
        let mut b = CircuitBuilder::new("capped");
        let gnd = b.ground();
        let top = b.node("top");
        CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &gnd);
        b.device(mixed_design::Capped::module(), "cc", &[("cap", ParamValue::Real(cap))], &[BindPort::Node(top.clone())]);
        let run = Run::under(b, rule, 1.0e-5, 1.0e-6);
        let times: Vec<f64> = run.result.iter().map(|step| step.time()).collect();
        let widest = times.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
        assert!(widest <= cap * (1.0 + 1.0e-9), "{rule:?}: a step of {widest:e} s beat the cap");
        assert!(run.statistics().ended(StepEnd::Cap) > 0, "{rule:?}: {:?}", run.statistics());
    }
}

#[test]
fn core01_ac4_step_clamp_acts_scheduled_reaction_solver_land() {
    // §15 T7: a tick is 1 s. The controller proposes 0.25 s, under a tick: the step clamp raises it to tick 1,
    // where an instant is due, and the step is an exact landing there, so the reaction reads the solution at 1 s
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let mut a = ScriptedAnalog::new(&log);
    d.next = Some(1);
    a.proposals.push_back(0.25);
    let mut p = Protocol::new(d, a, ProtocolOptions::new(1.0));
    assert_eq!(p.transient(3.0).unwrap(), Ended::StopTime);
    assert_eq!(
        ScriptedLog::calls(&log, |c| matches!(c, Call::Attempt { .. })),
        [Call::Attempt { to: 1.0, landing: true }, Call::Attempt { to: 3.0, landing: false }]
    );
}

#[test]
fn a_step_that_ends_on_a_due_instant_is_solved_at_its_tick() {
    // §15 T7: the controller's own proposal ends on tick 2, where an instant is due: the step is exact there too
    let log = ScriptedLog::new();
    let mut d = ScriptedDiscrete::new(&log);
    let mut a = ScriptedAnalog::new(&log);
    d.next = Some(2);
    a.proposals.push_back(2.0);
    let mut p = Protocol::new(d, a, ProtocolOptions::new(1.0));
    assert_eq!(p.transient(3.0).unwrap(), Ended::StopTime);
    assert_eq!(
        ScriptedLog::calls(&log, |c| matches!(c, Call::Attempt { .. })),
        [Call::Attempt { to: 2.0, landing: true }, Call::Attempt { to: 3.0, landing: false }]
    );
}

#[test]
fn core01_ac6_stop_time_lies_between_two_ticks_round() {
    // §15 T2, at 1 fs a tick: 1 us + 1.6 fs is tick 1000000001.6, which rounds to 1000000002; + 1.4 fs rounds to
    // 1000000001; the run ends there
    for (stop, tick) in [(1.0e-6 + 1.6e-15, 1_000_000_002_u64), (1.0e-6 + 1.4e-15, 1_000_000_001)] {
        let mut b = CircuitBuilder::new("rc");
        let (gnd, top, out) = (b.ground(), b.node("top"), b.node("out"));
        CircuitBuilding::add_voltage_source(&mut b, "v1", 1.0, &top, &gnd);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &top, &out);
        CircuitBuilding::add_capacitor(&mut b, "c1", 1.0e-9, &out, &gnd);
        let mut circuit = b.build().expect("build");
        let mut solver = circuit.transient(TransientAnalysisOptions::new(stop, 1.0e-8), AnalysisContext::default()).expect("tran");
        let result = solver.solve().expect("solve");
        let last = result.last().expect("steps").time();
        assert_eq!(last.to_bits(), (tick as f64 * 1.0e-15).to_bits(), "stop {stop:e} s ends at tick {tick}, not {last:e}");
    }
}

#[test]
fn core01_ac7_e0502_reported_name_instance_statement_commit_instant() {
    // the oscillator's `half` of 1e10 s is 1e25 ticks of 1 fs: the commit its start reaction makes at tick 0 through
    // statement 0 is outside the range of the tick count
    let mut b = CircuitBuilder::new("clock");
    b.device(digital::Timer::module(), "clk", &[("half", ParamValue::Real(1.0e10))], &[Circuits::net("code")]);
    let mut circuit = b.build().expect("build");
    let run = circuit
        .transient(TransientAnalysisOptions::new(1.0e-6, 1.0e-8), AnalysisContext::default())
        .and_then(|mut solver| solver.solve());
    let text = run.err().expect("E0502").to_string();
    for part in ["E0502", "statement 0", "clk`", "at tick 0"] {
        assert!(text.contains(part), "`{part}` in {text}");
    }

    // a stop time outside the range is E0502 before the run starts
    let mut b = CircuitBuilder::new("clock");
    b.device(digital::Timer::module(), "clk", &[], &[Circuits::net("code")]);
    let mut circuit = b.build().expect("build");
    let run = circuit
        .transient(TransientAnalysisOptions::new(1.0e10, 1.0e-8), AnalysisContext::default())
        .and_then(|mut solver| solver.solve());
    let text = run.err().expect("E0502").to_string();
    assert!(text.contains("E0502") && text.contains("stop time"), "{text}");
}

#[test]
fn runs_to_exact_stops_one_after_another_run_every_instant_once() {
    // §15 T8: a clock of a quarter of T drives an RC through four runs to kT, each continuing the one before, T no whole
    // number of ticks. Every edge due by the last stop's tick runs once, on its own tick; none twice at a stop, none lost
    for frequency in [7.0e6_f64, 13.56e6, 21.0e6, 27.12e6, 433.92e6] {
        let period = 1.0 / frequency;
        let half = (period / 4.0 / 1.0e-15).round() as u64;
        let mut b = CircuitBuilder::new("clocked rc");
        let gnd = b.ground();
        let (o, c) = (b.node("o"), b.node("c"));
        b.device(digital::Timer::module(), "osc", &[("half", ParamValue::Real(period / 4.0))], &[Circuits::net("clk")]);
        b.device(mixed_design::BitDigitalToAnalog::module(), "dac", &[("vref", ParamValue::Real(1.0))], &[Circuits::net("clk"), BindPort::Node(o.clone())]);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &o, &c);
        CircuitBuilding::add_capacitor(&mut b, "c1", period / 1.0e4, &c, &gnd);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let mut solver = Solver::new(b.build().expect("build")).with_sink(Box::new(Collect(Rc::clone(&seen)))).build();
        let mut reached: Option<TransientStep> = None;
        for run in 1..=4 {
            let (start, stop) = ((run - 1) as f64 * period, run as f64 * period);
            let mut options = TransientAnalysisOptions::new(stop, period / 100.0).with_start(start);
            options.exact_stop = Some(ExactStop::Nearest);
            solver = solver.with_tran_opts(options);
            let mut transient = solver.tran().expect("tran");
            if let Some(step) = &reached {
                transient.with_initial_state(step);
            }
            let last = transient.solve().expect("solve").last().expect("steps").clone();
            assert_eq!(last.time().to_bits(), stop.to_bits(), "{frequency:e} Hz: run {run} ends at {stop:e} itself");
            reached = Some(last);
        }
        let ticks: Vec<u64> = seen
            .borrow()
            .iter()
            .filter(|o| o.path == "clk" && matches!(o.kind, ObservationKind::Change { .. }))
            .map(|o| (o.time / 1.0e-15).round() as u64)
            .filter(|tick| *tick > 0)
            .collect();
        let end = (4.0 * period / 1.0e-15).round() as u64;
        let due: Vec<u64> = (1..).map(|edge| edge * half).take_while(|tick| *tick <= end).collect();
        assert_eq!(ticks, due, "{frequency:e} Hz");
    }
}
