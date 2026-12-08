//! The devices of the solver target `pz_device_fault`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

/// A conductance to ground that faults once `FREQ` is non-zero (an AC probe).
pub struct AcFault;
static MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for AcFault {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, PzDeviceFaultShapes::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AcFault, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if ShapeParts::real(frame, 1)? != 0.0 {
            return Err(Fault::new(9, "no small-signal model"));
        }
        let voltage = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &(1.0e-3 * voltage))?;
        frame.partials(&[1.0e-3])
    }
}

impl AcFault {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<AcFault>(&MODULE, "AcFault")
    }
}

/// The shapes the `pz_device_fault` devices are built from.
pub struct PzDeviceFaultShapes;

impl PzDeviceFaultShapes {
    /// The shape of the shape fixture, built once and shared by every instance.
    pub fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground).origin("pz_device_fault.rs"));
        let mut code = FunctionSpecification::new("i").origin("pz_device_fault.rs");
        let read = code.read::<f64>(Read::continuous_pin_value(p));
        code.read::<f64>(Read::frequency());
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read);
        builder.function(code);
        builder.freeze().expect("the ac-fault device freezes")
    }
}
