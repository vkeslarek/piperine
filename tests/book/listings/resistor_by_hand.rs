//! The resistor of the Book's chapter "Writing a device", written by hand against the authoring surface of
//! `piperine-abi`: the regions between `// listing` and `// end listing` are the listings the chapter prints, and
//! `Divider` places two of these resistors in a circuit and solves it.

// listing imports
use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, PlainOldData};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, FunctionIndex, ReadPosition, TermIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};
// end listing

use piperine_device_fixtures::circuit::VoltageSource;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_solver::prelude::{AnalysisContext, BindPort, CircuitBuilder, ParamValue};

// listing tables
/// A resistor. It keeps nothing: its resistance is on a pin.
pub struct Resistor;

/// Where each entry of a resistor's shape is.
pub struct ResistorTables {
    resistance: DiscretePinIndex,
    positive: ContinuousPinIndex,
    negative: ContinuousPinIndex,
    current: TermIndex,
}

impl ResistorTables {
    /// The resistance a resistor has when none is given, in ohms.
    const DEFAULT_RESISTANCE: f64 = 1.0e3;

    /// Adds the pins and the term of a resistor to `shape`.
    fn declare(shape: &mut ShapeBuilder) -> ResistorTables {
        let resistance = shape.discrete_pin(
            DiscretePinSpecification::new("r", &F64, Linkage::parameter()).initial_value(Self::DEFAULT_RESISTANCE.as_bytes()),
        );
        let positive = shape.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let negative = shape.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = shape.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(positive), TermEnd::Pin(negative)));
        ResistorTables { resistance, positive, negative, current }
    }
}
// end listing

// listing specification
impl Resistor {
    /// What `current` reads, writes and differentiates.
    fn current_specification(tables: &ResistorTables) -> FunctionSpecification<'static> {
        let mut specification = FunctionSpecification::new("i");
        let positive = specification.read::<f64>(Read::continuous_pin_value(tables.positive));
        let negative = specification.read::<f64>(Read::continuous_pin_value(tables.negative));
        let resistance = specification.read::<f64>(Read::discrete_pin_value(tables.resistance));
        let current = specification.write::<f64>(Write::term_value(tables.current));
        specification.partial(current, positive);
        specification.partial(current, negative);
        specification.partial(current, resistance);
        specification
    }
}
// end listing

// listing code
impl Resistor {
    /// The current through the resistor and its gradient against the potentials and the resistance.
    fn current(&self, positive: f64, negative: f64, resistance: f64, current: &mut f64, gradient: &mut [f64; 3]) -> Result<(), Fault> {
        let conductance = 1.0 / resistance;
        *current = conductance * positive - conductance * negative;
        *gradient = [conductance, -conductance, -(positive - negative) / (resistance * resistance)];
        Ok(())
    }
}
// end listing

// listing frame
impl Resistor {
    /// Unpacks the frame of `current`, calls it and stores its results.
    fn current_from_frame(&self, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let positive = frame.read::<f64>(ReadPosition::at(0))?;
        let negative = frame.read::<f64>(ReadPosition::at(1))?;
        let resistance = frame.read::<f64>(ReadPosition::at(2))?;
        let mut current = f64::default();
        let mut gradient = [0.0_f64; 3];
        self.current(positive, negative, resistance, &mut current, &mut gradient)?;
        frame.write(WritePosition::at(0), &current)?;
        frame.partials(&gradient)
    }
}
// end listing

// listing wiring
impl Resistor {
    /// The position of `current` among the functions of the shape.
    const CURRENT: FunctionIndex = FunctionIndex::at(0);

    /// Adds the code of a resistor to `shape`.
    fn declare_code(shape: &mut ShapeBuilder, tables: &ResistorTables) {
        shape.function(Resistor::current_specification(tables));
    }

    /// Runs the function at `function`.
    fn evaluate_function(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function {
            Resistor::CURRENT => self.current_from_frame(frame),
            other => Err(Fault::unknown_function(other)),
        }
    }
}
// end listing

// listing shape
impl Resistor {
    /// The shape every resistor shares.
    fn shape() -> SharedShape {
        let mut shape = ShapeBuilder::new();
        let tables = ResistorTables::declare(&mut shape);
        Resistor::declare_code(&mut shape, &tables);
        shape.freeze().expect("the resistor's shape follows the rules")
    }
}

impl DeviceImplementation for Resistor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(Resistor::shape)
    }

    fn create(_values: &ParameterValues<'_>) -> Result<(Resistor, SharedShape), Fault> {
        Ok((Resistor, Resistor::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        self.evaluate_function(function, frame)
    }
}
// end listing

// listing device_type
impl Resistor {
    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<Resistor>("Resistor"))
    }
}
// end listing

// listing divider
/// A source across two resistors in series, solved at its operating point.
pub struct Divider;

impl Divider {
    /// The voltage of the node between the resistors `upper` and `lower` (in ohms) under a source of `volts`.
    pub fn middle_node(volts: f64, upper: f64, lower: f64) -> f64 {
        let mut builder = CircuitBuilder::new("divider");
        let ground = builder.ground();
        let top = builder.node("top");
        let middle = builder.node("middle");
        builder.device(
            VoltageSource::module(),
            "source",
            &[("dc", ParamValue::Real(volts))],
            &[BindPort::Node(top.clone()), BindPort::Node(ground.clone())],
        );
        builder.device(
            Resistor::device_type(),
            "upper",
            &[("r", ParamValue::Real(upper))],
            &[BindPort::Node(top), BindPort::Node(middle.clone())],
        );
        builder.device(
            Resistor::device_type(),
            "lower",
            &[("r", ParamValue::Real(lower))],
            &[BindPort::Node(middle.clone()), BindPort::Node(ground)],
        );
        let mut circuit = builder.build().expect("the divider binds");
        let solution = circuit.dc(AnalysisContext::default()).expect("the analysis starts").solve().expect("the divider solves");
        solution.get_node(&CircuitBuilding::node_id(&middle)).expect("the middle node is solved")
    }
}
// end listing
