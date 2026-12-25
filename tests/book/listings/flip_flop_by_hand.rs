//! The D flip-flop of the Book's chapter "Writing a device", written by hand: the same device as
//! `flip_flop_with_attributes`. `Clocked` clocks one in a small circuit and reads its output.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, PlainOldData, ReactionOutcome};
use piperine_abi::layout::{BIT, LOW};
use piperine_abi::lens::{CommitSiteHandle, FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage, ReactionSpecification, Read, Write,
};
use piperine_device_fixtures::digital::Timer;
use piperine_solver::prelude::NetKey;
use piperine_solver::prelude::{AnalysisContext, BindPort, CircuitBuilder, ParamValue, TransientAnalysisOptions};

/// A D flip-flop. Its stored bit is the pin `q`.
pub struct FlipFlop;

/// Where each entry of a flip-flop's shape is.
pub struct FlipFlopTables {
    clk: DiscretePinIndex,
    d: DiscretePinIndex,
    q: DiscretePinIndex,
    rise: EventPinIndex,
}

impl FlipFlopTables {
    /// Adds the pins of a flip-flop to `shape`.
    fn declare(shape: &mut ShapeBuilder) -> FlipFlopTables {
        let clk = shape.discrete_pin(DiscretePinSpecification::new("clk", &BIT, Linkage::port(0)));
        let d = shape.discrete_pin(DiscretePinSpecification::new("d", &BIT, Linkage::port(1)));
        let q = shape.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(2)).initial_value(LOW.as_bytes()));
        let rise = shape.event_pin(EventPinSpecification::new("rise", Linkage::private()));
        FlipFlopTables { clk, d, q, rise }
    }
}

impl FlipFlop {
    /// Fires `rise` in the microstep in which the clock goes from low to high.
    fn rising_edge(&self, now: u8, before: u8, changed: u8, fired: &mut u8) -> Result<(), Fault> {
        *fired = u8::from(changed == 1 && now == 1 && before == 0);
        Ok(())
    }

    /// At a rising edge, asks for `q` to take the value of `d`.
    fn capture(&self, d: u8, q: CommitSiteHandle<'_, '_>) -> Result<ReactionOutcome, Fault> {
        q.commit(&d, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }

    /// What `rising_edge` reads and writes.
    fn rising_edge_specification(tables: &FlipFlopTables) -> FunctionSpecification<'static> {
        let mut specification = FunctionSpecification::new("rising_edge");
        specification.read::<u8>(Read::discrete_pin_value(tables.clk));
        specification.read::<u8>(Read::discrete_pin_previous(tables.clk));
        specification.read::<u8>(Read::discrete_pin_changed(tables.clk));
        specification.write::<u8>(Write::event_pin_fired(tables.rise));
        specification
    }

    /// Unpacks the frame of `rising_edge`, calls it and stores its result.
    fn rising_edge_from_frame(&self, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let now = frame.read::<u8>(ReadPosition::at(0))?;
        let before = frame.read::<u8>(ReadPosition::at(1))?;
        let changed = frame.read::<u8>(ReadPosition::at(2))?;
        let mut fired = u8::default();
        self.rising_edge(now, before, changed, &mut fired)?;
        frame.write(WritePosition::at(0), &fired)
    }

    /// The position of `rising_edge` in `functions`.
    const RISING_EDGE: FunctionIndex = FunctionIndex::at(0);
    /// The position of `capture` in `reactions`.
    const CAPTURE: ReactionIndex = ReactionIndex::at(0);

    /// Adds the code of a flip-flop to `shape`: its function, then its reaction.
    fn declare_code(shape: &mut ShapeBuilder, tables: &FlipFlopTables) {
        shape.function(FlipFlop::rising_edge_specification(tables));
        shape.reaction(FlipFlop::capture_specification(tables));
    }

    /// Runs the function at `function`.
    fn evaluate_function(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function {
            FlipFlop::RISING_EDGE => self.rising_edge_from_frame(frame),
            other => Err(Fault::unknown_function(other)),
        }
    }

    /// Runs the reaction at `reaction`.
    fn run_reaction(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        match reaction {
            FlipFlop::CAPTURE => self.capture_from_frame(frame),
            other => Err(Fault::unknown_reaction(other)),
        }
    }

    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<FlipFlop>("FlipFlop"))
    }
}

// listing reaction
impl FlipFlop {
    /// What `capture` is triggered by, reads and may commit to.
    fn capture_specification(tables: &FlipFlopTables) -> ReactionSpecification<'static> {
        let mut specification = ReactionSpecification::new("capture");
        specification.triggered_by(tables.rise);
        specification.read::<u8>(Read::discrete_pin_value(tables.d));
        specification.commit_site(CommitSiteSpecification::discrete_pin(tables.q, 0, 1));
        specification
    }

    /// Unpacks the frame of `capture` and calls it.
    fn capture_from_frame(&self, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let d = frame.read::<u8>(ReadPosition::at(0))?;
        let q = frame.commit_site(CommitSiteIndex::at(0));
        self.capture(d, q)
    }
}
// end listing

// listing wiring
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
        bound.digital.read(bound.names.nets[&NetKey::Wire("q".into())])[0]
    }
}
