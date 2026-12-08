//! Devices that keep a record of the calls the solver makes on them, for the tests that follow a device through the
//! phases of a simulation. A spy is the device of a listing with one addition: each call is logged before it runs.

use std::sync::{Mutex, MutexGuard, OnceLock};

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::SharedShape;
use piperine_abi::shape::index::{DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition};

use crate::listings::flip_flop_by_hand::FlipFlop;
use crate::listings::resistor_by_hand::Resistor;

/// One call of `evaluate` on a spied resistor: the resistance of the instance, the bytes of the three reads read as
/// reals, and which of the three partials the caller asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct EvaluateCall {
    /// The resistance the instance was created with, which names it.
    pub resistance: f64,
    /// The position of the function in the shape.
    pub function: u32,
    /// The potential of `p`, the potential of `n` and the resistance, as the frame held them.
    pub reads: [f64; 3],
    /// Whether the caller wanted the partial against `p`, against `n` and against `r`.
    pub wanted: [bool; 3],
}

/// The record of the calls on the spied resistors, shared by every instance. A test takes the session first, which
/// clears the record and keeps another test from writing to it.
pub struct CallLog;

impl CallLog {
    /// The calls made since the session began.
    fn calls_cell() -> &'static Mutex<Vec<EvaluateCall>> {
        static CALLS: OnceLock<Mutex<Vec<EvaluateCall>>> = OnceLock::new();
        CALLS.get_or_init(|| Mutex::new(Vec::new()))
    }

    /// Begins a session: waits for the test that holds the log, clears it, and keeps it until the guard is dropped.
    pub fn session() -> MutexGuard<'static, ()> {
        static SERIAL: Mutex<()> = Mutex::new(());
        let guard = SERIAL.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        Self::calls_cell().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
        guard
    }

    /// Adds a call to the record.
    fn record(call: EvaluateCall) {
        Self::calls_cell().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(call);
    }

    /// The calls of the instance created with `resistance`, in the order they were made.
    pub fn calls_of(resistance: f64) -> Vec<EvaluateCall> {
        Self::calls_cell().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter().filter(|call| call.resistance == resistance).cloned().collect()
    }
}

/// The resistor of the chapter, which logs each `evaluate` and then runs the chapter's code.
pub struct SpiedResistor {
    /// The resistance the instance was created with.
    resistance: f64,
}

impl SpiedResistor {
    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<SpiedResistor>("SpiedResistor"))
    }
}

impl DeviceImplementation for SpiedResistor {
    fn default_shape() -> &'static SharedShape {
        Resistor::default_shape()
    }

    fn create(values: &ParameterValues<'_>) -> Result<(SpiedResistor, SharedShape), Fault> {
        let resistance = values.real(DiscretePinIndex::at(0)).unwrap_or(1.0e3);
        Ok((SpiedResistor { resistance }, Resistor::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let read = |at: u32| frame.read::<f64>(ReadPosition::at(at));
        let reads = [read(0)?, read(1)?, read(2)?];
        CallLog::record(EvaluateCall { resistance: self.resistance, function: function.position(), reads, wanted: [frame.wanted(0), frame.wanted(1), frame.wanted(2)] });
        Resistor.evaluate(function, frame)
    }
}

/// One call of `evaluate` on a spied flip-flop: the three reads of `rising_edge` as the frame held them.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeCall {
    /// The value of `clk`, its value before the latest change, and whether it changed in this microstep.
    pub clock: [u8; 3],
}

/// The record of the calls on the spied flip-flops.
pub struct EdgeLog;

impl EdgeLog {
    /// The calls made since the session began.
    fn calls_cell() -> &'static Mutex<Vec<EdgeCall>> {
        static CALLS: OnceLock<Mutex<Vec<EdgeCall>>> = OnceLock::new();
        CALLS.get_or_init(|| Mutex::new(Vec::new()))
    }

    /// Clears the record; the session of `CallLog` keeps the other tests away.
    pub fn clear() {
        Self::calls_cell().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clear();
    }

    /// Adds a call to the record.
    fn record(call: EdgeCall) {
        Self::calls_cell().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(call);
    }

    /// The calls made so far, in order.
    pub fn calls() -> Vec<EdgeCall> {
        Self::calls_cell().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }
}

/// The flip-flop of the chapter, which logs each `evaluate` and then runs the chapter's code.
pub struct SpiedFlipFlop;

impl SpiedFlipFlop {
    /// The device type the solver instantiates, built once.
    pub fn device_type() -> &'static RawDeviceType {
        static DEVICE_TYPE: OnceLock<RawDeviceType> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| RawDeviceType::implemented_by::<SpiedFlipFlop>("SpiedFlipFlop"))
    }
}

impl DeviceImplementation for SpiedFlipFlop {
    fn default_shape() -> &'static SharedShape {
        FlipFlop::default_shape()
    }

    fn create(_values: &ParameterValues<'_>) -> Result<(SpiedFlipFlop, SharedShape), Fault> {
        Ok((SpiedFlipFlop, FlipFlop::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let read = |at: u32| frame.read::<u8>(ReadPosition::at(at));
        EdgeLog::record(EdgeCall { clock: [read(0)?, read(1)?, read(2)?] });
        FlipFlop.evaluate(function, frame)
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        FlipFlop.react(reaction, frame)
    }
}
