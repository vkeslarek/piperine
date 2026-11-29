//! The devices of the solver target `solver_entry`, one type per device.

use std::result::Result;
use std::sync::{Arc, OnceLock};
use piperine_abi::device::{Device, DeviceEval, Fault, DeviceValues};
use piperine_abi::raw::{CallModule, RawShape, role};
use piperine_abi::shape::{PinSpec, ShapeBuffer, ShapeRef};
use piperine_abi::thunk::module;

/// A device whose creation fails: the error reaches the host at build.
pub struct BadElement;
static BAD_SHAPE: OnceLock<ShapeRef> = OnceLock::new();
static BAD: OnceLock<CallModule> = OnceLock::new();

impl Device for BadElement {
    fn prototype() -> &'static RawShape<'static> {
        BAD_SHAPE.get_or_init(SolverEntryShapes::bad_shape).shape()
    }
    fn create(_: &DeviceValues<'_>) -> Result<(Self, ShapeRef), Fault> {
        let _ = Arc::clone(BAD_SHAPE.get_or_init(SolverEntryShapes::bad_shape));
        Err(Fault::new(1, "setup error"))
    }
    fn eval(&self, _k: u32, _cx: &mut DeviceEval) -> Result<(), Fault> {
        Ok(())
    }
}
impl BadElement {
    /// The module of the device, built once.
    pub fn module() -> &'static CallModule {
        BAD.get_or_init(|| module::<BadElement>("BadElement"))
    }
}

/// The shapes the `solver_entry` devices are built from.
pub struct SolverEntryShapes;

impl SolverEntryShapes {
    /// The shape of `BadElement`, built once and shared by every instance.
    pub fn bad_shape() -> ShapeRef {
        let mut s = ShapeBuffer::new();
        s.pin(PinSpec::continuous("p", role::PORT));
        s.freeze()
    }
}
