//! The devices of the solver target `lifecycle`, one type per device.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::FunctionIndex;
use piperine_abi::shape::specification::{ContinuousPinSpecification, Linkage};

use crate::examples::ShapeParts;

/// The shape of `Counted` and `Failing`: one port and no param.
pub static SHAPE: OnceLock<SharedShape> = OnceLock::new();
/// The creations `Counted` has seen in this process.
pub static CREATES: AtomicUsize = AtomicUsize::new(0);
/// The destructions `Counted` has seen in this process.
pub static DESTROYS: AtomicUsize = AtomicUsize::new(0);
static COUNTED: OnceLock<RawDeviceType> = OnceLock::new();

/// Counts its creations and its destruction.
pub struct Counted;

impl Drop for Counted {
    fn drop(&mut self) {
        DESTROYS.fetch_add(1, Ordering::SeqCst);
    }
}

impl DeviceImplementation for Counted {
    fn default_shape() -> &'static SharedShape {
        LifecycleShapes::shared()
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        CREATES.fetch_add(1, Ordering::SeqCst);
        Ok((Counted, LifecycleShapes::shared().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

/// The creations `Failing` has been asked for in this process.
pub static FAIL_CREATES: AtomicUsize = AtomicUsize::new(0);
static FAILING: OnceLock<RawDeviceType> = OnceLock::new();

/// Fails at creation.
pub struct Failing;

impl DeviceImplementation for Failing {
    fn default_shape() -> &'static SharedShape {
        LifecycleShapes::shared()
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        FAIL_CREATES.fetch_add(1, Ordering::SeqCst);
        Err(Fault::new(1, "test setup error"))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

impl Counted {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Counted>(&COUNTED, "Counted")
    }
}

impl Failing {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Failing>(&FAILING, "Failing")
    }
}

/// The shapes the `lifecycle` devices are built from.
pub struct LifecycleShapes;

impl LifecycleShapes {
    /// The shape of the shape fixture, built once and shared by every instance.
    pub fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        builder.freeze().expect("the lifecycle shape freezes")
    }

    /// The shape `build` makes, built the first time and kept in `slot` so every instance shares it.
    pub fn shared() -> &'static SharedShape {
        ShapeParts::shape_of(&SHAPE, LifecycleShapes::shape)
    }
}
