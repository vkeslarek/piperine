//! The devices of the solver target `protocol`, module `protocol_host`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::{List, RawDeviceType, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::specification::{DiscretePinSpecification, Linkage};

use crate::examples::ShapeParts;

/// A device with a `SESSION_PARAMETER` pin and a `PARAMETER` pin, both laid out `{ v, known }`.
pub struct KnownFlagDevice;

/// The fields of the layout of both pins.
static KNOWN_FIELDS: [ShapeField; 2] = [
    ShapeField { name: Str::from_static("v"), leaf: leaf::F64, offset: 0, count: 1 },
    ShapeField { name: Str::from_static("known"), leaf: leaf::BOOL, offset: 8, count: 1 },
];

/// The layout of both pins.
static KNOWN_LAYOUT: ShapeLayout = ShapeLayout { size: 16, align: 8, fields: List::from_slice(&KNOWN_FIELDS) };

impl KnownFlagDevice {
    /// The pins `k` (session) and `p` (parameter).
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        builder.discrete_pin(DiscretePinSpecification::new("k", &KNOWN_LAYOUT, Linkage::session_parameter()));
        builder.discrete_pin(DiscretePinSpecification::new("p", &KNOWN_LAYOUT, Linkage::parameter()));
        builder.freeze().expect("the knower shape freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        ShapeParts::module_of::<KnownFlagDevice>(&DEVICE_TYPE, "knower")
    }
}

impl DeviceImplementation for KnownFlagDevice {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(KnownFlagDevice::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((KnownFlagDevice, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}
