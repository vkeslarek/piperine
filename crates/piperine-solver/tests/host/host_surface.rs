//! The solver's host surface on a circuit of devices (ABI §4.2, §6.6, §8.5, Annex D): `Solver::with_sink` receives every observation of a
//! real mixed run in instant order and none of an undone instant; an
//! irreversible reaction and a host waiter (`Solver::on_event`) run once at
//! an accepted time; `FINISH` ends the analysis at its instant.

use piperine_device_fixtures::circuit;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::mixed_design;
use piperine_device_fixtures::solver_devices::parity_baseline::ThresholdComparator;
use piperine_device_fixtures::digital;
use std::cell::{Cell as StdCell, RefCell};
use std::rc::Rc;

use piperine_abi::layout::{HIGH, LOW};
use piperine_solver::device_authoring::{AnalogReference, BindBound, ParamValue, BindPort};
use piperine_solver::prelude::{CircuitBuilder, CircuitInstance, Solver, TransientAnalysisOptions, TransientAnalysisResult};
use piperine_solver::protocol::{NetId, SideAnalysisKind, SideObservation, ObservationKind, Sink};

/// A sink that keeps what it sees.
struct Collect(Rc<RefCell<Vec<SideObservation>>>);

impl Sink for Collect {
    fn observe(&mut self, o: &SideObservation) {
        self.0.borrow_mut().push(o.clone());
    }
}

#[test]
fn the_sink_receives_everything_in_instant_order() {
    // The comparator, flip-flop and DAC loop of `operating_point.rs` (a crossing
    // between the rounds of the operating point), a recorder fired at 2 µs and a
    // conductance writing a TRACE record at every evaluation.
    let mut b = CircuitBuilder::new("mixed");
    let gnd = b.ground();
    let a = b.node("a");
    let r = b.node("r");
    CircuitBuilding::add_voltage_source(&mut b, "vr", 0.5, &r, &gnd);
    b.device(mixed_design::BitDigitalToAnalog::module(), "dac", &[("vref", ParamValue::Real(1.0))], &[SurfaceCircuit::net("code"), BindPort::Node(a.clone())]);
    b.device(ThresholdComparator::module(), "cmp", &[("threshold", ParamValue::Real(0.5))], &[BindPort::Node(a.clone()), SurfaceCircuit::net("cmp")]);
    b.device(digital::DataFlipFlop::module(), "ff", &[], &[SurfaceCircuit::net("cmp"), SurfaceCircuit::net("code"), SurfaceCircuit::net("q")]);
    b.device(digital::Inverter::module(), "inv", &[], &[SurfaceCircuit::net("q"), SurfaceCircuit::net("code")]);
    b.device(mixed_design::ConductanceTracer::module(), "tr", &[], &[BindPort::Node(r)]);
    b.device(mixed_design::Delay::module(), "kick", &[("at", ParamValue::Real(2.0e-6))], &[SurfaceCircuit::net("go")]);
    b.device(digital::MultiRecorder::module(), "rec", &[], &[SurfaceCircuit::net("go"), SurfaceCircuit::net("log")]);
    let (mut solver, seen) = SurfaceReading::with_sink(b.build().expect("build"), 5.0e-6, 1.0e-7);
    SurfaceCircuit::tran(&mut solver);
    let seen = seen.borrow();

    let has = |f: &dyn Fn(&SideObservation) -> bool| seen.iter().any(f);
    assert!(seen.iter().all(|o| !o.path.is_empty()), "every observation names its path");
    assert!(has(&|o| matches!(o.kind, ObservationKind::Change { .. }) && o.path == "q"), "q changed");
    assert!(has(&|o| matches!(o.kind, ObservationKind::Commit { .. }) && o.path == "cmp"), "the comparator committed");
    assert!(
        has(&|o| o.kind == ObservationKind::Crossing && o.analysis == SideAnalysisKind::OperatingPoint && o.time == 0.0),
        "a crossing between the rounds of the operating point"
    );
    let recs: Vec<&SideObservation> = seen.iter().filter(|o| matches!(o.kind, ObservationKind::Record { .. })).collect();
    assert_eq!(recs.len(), 8, "the recorder's eight records");
    assert!(recs.iter().all(|o| o.analysis == SideAnalysisKind::Transient && (o.time - 2.0e-6).abs() < 1.0e-15));
    let traces: Vec<u32> = seen
        .iter()
        .filter_map(|o| match &o.kind {
            ObservationKind::Trace { iteration, bytes } => {
                assert_eq!(o.path, "tr.seen");
                assert_eq!(bytes, &vec![1]);
                Some(*iteration)
            }
            _ => None,
        })
        .collect();
    assert!(traces.iter().any(|i| *i >= 1), "a TRACE record carries its Newton iteration: {traces:?}");
    for pair in seen.windows(2) {
        assert!(pair[0].time <= pair[1].time, "instant order: {:?} before {:?}", pair[0], pair[1]);
    }
}

#[test]
fn records_of_an_undone_instant_do_not_reach_the_sink() {
    // The recorder fires at 0.2 ms, inside the first attempt (to 1 ms), which the
    // truncation test rejects: that instant is undone and replayed.
    let mut b = CircuitBuilder::new("undone");
    SurfaceCircuit::sine_rc(&mut b);
    b.device(mixed_design::Delay::module(), "kick", &[("at", ParamValue::Real(2.0e-4))], &[SurfaceCircuit::net("go")]);
    b.device(digital::MultiRecorder::module(), "rec", &[], &[SurfaceCircuit::net("go"), SurfaceCircuit::net("log")]);
    let (mut solver, seen) = SurfaceReading::with_sink(b.build().expect("build"), 1.0e-3, 1.0e-3);
    let result = SurfaceCircuit::tran(&mut solver);
    assert!(result.stats.steps_rejected >= 1);
    assert_eq!(mixed_design::ReactionCounts::of("recorder"), 2, "run ahead in the rejected attempt, then again after the restore");
    let expected: Vec<Vec<u8>> = (1..=8u8).map(|i| vec![i]).collect();
    assert_eq!(SurfaceReading::records(&seen.borrow()), expected, "each record reaches the sink once");
}

#[test]
fn an_irreversible_reaction_runs_once_at_an_accepted_time() {
    // The stub fires at 0.2 ms. The first attempt that reaches it is shortened to
    // land there, and its Newton solve fails (the conductance faults at 0.117 ms,
    // inside that attempt): the stub must not run until the landing is accepted.
    mixed_design::FlakyConductance::arm((1.1e-4, 1.2e-4));
    let at = 2.0e-4;
    let mut b = CircuitBuilder::new("irreversible");
    SurfaceCircuit::sine_rc(&mut b);
    b.device(mixed_design::Delay::module(), "kick", &[("at", ParamValue::Real(at))], &[SurfaceCircuit::net("go")]);
    b.device(digital::Stub::module(), "emu", &[], &[SurfaceCircuit::net("go"), SurfaceCircuit::net("out")]);
    let (mut solver, _) = SurfaceReading::with_sink(b.build().expect("build"), 1.0e-3, 1.0e-3);
    let result = SurfaceCircuit::tran(&mut solver);
    assert!(mixed_design::FlakyConductance::has_faulted(), "the Newton failure happened");
    assert!(result.stats.steps_rejected >= 1);
    assert_eq!(mixed_design::ReactionCounts::of("stub"), 1, "the irreversible reaction ran once");
    assert!(result.iter().any(|s| (s.time() - at).abs() < 1.0e-15), "its instant is an accepted time");
    assert_eq!(SurfaceReading::bytes_of(solver.circuit().bound(), "out"), HIGH.to_vec());
}

#[test]
fn finish_ends_the_analysis_at_an_accepted_time() {
    let at = 3.0e-4;
    let mut b = CircuitBuilder::new("finish");
    SurfaceCircuit::sine_rc(&mut b);
    b.device(mixed_design::Delay::module(), "kick", &[("at", ParamValue::Real(at))], &[SurfaceCircuit::net("go")]);
    b.device(mixed_design::Finisher::module(), "end", &[], &[SurfaceCircuit::net("go")]);
    let (mut solver, _) = SurfaceReading::with_sink(b.build().expect("build"), 1.0e-3, 1.0e-5);
    let result = SurfaceCircuit::tran(&mut solver);
    let last = result.last().unwrap().time();
    assert!((last - at).abs() < 1.0e-15, "the last recorded time is the FINISH instant: {last}");
    assert!(mixed_design::ReactionCounts::of("finisher") >= 1);
}

#[test]
fn a_host_waiter_is_called_once_and_its_write_is_due_next_microstep() {
    let at = 2.5e-4;
    let mut b = CircuitBuilder::new("waiter");
    SurfaceCircuit::sine_rc(&mut b);
    b.device(mixed_design::Delay::module(), "kick", &[("at", ParamValue::Real(at))], &[SurfaceCircuit::net("go")]);
    b.device(digital::Inverter::module(), "inv", &[], &[SurfaceCircuit::net("h"), SurfaceCircuit::net("hy")]);
    let circuit = b.build().expect("build");
    let h = circuit.bound().names.nets["net:h"].0;
    let (mut solver, seen) = SurfaceReading::with_sink(circuit, 1.0e-3, 1.0e-5);
    let calls = Rc::new(StdCell::new(0u32));
    let times = Rc::new(RefCell::new(Vec::new()));
    let (c, t) = (Rc::clone(&calls), Rc::clone(&times));
    solver.on_event(
        "go",
        Box::new(move |cx| {
            c.set(c.get() + 1);
            t.borrow_mut().push(cx.time());
            cx.set(NetId(h), 0, &HIGH).expect("the host write");
        }),
    );
    let result = SurfaceCircuit::tran(&mut solver);

    assert_eq!(calls.get(), 1, "called once");
    assert!((times.borrow()[0] - at).abs() < 1.0e-15, "at its instant");
    assert!(result.iter().any(|s| (s.time() - at).abs() < 1.0e-15), "an accepted time");
    let bound = solver.circuit().bound();
    assert_eq!(SurfaceReading::bytes_of(bound, "h"), HIGH.to_vec());
    assert_eq!(SurfaceReading::bytes_of(bound, "hy"), LOW.to_vec(), "the write ran its readers");
    let h_changes: Vec<f64> = seen
        .borrow()
        .iter()
        .filter(|o| o.path == "h" && matches!(o.kind, ObservationKind::Change { .. }))
        .map(|o| o.time)
        .collect();
    assert_eq!(h_changes.len(), 1);
    assert!((h_changes[0] - at).abs() < 1.0e-15, "applied within the instant");
}

/// The circuits the host surface tests run: a net, a sine-driven RC and its transient.
struct SurfaceCircuit;

impl SurfaceCircuit {
    /// The net helper `net`.
    fn net(name: &str) -> BindPort {
        BindPort::Net(name.to_string())
    }

    /// A 1 V, 1 kHz sine through 1 kΩ into 1 µF beside a 1 mS conductance that
    /// faults once when armed: its first step (a whole period) is rejected by the
    /// truncation test.
    fn sine_rc(b: &mut CircuitBuilder) -> AnalogReference {
        let gnd = b.ground();
        let top = b.node("top");
        let out = b.node("out");
        b.device(circuit::SineSource::module(), "v1", &[("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(1.0e3))], &[
            BindPort::Node(top.clone()),
            BindPort::Node(gnd.clone()),
        ]);
        CircuitBuilding::add_resistor(b, "r1", 1.0e3, &top, &out);
        CircuitBuilding::add_capacitor(b, "c1", 1.0e-6, &out, &gnd);
        b.device(mixed_design::FlakyConductance::module(), "g1", &[], &[BindPort::Node(out.clone()), BindPort::Node(gnd)]);
        out
    }

    /// The tran helper `tran`.
    fn tran(solver: &mut Solver) -> TransientAnalysisResult {
        solver.tran().expect("tran").solve().expect("solve")
    }
}

/// What the host surface tests read back: bytes, a sink and the records.
struct SurfaceReading;

impl SurfaceReading {
    /// The bytes of helper `bytes_of`.
    fn bytes_of(bound: &BindBound, name: &str) -> Vec<u8> {
        bound.digital.read(bound.names.nets[&format!("net:{name}")]).to_vec()
    }

    /// A solver over `circuit` whose sink collects into the returned list.
    fn with_sink(circuit: CircuitInstance, stop: f64, dt: f64) -> (Solver<'static>, Rc<RefCell<Vec<SideObservation>>>) {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let solver = Solver::new(circuit)
            .with_tran_opts(TransientAnalysisOptions::new(stop, dt))
            .with_sink(Box::new(Collect(Rc::clone(&seen))))
            .build();
        (solver, seen)
    }

    /// The records helper `records`.
    fn records(seen: &[SideObservation]) -> Vec<Vec<u8>> {
        seen.iter()
            .filter_map(|o| match &o.kind {
                ObservationKind::Record { bytes, .. } => Some(bytes.clone()),
                _ => None,
            })
            .collect()
    }
}
