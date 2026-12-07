//! The D flip-flop of the Book's chapter "Writing a device", written with the attributes.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, LOW};
use piperine_abi::lens::{CommitSiteHandle, FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{DiscretePinIndex, EventPinIndex, FunctionIndex, ReactionIndex};
use piperine_abi_macros::{device_code, shape_tables};

// listing code
/// A D flip-flop. Its stored bit is the pin `q`.
pub struct FlipFlop;

/// Where each entry of a flip-flop's shape is.
#[shape_tables]
pub struct FlipFlopTables {
    #[discrete_pin(linkage = port(0), layout = BIT)]
    clk: DiscretePinIndex,
    #[discrete_pin(linkage = port(1), layout = BIT)]
    d: DiscretePinIndex,
    #[discrete_pin(linkage = port(2), layout = BIT, initial_value = LOW)]
    q: DiscretePinIndex,
    #[event_pin(linkage = private)]
    rise: EventPinIndex,
}

#[device_code(tables = FlipFlopTables)]
impl FlipFlop {
    /// Fires `rise` in the microstep in which the clock goes from low to high.
    #[function]
    fn rising_edge(
        &self,
        #[read(discrete_pin_value(tables.clk))] now: u8,
        #[read(discrete_pin_previous(tables.clk))] before: u8,
        #[read(discrete_pin_changed(tables.clk))] changed: u8,
        #[write(event_pin_fired(tables.rise))] fired: &mut u8,
    ) -> Result<(), Fault> {
        *fired = u8::from(changed == 1 && now == 1 && before == 0);
        Ok(())
    }

    /// At a rising edge, asks for `q` to take the value of `d`.
    #[reaction(triggering_events(tables.rise))]
    fn capture(
        &self,
        #[read(discrete_pin_value(tables.d))] d: u8,
        #[commit_site(discrete_pin_value(tables.q), length = 1)] q: CommitSiteHandle<'_, '_>,
    ) -> Result<ReactionOutcome, Fault> {
        q.commit(&d, 0.0)?;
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
