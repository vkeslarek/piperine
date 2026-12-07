//! The capacitor, written with the attributes: `C`, the fixture `Capacitor` of `piperine-device-fixtures`.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, FunctionIndex, TermIndex};
use piperine_abi_macros::{device_code, shape_tables};

/// Where each entry of a capacitor's shape is.
#[shape_tables]
pub struct CapacitorTables {
    #[discrete_pin(name = "c", linkage = parameter, layout = F64, initial_value = 1.0e-6_f64)]
    capacitance: DiscretePinIndex,
    #[continuous_pin(name = "p", linkage = port(0))]
    positive: ContinuousPinIndex,
    #[continuous_pin(name = "n", linkage = port(1))]
    negative: ContinuousPinIndex,
    #[term(name = "q", operator = time_derivative, positive = positive, negative = negative)]
    charge: TermIndex,
}

/// The capacitor of the corpus, its shape and its code declared by attribute.
pub struct CapacitorTwin;

#[device_code(tables = CapacitorTables)]
impl CapacitorTwin {
    /// The charge of the capacitor and its gradient against the potentials and the capacitance.
    #[function(name = "q")]
    fn charge(
        &self,
        #[read(continuous_pin_value(tables.positive))] positive: f64,
        #[read(continuous_pin_value(tables.negative))] negative: f64,
        #[read(discrete_pin_value(tables.capacitance))] capacitance: f64,
        #[write(term_value(tables.charge))] charge: &mut f64,
        #[partials(of = charge, against(positive, negative, capacitance))] gradient: &mut [f64; 3],
    ) -> Result<(), Fault> {
        let voltage = positive - negative;
        *charge = capacitance * voltage;
        *gradient = [capacitance, -capacitance, voltage];
        Ok(())
    }
}

impl CapacitorTwin {
    /// The shape every capacitor shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let tables = CapacitorTables::declare(&mut builder);
        Self::declare_code(&mut builder, &tables);
        builder.freeze().expect("the capacitor twin freezes")
    }
}

impl DeviceImplementation for CapacitorTwin {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(CapacitorTwin::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((CapacitorTwin, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        self.evaluate_function(function, frame)
    }
}
