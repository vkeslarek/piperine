//! The resistor of the Book's chapter "Writing a device", written again with the attributes of
//! `piperine-abi-macros`: the same device as `resistor_by_hand`, and the test `the_two_forms_of_a_device_are_one_device`
//! holds the two to equal shapes and equal answers.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, FunctionIndex, TermIndex};
use piperine_abi_macros::{device_code, shape_tables};

// listing tables
/// A resistor. It keeps nothing: its resistance is on a pin.
pub struct Resistor;

/// Where each entry of a resistor's shape is.
#[shape_tables]
pub struct ResistorTables {
    #[continuous_pin(linkage = port(0))]
    p: ContinuousPinIndex,
    #[continuous_pin(linkage = port(1))]
    n: ContinuousPinIndex,
    #[discrete_pin(linkage = parameter, layout = F64, initial_value = 1.0e3_f64)]
    r: DiscretePinIndex,
    #[term(operator = direct, positive = p, negative = n)]
    i: TermIndex,
}

#[device_code(tables = ResistorTables)]
impl Resistor {
    /// The current through the resistor and its gradient against `p`, `n` and `r`.
    #[function]
    fn current(
        &self,
        #[read(continuous_pin_value(tables.p))] p: f64,
        #[read(continuous_pin_value(tables.n))] n: f64,
        #[read(discrete_pin_value(tables.r))] r: f64,
        #[write(term_value(tables.i))] i: &mut f64,
        #[partials(of = i, against(p, n, r))] gradient: &mut [f64; 3],
    ) -> Result<(), Fault> {
        let v = p - n;
        *i = v / r;
        *gradient = [1.0 / r, -1.0 / r, -v / (r * r)];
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
