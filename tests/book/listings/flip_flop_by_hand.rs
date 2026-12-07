//! The D flip-flop of the Book's chapter "Writing a device", written by hand: a digital function that fires an event,
//! a reaction that commits, and `Clocked`, which clocks one in a small circuit and reads its output.

// listing imports
use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, PlainOldData, ReactionOutcome};
use piperine_abi::layout::{BIT, LOW};
use piperine_abi::lens::{CommitSiteHandle, FunctionFrameLens, ReactionFrameLens};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, ReactionSpecification, Read, Write,
};
// end listing

use piperine_abi::raw::RawDeviceType;
use piperine_device_fixtures::digital::Timer;
use piperine_solver::prelude::{AnalysisContext, BindPort, CircuitBuilder, ParamValue, TransientAnalysisOptions};

// listing tables
/// A D flip-flop. Its stored bit is the pin `q`, so it keeps nothing itself.
pub struct FlipFlop;

/// Where each entry of a flip-flop's shape is.
pub struct FlipFlopTables {
    clock: DiscretePinIndex,
    data: DiscretePinIndex,
    stored: DiscretePinIndex,
    rise: EventPinIndex,
}

impl FlipFlopTables {
    /// Adds the pins of a flip-flop to `shape`: three bits on ports, and an event pin of its own.
    fn declare(shape: &mut ShapeBuilder) -> FlipFlopTables {
        let clock = shape.discrete_pin(DiscretePinSpecification::new("clk", &BIT, Linkage::port(0)));
        let data = shape.discrete_pin(DiscretePinSpecification::new("d", &BIT, Linkage::port(1)));
        let stored = shape.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(2)).initial_value(LOW.as_bytes()));
        let rise = shape.event_pin(EventPinSpecification::new("rise", Linkage::private()));
        FlipFlopTables { clock, data, stored, rise }
    }
}
// end listing

// listing function
impl FlipFlop {
    /// Fires `rise` when the clock goes from low to high.
    fn sense_edge(&self, now: u8, previous: u8, changed: u8, fired: &mut u8) -> Result<(), Fault> {
        *fired = u8::from(changed == 1 && now == 1 && previous == 0);
        Ok(())
    }

    /// What `sense_edge` reads and writes.
    fn sense_edge_specification(tables: &FlipFlopTables) -> FunctionSpecification<'static> {
        let mut specification = FunctionSpecification::new("rise");
        specification.read::<u8>(Read::discrete_pin_value(tables.clock));
        specification.read::<u8>(Read::discrete_pin_previous(tables.clock));
        specification.read::<u8>(Read::discrete_pin_changed(tables.clock));
        specification.write::<u8>(Write::event_pin_fired(tables.rise));
        specification
    }

    /// Unpacks the frame of `sense_edge`, calls it and stores its result.
    fn sense_edge_from_frame(&self, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let now = frame.read::<u8>(ReadPosition::at(0))?;
        let previous = frame.read::<u8>(ReadPosition::at(1))?;
        let changed = frame.read::<u8>(ReadPosition::at(2))?;
        let mut fired = u8::default();
        self.sense_edge(now, previous, changed, &mut fired)?;
        frame.write(WritePosition::at(0), &fired)
    }
}
// end listing

// listing reaction
impl FlipFlop {
    /// Stores the data on the rising edge, with no delay.
    fn sample(&self, data: u8, stored: CommitSiteHandle<'_, '_>) -> Result<ReactionOutcome, Fault> {
        stored.commit(&data, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }

    /// What `sample` is triggered by, reads and commits to.
    fn sample_specification(tables: &FlipFlopTables) -> ReactionSpecification<'static> {
        let mut specification = ReactionSpecification::new("sample");
        specification.triggered_by(tables.rise);
        specification.read::<u8>(Read::discrete_pin_value(tables.data));
        specification.commit_site(CommitSiteSpecification::discrete_pin(tables.stored, 0, 1));
        specification
    }

    /// Unpacks the frame of `sample` and calls it.
    fn sample_from_frame(&self, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let data = frame.read::<u8>(ReadPosition::at(0))?;
        let stored = frame.commit_site(CommitSiteIndex::at(0));
        self.sample(data, stored)
    }
}
// end listing

// listing wiring
impl FlipFlop {
    /// The position of `sense_edge` among the functions of the shape.
    const SENSE_EDGE: FunctionIndex = FunctionIndex::at(0);
    /// The position of `sample` among the reactions of the shape.
    const SAMPLE: ReactionIndex = ReactionIndex::at(0);

    /// Adds the code of a flip-flop to `shape`: its function, then its reaction.
    fn declare_code(shape: &mut ShapeBuilder, tables: &FlipFlopTables) {
        shape.function(FlipFlop::sense_edge_specification(tables));
        shape.reaction(FlipFlop::sample_specification(tables));
    }

    /// Runs the function at `function`.
    fn evaluate_function(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function {
            FlipFlop::SENSE_EDGE => self.sense_edge_from_frame(frame),
            other => Err(Fault::unknown_function(other)),
        }
    }

    /// Runs the reaction at `reaction`.
    fn run_reaction(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        match reaction {
            FlipFlop::SAMPLE => self.sample_from_frame(frame),
            other => Err(Fault::unknown_reaction(other)),
        }
    }
}

impl FlipFlop {
    /// The shape every flip-flop shares.
    fn shape() -> SharedShape {
        let mut shape = ShapeBuilder::new();
        let tables = FlipFlopTables::declare(&mut shape);
        FlipFlop::declare_code(&mut shape, &tables);
        shape.freeze().expect("the flip-flop's shape follows the rules")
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
// end listing

impl FlipFlop {
    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<FlipFlop>("FlipFlop"))
    }
}

// listing clocked
/// A flip-flop between a clock and a data input, run for a while.
pub struct Clocked;

impl Clocked {
    /// The value of `q` at `stop` seconds when `flip_flop` is clocked by a net that rises at 1 us and is given data
    /// that rises at 0.9 us: the two come from timers of the shared test devices, which toggle every `half` seconds.
    pub fn output_at(flip_flop: &'static RawDeviceType, stop: f64) -> u8 {
        let mut builder = CircuitBuilder::new("clocked");
        let net = |name: &str| BindPort::Net(name.to_string());
        builder.device(Timer::module(), "clock", &[("half", ParamValue::Real(1.0e-6))], &[net("clk")]);
        builder.device(Timer::module(), "data", &[("half", ParamValue::Real(0.9e-6))], &[net("d")]);
        builder.device(flip_flop, "flip_flop", &[], &[net("clk"), net("d"), net("q")]);
        let mut circuit = builder.build().expect("the circuit binds");
        circuit.transient(TransientAnalysisOptions::new(stop, 1.0e-7), AnalysisContext::default()).expect("the analysis starts").solve().expect("the run solves");
        let bound = circuit.bound();
        bound.digital.read(bound.names.nets["net:q"])[0]
    }
}
// end listing
