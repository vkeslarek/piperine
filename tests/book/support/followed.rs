//! `FollowedThrough`: the resistor and the flip-flop of the chapter "The device ABI" run through the phases the chapter
//! follows them through, each phase a method that asserts the values the chapter states about it. The test
//! `one_device_is_followed_through_every_phase` calls them in the order of the chapter.

use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::function_kind::FunctionKind;
use piperine_abi::raw::{MAJOR, MINOR, RawDeviceType, RawLibrary, SYMBOL};
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::specification::{LinkageKind, ShapeTables};
use piperine_abi::shape::view::ShapeView;
use num_complex::Complex;
use piperine_abi::shape::specification::SmallSignalSourceKind;
use piperine_device_fixtures::circuit::{AcCurrentSource, Capacitor, OptionalResistor, SineSource, VoltageSource};
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::digital::Timer;
use piperine_device_fixtures::mixed_design::BitDigitalToAnalog;
use piperine_device_fixtures::scheduled::ScheduledRun;
use piperine_device_fixtures::solver_devices::host_set::{CheckedResistor, Collapsible};
use piperine_solver::prelude::NetKey;
use piperine_solver::prelude::{AcSweepAnalysisOptions, AnalogReference, TransientAnalysisOptions};
use piperine_solver::prelude::{AnalysisContext, BindPort, CircuitBuilder, CircuitInstance, ParamValue};
use piperine_solver::protocol::SideLandingCause;

use crate::listings::flip_flop_by_hand::FlipFlop;
use crate::listings::resistor_by_hand::Resistor;
use crate::listings::diode::{Diode, DiodeCircuit};
use crate::support::sampler::Sampler;
use crate::support::spies::{CallLog, EdgeCall, EdgeLog, EvaluateCall, SpiedFlipFlop, SpiedResistor};

/// The devices of the chapter, followed through load, create and bind, and a DC solve.
pub struct FollowedThrough;

impl FollowedThrough {
    /// The device types of the library the chapter's loader opens.
    fn device_types() -> &'static [RawDeviceType; 2] {
        static TYPES: OnceLock<[RawDeviceType; 2]> = OnceLock::new();
        TYPES.get_or_init(|| [*Resistor::device_type(), *FlipFlop::device_type()])
    }

    /// The tables of the default shape of a device type.
    fn default_tables(device_type: &'static RawDeviceType) -> ShapeTables<'static> {
        ShapeView::of(device_type.default_shape()).unwrap_or_else(|error| panic!("{error}")).tables().clone()
    }

    /// Load: the library says its name, its version and its device types, and a host reads the parameters of a
    /// default shape from its discrete pins.
    pub fn assert_load() {
        let library = RawLibrary::of("the devices of the chapter", "book", Self::device_types());
        assert_eq!((MAJOR, library.minor, SYMBOL), (1, MINOR, "piperine_abi_1"), "the major is the one in the symbol's name");
        assert_eq!(library.size as usize, size_of::<RawLibrary>(), "the library says how large it was built");
        let names: Vec<&str> = library.device_types.iter().map(|device_type| device_type.name().as_str()).collect();
        assert_eq!(names, ["Resistor", "FlipFlop"], "the device types the library offers");

        let tables = Self::default_tables(Resistor::device_type());
        let parameters: Vec<_> = tables.discrete_pins.iter().filter(|pin| pin.linkage.kind() == LinkageKind::Parameter).collect();
        assert_eq!(parameters.len(), 1, "the resistor takes one parameter");
        assert_eq!(parameters[0].name, "r");
        assert!(parameters[0].layout.equals(&piperine_abi::layout::F64), "of layout F64");
        assert_eq!(parameters[0].initial_value, Some(&1000.0_f64.to_le_bytes()[..]), "with the initial value 1000");
    }

    /// Create and bind, in the library: two instances of the resistor get the same shape, and a function is analog or
    /// digital by what it writes.
    pub fn assert_create() {
        let (first, second) = (Self::created(1000.0), Self::created(2000.0));
        assert_eq!(first.shape().functions.len(), 1);
        let (first_tables, second_tables) = (ShapeView::of(first.shape()).unwrap_or_else(|error| panic!("{error}")), ShapeView::of(second.shape()).unwrap_or_else(|error| panic!("{error}")));
        assert_eq!(first_tables.tables(), second_tables.tables(), "both instances get the same shape: a resistance changes a value, not a structure");
        assert_eq!(first_tables.function_kind(FunctionIndex::at(0)), Some(FunctionKind::Analog), "`current` writes a term, so it is analog");
        let flip_flop = Self::default_tables(FlipFlop::device_type());
        assert_eq!(flip_flop.functions[0].name, "rising_edge");
        let created = DeviceHandle::create(FlipFlop::device_type(), &[]).unwrap_or_else(|error| panic!("{error}"));
        let view = ShapeView::of(created.shape()).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(view.function_kind(FunctionIndex::at(0)), Some(FunctionKind::Digital), "`rising_edge` writes an event pin, so it is digital");
    }

    /// An instance of the resistor created with `resistance` ohms.
    fn created(resistance: f64) -> DeviceHandle {
        DeviceHandle::create(Resistor::device_type(), &[(0, &resistance.to_le_bytes())]).unwrap_or_else(|error| panic!("{error}"))
    }

    /// The divider of the chapter: a source of 3 V, a first resistor of 1 kOhm from the source to `middle` and a
    /// second of 2 kOhm from `middle` to ground, built with the spied resistor.
    pub fn divider() -> CircuitInstance {
        let mut builder = CircuitBuilder::new("divider");
        let ground = builder.ground();
        let top = builder.node("top");
        let middle = builder.node("middle");
        builder.device(VoltageSource::module(), "source", &[("dc", ParamValue::Real(3.0))], &[BindPort::Node(top.clone()), BindPort::Node(ground.clone())]);
        builder.device(SpiedResistor::device_type(), "upper", &[("r", ParamValue::Real(1000.0))], &[BindPort::Node(top), BindPort::Node(middle.clone())]);
        builder.device(SpiedResistor::device_type(), "lower", &[("r", ParamValue::Real(2000.0))], &[BindPort::Node(middle), BindPort::Node(ground)]);
        builder.build().unwrap_or_else(|error| panic!("the divider does not bind: {error}"))
    }

    /// Bind: each pin joins the net its linkage names, and a parameter's net holds the value it was given.
    pub fn assert_bind(circuit: &CircuitInstance) {
        let bound = circuit.bound();
        let place = |path: &str| bound.names.instances.iter().position(|instance| instance == path).unwrap_or_else(|| panic!("no instance `{path}`"));
        let (upper, lower) = (&bound.names.pins[place("upper")], &bound.names.pins[place("lower")]);
        assert_eq!(upper.continuous[1], lower.continuous[0], "the second port of the first resistor and the first port of the second are on `middle`");
        assert_ne!(upper.continuous[0], upper.continuous[1], "the two ports of the first resistor are on two nodes");
        let source = &bound.names.pins[place("source")];
        assert_eq!(upper.continuous[0], source.continuous[0], "the first port of the first resistor is on the source's node");
        let resistance = |path: &str| f64::from_le_bytes(bound.digital.read(bound.names.params[&(path.to_string(), "r".to_string())]).try_into().expect("eight bytes"));
        assert_eq!((resistance("upper"), resistance("lower")), (1000.0, 2000.0), "the solver makes a net for each resistance and stores the value there");
    }

    /// A DC solve: the middle node sits at 2 V, each resistor carries 1 mA, and `evaluate` is called with a buffer per
    /// read and per write, the partial against `r` not wanted, and not again when its reads are what they were.
    pub fn assert_dc_solve(circuit: &mut CircuitInstance) {
        let solution = circuit.dc(AnalysisContext::default()).expect("the analysis starts").solve().expect("the divider solves");
        let middle = circuit.node("middle").expect("the node `middle`").clone();
        let volts = solution.get_node(&Self::node_id(&middle)).expect("the node is solved");
        assert!((volts - 2.0).abs() < 1.0e-9, "the middle node sits at 2 V: {volts}");
        for (resistance, p, n) in [(1000.0, 3.0, 2.0), (2000.0, 2.0, 0.0)] {
            let calls = CallLog::calls_of(resistance);
            assert_eq!(calls.len(), 2, "one call at the first guess and one at the solution; the confirming iteration reads the same bytes and calls nothing: {calls:?}");
            assert_eq!(calls[0].reads, [0.0, 0.0, resistance], "the first guess");
            assert_eq!(calls[1].reads, [p, n, resistance], "the solution");
            assert!(calls.iter().all(|call: &EvaluateCall| call.function == 0 && call.wanted == [true, true, false]), "the partials against `p` and `n` are wanted, the one against `r` is not");
            assert!(((p - n) / resistance - 1.0e-3).abs() < 1.0e-12, "1 mA through each resistor");
        }
    }

    /// The identifier of a node of the netlist, as the solution names it.
    fn node_id(node: &piperine_solver::prelude::AnalogReference) -> piperine_solver::prelude::NodeIdentifier {
        piperine_device_fixtures::circuits::CircuitBuilding::node_id(node)
    }

    /// The flip-flop at its operating point: bind gives `rise` a net of its own, and `q` starts low.
    pub fn assert_flip_flop_operating_point() {
        let mut builder = CircuitBuilder::new("flip_flop");
        let net = |name: &str| BindPort::Net(name.to_string());
        builder.device(FlipFlop::device_type(), "flip_flop", &[], &[net("clk"), net("d"), net("q")]);
        let mut circuit = builder.build().unwrap_or_else(|error| panic!("the flip-flop does not bind: {error}"));
        {
            let bound = circuit.bound();
            let pins = &bound.names.pins[0];
            assert!(pins.discrete.iter().all(|other| *other != pins.event[0]), "the private `rise` has a net of its own");
        }
        circuit.dc(AnalysisContext::default()).expect("the analysis starts").solve().expect("the flip-flop solves");
        let bound = circuit.bound();
        assert_eq!(bound.digital.read(bound.names.nets[&NetKey::Wire("q".into())])[0], 0, "q starts low");
    }
}

/// A flip-flop clocked by a timer, run for 3 us, with or without a DAC that reads the clock (so that each edge is a
/// landing) and with or without an analog circuit beside it that makes the solver reject steps.
pub struct ClockedCircuit {
    /// Whether a sine source into a resistor and a capacitor is in the circuit.
    pub rejections: bool,
    /// Whether a DAC whose analog function reads the clock net is in the circuit.
    pub analog_reads_clock: bool,
}

/// What a transient of a `ClockedCircuit` leaves.
pub struct ClockedOutcome {
    /// The value of `q` at the end.
    pub q: u8,
    /// The attempts the solver rejected.
    pub rejected_steps: usize,
    /// The accepted steps, by the protocol's own count.
    pub accepted_steps: u64,
    /// The accepted steps that ended on a landing because an analog function reads a net that changes.
    pub analog_read_landings: u64,
    /// The landings of every cause.
    pub landings: u64,
    /// The times of the accepted steps, in seconds.
    pub times: Vec<f64>,
    /// The calls of `rising_edge`, in order.
    pub edge_calls: Vec<EdgeCall>,
}

impl ClockedCircuit {
    /// The first rising edge of the clock, in seconds.
    pub const FIRST_EDGE: f64 = 1.0e-6;

    /// Runs the circuit to 3 us.
    pub fn run(&self) -> ClockedOutcome {
        let mut builder = CircuitBuilder::new("clocked");
        let ground = builder.ground();
        let net = |name: &str| BindPort::Net(name.to_string());
        builder.device(Timer::module(), "clock", &[("half", ParamValue::Real(1.0e-6))], &[net("clk")]);
        builder.device(Timer::module(), "data", &[("half", ParamValue::Real(0.9e-6))], &[net("d")]);
        builder.device(SpiedFlipFlop::device_type(), "flip_flop", &[], &[net("clk"), net("d"), net("q")]);
        if self.analog_reads_clock {
            let out = builder.node("out");
            builder.device(BitDigitalToAnalog::module(), "dac", &[], &[net("clk"), BindPort::Node(out.clone())]);
            CircuitBuilding::add_resistor(&mut builder, "load", 1.0e3, &out, &ground);
        }
        if self.rejections {
            let top = builder.node("top");
            let middle = builder.node("middle");
            builder.device(SineSource::module(), "sine", &[("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(1.0e6))], &[BindPort::Node(top.clone()), BindPort::Node(ground.clone())]);
            CircuitBuilding::add_resistor(&mut builder, "resistor", 1.0e3, &top, &middle);
            CircuitBuilding::add_capacitor(&mut builder, "capacitor", 1.0e-10, &middle, &ground);
        }
        EdgeLog::clear();
        let mut circuit = builder.build().unwrap_or_else(|error| panic!("the circuit does not bind: {error}"));
        let result = circuit.transient(TransientAnalysisOptions::new(3.0e-6, 1.0e-7), AnalysisContext::default()).expect("the analysis starts").solve().expect("the run solves");
        let statistics = result.statistics();
        let landings = [SideLandingCause::AnalogReadChanged, SideLandingCause::ContinuousRead, SideLandingCause::DeclaredReach, SideLandingCause::Irreversible, SideLandingCause::HostWaiter];
        let bound = circuit.bound();
        ClockedOutcome {
            q: bound.digital.read(bound.names.nets[&NetKey::Wire("q".into())])[0],
            rejected_steps: result.stats.steps_rejected,
            accepted_steps: statistics.accepted(),
            analog_read_landings: statistics.landings(SideLandingCause::AnalogReadChanged),
            landings: landings.iter().map(|cause| statistics.landings(*cause)).sum(),
            times: result.iter().map(|step| step.time()).collect(),
            edge_calls: EdgeLog::calls(),
        }
    }
}

impl FollowedThrough {
    /// A transient step: the digital side runs the instants due before the end of the step and stops before a landing,
    /// a rejected step is retaken with the flip-flop's code called again and giving the same answer.
    pub fn assert_transient_step() {
        let alone = ClockedCircuit { rejections: false, analog_reads_clock: false }.run();
        assert_eq!((alone.landings, alone.accepted_steps, alone.q), (0, 1, 1), "no analog function reads the clock: the digital side runs every instant to the stop in one step, and q took d");
        assert_eq!(alone.edge_calls.len(), 4, "the start and the three edges of the clock, each once");

        let landing = ClockedCircuit { rejections: false, analog_reads_clock: true }.run();
        assert!(landing.analog_read_landings >= 1, "an instant that changes a net an analog function reads is a landing");
        assert!(landing.times.iter().any(|time| (time - ClockedCircuit::FIRST_EDGE).abs() < 1.0e-12), "the analog solver completes its step to the landing's time: {:?}", landing.times);
        assert_eq!(landing.q, 1);

        let rejected = ClockedCircuit { rejections: true, analog_reads_clock: true }.run();
        assert!(rejected.rejected_steps > 0, "the sine into the resistor and the capacitor makes the solver reject steps");
        assert!(rejected.edge_calls.len() > alone.edge_calls.len(), "an edge whose step was rejected is replayed: the code is called again: {:?}", rejected.edge_calls);
        let mut distinct = rejected.edge_calls.clone();
        distinct.dedup();
        let mut once: Vec<EdgeCall> = alone.edge_calls.clone();
        once.sort_by_key(|call| call.clock);
        once.dedup();
        distinct.sort_by_key(|call| call.clock);
        distinct.dedup();
        assert_eq!(distinct, once, "a replayed call reads what it read before");
        assert_eq!(rejected.q, alone.q, "and gives the same answer: q is high after the edge, as without a rejection");
    }

    /// A reaction that reads a continuous pin: the instant that runs it is a landing, and the sample is the potential
    /// the analog solver found at that time (a 3 V source across 1 kOhm and 2 kOhm: 2 V at the node sampled).
    pub fn assert_landing_of_a_reaction_that_reads_a_potential() {
        let mut builder = CircuitBuilder::new("sampled");
        let ground = builder.ground();
        let top = builder.node("top");
        let middle = builder.node("middle");
        builder.device(VoltageSource::module(), "source", &[("dc", ParamValue::Real(3.0))], &[BindPort::Node(top.clone()), BindPort::Node(ground.clone())]);
        CircuitBuilding::add_resistor(&mut builder, "upper", 1000.0, &top, &middle);
        CircuitBuilding::add_resistor(&mut builder, "lower", 2000.0, &middle, &ground);
        builder.device(Sampler::device_type(), "sampler", &[], &[BindPort::Node(middle), BindPort::Net("held".to_string())]);
        let mut circuit = builder.build().unwrap_or_else(|error| panic!("the sampled circuit does not bind: {error}"));
        let result = circuit.transient(TransientAnalysisOptions::new(3.0e-6, 1.0e-5), AnalysisContext::default()).expect("the analysis starts").solve().expect("the run solves");
        let landings = result.statistics().landings(SideLandingCause::ContinuousRead);
        assert!(landings >= 1, "the instant that runs a reaction that reads a potential is a landing");
        assert!(result.iter().any(|step| (step.time() - Sampler::DELAY).abs() < 1.0e-12), "the step reaches the sample's time");
        let bound = circuit.bound();
        let held = f64::from_le_bytes(bound.digital.read(bound.names.nets[&NetKey::Wire("held".into())]).try_into().expect("eight bytes"));
        assert!((held - 2.0).abs() < 1.0e-9, "the reaction read the potential of the node: {held}");
    }

    /// The circuit of the small-signal sections: a source with a stimulus of 1 A into a node, a resistor of 1 kOhm and a
    /// capacitor of 1 nF from the node to ground.
    fn low_pass() -> (CircuitInstance, AnalogReference) {
        let mut builder = CircuitBuilder::new("low_pass");
        let ground = builder.ground();
        let output = builder.node("output");
        builder.device(AcCurrentSource::module(), "source", &[("i", ParamValue::Real(1.0))], &[BindPort::Node(output.clone())]);
        builder.device(SpiedResistor::device_type(), "resistor", &[("r", ParamValue::Real(1000.0))], &[BindPort::Node(output.clone()), BindPort::Node(ground.clone())]);
        builder.device(Capacitor::module(), "capacitor", &[("c", ParamValue::Real(1.0e-9))], &[BindPort::Node(output.clone()), BindPort::Node(ground)]);
        (builder.build().unwrap_or_else(|error| panic!("the low-pass does not bind: {error}")), output)
    }

    /// AC: the sweep starts from the operating point and the resistor is not called again at any frequency; the
    /// capacitor, whose code only computes a charge, answers as r / (1 + j w r c).
    pub fn assert_small_signal() {
        let (mut circuit, output) = Self::low_pass();
        let mut solver = circuit.ac(AnalysisContext::default()).expect("the analysis starts");
        let calls_at_the_operating_point = CallLog::calls_of(1000.0).len();
        assert!(calls_at_the_operating_point > 0, "the operating point called the resistor");
        let sweep = AcSweepAnalysisOptions { start_frequency: 1.0e3, stop_frequency: 1.0e7, steps: 9, logarithmic: true };
        let result = solver.solve_sweep(sweep).expect("the sweep solves");
        assert_eq!(CallLog::calls_of(1000.0).len(), calls_at_the_operating_point, "the resistor is not called again at any of the nine frequencies");
        assert_eq!(result.len(), 9);
        for step in result.iter() {
            let omega = 2.0 * std::f64::consts::PI * step.frequency;
            let expected = Complex::new(1000.0, 0.0) / Complex::new(1.0, omega * 1000.0 * 1.0e-9);
            let found = step.get_node(&Self::node_id(&output)).expect("the output node");
            assert!((found - expected).norm() < 1.0e-9, "{} Hz: {found} against {expected}", step.frequency);
        }

        // the stimulus source of the AC current source is declared with the kind STIMULUS, and the diode's noise source
        // is reported by the name its shape gave it
        let source = ShapeView::of(AcCurrentSource::module().default_shape()).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(source.tables().small_signal_sources[0].kind, SmallSignalSourceKind::Stimulus);
        let diode = ShapeView::of(Diode::device_type().default_shape()).unwrap_or_else(|error| panic!("{error}"));
        let declared = (diode.tables().small_signal_sources[0].name, diode.tables().small_signal_sources[0].kind);
        assert_eq!(declared, ("shot_noise", SmallSignalSourceKind::Noise));
        let (_, reported) = DiodeCircuit::new().noise_at_the_middle_node();
        assert_eq!(reported, [("diode".to_string(), "shot_noise".to_string())], "the report lists the source by the name the shape gave it");
    }

    /// A divider of 1 V over 1 kOhm into the device `module` at the instance `x`, to ground.
    fn divider_over(module: &'static RawDeviceType) -> (CircuitInstance, AnalogReference) {
        let mut builder = CircuitBuilder::new("divider");
        let ground = builder.ground();
        let top = builder.node("top");
        let middle = builder.node("middle");
        CircuitBuilding::add_voltage_source(&mut builder, "source", 1.0, &top, &ground);
        CircuitBuilding::add_resistor(&mut builder, "upper", 1.0e3, &top, &middle);
        builder.device(module, "x", &[], &[BindPort::Node(middle.clone()), BindPort::Node(ground)]);
        (builder.build().unwrap_or_else(|error| panic!("the divider does not bind: {error}")), middle)
    }

    /// The voltage of `node` at the operating point.
    fn operating_point(circuit: &mut CircuitInstance, node: &AnalogReference) -> f64 {
        let solution = circuit.dc(AnalysisContext::default()).expect("the analysis starts").solve().expect("the operating point solves");
        solution.get_node(&Self::node_id(node)).expect("the node is solved")
    }

    /// The refusal of a write of -5 to `r` of a resistor declared `where r > 0`: the text the chapter prints.
    pub fn refusal_of_a_negative_resistance() -> String {
        let (mut circuit, _) = Self::divider_over(CheckedResistor::module());
        circuit.set("x", "r", ParamValue::Real(-5.0)).expect_err("a negative resistance is refused").to_string()
    }

    /// A host write: tried on a shadow store first; a false where condition refuses it and nothing changes, a true one
    /// makes it; a structural parameter and a reshape are refused inside a run.
    pub fn assert_host_write() {
        let (mut circuit, middle) = Self::divider_over(CheckedResistor::module());
        assert!((Self::operating_point(&mut circuit, &middle) - 0.5).abs() < 1.0e-12, "1 kOhm over 1 kOhm");
        let refusal = Self::refusal_of_a_negative_resistance();
        assert!(refusal.contains("`x.r`") && refusal.contains("where condition x.ok"), "the refusal names the instance and the pin of the condition: {refusal}");
        circuit.set("x", "r", ParamValue::Real(-5.0)).expect_err("refused");
        assert!((Self::operating_point(&mut circuit, &middle) - 0.5).abs() < 1.0e-12, "nothing changed");
        circuit.set("x", "r", ParamValue::Real(5000.0)).expect("5000 holds the condition, so the write is made");
        assert!((Self::operating_point(&mut circuit, &middle) - 5.0 / 6.0).abs() < 1.0e-12, "5 kOhm under 1 kOhm: 5/6 V");

        let (circuit, _) = Self::divider_over(OptionalResistor::module());
        let writes = vec![(5.0e-4, ScheduledRun::set("x", "w", ParamValue::Real(2.0e-3)))];
        let (refused, mut circuit) = ScheduledRun::run(circuit, TransientAnalysisOptions::new(1.0e-3, 1.0e-5), writes);
        let refusal = refused.expect_err("a structural parameter cannot change during a run").to_string();
        assert!(refusal.contains("is structural"), "{refusal}");
        circuit.set("x", "w", ParamValue::Real(2.0e-3)).expect("between analyses the instance is created again with the new value");

        let (circuit, middle) = Self::divider_over(Collapsible::module());
        let writes = vec![(5.0e-4, ScheduledRun::set("x", "r", ParamValue::Real(50.0)))];
        let (refused, mut circuit) = ScheduledRun::run(circuit, TransientAnalysisOptions::new(1.0e-3, 1.0e-5), writes);
        let refusal = refused.expect_err("a reshape is refused inside a transient").to_string();
        assert!(refusal.contains("another shape"), "{refusal}");
        let unknowns = circuit.netlist().all_references().len();
        circuit.set("x", "r", ParamValue::Real(50.0)).expect("between analyses the instance is created again");
        assert_eq!(circuit.netlist().all_references().len(), unknowns - 1, "the instance's private node is gone: it was created again in another shape");
        assert!((Self::operating_point(&mut circuit, &middle) - 50.0 / 1050.0).abs() < 1.0e-12);
    }
}
