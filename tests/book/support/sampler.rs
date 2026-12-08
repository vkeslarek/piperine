//! `Sampler`: a device with a reaction that reads a continuous pin, for the landing of the chapter "The device ABI" that
//! has that cause. It arms an event 1 us after the analysis starts, and the reaction that event triggers reads the
//! potential of its port and commits it to its other port, a net of bytes.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::F64;
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, Linkage, ReactionSpecification, Read,
};

/// A device that samples the potential of its port 1 us after the analysis starts.
pub struct Sampler;

impl Sampler {
    /// The seconds between the start and the sample.
    pub const DELAY: f64 = 1.0e-6;

    /// The reaction that arms the event, triggered by the start of the analysis.
    const ARM: ReactionIndex = ReactionIndex::at(0);
    /// The reaction that samples, triggered by the event.
    const SAMPLE: ReactionIndex = ReactionIndex::at(1);

    /// The shape every sampler shares.
    fn shape() -> SharedShape {
        let mut shape = ShapeBuilder::new();
        let port = shape.continuous_pin(ContinuousPinSpecification::new("port", Linkage::port(0)));
        let held = shape.discrete_pin(DiscretePinSpecification::new("held", &F64, Linkage::port(1)));
        let start = shape.event_pin(EventPinSpecification::new("start", Linkage::start()));
        let tick = shape.event_pin(EventPinSpecification::new("tick", Linkage::private()));
        let mut arm = ReactionSpecification::new("arm");
        arm.triggered_by(start);
        arm.commit_site(CommitSiteSpecification::event_pin(tick));
        shape.reaction(arm);
        let mut sample = ReactionSpecification::new("sample");
        sample.triggered_by(tick);
        sample.read::<f64>(Read::continuous_pin_value(port));
        sample.commit_site(CommitSiteSpecification::discrete_pin(held, 0, 8));
        shape.reaction(sample);
        shape.freeze().expect("the shape of a sampler follows the rules")
    }

    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<Sampler>("Sampler"))
    }
}

impl DeviceImplementation for Sampler {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(Sampler::shape)
    }

    fn create(_values: &ParameterValues<'_>) -> Result<(Sampler, SharedShape), Fault> {
        Ok((Sampler, Sampler::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Err(Fault::unknown_function(function))
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        match reaction {
            Sampler::ARM => frame.commit_site(CommitSiteIndex::at(0)).fire(Sampler::DELAY)?,
            Sampler::SAMPLE => {
                let potential = frame.read::<f64>(ReadPosition::at(0))?;
                frame.commit_site(CommitSiteIndex::at(0)).commit(&potential, 0.0)?;
            }
            other => return Err(Fault::unknown_reaction(other)),
        }
        Ok(ReactionOutcome::Continue)
    }
}
