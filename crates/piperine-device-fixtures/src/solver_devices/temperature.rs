//! The devices of the solver target `temperature`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "temperature.rs";

/// A current of `T · 1 µA` drawn out of `p` into `n`, `T` the `TEMPERATURE`
/// global.
/// pins: t=0 (GLOBAL TEMPERATURE F64); p=1, n=2 (PORT)
/// terms: T0 FLOW{p, n}; fn 0: reads [t] writes [T0], no partial (constant in the unknowns)
pub struct Thermal;
static THERMO: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Thermal {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TemperatureShapes::thermal_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Thermal, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let t = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &(-t * 1.0e-6))
    }
}

impl Thermal {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Thermal>(&THERMO, "Thermo")
    }
}

/// The shapes the `temperature` devices are built from.
pub struct TemperatureShapes;

impl TemperatureShapes {
    /// The shape of `Thermal`, built once and shared by every instance.
    pub fn thermal_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let t = builder.discrete_pin(DiscretePinSpecification::new("t", &F64, Linkage::temperature()));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin(ORIGIN));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        code.read::<f64>(Read::discrete_pin_value(t));
        code.write::<f64>(Write::term_value(current));
        builder.function(code);
        builder.freeze().expect("the thermal device freezes")
    }
}
