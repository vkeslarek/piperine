//! The devices of the solver target `digital_settle_subscriber`, one type per device.

use std::cell::RefCell;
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

const ORIGIN: &str = "digital_settle_subscriber.rs";

thread_local! {
    /// `(time, value)` of every `SETTLE` the subscriber saw on this thread.
    pub static SETTLED: RefCell<Vec<(f64, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
}

/// Drives `a` from `LOW` to `HIGH` when `go` fires.
/// pins: a=0 (PORT BIT, init LOW); go=1 (PORT event); reaction 0: on [go] writes [S0 {a}]
pub struct InitialLowSetter;
static SETTER: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for InitialLowSetter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, DigitalSettleSubscriberShapes::setter_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((InitialLowSetter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// An inverter one microstep late: a reaction writes `y <- NOT a` with no
/// delay (due the next microstep), so a reader of both `a` and `y` sees the
/// new `a` beside the old `y` for one microstep (a delta-cycle glitch).
/// pins: a=0 (PORT BIT); y=1 (PORT BIT, init HIGH); flip=2 (PRIVATE event)
/// fn 0 "edge": reads [a.CHANGED] writes [flip.CHANGED]
/// reaction 0: on [flip] reads [a] writes [S0 {y}]
pub struct LagInverter;
static LAG: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for LagInverter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, DigitalSettleSubscriberShapes::lag_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LagInverter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let changed = frame.read::<u8>(ReadPosition::at(0))? == 1;
        frame.write(WritePosition::at(0), &(changed as u8))
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let a = frame.read::<u8>(ReadPosition::at(0))?;
        let y = if a == HIGH[0] { LOW } else { HIGH };
        frame.commit_site(CommitSiteIndex::at(0)).commit(&y, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// Records the value of `c` at every `SETTLE`.
/// pins: settle=0 (GLOBAL SETTLE event); c=1 (PORT BIT)
/// reaction 0 "settled": on [settle] reads [TIME, c]
pub struct Subscriber;
static SUB: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Subscriber {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, DigitalSettleSubscriberShapes::sub_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Subscriber, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let time = frame.read::<f64>(ReadPosition::at(0))?;
        let value = frame.with_bytes(ReadPosition::at(1), |bytes| bytes.to_vec())?;
        SETTLED.with(|settled| settled.borrow_mut().push((time, value)));
        Ok(ReactionOutcome::Continue)
    }
}

impl LagInverter {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<LagInverter>(&LAG, "LagInverter")
    }
}

impl InitialLowSetter {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<InitialLowSetter>(&SETTER, "Setter")
    }
}

impl Subscriber {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Subscriber>(&SUB, "Subscriber")
    }
}

/// The shapes the `digital_settle_subscriber` devices are built from.
pub struct DigitalSettleSubscriberShapes;

impl DigitalSettleSubscriberShapes {
    /// The shape of `InitialLowSetter`, built once and shared by every instance.
    pub fn setter_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.discrete_pin(DiscretePinSpecification::new("a", &BIT, Linkage::port(0)).initial_value(&LOW));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(1)));
        let mut flip = ReactionSpecification::new("flip").origin(ORIGIN);
        flip.triggered_by(go);
        flip.commit_site(CommitSiteSpecification::discrete_pin(a, 0, 1));
        builder.reaction(flip);
        builder.freeze().expect("the initial-low setter freezes")
    }

    /// The shape of `LagInverter`, built once and shared by every instance.
    pub fn lag_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.discrete_pin(DiscretePinSpecification::new("a", &BIT, Linkage::port(0)));
        let y = builder.discrete_pin(DiscretePinSpecification::new("y", &BIT, Linkage::port(1)).initial_value(&HIGH));
        let flip = builder.event_pin(EventPinSpecification::new("flip", Linkage::private()));
        let mut edge = FunctionSpecification::new("edge").origin(ORIGIN);
        edge.read::<u8>(Read::discrete_pin_changed(a));
        edge.write::<u8>(Write::event_pin_fired(flip));
        builder.function(edge);
        let mut invert = ReactionSpecification::new("invert").origin(ORIGIN);
        invert.triggered_by(flip);
        invert.read::<u8>(Read::discrete_pin_value(a));
        invert.commit_site(CommitSiteSpecification::discrete_pin(y, 0, 1));
        builder.reaction(invert);
        builder.freeze().expect("the lag inverter freezes")
    }

    /// The shape of `Subscriber`, built once and shared by every instance.
    pub fn sub_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
        let c = builder.discrete_pin(DiscretePinSpecification::new("c", &BIT, Linkage::port(0)));
        let mut settled = ReactionSpecification::new("settled").origin(ORIGIN);
        settled.triggered_by(settle);
        settled.read::<f64>(Read::time());
        settled.read::<u8>(Read::discrete_pin_value(c));
        builder.reaction(settled);
        builder.freeze().expect("the subscriber freezes")
    }
}
