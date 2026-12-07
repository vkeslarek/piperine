//! The devices of the solver target `solver_entry`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::specification::{ContinuousPinSpecification, Linkage};

use crate::examples::ShapeParts;

/// A device whose creation fails: the error reaches the host at build.
pub struct BadElement;
static BAD: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for BadElement {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SolverEntryShapes::bad_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Err(Fault::new(1, "setup error"))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

impl BadElement {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<BadElement>(&BAD, "BadElement")
    }
}

/// The shapes the `solver_entry` devices are built from.
pub struct SolverEntryShapes;

impl SolverEntryShapes {
    /// The shape of `BadElement`, built once and shared by every instance.
    pub fn bad_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        builder.freeze().expect("the bad element freezes")
    }
}
