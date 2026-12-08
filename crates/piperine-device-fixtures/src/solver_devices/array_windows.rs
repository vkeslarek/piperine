//! The devices of the solver target `array_windows`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, BYTE};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{RawDeviceType, aspect};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition};
use piperine_abi::shape::specification::{CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, Linkage, Read, ReactionSpecification};

use crate::examples::ShapeParts;

/// Writes `1` to its scalar pin `bit` when `go` fires; the digital engine's `array_nets` target binds it to one element of an array net.
pub struct Poker;
static POKER: OnceLock<RawDeviceType> = OnceLock::new();

impl Poker {
    /// pins: `bit` (0, `BIT`), `go` (1, event); reaction 0 on `go` writes statement 0 on `bit`.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let bit = builder.discrete_pin(DiscretePinSpecification::new("bit", &BIT, Linkage::port(0)));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::private()));
        let mut poke = ReactionSpecification::new("poke");
        poke.triggered_by(go);
        poke.commit_site(CommitSiteSpecification::discrete_pin(bit, 0, 1));
        builder.reaction(poke);
        builder.freeze().expect("the poker freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Poker>(&POKER, "poker")
    }
}

impl DeviceImplementation for Poker {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Poker::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Poker, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        frame.commit_site(CommitSiteIndex::at(0)).commit(&1u8, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// On `go`, counts the elements of its array pin `mem` (four elements, read whole) that are `1` into `sum`.
pub struct Summer;
static SUMMER: OnceLock<RawDeviceType> = OnceLock::new();

impl Summer {
    /// pins: `mem` (0, `BIT`, 4 elements), `go` (1, event), `sum` (2, `BYTE`).
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let mem = builder.discrete_pin(DiscretePinSpecification::new("mem", &BIT, Linkage::port(0)).element_count(4));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::private()));
        let sum = builder.discrete_pin(DiscretePinSpecification::new("sum", &BYTE, Linkage::port(1)));
        let mut total = ReactionSpecification::new("sum");
        total.triggered_by(go);
        total.read_array(Read::discrete_pin_value(mem));
        total.commit_site(CommitSiteSpecification::discrete_pin(sum, 0, 1));
        builder.reaction(total);
        builder.freeze().expect("the summer freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Summer>(&SUMMER, "summer")
    }
}

impl DeviceImplementation for Summer {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Summer::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Summer, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let view = frame.array(ReadPosition::at(0))?;
        let ones = (0..view.element_count).filter(|element| view.element(*element, aspect::DISCRETE_PIN_VALUE) == Some(&[1][..])).count();
        frame.commit_site(CommitSiteIndex::at(0)).commit(&(ones as u8), 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}
