//! The devices of the solver target `live_params`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::specification::{ContinuousPinSpecification, Linkage};

use crate::examples::ShapeParts;

/// A device whose shape declares no param: one port and nothing else.
pub struct Mute;
static MUTE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Mute {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, LiveParamsShapes::mute_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Mute, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

impl Mute {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Mute>(&MUTE, "Mute")
    }
}

/// The shapes the `live_params` devices are built from.
pub struct LiveParamsShapes;

impl LiveParamsShapes {
    /// The shape of `Mute`, built once and shared by every instance.
    pub fn mute_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        builder.freeze().expect("the mute device freezes")
    }
}
