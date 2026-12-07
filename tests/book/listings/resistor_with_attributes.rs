//! The resistor of the Book's chapter "Writing a device", written again with the attributes of
//! `piperine-abi-macros`: the same device as `resistor_by_hand`, and the test `the_two_forms_of_a_device_are_one_device`
//! holds the two to equal shapes and equal answers.

// listing imports
use piperine_abi::device::Fault;
use piperine_abi::layout::F64;
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, TermIndex};
use piperine_abi_macros::{device_code, shape_tables};
// end listing

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::FunctionIndex;

// listing tables
/// A resistor. It keeps nothing: its resistance is on a pin.
pub struct Resistor;

/// Where each entry of a resistor's shape is.
#[shape_tables]
pub struct ResistorTables {
    #[discrete_pin(name = "r", linkage = parameter, layout = F64, initial_value = 1.0e3_f64)]
    resistance: DiscretePinIndex,
    #[continuous_pin(name = "p", linkage = port(0))]
    positive: ContinuousPinIndex,
    #[continuous_pin(name = "n", linkage = port(1))]
    negative: ContinuousPinIndex,
    #[term(name = "i", operator = direct, positive = positive, negative = negative)]
    current: TermIndex,
}
// end listing

// listing code
#[device_code(tables = ResistorTables)]
impl Resistor {
    /// The current through the resistor and its gradient against the potentials and the resistance.
    #[function(name = "i")]
    fn current(
        &self,
        #[read(continuous_pin_value(tables.positive))] positive: f64,
        #[read(continuous_pin_value(tables.negative))] negative: f64,
        #[read(discrete_pin_value(tables.resistance))] resistance: f64,
        #[write(term_value(tables.current))] current: &mut f64,
        #[partials(of = current, against(positive, negative, resistance))] gradient: &mut [f64; 3],
    ) -> Result<(), Fault> {
        let conductance = 1.0 / resistance;
        *current = conductance * positive - conductance * negative;
        *gradient = [conductance, -conductance, -(positive - negative) / (resistance * resistance)];
        Ok(())
    }
}
// end listing

impl Resistor {
    /// The shape every resistor shares.
    fn shape() -> SharedShape {
        let mut shape = ShapeBuilder::new();
        let tables = ResistorTables::declare(&mut shape);
        Resistor::declare_code(&mut shape, &tables);
        shape.freeze().expect("the resistor's shape follows the rules")
    }

    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<Resistor>("Resistor"))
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
