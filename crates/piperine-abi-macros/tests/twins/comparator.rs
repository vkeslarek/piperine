//! The comparator, written with the attributes: `Comparator`, the fixture of `piperine-device-fixtures`.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, HIGH, LOW};
use piperine_abi::lens::{CommitSiteHandle, FunctionFrameLens, ReactionFrameLens};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, ReactionIndex};
use piperine_abi_macros::{device_code, shape_tables};

/// Where each entry of the comparator's shape is.
#[shape_tables]
pub struct ComparatorTables {
    #[continuous_pin(name = "inp", linkage = port(0))]
    positive_input: ContinuousPinIndex,
    #[continuous_pin(name = "inn", linkage = port(1))]
    negative_input: ContinuousPinIndex,
    #[discrete_pin(name = "out", linkage = port(2), layout = BIT, initial_value = LOW)]
    output: DiscretePinIndex,
    #[event_pin(name = "up", linkage = private)]
    rising_event: EventPinIndex,
    #[event_pin(name = "down", linkage = private)]
    falling_event: EventPinIndex,
    #[crossing(name = "up", event_pin = rising_event)]
    rising: CrossingIndex,
    #[crossing(name = "down", event_pin = falling_event)]
    falling: CrossingIndex,
}

/// The comparator of the corpus, its shape and its code declared by attribute.
pub struct ComparatorTwin;

#[device_code(tables = ComparatorTables)]
impl ComparatorTwin {
    /// The error of the inputs, which crosses zero upward as `rising` and downward as `falling`.
    #[function(name = "e")]
    fn error(
        &self,
        #[read(continuous_pin_value(tables.positive_input))] positive: f64,
        #[read(continuous_pin_value(tables.negative_input))] negative: f64,
        #[write(crossing_value(tables.rising))] upward: &mut f64,
        #[write(crossing_value(tables.falling))] downward: &mut f64,
        #[partials(of = upward, against(positive, negative))] upward_gradient: &mut [f64; 2],
        #[partials(of = downward, against(positive, negative))] downward_gradient: &mut [f64; 2],
    ) -> Result<(), Fault> {
        let difference = positive - negative;
        *upward = difference;
        *downward = -difference;
        *upward_gradient = [1.0, -1.0];
        *downward_gradient = [-1.0, 1.0];
        Ok(())
    }

    /// Drives the output high when the error crosses upward.
    #[reaction(triggering_events(tables.rising_event))]
    fn up(
        &self,
        #[commit_site(discrete_pin_value(tables.output), length = 1)] output: CommitSiteHandle<'_, '_>,
    ) -> Result<ReactionOutcome, Fault> {
        output.commit(&HIGH, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }

    /// Drives the output low when the error crosses downward.
    #[reaction(triggering_events(tables.falling_event))]
    fn down(
        &self,
        #[commit_site(discrete_pin_value(tables.output), length = 1)] output: CommitSiteHandle<'_, '_>,
    ) -> Result<ReactionOutcome, Fault> {
        output.commit(&LOW, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

impl ComparatorTwin {
    /// The shape every comparator shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let tables = ComparatorTables::declare(&mut builder);
        Self::declare_code(&mut builder, &tables);
        builder.freeze().expect("the comparator twin freezes")
    }
}

impl DeviceImplementation for ComparatorTwin {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(ComparatorTwin::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ComparatorTwin, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        self.evaluate_function(function, frame)
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        self.run_reaction(reaction, frame)
    }
}
