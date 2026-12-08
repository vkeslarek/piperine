//! The devices of the solver target `abi_dc`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{ContinuousPinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write};

use crate::examples::ShapeParts;

// ---------------------------------------------------------------------------
// The gmin-stepping continuation reaches a device through the minimum conductance.
// ---------------------------------------------------------------------------

/// Drives the ambient minimum conductance (in amperes per siemens) into its node.
/// pins: a=0 (PORT); terms: T0 FLOW{a, GROUND} "i" = -GMIN
/// fn 0: reads [GMIN] writes [T0] (no partial: the term reads no unknown)
pub struct GminProbe;
static GMIN_PROBE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for GminProbe {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, AbiDcShapes::gmin_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((GminProbe, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let gmin = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &-gmin)
    }
}

impl GminProbe {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<GminProbe>(&GMIN_PROBE, "GminProbe")
    }
}

/// The shapes the `abi_dc` devices are built from.
pub struct AbiDcShapes;

impl AbiDcShapes {
    /// The shape of `GminProbe`, built once and shared by every instance.
    pub fn gmin_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.continuous_pin(ContinuousPinSpecification::new("a", Linkage::port(0)));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(a), TermEnd::Ground).origin("abi_dc.rs"));
        let mut code = FunctionSpecification::new("i").origin("abi_dc.rs");
        code.read::<f64>(Read::minimum_conductance());
        code.write::<f64>(Write::term_value(current));
        builder.function(code);
        builder.freeze().expect("the gmin probe freezes")
    }
}
