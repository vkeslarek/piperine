//! The devices of the solver target `settled_value`, one type per device.

use std::cell::Cell as StdCell;
use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "settled_value.rs";

thread_local! {
    /// How many times `SettledWatch` has reacted in this thread.
    pub static FIRED: StdCell<u32> = const { StdCell::new(0) };
}

/// pins: x=0 (PORT BIT, init LOW); go=1 (PORT event)
/// reaction 0: on [go] writes [S0 {x}, S1 {x}]; x <- HIGH; x <- LOW, no delay
pub struct TwoWrites;
static TW: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for TwoWrites {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SettledValueShapes::two_writes_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((TwoWrites, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 0.0)?;
        frame.commit_site(CommitSiteIndex::at(1)).commit(&LOW, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// pins: x=0 (PORT BIT); flip=1 (PRIVATE event)
/// fn 0: reads [x.CHANGED] writes [flip.CHANGED];  reaction 0: on [flip] counts
pub struct SettledWatch;
static W: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for SettledWatch {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SettledValueShapes::write_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SettledWatch, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let changed = frame.read::<u8>(ReadPosition::at(0))? == 1;
        frame.write(WritePosition::at(0), &(changed as u8))
    }

    fn react(&self, _: ReactionIndex, _: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        FIRED.with(|fired| fired.set(fired.get() + 1));
        Ok(ReactionOutcome::Continue)
    }
}

impl TwoWrites {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<TwoWrites>(&TW, "TwoWrites")
    }
}

impl SettledWatch {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<SettledWatch>(&W, "Watch")
    }
}

/// The shapes the `settled_value` devices are built from.
pub struct SettledValueShapes;

impl SettledValueShapes {
    /// The shape of `TwoWrites`, built once and shared by every instance.
    pub fn two_writes_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let x = builder.discrete_pin(DiscretePinSpecification::new("x", &BIT, Linkage::port(0)).initial_value(&LOW));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(1)));
        let mut two = ReactionSpecification::new("two").origin(ORIGIN);
        two.triggered_by(go);
        two.commit_site(CommitSiteSpecification::discrete_pin(x, 0, 1));
        two.commit_site(CommitSiteSpecification::discrete_pin(x, 0, 1));
        builder.reaction(two);
        builder.freeze().expect("the two-writes device freezes")
    }

    /// The shape of `SettledWatch`, built once and shared by every instance.
    pub fn write_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let x = builder.discrete_pin(DiscretePinSpecification::new("x", &BIT, Linkage::port(0)));
        let flip = builder.event_pin(EventPinSpecification::new("flip", Linkage::private()));
        let mut edge = FunctionSpecification::new("edge").origin(ORIGIN);
        edge.read::<u8>(Read::discrete_pin_changed(x));
        edge.write::<u8>(Write::event_pin_fired(flip));
        builder.function(edge);
        let mut count = ReactionSpecification::new("count").origin(ORIGIN);
        count.triggered_by(flip);
        builder.reaction(count);
        builder.freeze().expect("the settled watch freezes")
    }
}
