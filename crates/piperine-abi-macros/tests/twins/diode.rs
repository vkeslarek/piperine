//! The diode, written with the attributes: `D`, the fixture `Diode` of `piperine-device-fixtures`.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, FunctionIndex, TermIndex};
use piperine_abi_macros::{device_code, shape_tables};

/// The thermal voltage the junction equation divides by, as the fixture has it.
const THERMAL_VOLTAGE: f64 = 0.02585;

/// Where each entry of a diode's shape is.
#[shape_tables]
pub struct DiodeTables {
    #[discrete_pin(name = "is_sat", linkage = parameter, layout = F64, initial_value = 1.0e-14_f64)]
    saturation_current: DiscretePinIndex,
    #[continuous_pin(name = "p", linkage = port(0))]
    positive: ContinuousPinIndex,
    #[continuous_pin(name = "n", linkage = port(1))]
    negative: ContinuousPinIndex,
    #[term(name = "i", operator = direct, positive = positive, negative = negative)]
    current: TermIndex,
}

/// The diode of the corpus, its shape and its code declared by attribute.
pub struct DiodeTwin;

#[device_code(tables = DiodeTables)]
impl DiodeTwin {
    /// The current through the diode and its gradient against the potentials and the saturation current.
    #[function(name = "i")]
    fn current(
        &self,
        #[read(continuous_pin_value(tables.positive))] positive: f64,
        #[read(continuous_pin_value(tables.negative))] negative: f64,
        #[read(discrete_pin_value(tables.saturation_current))] saturation_current: f64,
        #[write(term_value(tables.current))] current: &mut f64,
        #[partials(of = current, against(positive, negative, saturation_current))] gradient: &mut [f64; 3],
    ) -> Result<(), Fault> {
        let voltage = positive - negative;
        let exponential = (voltage / THERMAL_VOLTAGE).exp();
        let conductance = saturation_current / THERMAL_VOLTAGE * exponential;
        *current = saturation_current * (exponential - 1.0);
        *gradient = [conductance, -conductance, exponential - 1.0];
        Ok(())
    }
}

impl DiodeTwin {
    /// The shape every diode shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let tables = DiodeTables::declare(&mut builder);
        Self::declare_code(&mut builder, &tables);
        builder.freeze().expect("the diode twin freezes")
    }
}

impl DeviceImplementation for DiodeTwin {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(DiodeTwin::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((DiodeTwin, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        self.evaluate_function(function, frame)
    }
}
