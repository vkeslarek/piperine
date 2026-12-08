//! The D flip-flop, written with the attributes: `dff`, the fixture `DataFlipFlop` of `piperine-device-fixtures`.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, LOW};
use piperine_abi::lens::{CommitSiteHandle, FunctionFrameLens, ReactionFrameLens};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{DiscretePinIndex, EventPinIndex, FunctionIndex, ReactionIndex};
use piperine_abi_macros::{device_code, shape_tables};

/// Where each entry of the flip-flop's shape is.
#[shape_tables]
pub struct FlipFlopTables {
    #[discrete_pin(name = "clk", linkage = port(0), layout = BIT)]
    clock: DiscretePinIndex,
    #[discrete_pin(name = "d", linkage = port(1), layout = BIT)]
    data: DiscretePinIndex,
    #[discrete_pin(name = "q", linkage = port(2), layout = BIT, initial_value = LOW)]
    stored: DiscretePinIndex,
    #[event_pin(linkage = private)]
    rise: EventPinIndex,
}

/// The D flip-flop of the corpus, its shape and its code declared by attribute.
pub struct FlipFlopTwin;

#[device_code(tables = FlipFlopTables)]
impl FlipFlopTwin {
    /// Fires `rise` when the clock goes from low to high.
    #[function(name = "rise")]
    fn sense_edge(
        &self,
        #[read(discrete_pin_value(tables.clock))] now: u8,
        #[read(discrete_pin_previous(tables.clock))] previous: u8,
        #[read(discrete_pin_changed(tables.clock))] changed: u8,
        #[write(event_pin_fired(tables.rise))] fired: &mut u8,
    ) -> Result<(), Fault> {
        *fired = u8::from(changed == 1 && now == 1 && previous == 0);
        Ok(())
    }

    /// Stores the data on the rising edge, with no delay.
    #[reaction(triggering_events(tables.rise))]
    fn sample(
        &self,
        #[read(discrete_pin_value(tables.data))] data: u8,
        #[commit_site(discrete_pin_value(tables.stored), length = 1)] stored: CommitSiteHandle<'_, '_>,
    ) -> Result<ReactionOutcome, Fault> {
        stored.commit(&data, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

impl FlipFlopTwin {
    /// The shape every flip-flop shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let tables = FlipFlopTables::declare(&mut builder);
        Self::declare_code(&mut builder, &tables);
        builder.freeze().expect("the flip-flop twin freezes")
    }
}

impl DeviceImplementation for FlipFlopTwin {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(FlipFlopTwin::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((FlipFlopTwin, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        self.evaluate_function(function, frame)
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        self.run_reaction(reaction, frame)
    }
}
