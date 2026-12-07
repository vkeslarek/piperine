//! The D flip-flop of the Book's chapter "Writing a device", written again with the attributes: the same device as
//! `flip_flop_by_hand`, held to it by the test `the_two_forms_of_a_device_are_one_device`.

// listing imports
use piperine_abi::device::{Fault, ReactionOutcome};
use piperine_abi::layout::{BIT, LOW};
use piperine_abi::lens::CommitSiteHandle;
use piperine_abi::shape::index::{DiscretePinIndex, EventPinIndex};
use piperine_abi_macros::{device_code, shape_tables};
// end listing

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, ParameterValues};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, ReactionIndex};

// listing tables
/// A D flip-flop. Its stored bit is the pin `q`, so it keeps nothing itself.
pub struct FlipFlop;

/// Where each entry of a flip-flop's shape is.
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
// end listing

// listing code
#[device_code(tables = FlipFlopTables)]
impl FlipFlop {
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
// end listing

impl FlipFlop {
    /// The shape every flip-flop shares.
    fn shape() -> SharedShape {
        let mut shape = ShapeBuilder::new();
        let tables = FlipFlopTables::declare(&mut shape);
        FlipFlop::declare_code(&mut shape, &tables);
        shape.freeze().expect("the flip-flop's shape follows the rules")
    }

    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<FlipFlop>("FlipFlop"))
    }
}

impl DeviceImplementation for FlipFlop {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(FlipFlop::shape)
    }

    fn create(_values: &ParameterValues<'_>) -> Result<(FlipFlop, SharedShape), Fault> {
        Ok((FlipFlop, FlipFlop::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        self.evaluate_function(function, frame)
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        self.run_reaction(reaction, frame)
    }
}
