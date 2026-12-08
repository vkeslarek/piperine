//! The resistor of the Book's chapter "Writing a device", written by hand against the authoring surface of
//! `piperine-abi`: the regions between `// listing` and `// end listing` are the listings the chapter prints, and
//! `Divider` places two of these resistors in a circuit and solves it.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, PlainOldData};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, ShapeRefused, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, FunctionIndex, ReadPosition, TermIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};
use piperine_device_fixtures::circuit::VoltageSource;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_solver::prelude::{AnalysisContext, BindPort, CircuitBuilder, ParamValue};

// listing tables
/// A resistor. It keeps nothing: its resistance is on a pin.
pub struct Resistor;

/// Where each entry of a resistor's shape is.
pub struct ResistorTables {
    p: ContinuousPinIndex,
    n: ContinuousPinIndex,
    r: DiscretePinIndex,
    i: TermIndex,
}

impl ResistorTables {
    /// Adds the pins and the term of a resistor to `shape`.
    fn declare(shape: &mut ShapeBuilder) -> ResistorTables {
        let p = shape.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = shape.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let r = shape.discrete_pin(
            DiscretePinSpecification::new("r", &F64, Linkage::parameter()).initial_value(1.0e3_f64.as_bytes()),
        );
        let i = shape.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)));
        ResistorTables { p, n, r, i }
    }
}
// end listing

// listing specification
impl Resistor {
    /// What `current` reads, writes and differentiates.
    fn current_specification(tables: &ResistorTables) -> FunctionSpecification<'static> {
        let mut specification = FunctionSpecification::new("current");
        let p = specification.read::<f64>(Read::continuous_pin_value(tables.p));
        let n = specification.read::<f64>(Read::continuous_pin_value(tables.n));
        let r = specification.read::<f64>(Read::discrete_pin_value(tables.r));
        let i = specification.write::<f64>(Write::term_value(tables.i));
        specification.partial(i, p);
        specification.partial(i, n);
        specification.partial(i, r);
        specification
    }
}
// end listing

// listing code
impl Resistor {
    /// The current through the resistor and its gradient against `p`, `n` and `r`.
    fn current(&self, p: f64, n: f64, r: f64, i: &mut f64, gradient: &mut [f64; 3]) -> Result<(), Fault> {
        let v = p - n;
        *i = v / r;
        *gradient = [1.0 / r, -1.0 / r, -v / (r * r)];
        Ok(())
    }
}
// end listing

// listing frame
impl Resistor {
    /// Unpacks the frame of `current`, calls it and stores its results.
    fn current_from_frame(&self, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let p = frame.read::<f64>(ReadPosition::at(0))?;
        let n = frame.read::<f64>(ReadPosition::at(1))?;
        let r = frame.read::<f64>(ReadPosition::at(2))?;
        let mut i = f64::default();
        let mut gradient = [0.0_f64; 3];
        self.current(p, n, r, &mut i, &mut gradient)?;
        frame.write(WritePosition::at(0), &i)?;
        frame.partials(&gradient)
    }
}
// end listing

// listing wiring
impl Resistor {
    /// The position of `current` in `functions`.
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
    fn shape() -> Result<SharedShape, ShapeRefused> {
        let mut shape = ShapeBuilder::new();
        let tables = ResistorTables::declare(&mut shape);
        Resistor::declare_code(&mut shape, &tables);
        shape.freeze()
    }
}

impl DeviceImplementation for Resistor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(|| Resistor::shape().expect("the shape of a resistor passes validation"))
    }
    fn create(_values: &ParameterValues<'_>) -> Result<(Resistor, SharedShape), Fault> {
        Ok((Resistor, Resistor::default_shape().clone()))
    }
    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        self.evaluate_function(function, frame)
    }
}
// end listing

// listing testing
#[test]
fn the_shape_of_a_resistor_is_accepted() {
    Resistor::shape().expect("the shape passes validation");
}

#[test]
fn a_resistor_carries_one_milliampere_per_volt_at_one_kilohm() {
    let (mut i, mut gradient) = (0.0, [0.0; 3]);
    Resistor.current(3.0, 2.0, 1.0e3, &mut i, &mut gradient).expect("the current");
    assert!((i - 1.0e-3).abs() < 1.0e-15);
}

#[test]
fn the_gradient_of_the_current_is_its_derivative() {
    // The current at a point, without its gradient.
    let current_at = |p: f64, n: f64, r: f64| {
        let (mut i, mut gradient) = (0.0, [0.0; 3]);
        Resistor.current(p, n, r, &mut i, &mut gradient).expect("the current");
        i
    };
    let (p, n, r, move_by) = (3.0, 2.0, 1.0e3, 1.0e-6);
    let (mut i, mut gradient) = (0.0, [0.0; 3]);
    Resistor.current(p, n, r, &mut i, &mut gradient).expect("the current");

    let against_p = (current_at(p + move_by, n, r) - current_at(p - move_by, n, r)) / (2.0 * move_by);
    let against_n = (current_at(p, n + move_by, r) - current_at(p, n - move_by, r)) / (2.0 * move_by);
    let against_r = (current_at(p, n, r + move_by) - current_at(p, n, r - move_by)) / (2.0 * move_by);
    assert!((gradient[0] - against_p).abs() < 1.0e-9);
    assert!((gradient[1] - against_n).abs() < 1.0e-9);
    assert!((gradient[2] - against_r).abs() < 1.0e-9);
}
// end listing

impl Resistor {
    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<Resistor>("Resistor"))
    }
}

/// A source across two resistors in series, solved at its operating point.
pub struct Divider;

impl Divider {
    /// The voltage of the node between the resistors `upper` and `lower` (in ohms) under a source of `volts`.
    pub fn middle_node(volts: f64, upper: f64, lower: f64) -> f64 {
        let mut builder = CircuitBuilder::new("divider");
        let ground = builder.ground();
        let top = builder.node("top");
        let middle = builder.node("middle");
        builder.device(VoltageSource::module(), "source", &[("dc", ParamValue::Real(volts))], &[BindPort::Node(top.clone()), BindPort::Node(ground.clone())]);
        builder.device(Resistor::device_type(), "upper", &[("r", ParamValue::Real(upper))], &[BindPort::Node(top), BindPort::Node(middle.clone())]);
        builder.device(Resistor::device_type(), "lower", &[("r", ParamValue::Real(lower))], &[BindPort::Node(middle.clone()), BindPort::Node(ground)]);
        let mut circuit = builder.build().expect("the divider binds");
        let solution = circuit.dc(AnalysisContext::default()).expect("the analysis starts").solve().expect("the divider solves");
        solution.get_node(&CircuitBuilding::node_id(&middle)).expect("the middle node is solved")
    }
}
