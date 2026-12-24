//! A node a host names forceable has a row of its own, and is held at a voltage and released (feature `host-iii`).

use std::cell::RefCell;
use std::rc::Rc;

use num_complex::Complex64;

use piperine_analog_solver::device::ForceRow;
use piperine_analog_solver::error::RunCode;
use piperine_device_fixtures::circuit::{AcCurrentSource, SineSource};
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::truncation::StepSource;
use piperine_solver::device_authoring::{BindPort, Hold, ParamValue};
use piperine_solver::prelude::{
    AcSweepAnalysisOptions, ActAt, AnalogError, AnalogVariable, AnalysisContext, BranchIdentifier, CircuitBuilder, CircuitInstance, HostHands,
    LiveAction, LiveOptions, LiveTransient, NodeIdentifier, Policy, PssAnalysisOptions, SideObservation, Sink, StepObserver, StepView,
    TransientAnalysisOptions, TransientAnalysisResult, TransientStep, Until,
};
use piperine_solver::protocol::ObservationKind;

/// The resistance of the low pass of this file, ohms.
const RESISTANCE: f64 = 1.0e3;
/// Its capacitance, farads.
const CAPACITANCE: f64 = 1.0e-6;
/// Its time constant, seconds.
const TIME_CONSTANT: f64 = RESISTANCE * CAPACITANCE;
/// The branch of the row of the node `out`.
const ROW: &str = "force(out)";
/// The stop of the runs that hold the low pass, seconds.
const STOP: f64 = 4.0e-3;

/// A sink that keeps what it reads.
struct Tape(Rc<RefCell<Vec<SideObservation>>>);

impl Sink for Tape {
    fn observe(&mut self, o: &SideObservation) {
        self.0.borrow_mut().push(o.clone());
    }
}

/// An observer that reads no step.
struct NoObserver;

impl StepObserver for NoObserver {
    fn step(&mut self, _: &StepView<'_>) {}
}

/// A live run over a circuit whose node `out` is forceable, and what its sink read.
struct HeldRun {
    /// The run.
    live: LiveTransient,
    /// The observations, in order.
    observed: Rc<RefCell<Vec<SideObservation>>>,
}

impl HeldRun {
    /// A run of `circuit` to `STOP` that has not begun, with steps of at most a hundredth of the time constant.
    fn new(circuit: CircuitInstance) -> HeldRun {
        let options = TransientAnalysisOptions::new(STOP, 1.0e-6).with_max_time_step(TIME_CONSTANT / 100.0);
        let live = LiveTransient::new(circuit, LiveOptions { options, context: AnalysisContext::default(), policy: Policy::default() }).expect("the options are taken");
        HeldRun { live, observed: Rc::default() }
    }

    /// Holds `out` at `value` volts from `at`.
    fn hold(&mut self, value: f64, at: ActAt) {
        self.live.act(&LiveAction::ForceNode { node: "out".to_string(), value }, at).expect("a forceable node is held");
    }

    /// Lets `out` go at `at`.
    fn release(&mut self, at: ActAt) {
        self.live.act(&LiveAction::ReleaseNode { node: "out".to_string() }, at).expect("a held node is let go");
    }

    /// Runs to `stop`, or to the end.
    fn advance(&mut self, stop: Option<f64>) {
        let hands = HostHands { sink: Box::new(Tape(Rc::clone(&self.observed))), observer: Box::new(NoObserver) };
        self.live.advance(&Until { waits: Vec::new(), stop }, hands).expect("the run goes on");
    }

    /// The kept steps of the run, ended.
    fn finish(self) -> TransientAnalysisResult {
        self.live.finish().expect("the run ends")
    }

    /// The low pass with `out` held at 0 V from before the run to 1 ms, let go to 2 ms, held at 0 V to 3 ms and let go
    /// to the stop. Each action is given after the one before took effect.
    fn low_pass() -> (TransientAnalysisResult, NodeIdentifier) {
        let (circuit, out) = NodeForce::low_pass();
        let mut run = HeldRun::new(circuit);
        run.hold(0.0, ActAt::Now);
        run.release(ActAt::Time(1.0e-3));
        run.advance(Some(1.5e-3));
        run.hold(0.0, ActAt::Time(2.0e-3));
        run.advance(Some(2.5e-3));
        run.release(ActAt::Time(3.0e-3));
        run.advance(None);
        (run.finish(), out)
    }
}

/// The circuits of this file and what is read of them.
struct NodeForce;

impl NodeForce {
    /// Every unknown of `circuit`, in the order of its index.
    fn unknowns(circuit: &CircuitInstance) -> Vec<AnalogVariable> {
        let mut unknowns: Vec<(usize, AnalogVariable)> =
            circuit.netlist().all_references().into_iter().filter_map(|reference| Some((reference.index()?, reference.variable().as_ref().clone()))).collect();
        unknowns.sort_by_key(|(index, _)| *index);
        unknowns.into_iter().map(|(_, variable)| variable).collect()
    }

    /// The names of the discrete nets of `circuit`, in the order of their ids.
    fn discrete_nets(circuit: &CircuitInstance) -> Vec<String> {
        circuit.bound().digital.plan().nets.iter().map(|net| net.name.clone()).collect()
    }

    /// The labels of the signals `circuit` lists, sorted.
    fn signals(circuit: &CircuitInstance) -> Vec<String> {
        let mut labels: Vec<String> = circuit.nets().iter().map(ToString::to_string).collect();
        labels.sort();
        labels
    }

    /// A source of 1 V at `in`, a resistor to the forceable node `out` and a capacitor from there to ground.
    fn low_pass() -> (CircuitInstance, NodeIdentifier) {
        let mut builder = CircuitBuilder::new("low pass");
        let (ground, input, out) = (builder.ground(), builder.node("in"), builder.node("out"));
        CircuitBuilding::add_voltage_source(&mut builder, "v1", 1.0, &input, &ground);
        CircuitBuilding::add_resistor(&mut builder, "r1", RESISTANCE, &input, &out);
        CircuitBuilding::add_capacitor(&mut builder, "c1", CAPACITANCE, &out, &ground);
        NodeForce::forceable(builder, "out")
    }

    /// The circuit of `builder` with its node `node` forceable, and the node.
    fn forceable(mut builder: CircuitBuilder, node: &str) -> (CircuitInstance, NodeIdentifier) {
        let identifier = CircuitBuilding::node_id(&builder.node(node));
        let mut circuit = builder.build().expect("build");
        circuit.forceable(node).expect("a node of the circuit");
        (circuit, identifier)
    }

    /// Writes to the analog side's slot of the one forceable node of `circuit` that it is held at `voltage`, as the
    /// delivery of a commit to its net does.
    fn hold_slot(circuit: &mut CircuitInstance, voltage: f64) {
        let bound = circuit.bound_mut();
        let slot = bound.names.slots[&bound.names.forces[0].net];
        let mut bytes = [0u8; ForceRow::SLOT_SIZE];
        bytes[..8].copy_from_slice(&voltage.to_le_bytes());
        bytes[8] = 1;
        bound.analog.set_discrete(slot, &bytes);
    }

    /// What the low pass has at `out` a time `since` after it is let go from 0 V.
    fn charge(since: f64) -> f64 {
        1.0 - (-since / TIME_CONSTANT).exp()
    }

    /// Asserts that `value` is `expected`, in the class of the transient tests of this crate: 1 nV or 1 nA, and one
    /// thousandth.
    fn assert_close(value: f64, expected: f64, what: &str) {
        assert!((value - expected).abs() <= 1.0e-9 + 1.0e-3 * expected.abs(), "{what}: {value:e}, not {expected:e}");
    }

    /// The current of the row of `out` in `step`: from the node to ground, through the source that holds it.
    fn row_current(step: &TransientStep) -> f64 {
        step.get_branch(ROW).expect("the row has an unknown")
    }

    /// The small signal of `circuit` at 1 kHz: the voltage of `out` and the current of its row.
    fn small_signal(circuit: &mut CircuitInstance, out: &NodeIdentifier) -> (Complex64, Complex64) {
        let sweep = AcSweepAnalysisOptions { start_frequency: 1.0e3, stop_frequency: 1.0e3, steps: 1, logarithmic: false };
        let result = circuit.ac(AnalysisContext::default()).expect("ac").solve_sweep(sweep).expect("the sweep solves");
        let step = result.get(0).expect("one frequency");
        (*step.get_node(out).expect("a node of the circuit"), *step.get_branch(ROW).expect("the row has an unknown"))
    }
}

/// The row of a forceable node is one unknown and its net is one net, each the last: none of the others moves, and the
/// list of the circuit's signals does not have it. Naming the node again adds nothing.
#[test]
fn a_forceable_node_appends_one_unknown() {
    let (mut circuit, _) = CircuitBuilding::divider_fixture("RcTop");
    let (unknowns, nets, signals) = (NodeForce::unknowns(&circuit), NodeForce::discrete_nets(&circuit), NodeForce::signals(&circuit));

    for _ in 0..2 {
        circuit.forceable("mid").expect("a node of the circuit");
        let with_row = NodeForce::unknowns(&circuit);
        assert_eq!(with_row[..unknowns.len()], unknowns[..], "no unknown moves");
        assert_eq!(with_row[unknowns.len()..], [AnalogVariable::Branch(BranchIdentifier::from("force(mid)"))]);
        let with_net = NodeForce::discrete_nets(&circuit);
        assert_eq!(with_net[..nets.len()], nets[..], "no net moves");
        assert_eq!(with_net[nets.len()..], ["$force:mid"]);
        assert_eq!(NodeForce::signals(&circuit), signals, "the row is no signal of the circuit");
    }
}

/// A circuit with no forceable node has no row and no net of one, and a refused name leaves it so: `gnd`, and a name that
/// is no node.
#[test]
fn no_forceable_node_leaves_the_netlist() {
    let (mut circuit, _) = CircuitBuilding::divider_fixture("RcTop");
    let (unknowns, nets) = (NodeForce::unknowns(&circuit), NodeForce::discrete_nets(&circuit));
    assert!(!unknowns.iter().any(|unknown| matches!(unknown, AnalogVariable::Branch(branch) if branch.component.starts_with("force("))));
    assert!(!nets.iter().any(|net| net.starts_with("$force:")));

    for (name, fragment) in [("gnd", "reference node"), ("nowhere", "no node has that name")] {
        let refusal = circuit.forceable(name).expect_err("refused").to_string();
        assert!(refusal.contains(&format!("`{name}`")) && refusal.contains(fragment), "{refusal}");
        assert_eq!(NodeForce::unknowns(&circuit), unknowns);
        assert_eq!(NodeForce::discrete_nets(&circuit), nets);
    }
}

/// A node held at 0 V is at 0 V, and the low pass it is in charges from there when it is let go:
/// `v = 1 - exp(-(t - release) / 1 ms)`.
#[test]
fn a_forced_node_holds_its_voltage() {
    let (result, out) = HeldRun::low_pass();
    for step in result.iter() {
        let (time, voltage) = (step.time(), step.get_node(&out).expect("a node of the circuit"));
        let expected = match time {
            t if t <= 1.0e-3 => 0.0,
            t if t < 2.0e-3 => NodeForce::charge(t - 1.0e-3),
            t if t > 2.0e-3 && t <= 3.0e-3 => 0.0,
            t if t > 3.0e-3 => NodeForce::charge(t - 3.0e-3),
            // the instant the node is held again has a value on each side of the jump
            _ => continue,
        };
        NodeForce::assert_close(voltage, expected, &format!("v(out) at {time:e} s"));
    }
    assert_eq!(result.final_step().expect("a step").time(), STOP);
}

/// A node with an initial value that the host holds from before the run is at the voltage of the force through the
/// operating point, not at its initial value, and the two do not close a loop of sources.
#[test]
fn a_force_from_the_start_wins_over_an_initial_value() {
    let (mut circuit, out) = NodeForce::low_pass();
    let bound = circuit.bound_mut();
    let node = bound.names.forces[0].node.node.clone();
    bound.holds.push(Hold { reference: node, value: 0.5 });
    let mut run = HeldRun::new(circuit);
    run.hold(0.25, ActAt::Now);
    run.advance(None);
    for step in run.finish().iter() {
        NodeForce::assert_close(step.get_node(&out).expect("a node of the circuit"), 0.25, &format!("v(out) at {:e} s", step.time()));
    }
}

/// The source that holds `out` at 0 V takes the whole current of the resistor, `1 V / 1 kohm`, from the node to ground,
/// once the charge of the capacitor is gone; a node let go gives it none, not a rounding of one.
#[test]
fn a_released_node_carries_no_current() {
    let (result, _) = HeldRun::low_pass();
    let (mut held, mut released) = (0, 0);
    for step in result.iter() {
        let (time, current) = (step.time(), NodeForce::row_current(step));
        if time < 1.0e-3 || (time > 2.1e-3 && time < 3.0e-3) {
            NodeForce::assert_close(current, 1.0 / RESISTANCE, &format!("the current at {time:e} s"));
            held += 1;
        } else if (time > 1.0e-3 && time < 2.0e-3) || time > 3.0e-3 {
            assert_eq!(current, 0.0, "the current at {time:e} s");
            released += 1;
        }
    }
    assert!(held > 0 && released > 0, "{held} steps held, {released} released");
}

/// A node held across an ideal source is two potential sources on one node: `E0503` names the source and the row, by the
/// node's name.
#[test]
fn a_force_across_a_source_is_singular_and_names_the_node() {
    let (mut circuit, _) = CircuitBuilding::divider_fixture("Top");
    circuit.forceable("top").expect("a node of the circuit");
    NodeForce::hold_slot(&mut circuit, 5.0);

    let error = circuit.dc(AnalysisContext::default()).expect("dc").solve().map(|_| ()).expect_err("two sources on one node");
    assert_eq!(error.code(), Some(RunCode::E0503), "{error}");
    let AnalogError::Run(run) = &error else { panic!("a run error, got {error}") };
    assert_eq!(run.names, ["flow of v1 (f)", "force(top)"], "{error}");
}

/// A source that jumps with no announcement rejects the step that spans the jump, whose end is the instant of a force
/// 0.5 us later. The force of that attempt is taken back: no step before its time reads it, and the sink reads it once,
/// on the node's name.
#[test]
fn a_force_in_a_rejected_step_is_taken_back() {
    // the force is at tick 500500000000, whose time is one unit in the last place after the literal 5.005e-4
    let (jump, force, level) = (5.0e-4, 500_500_000_000_i64 as f64 * 1.0e-15, 0.25);
    let mut builder = CircuitBuilder::new("jump");
    let (ground, input, out) = (builder.ground(), builder.node("in"), builder.node("out"));
    let ports = [BindPort::Node(input.clone()), BindPort::Node(ground.clone())];
    builder.device(StepSource::module(), "v1", &[("at", ParamValue::Real(jump)), ("width", ParamValue::Real(0.0))], &ports);
    CircuitBuilding::add_resistor(&mut builder, "r1", RESISTANCE, &input, &out);
    CircuitBuilding::add_capacitor(&mut builder, "c1", CAPACITANCE, &out, &ground);
    let (circuit, out) = NodeForce::forceable(builder, "out");

    let mut run = HeldRun::new(circuit);
    run.hold(level, ActAt::Time(force));
    run.advance(None);
    let observed = Rc::clone(&run.observed);
    let result = run.finish();

    assert!(result.stats.steps_rejected > 0, "the jump rejects a step");
    for step in result.iter() {
        let (time, voltage) = (step.time(), step.get_node(&out).expect("a node of the circuit"));
        if time < force {
            // the node charges for 0.5 us at most
            assert!(voltage.abs() <= NodeForce::charge(force - jump) * 1.001 + 1.0e-9, "v(out) at {time:e} s is {voltage:e}");
        } else if time > force {
            NodeForce::assert_close(voltage, level, &format!("v(out) at {time:e} s"));
        }
    }
    let observed = observed.borrow();
    let forces: Vec<(&str, &ObservationKind)> = observed.iter().map(|o| (o.path.as_str(), &o.kind)).collect();
    assert_eq!(forces, [("out", &ObservationKind::Force { bytes: level.to_le_bytes().to_vec() })]);
}

/// Each force and each release of a node is observed once, in the order the host gave them (AC 5): a force to the voltage
/// the node already has, two forces of one instant, of which the last holds, and a force let go at its own instant.
#[test]
fn each_action_on_a_node_has_a_record() {
    let (circuit, out) = NodeForce::low_pass();
    let mut run = HeldRun::new(circuit);
    run.hold(1.0, ActAt::Now);
    run.hold(1.0, ActAt::Time(1.0e-3));
    run.hold(1.0, ActAt::Time(2.0e-3));
    run.hold(2.0, ActAt::Time(2.0e-3));
    run.advance(Some(2.5e-3));
    run.release(ActAt::Time(3.0e-3));
    run.hold(0.5, ActAt::Time(3.5e-3));
    run.release(ActAt::Time(3.5e-3));
    run.advance(None);

    let forced = |microseconds: i64, volts: f64| (microseconds, ObservationKind::Force { bytes: volts.to_le_bytes().to_vec() });
    let released = |microseconds: i64| (microseconds, ObservationKind::Release);
    let observed: Vec<(i64, ObservationKind)> = run.observed.borrow().iter().map(|o| ((o.time * 1.0e6).round() as i64, o.kind.clone())).collect();
    let expected = [forced(0, 1.0), forced(1000, 1.0), forced(2000, 1.0), forced(2000, 2.0), released(3000), forced(3500, 0.5), released(3500)];
    assert_eq!(observed, expected);
    assert!(run.observed.borrow().iter().all(|o| o.path == "out"), "each is the node's");
    for step in run.finish().iter().filter(|step| step.time() > 2.0e-3 && step.time() <= 3.0e-3) {
        NodeForce::assert_close(step.get_node(&out).expect("a node of the circuit"), 2.0, "the last force of the instant holds");
    }
}

/// A release is judged against the forces given for before it: one of a node that none holds by then is refused by the
/// node's name (AC 6), and the run goes on as if it had not been asked.
#[test]
fn a_release_of_a_node_not_held_is_refused() {
    let (circuit, out) = NodeForce::low_pass();
    let mut run = HeldRun::new(circuit);
    run.advance(Some(1.0e-3));
    let refuse = |run: &mut HeldRun, at: ActAt| {
        let refused = run.live.act(&LiveAction::ReleaseNode { node: "out".to_string() }, at).expect_err("nothing holds the node").to_string();
        assert!(refused.contains("node `out`") && refused.contains("not forced"), "{refused}");
    };
    refuse(&mut run, ActAt::Now);
    run.hold(0.0, ActAt::Time(2.0e-3));
    refuse(&mut run, ActAt::Time(1.5e-3));
    run.release(ActAt::Time(3.0e-3));
    refuse(&mut run, ActAt::Time(3.5e-3));
    run.advance(None);
    assert_eq!(run.observed.borrow().iter().map(|o| &o.kind).collect::<Vec<_>>(), [&ObservationKind::Force { bytes: vec![0; 8] }, &ObservationKind::Release]);
    let last = run.finish().final_step().expect("a step").get_node(&out).expect("a node of the circuit");
    NodeForce::assert_close(last, NodeForce::charge(STOP - 3.0e-3), "v(out) at the stop");
}

/// A row that holds nothing changes no value of a transient: the low pass gives the voltage it gives without the row, and
/// takes as many steps.
#[test]
fn a_node_that_is_not_held_changes_no_result() {
    let (mut plain, nodes) = CircuitBuilding::divider_fixture("RcTop");
    let (mut with_row, _) = CircuitBuilding::divider_fixture("RcTop");
    with_row.forceable("mid").expect("a node of the circuit");
    let run = |circuit: &mut CircuitInstance| {
        let options = TransientAnalysisOptions::new(1.0e-5, 1.0e-8);
        circuit.transient(options, AnalysisContext::default()).expect("tran").solve().expect("the run")
    };
    let (plain, with_row) = (run(&mut plain), run(&mut with_row));
    assert_eq!(plain.len(), with_row.len(), "the steps");
    for (step, other) in plain.iter().zip(with_row.iter()) {
        let voltage = |step: &TransientStep| step.get_node(&nodes.id("mid")).expect("a node of the circuit");
        NodeForce::assert_close(other.time(), step.time(), "the time of a step");
        NodeForce::assert_close(voltage(other), voltage(step), "v(mid)");
        assert_eq!(other.get_branch("force(mid)"), Some(0.0));
    }
}

/// A small-signal current of 1 A into the middle of a divider of two 1 kohm gives 500 V there; with the node held it
/// gives none, and the whole current goes through the source that holds it.
#[test]
fn a_held_node_has_no_small_signal() {
    let mut builder = CircuitBuilder::new("divider");
    let (ground, input, out) = (builder.ground(), builder.node("in"), builder.node("out"));
    CircuitBuilding::add_voltage_source(&mut builder, "v1", 10.0, &input, &ground);
    CircuitBuilding::add_resistor(&mut builder, "r1", RESISTANCE, &input, &out);
    CircuitBuilding::add_resistor(&mut builder, "r2", RESISTANCE, &out, &ground);
    builder.device(AcCurrentSource::module(), "i1", &[("i", ParamValue::Real(1.0))], &[BindPort::Node(out)]);
    let (mut circuit, out) = NodeForce::forceable(builder, "out");

    let (voltage, current) = NodeForce::small_signal(&mut circuit, &out);
    NodeForce::assert_close(voltage.re, RESISTANCE / 2.0, "v(out) of a node that is not held");
    assert_eq!(current, Complex64::new(0.0, 0.0));

    NodeForce::hold_slot(&mut circuit, 2.5);
    let (voltage, current) = NodeForce::small_signal(&mut circuit, &out);
    NodeForce::assert_close(voltage.norm(), 0.0, "v(out) of a held node");
    NodeForce::assert_close(current.re, 1.0, "the current of the row");
}

/// The shooting of a periodic steady state does not see the row: it takes as many iterations with it as without.
#[test]
fn a_row_adds_no_shot_to_a_periodic_steady_state() {
    let iterations = |forceable: bool| {
        let mut builder = CircuitBuilder::new("sine low pass");
        let (ground, input, out) = (builder.ground(), builder.node("in"), builder.node("out"));
        let ports = [BindPort::Node(input.clone()), BindPort::Node(ground.clone())];
        builder.device(SineSource::module(), "v1", &[("amp", ParamValue::Real(5.0)), ("freq", ParamValue::Real(1.0e3))], &ports);
        CircuitBuilding::add_resistor(&mut builder, "r1", RESISTANCE, &input, &out);
        CircuitBuilding::add_capacitor(&mut builder, "c1", CAPACITANCE, &out, &ground);
        let mut circuit = builder.build().expect("build");
        if forceable {
            circuit.forceable("out").expect("a node of the circuit");
        }
        circuit.pss(PssAnalysisOptions::new(1.0e-3), AnalysisContext::default()).expect("pss").solve().expect("orbit").stats.shoot_iterations
    };
    assert_eq!(iterations(true), iterations(false));
}
