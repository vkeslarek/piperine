//! The devices of the solver target `protocol_transient`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::BIT;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{DiscretePinFlag, DiscretePinSpecification, FunctionSpecification, Linkage, Read, Write};

use crate::examples::ShapeParts;

/// A function that never settles on its own net: it writes the inverse of the level it reads.
/// Bound with `a` and `y` on one `RELAX` net it relaxes forever.
///
/// pins: a=0 (PORT BIT); y=1 (PORT BIT, RELAX).  fn 0 "flip": reads [a] writes [y]
pub struct Flipper;
static FLIPPER: OnceLock<RawDeviceType> = OnceLock::new();

impl Flipper {
    /// The shape every `Flipper` shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.discrete_pin(DiscretePinSpecification::new("a", &BIT, Linkage::port(0)));
        let y = builder.discrete_pin(DiscretePinSpecification::new("y", &BIT, Linkage::port(1)).flag(DiscretePinFlag::RelaxedLoopAllowed));
        let mut flip = FunctionSpecification::new("flip").origin("protocol_transient.rs");
        flip.read::<u8>(Read::discrete_pin_value(a));
        flip.write::<u8>(Write::discrete_pin_value(y));
        builder.function(flip);
        builder.freeze().expect("the flipper freezes")
    }
}

impl DeviceImplementation for Flipper {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Flipper::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Flipper, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let level = frame.read::<u8>(ReadPosition::at(0))? == 0;
        frame.write(WritePosition::at(0), &(level as u8))
    }
}

impl Flipper {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Flipper>(&FLIPPER, "Flipper")
    }
}
