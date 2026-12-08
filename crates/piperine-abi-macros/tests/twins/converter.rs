//! The DAC, written with the attributes: `Dac`, the fixture `BitDigitalToAnalog` of `piperine-device-fixtures`.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::{BIT, F64};
use piperine_abi::lens::{FunctionFrameLens};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, FunctionIndex, TermIndex};
use piperine_abi_macros::{device_code, shape_tables};

/// Where each entry of the converter's shape is.
#[shape_tables]
pub struct ConverterTables {
    #[discrete_pin(name = "vref", linkage = parameter, layout = F64, initial_value = 1.0_f64)]
    reference: DiscretePinIndex,
    #[discrete_pin(name = "code", linkage = port(0), layout = BIT)]
    code: DiscretePinIndex,
    #[continuous_pin(name = "out", linkage = port(1))]
    output: ContinuousPinIndex,
    #[continuous_pin(name = "f", linkage = private)]
    branch: ContinuousPinIndex,
    #[term(name = "i", operator = direct, positive = output, negative = GROUND)]
    current: TermIndex,
    #[term(name = "eq", operator = direct, positive = branch, negative = GROUND)]
    equation: TermIndex,
}

/// The digital-to-analog converter of the corpus, its shape and its code declared by attribute.
pub struct ConverterTwin;

#[device_code(tables = ConverterTables)]
impl ConverterTwin {
    /// The branch current and the equation that holds the output at `code · vref`.
    #[function(name = "dac")]
    fn convert(
        &self,
        #[read(discrete_pin_value(tables.code))] code: u8,
        #[read(continuous_pin_value(tables.output))] output: f64,
        #[read(continuous_pin_value(tables.branch))] branch: f64,
        #[read(discrete_pin_value(tables.reference))] reference: f64,
        #[write(term_value(tables.current))] current: &mut f64,
        #[write(term_value(tables.equation))] equation: &mut f64,
        #[partials(of = current, against(branch))] current_gradient: &mut [f64; 1],
        #[partials(of = equation, against(output, reference))] equation_gradient: &mut [f64; 2],
    ) -> Result<(), Fault> {
        let level = f64::from(code);
        *current = branch;
        *equation = output - level * reference;
        *current_gradient = [1.0];
        *equation_gradient = [1.0, -level];
        Ok(())
    }
}

impl ConverterTwin {
    /// The shape every converter shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let tables = ConverterTables::declare(&mut builder);
        Self::declare_code(&mut builder, &tables);
        builder.freeze().expect("the converter twin freezes")
    }
}

impl DeviceImplementation for ConverterTwin {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(ConverterTwin::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ConverterTwin, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        self.evaluate_function(function, frame)
    }
}
