//! The hand-written cosim device with real ports: `level` in and `held` out. Its reaction is `IRREVERSIBLE`, as a cosim device's must be, and commits
//! twice `level` on `held` each time `level` changes: a derivative of 2 that a host may not take, since the reaction may be called once only.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceFactory, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::F64;
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{RawDeviceType, RawLibrary};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, Read, ReactionSpecification, Write,
};

/// The factory of the device: its shape, built at the first use.
///
/// pins: `level` = 0 (`PORT F64`), `held` = 1 (`PORT F64`, initial 0); the private event `moved`.
/// function 0 `moved`: reads [`level` changed], writes [`moved`].
/// reaction 0 `double`, `IRREVERSIBLE`: on [`moved`], reads [`level`], commits [`held`].
pub struct DoubledLevel {
    /// The shape.
    shape: OnceLock<SharedShape>,
}

/// The one factory.
static DOUBLED: DoubledLevel = DoubledLevel { shape: OnceLock::new() };

impl DoubledLevel {
    /// The name of the device type.
    pub const DEVICE_NAME: &'static str = "doubled_level";

    /// The library of the device alone, built against this revision.
    pub fn library() -> &'static RawLibrary {
        static DEVICE_TYPES: OnceLock<[RawDeviceType; 1]> = OnceLock::new();
        static LIBRARY: OnceLock<RawLibrary> = OnceLock::new();
        LIBRARY.get_or_init(|| RawLibrary::revised("cosim_level", DEVICE_TYPES.get_or_init(|| [RawDeviceType::made_by(Self::DEVICE_NAME, &DOUBLED)])))
    }

    /// The shape of the device.
    fn frozen() -> SharedShape {
        static ZERO: [u8; 8] = 0.0_f64.to_le_bytes();
        let mut builder = ShapeBuilder::new();
        let level = builder.discrete_pin(DiscretePinSpecification::new("level", &F64, Linkage::port(0)).origin("level"));
        let held = builder.discrete_pin(DiscretePinSpecification::new("held", &F64, Linkage::port(1)).origin("held").initial_value(&ZERO));
        let moved = builder.event_pin(EventPinSpecification::new("moved", Linkage::private()).origin("moved"));
        let mut change = FunctionSpecification::new("moved").origin("moved");
        change.read::<u8>(Read::discrete_pin_changed(level));
        change.write::<u8>(Write::event_pin_fired(moved));
        builder.function(change);
        let mut double = ReactionSpecification::new("double").origin("double");
        double.triggered_by(moved);
        double.irreversible();
        double.read::<f64>(Read::discrete_pin_value(level));
        double.commit_site(CommitSiteSpecification::discrete_pin(held, 0, F64.size));
        builder.reaction(double);
        builder.freeze().unwrap_or_else(|refused| panic!("the doubled level's shape freezes: {refused}"))
    }
}

/// An instance: the device keeps nothing between its calls.
pub struct DoubledLevelInstance;

impl DeviceFactory for DoubledLevel {
    type Instance = DoubledLevelInstance;

    fn default_shape(&self) -> &SharedShape {
        self.shape.get_or_init(DoubledLevel::frozen)
    }

    fn create(&self, _values: &ParameterValues<'_>) -> Result<(DoubledLevelInstance, SharedShape), Fault> {
        Ok((DoubledLevelInstance, self.default_shape().clone()))
    }

    fn evaluate(_instance: &DoubledLevelInstance, _function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let changed = frame.read::<u8>(ReadPosition::at(0))?;
        frame.write(WritePosition::at(0), &changed)
    }

    fn react(_instance: &DoubledLevelInstance, _reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let level = frame.read::<f64>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&(2.0 * level), 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_abi::raw::reaction_flag;

    #[test]
    fn the_shape_freezes_and_its_reaction_is_irreversible() {
        let shape = DoubledLevel::frozen();
        assert!(shape.raw().reactions.iter().all(|reaction| reaction.flags & reaction_flag::IRREVERSIBLE != 0), "a cosim device's reaction");
        assert_eq!(DoubledLevel::library().device_types.len(), 1, "the library holds the device alone");
    }
}
