//! The devices of the solver target `abi_ac`, one type per device.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::BYTE;
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex};
use piperine_abi::shape::specification::{CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, Linkage, ReactionSpecification};

use crate::examples::ShapeParts;

/// The reactions `Spy` has run in this process.
pub static REACTIONS: AtomicUsize = AtomicUsize::new(0);

/// A device with a reaction on `START` that counts its runs: pins start=0 (GLOBAL START),
/// log=1 (PRIVATE BYTE); reaction 0 on [start] writes [S0 {log}].
pub struct Spy;
static SPY_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Spy {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, AbiAcShapes::spy_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Spy, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        REACTIONS.fetch_add(1, Ordering::SeqCst);
        frame.commit_site(CommitSiteIndex::at(0)).commit(&1u8, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

impl Spy {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Spy>(&SPY_MODULE, "Spy")
    }
}

/// The shapes the `abi_ac` devices are built from.
pub struct AbiAcShapes;

impl AbiAcShapes {
    /// The shape of `Spy`, built once and shared by every instance.
    pub fn spy_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()));
        let log = builder.discrete_pin(DiscretePinSpecification::new("log", &BYTE, Linkage::private()));
        let mut run = ReactionSpecification::new("run").origin("abi_ac.rs");
        run.triggered_by(start);
        run.commit_site(CommitSiteSpecification::discrete_pin(log, 0, 1));
        builder.reaction(run);
        builder.freeze().expect("the spy freezes")
    }
}
