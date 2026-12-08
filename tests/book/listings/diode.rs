//! The diode of the Book's chapter "Writing a device": a junction with a limit and a noise source, written with the
//! attributes. `DiodeCircuit` solves it in series with a source and a resistor.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{
    ContinuousPinIndex, DiscretePinIndex, FunctionIndex, LimitIndex, ReadPosition, SmallSignalSourceIndex, TermIndex, WritePosition,
};
use piperine_abi::shape::specification::{FunctionSpecification, Read, Write};
use piperine_abi_macros::{device_code, shape_tables};
use piperine_device_fixtures::circuit::VoltageSource;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_solver::prelude::{
    AcSweepAnalysisOptions, AnalysisContext, AnalogReference, BindPort, CircuitBuilder, CircuitInstance, NodeIdentifier, NoiseAnalysisOptions, ParamValue,
};

use crate::listings::resistor_by_hand::Resistor;

// listing tables
/// The thermal voltage at 300.15 K, in volts.
const THERMAL_VOLTAGE: f64 = 0.025_865;
/// The elementary charge, in coulombs.
const ELEMENTARY_CHARGE: f64 = 1.602_176_634e-19;
/// The junction voltage above which the exponential is steep enough to need limiting, in volts.
const CRITICAL_VOLTAGE: f64 = 0.6;
/// The most the held junction voltage may move in one iteration, in volts.
const LARGEST_MOVE: f64 = 2.0 * THERMAL_VOLTAGE;

/// A junction diode.
pub struct Diode;

/// Where each entry of a diode's shape is.
#[shape_tables]
pub struct DiodeTables {
    #[continuous_pin(linkage = port(0))]
    anode: ContinuousPinIndex,
    #[continuous_pin(linkage = port(1))]
    cathode: ContinuousPinIndex,
    #[discrete_pin(linkage = parameter, layout = F64, initial_value = 1.0e-14_f64)]
    saturation_current: DiscretePinIndex,
    #[limit]
    junction_voltage: LimitIndex,
    #[small_signal_source(kind = noise)]
    shot_noise: SmallSignalSourceIndex,
    #[term(operator = direct, positive = anode, negative = cathode)]
    current: TermIndex,
}
// end listing

// listing code
#[device_code(tables = DiodeTables)]
impl Diode {
    /// The current through the junction, computed at the held voltage.
    #[function]
    fn conduct(
        &self,
        #[read(limit_value(tables.junction_voltage))] voltage: f64,
        #[read(discrete_pin_value(tables.saturation_current))] saturation_current: f64,
        #[read(small_signal_source_value(tables.shot_noise))] noise: f64,
        #[write(term_value(tables.current))] current: &mut f64,
        #[partials(of = current, against(voltage, saturation_current, noise))] gradient: &mut [f64; 3],
    ) -> Result<(), Fault> {
        let exponential = (voltage / THERMAL_VOLTAGE).exp();
        *current = saturation_current * (exponential - 1.0) + noise;
        *gradient = [saturation_current * exponential / THERMAL_VOLTAGE, exponential - 1.0, 1.0];
        Ok(())
    }

    /// The spectral density of the shot noise: twice the elementary charge times the current.
    #[function]
    fn shot_noise_density(
        &self,
        #[read(limit_value(tables.junction_voltage))] voltage: f64,
        #[read(discrete_pin_value(tables.saturation_current))] saturation_current: f64,
        #[write(small_signal_source_strength(tables.shot_noise))] density: &mut f64,
    ) -> Result<(), Fault> {
        let current = saturation_current * ((voltage / THERMAL_VOLTAGE).exp() - 1.0);
        *density = 2.0 * ELEMENTARY_CHARGE * current.abs();
        Ok(())
    }
}

impl Diode {
    /// The position of `limit_junction` in `functions`: after the two that the attributes declared.
    const LIMIT_JUNCTION: FunctionIndex = FunctionIndex::at(2);

    /// The voltage to compute with in this iteration: the proposed one, unless the junction is forward biased and the
    /// proposal jumped by more than the largest move since the previous iteration.
    fn held_voltage(proposed: f64, previous: f64, age: u8) -> f64 {
        let step = proposed - previous;
        let too_far = age != 0 && proposed > CRITICAL_VOLTAGE && step.abs() > LARGEST_MOVE;
        if too_far { previous + LARGEST_MOVE.copysign(step) } else { proposed }
    }

    /// What `limit_junction` reads, writes and differentiates.
    fn limit_junction_specification(tables: &DiodeTables) -> FunctionSpecification<'static> {
        let mut specification = FunctionSpecification::new("limit_junction");
        let anode = specification.read::<f64>(Read::continuous_pin_value(tables.anode));
        let cathode = specification.read::<f64>(Read::continuous_pin_value(tables.cathode));
        specification.read::<f64>(Read::limit_previous(tables.junction_voltage));
        specification.read::<u8>(Read::limit_age(tables.junction_voltage));
        let proposed = specification.write::<f64>(Write::limit_proposed(tables.junction_voltage));
        specification.write::<f64>(Write::limit_value(tables.junction_voltage));
        specification.partial(proposed, anode);
        specification.partial(proposed, cathode);
        specification
    }

    /// Proposes the junction voltage and chooses the one to compute with in this iteration.
    fn limit_junction_from_frame(&self, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let anode = frame.read::<f64>(ReadPosition::at(0))?;
        let cathode = frame.read::<f64>(ReadPosition::at(1))?;
        let previous = frame.read::<f64>(ReadPosition::at(2))?;
        let age = frame.read::<u8>(ReadPosition::at(3))?;
        let proposed = anode - cathode;
        frame.write(WritePosition::at(0), &proposed)?;
        frame.write(WritePosition::at(1), &Diode::held_voltage(proposed, previous, age))?;
        frame.partials(&[1.0, -1.0])
    }

    /// The shape every diode shares: the attributes' functions first, then the one written by hand.
    fn shape() -> SharedShape {
        let mut shape = ShapeBuilder::new();
        let tables = DiodeTables::declare(&mut shape);
        Diode::declare_code(&mut shape, &tables);
        shape.function(Diode::limit_junction_specification(&tables));
        shape.freeze().expect("the diode's shape follows the rules")
    }
}

impl DeviceImplementation for Diode {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(Diode::shape)
    }
    fn create(_values: &ParameterValues<'_>) -> Result<(Diode, SharedShape), Fault> {
        Ok((Diode, Diode::default_shape().clone()))
    }
    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function {
            Diode::LIMIT_JUNCTION => self.limit_junction_from_frame(frame),
            other => self.evaluate_function(other, frame),
        }
    }
}
// end listing

impl Diode {
    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<Diode>("Diode"))
    }
}

/// A source, a resistor and a diode in series, solved.
pub struct DiodeCircuit {
    circuit: CircuitInstance,
    middle: AnalogReference,
}

impl DiodeCircuit {
    /// The voltage of the source, in volts.
    pub const SUPPLY: f64 = 1.0;
    /// The resistance in series with the diode, in ohms.
    pub const RESISTANCE: f64 = 1.0e3;

    /// The circuit: the source on `top`, the resistor from `top` to `middle`, the diode from `middle` to ground.
    pub fn new() -> DiodeCircuit {
        let mut builder = CircuitBuilder::new("diode");
        let ground = builder.ground();
        let top = builder.node("top");
        let middle = builder.node("middle");
        builder.device(VoltageSource::module(), "source", &[("dc", ParamValue::Real(Self::SUPPLY))], &[BindPort::Node(top.clone()), BindPort::Node(ground.clone())]);
        builder.device(Resistor::device_type(), "resistor", &[("r", ParamValue::Real(Self::RESISTANCE))], &[BindPort::Node(top), BindPort::Node(middle.clone())]);
        builder.device(Diode::device_type(), "diode", &[], &[BindPort::Node(middle.clone()), BindPort::Node(ground)]);
        DiodeCircuit { circuit: builder.build().expect("the circuit binds"), middle }
    }

    /// The voltage across the diode at the operating point, in volts.
    pub fn junction_voltage(&mut self) -> f64 {
        let solution = self.circuit.dc(AnalysisContext::default()).expect("the analysis starts").solve().expect("the operating point solves");
        solution.get_node(&CircuitBuilding::node_id(&self.middle)).expect("the middle node is solved")
    }

    /// The current through the diode at the operating point, in amperes: what the resistor carries.
    pub fn current(&mut self) -> f64 {
        (Self::SUPPLY - self.junction_voltage()) / Self::RESISTANCE
    }

    /// The noise voltage density at the middle node, in V²/Hz, and the names of the sources that contribute to it, as
    /// instance and source.
    pub fn noise_at_the_middle_node(&mut self) -> (f64, Vec<(String, String)>) {
        let sweep = AcSweepAnalysisOptions { start_frequency: 1.0, stop_frequency: 100.0, steps: 10, logarithmic: false };
        let options = NoiseAnalysisOptions {
            sweep_options: sweep,
            output_node: CircuitBuilding::node_id(&self.middle),
            reference_node: NodeIdentifier::Gnd,
            input_source_name: None,
            output_flow: None,
        };
        let result = self.circuit.noise(options, AnalysisContext::default()).expect("the analysis starts").solve().expect("the noise solves");
        let sources = result.contributions().iter().map(|contribution| (contribution.element.clone(), contribution.source.clone())).collect();
        (result.out_noise_squared[0], sources)
    }
}
