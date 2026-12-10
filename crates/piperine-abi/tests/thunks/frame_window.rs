//! The lenses over the raw frame (ABI §8.1.3, §8.4, §8.5): a thunk lends a lens the frame's pointer lists and cuts
//! one buffer per access; a read or a write past the frame is the fault it always was, through the handle.

use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, F64};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{RawDeviceType, status};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, ReactionSpecification, Read, Write};
use piperine_device_fixtures::examples::ShapeParts;

/// A device whose every entry reaches past its frame.
///
/// discrete pins: a=0 (parameter F64), q=1 (port BIT); event pins: e=0 (private);
/// fn 0 "read_past": reads [a] writes [q], reads read 5; fn 1 "write_past": reads [a] writes [q], writes write 3;
/// reaction 0 "react_past": on [e] reads [a], reads read 2.
struct OutOfFrame;

impl OutOfFrame {
    /// The shape of the device type.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.discrete_pin(DiscretePinSpecification::new("a", &F64, Linkage::parameter()));
        let q = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(0)));
        let e = builder.event_pin(EventPinSpecification::new("e", Linkage::private()));
        for name in ["read_past", "write_past"] {
            let mut function = FunctionSpecification::new(name);
            function.read::<f64>(Read::discrete_pin_value(a));
            function.write::<u8>(Write::discrete_pin_value(q));
            builder.function(function);
        }
        let mut reaction = ReactionSpecification::new("react_past");
        reaction.triggered_by(e);
        reaction.read::<f64>(Read::discrete_pin_value(a));
        builder.reaction(reaction);
        builder.freeze().expect("the shape freezes")
    }

    /// The device type.
    fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        ShapeParts::module_of::<OutOfFrame>(&DEVICE_TYPE, "out_of_frame")
    }
}

impl DeviceImplementation for OutOfFrame {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, OutOfFrame::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((OutOfFrame, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => frame.read::<f64>(ReadPosition::at(5)).map(|_| ()),
            _ => frame.write(WritePosition::at(3), &1u8),
        }
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        frame.read::<f64>(ReadPosition::at(2)).map(|_| ReactionOutcome::Continue)
    }
}

#[test]
fn a_position_past_the_frame_is_the_fault_of_before() {
    let mut handle = DeviceHandle::create(OutOfFrame::device_type(), &[]).expect("create");
    let a = 1.0f64.to_le_bytes();
    let mut q = [0u8; 1];

    let read = handle.evaluate(0, &[&a], &mut [&mut q], &[], &mut []).expect_err("a read past the frame");
    let write = handle.evaluate(1, &[&a], &mut [&mut q], &[], &mut []).expect_err("a write past the frame");
    let react = handle.react(0, &[&a], &mut |_| status::OK).expect_err("a reaction's read past the frame");

    assert_eq!((read.status, read.message.as_str()), (status::FAULT, "read 5 does not exist: the call has 1 reads"));
    assert_eq!((write.status, write.message.as_str()), (status::FAULT, "write 3 does not exist: the function has 1"));
    assert_eq!((react.status, react.message.as_str()), (status::FAULT, "read 2 does not exist: the call has 1 reads"));
}
