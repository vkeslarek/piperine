//! Hand-written devices for the ABI engine's tests (ABI Annex E, the flip-flop and the comparator's digital half).
//! Every device is a plain `impl DeviceImplementation` over a shape built once with `ShapeBuilder`, except
//! `Rogue`, a foreign device written against the C contract on purpose. Pin names and positions are listed above
//! each device. Each `evaluate` and `react` bumps a per-thread call counter (`CallCounts`), so a test can
//! count the calls its own engine made: a test runs on its own thread, so counts never mix.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, BYTE, F64, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{
    List, RawCreated, RawDeviceType, RawFailureMessage, RawFunctionFrame, RawInstance, RawParameterValue, RawReactionFrame,
    ShapeField, ShapeLayout, Str, leaf, status,
};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage,
    Read, ReactionSpecification, Write,
};

use crate::examples::ShapeParts;

// ─── Counting calls ─────────────────────────────────────────────────────────

thread_local! {
    static CALLS: RefCell<HashMap<&'static str, (u32, u32)>> = RefCell::new(HashMap::new());
}

static COUNT_FIELDS: [ShapeField; 1] =
    [ShapeField { name: Str::from_static("v"), leaf: leaf::U32, offset: 0, count: 1 }];
/// One `U32`: a field that can move with no "unknown" to fall back to.
pub static COUNT: ShapeLayout = ShapeLayout { size: 4, align: 4, fields: List::from_slice(&COUNT_FIELDS) };

static TICKS_FIELDS: [ShapeField; 2] = [
    ShapeField { name: Str::from_static("tick"), leaf: leaf::I64, offset: 0, count: 1 },
    ShapeField { name: Str::from_static("horizon"), leaf: leaf::I64, offset: 8, count: 1 },
];
/// Two `I64`s: the `TICK` and `HORIZON` a reaction read.
pub static TICKS: ShapeLayout = ShapeLayout { size: 16, align: 8, fields: List::from_slice(&TICKS_FIELDS) };

// ─── Inverter ──────────────────────────────────────────────────────────────

/// pins: a=0, y=1 (PORT BIT).  fn 0 "inv": reads [a] writes [y]; y is the negation of a.
pub struct Inverter;
static INVERTER: OnceLock<RawDeviceType> = OnceLock::new();

impl Inverter {
    /// The shape of `Inverter`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.discrete_pin(DiscretePinSpecification::new("a", &BIT, Linkage::port(0)));
        let y = builder.discrete_pin(DiscretePinSpecification::new("y", &BIT, Linkage::port(1)));
        let mut gate = FunctionSpecification::new("inv");
        gate.read::<u8>(Read::discrete_pin_value(a));
        gate.write::<u8>(Write::discrete_pin_value(y));
        builder.function(gate);
        builder.freeze().expect("the inverter shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Inverter>(&INVERTER, "inverter")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Inverter>(&INVERTER, "inverter")
    }
}

impl DeviceImplementation for Inverter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Inverter::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Inverter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CallCounts::bump("inverter", false);
        let a = frame.read::<u8>(ReadPosition::at(0))?;
        frame.write(WritePosition::at(0), &((a == 0) as u8))
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── And2 ──────────────────────────────────────────────────────────────────

/// pins: a=0, b=1, y=2 (PORT BIT).  fn 0 "and": reads [a, b] writes [y].
pub struct And2;
static AND2: OnceLock<RawDeviceType> = OnceLock::new();

impl And2 {
    /// The shape of `And2`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.discrete_pin(DiscretePinSpecification::new("a", &BIT, Linkage::port(0)));
        let b = builder.discrete_pin(DiscretePinSpecification::new("b", &BIT, Linkage::port(1)));
        let y = builder.discrete_pin(DiscretePinSpecification::new("y", &BIT, Linkage::port(2)));
        let mut gate = FunctionSpecification::new("and");
        gate.read::<u8>(Read::discrete_pin_value(a));
        gate.read::<u8>(Read::discrete_pin_value(b));
        gate.write::<u8>(Write::discrete_pin_value(y));
        builder.function(gate);
        builder.freeze().expect("the and2 shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<And2>(&AND2, "and2")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<And2>(&AND2, "and2")
    }
}

impl DeviceImplementation for And2 {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, And2::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((And2, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CallCounts::bump("and2", false);
        let (a, b) = (frame.read::<u8>(ReadPosition::at(0))?, frame.read::<u8>(ReadPosition::at(1))?);
        frame.write(WritePosition::at(0), &((a != 0 && b != 0) as u8))
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Or2 ───────────────────────────────────────────────────────────────────

/// pins: a=0, b=1, y=2 (PORT BIT).  fn 0 "or": reads [a, b] writes [y].
pub struct Or2;
static OR2: OnceLock<RawDeviceType> = OnceLock::new();

impl Or2 {
    /// The shape of `Or2`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.discrete_pin(DiscretePinSpecification::new("a", &BIT, Linkage::port(0)));
        let b = builder.discrete_pin(DiscretePinSpecification::new("b", &BIT, Linkage::port(1)));
        let y = builder.discrete_pin(DiscretePinSpecification::new("y", &BIT, Linkage::port(2)));
        let mut gate = FunctionSpecification::new("or");
        gate.read::<u8>(Read::discrete_pin_value(a));
        gate.read::<u8>(Read::discrete_pin_value(b));
        gate.write::<u8>(Write::discrete_pin_value(y));
        builder.function(gate);
        builder.freeze().expect("the or2 shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Or2>(&OR2, "or2")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Or2>(&OR2, "or2")
    }
}

impl DeviceImplementation for Or2 {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Or2::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Or2, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CallCounts::bump("or2", false);
        let (a, b) = (frame.read::<u8>(ReadPosition::at(0))?, frame.read::<u8>(ReadPosition::at(1))?);
        frame.write(WritePosition::at(0), &((a != 0 || b != 0) as u8))
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── DataFlipFlop ──────────────────────────────────────────────────────────

/// pins: clk=0, d=1 (PORT BIT); q=2 (PORT BIT, init LOW); rise=3 (PRIVATE event)
/// fn 0 "rise":  reads [clk.VALUE, clk.PREVIOUS, clk.CHANGED]   writes [rise]
/// reaction 0:   on [rise]   reads [d]   writes [S0 {q}]; q <- d, no delay
pub struct DataFlipFlop;
static DFF: OnceLock<RawDeviceType> = OnceLock::new();

impl DataFlipFlop {
    /// The builder of the shape of `DataFlipFlop`, every row given: what the reading view of the shape is held to.
    pub fn builder() -> ShapeBuilder {
        let mut builder = ShapeBuilder::new();
        let clk = builder.discrete_pin(DiscretePinSpecification::new("clk", &BIT, Linkage::port(0)));
        let data = builder.discrete_pin(DiscretePinSpecification::new("d", &BIT, Linkage::port(1)));
        let stored = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(2)).initial_value(&LOW));
        let rise = builder.event_pin(EventPinSpecification::new("rise", Linkage::private()));
        let mut edge = FunctionSpecification::new("rise");
        edge.read::<u8>(Read::discrete_pin_value(clk));
        edge.read::<u8>(Read::discrete_pin_previous(clk));
        edge.read::<u8>(Read::discrete_pin_changed(clk));
        edge.write::<u8>(Write::event_pin_fired(rise));
        builder.function(edge);
        let mut sample_reaction = ReactionSpecification::new("sample");
        sample_reaction.triggered_by(rise);
        sample_reaction.read::<u8>(Read::discrete_pin_value(data));
        sample_reaction.commit_site(CommitSiteSpecification::discrete_pin(stored, 0, 1));
        builder.reaction(sample_reaction);
        builder
    }

    /// The shape of `DataFlipFlop`, built once and shared by every instance.
    fn shape() -> SharedShape {
        Self::builder().freeze().expect("the dff shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<DataFlipFlop>(&DFF, "dff")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<DataFlipFlop>(&DFF, "dff")
    }
}

impl DeviceImplementation for DataFlipFlop {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, DataFlipFlop::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((DataFlipFlop, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CallCounts::bump("dff", false);
        let rising = DeviceParts::rising(frame)?;
        frame.write(WritePosition::at(0), &(rising as u8))
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("dff", true);
        let data = frame.read::<u8>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&data, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Timer ─────────────────────────────────────────────────────────────────

/// A clock: `out` toggles every `half` seconds, each edge committed ahead of time so it
/// applies at microstep 0 of its instant (the clock source of `docs/spec/part_v_execution.md` §15.1).
///
/// pins: half=0 (PARAM F64, default 10 ns); out=1 (PORT BIT, init LOW); tick=2 (PRIVATE event);
///       start=3 (GLOBAL START event)
/// reaction 0 "run": on [start, tick]  reads [out, half]
///                   writes [S0 {out}, S1 {tick, REPLACE}]
///   commits out <- not out and a `tick` event, both after `half`. A `half` of zero or less
///   re-arms at the next microstep forever: the engine's `E0501` case.
pub struct Timer;
static TIMER: OnceLock<RawDeviceType> = OnceLock::new();
const TEN_NS: [u8; 8] = 1e-8f64.to_le_bytes();

impl Timer {
    /// The shape of `Timer`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let half = builder.discrete_pin(DiscretePinSpecification::new("half", &F64, Linkage::parameter()).initial_value(&TEN_NS));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(0)).initial_value(&LOW));
        let tick = builder.event_pin(EventPinSpecification::new("tick", Linkage::private()));
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()));
        let mut run_reaction = ReactionSpecification::new("run");
        run_reaction.triggered_by(start);
        run_reaction.triggered_by(tick);
        run_reaction.read::<u8>(Read::discrete_pin_value(out));
        run_reaction.read::<f64>(Read::discrete_pin_value(half));
        run_reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        run_reaction.commit_site(CommitSiteSpecification::event_pin(tick).replaces_pending());
        builder.reaction(run_reaction);
        builder.freeze().expect("the timer shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Timer>(&TIMER, "timer")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Timer>(&TIMER, "timer")
    }
}

impl DeviceImplementation for Timer {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Timer::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Timer, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("timer", true);
        let out = frame.read::<u8>(ReadPosition::at(0))?;
        let half = frame.read::<f64>(ReadPosition::at(1))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&((out == 0) as u8), half)?;
        frame.commit_site(CommitSiteIndex::at(1)).fire(half)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Counter ───────────────────────────────────────────────────────────────

/// Counts rising edges in a `QUIET` state pin only its own reaction reads.
///
/// pins: clk=0 (PORT BIT); n=1 (PORT COUNT, QUIET); inc=2 (PRIVATE event)
/// fn 0 "rise": as the flip-flop's, writes [inc]
/// reaction 0:  on [inc]  reads [n]  writes [S0 {n}]; n <- n + 1, no delay
pub struct Counter;
static COUNTER: OnceLock<RawDeviceType> = OnceLock::new();

impl Counter {
    /// The shape of `Counter`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let clk = builder.discrete_pin(DiscretePinSpecification::new("clk", &BIT, Linkage::port(0)));
        let n = builder.discrete_pin(DiscretePinSpecification::new("n", &COUNT, Linkage::port(1)).flag(DiscretePinFlag::Untracked));
        let inc = builder.event_pin(EventPinSpecification::new("inc", Linkage::private()));
        let mut edge = FunctionSpecification::new("rise");
        edge.read::<u8>(Read::discrete_pin_value(clk));
        edge.read::<u8>(Read::discrete_pin_previous(clk));
        edge.read::<u8>(Read::discrete_pin_changed(clk));
        edge.write::<u8>(Write::event_pin_fired(inc));
        builder.function(edge);
        let mut count_reaction = ReactionSpecification::new("count");
        count_reaction.triggered_by(inc);
        count_reaction.read::<u32>(Read::discrete_pin_value(n));
        count_reaction.commit_site(CommitSiteSpecification::discrete_pin(n, 0, 4));
        builder.reaction(count_reaction);
        builder.freeze().expect("the counter shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Counter>(&COUNTER, "counter")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Counter>(&COUNTER, "counter")
    }
}

impl DeviceImplementation for Counter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Counter::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Counter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CallCounts::bump("counter", false);
        let rising = DeviceParts::rising(frame)?;
        frame.write(WritePosition::at(0), &(rising as u8))
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("counter", true);
        let n = frame.read::<u32>(ReadPosition::at(0))?.wrapping_add(1);
        frame.commit_site(CommitSiteIndex::at(0)).commit(&n, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── DriveDisjunction ──────────────────────────────────────────────────────

/// The disjunction of two drives (a wired-or) (ABI §4.2, `RelaxedLoopAllowed`).
///
/// pins: d0=0 (PORT BIT, RELAX); d1=1 (PORT BIT, RELAX, OPTIONAL: unbound it reads as zero); v=2 (PORT BIT)
/// fn 0 "resolve": reads [d0, d1] writes [v]
pub struct DriveDisjunction;
static DRIVE_DISJUNCTION: OnceLock<RawDeviceType> = OnceLock::new();

impl DriveDisjunction {
    /// The shape of `DriveDisjunction`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let d0 = builder.discrete_pin(DiscretePinSpecification::new("d0", &BIT, Linkage::port(0)).flag(DiscretePinFlag::RelaxedLoopAllowed));
        let d1 = builder.discrete_pin(DiscretePinSpecification::new("d1", &BIT, Linkage::port(1).optional()).flag(DiscretePinFlag::RelaxedLoopAllowed));
        let v = builder.discrete_pin(DiscretePinSpecification::new("v", &BIT, Linkage::port(2)));
        let mut gate = FunctionSpecification::new("resolve");
        gate.read::<u8>(Read::discrete_pin_value(d0));
        gate.read::<u8>(Read::discrete_pin_value(d1));
        gate.write::<u8>(Write::discrete_pin_value(v));
        builder.function(gate);
        builder.freeze().expect("the resolver shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<DriveDisjunction>(&DRIVE_DISJUNCTION, "resolver")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<DriveDisjunction>(&DRIVE_DISJUNCTION, "resolver")
    }
}

impl DeviceImplementation for DriveDisjunction {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, DriveDisjunction::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((DriveDisjunction, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CallCounts::bump("resolver", false);
        let (a, b) = (frame.read::<u8>(ReadPosition::at(0))?, frame.read::<u8>(ReadPosition::at(1))?);
        frame.write(WritePosition::at(0), &((a != 0 || b != 0) as u8))
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Successor ─────────────────────────────────────────────────────────────

/// A function whose output always moves: `y = a + 1`. Bound with `a` and `y` on one net it is a
/// relaxed self-loop that never settles (a net that still moves is a fault).
///
/// pins: a=0 (PORT COUNT); y=1 (PORT COUNT, RELAX)    fn 0 "succ": reads [a] writes [y]
pub struct Successor;
static SUCC: OnceLock<RawDeviceType> = OnceLock::new();

impl Successor {
    /// The shape of `Successor`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.discrete_pin(DiscretePinSpecification::new("a", &COUNT, Linkage::port(0)));
        let y = builder.discrete_pin(DiscretePinSpecification::new("y", &COUNT, Linkage::port(1)).flag(DiscretePinFlag::RelaxedLoopAllowed));
        let mut succ = FunctionSpecification::new("succ");
        succ.read::<u32>(Read::discrete_pin_value(a));
        succ.write::<u32>(Write::discrete_pin_value(y));
        builder.function(succ);
        builder.freeze().expect("the succ shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Successor>(&SUCC, "succ")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Successor>(&SUCC, "succ")
    }
}

impl DeviceImplementation for Successor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Successor::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Successor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CallCounts::bump("succ", false);
        let next = frame.read::<u32>(ReadPosition::at(0))?.wrapping_add(1);
        frame.write(WritePosition::at(0), &next)
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── MultiRecorder ─────────────────────────────────────────────────────────

/// Emits eight records through one statement when `go` fires.
///
/// pins: go=0 (PORT event); log=1 (PORT BYTE, RECORD)
/// reaction 0: on [go]  writes [S0 {log}]; commits `[i]` for i = 1 to 8, no delay
pub struct MultiRecorder;
static RECORDER: OnceLock<RawDeviceType> = OnceLock::new();

impl MultiRecorder {
    /// The shape of `MultiRecorder`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(0)));
        let log = builder.discrete_pin(DiscretePinSpecification::new("log", &BYTE, Linkage::port(1)).flag(DiscretePinFlag::RecordStream));
        let mut emit_reaction = ReactionSpecification::new("emit");
        emit_reaction.triggered_by(go);
        emit_reaction.commit_site(CommitSiteSpecification::discrete_pin(log, 0, 1));
        builder.reaction(emit_reaction);
        builder.freeze().expect("the recorder shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<MultiRecorder>(&RECORDER, "recorder")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<MultiRecorder>(&RECORDER, "recorder")
    }
}

impl DeviceImplementation for MultiRecorder {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, MultiRecorder::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((MultiRecorder, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("recorder", true);
        for record in 1..=8u8 {
            frame.commit_site(CommitSiteIndex::at(0)).commit(&record, 0.0)?;
        }
        Ok(ReactionOutcome::Continue)
    }
}

// ─── SettleRecorder ────────────────────────────────────────────────────────

/// `on settle() { emit(..) }`: one record when the settle phase runs.
///
/// pins: log=0 (PORT BYTE, RECORD); settle=1 (GLOBAL SETTLE event)
/// reaction 0: on [settle] writes [S0 {log}]; commits `[7]`, no delay
pub struct SettleRecorder;
static SETTLE_RECORDER: OnceLock<RawDeviceType> = OnceLock::new();

impl SettleRecorder {
    /// The shape of `SettleRecorder`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let log = builder.discrete_pin(DiscretePinSpecification::new("log", &BYTE, Linkage::port(0)).flag(DiscretePinFlag::RecordStream));
        let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
        let mut emit_reaction = ReactionSpecification::new("emit");
        emit_reaction.triggered_by(settle);
        emit_reaction.commit_site(CommitSiteSpecification::discrete_pin(log, 0, 1));
        builder.reaction(emit_reaction);
        builder.freeze().expect("the settle_recorder shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<SettleRecorder>(&SETTLE_RECORDER, "settle_recorder")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<SettleRecorder>(&SETTLE_RECORDER, "settle_recorder")
    }
}

impl DeviceImplementation for SettleRecorder {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SettleRecorder::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SettleRecorder, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("settle_recorder", true);
        frame.commit_site(CommitSiteIndex::at(0)).commit(&7u8, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── CheckedParameter ──────────────────────────────────────────────────────

/// A parameter with a where condition `r > 0`, and a setup function that asks for another
/// shape above 100 (ABI §4.2, §9.4).
///
/// pins: r=0 (PARAM F64, default 1.0); ok=1 (PRIVATE BIT, WHERE_CONDITION)
/// fn 0 "setup": reads [r] writes [ok]; `RESHAPE` when r > 100
pub struct CheckedParameter;
static CHECKED: OnceLock<RawDeviceType> = OnceLock::new();
const ONE: [u8; 8] = 1.0f64.to_le_bytes();

impl CheckedParameter {
    /// The shape of `CheckedParameter`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = builder.discrete_pin(DiscretePinSpecification::new("r", &F64, Linkage::parameter()).initial_value(&ONE));
        let ok = builder.discrete_pin(DiscretePinSpecification::new("ok", &BIT, Linkage::private()).flag(DiscretePinFlag::WhereCondition));
        let mut setup = FunctionSpecification::new("setup");
        setup.read::<f64>(Read::discrete_pin_value(r));
        setup.write::<u8>(Write::discrete_pin_value(ok));
        builder.function(setup);
        builder.freeze().expect("the checked shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<CheckedParameter>(&CHECKED, "checked")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<CheckedParameter>(&CHECKED, "checked")
    }
}

impl DeviceImplementation for CheckedParameter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, CheckedParameter::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((CheckedParameter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CallCounts::bump("checked", false);
        let r = frame.read::<f64>(ReadPosition::at(0))?;
        if r > 100.0 {
            return Err(Fault::reshape("r above 100 needs another shape"));
        }
        frame.write(WritePosition::at(0), &((r > 0.0) as u8))
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── BitFaulty ─────────────────────────────────────────────────────────────

/// A function that fails on demand: a known high `a` is a `FAULT` (code 7, "boom"), a known low
/// `a` is a `RESHAPE`. Used outside the parameter cone, where both are faults.
///
/// pins: a=0, y=1 (PORT BIT)   fn 0 "fail": reads [a] writes [y]
pub struct BitFaulty;
static FAULTY: OnceLock<RawDeviceType> = OnceLock::new();

impl BitFaulty {
    /// The shape of `BitFaulty`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.discrete_pin(DiscretePinSpecification::new("a", &BIT, Linkage::port(0)));
        let y = builder.discrete_pin(DiscretePinSpecification::new("y", &BIT, Linkage::port(1)));
        let mut gate = FunctionSpecification::new("fail");
        gate.read::<u8>(Read::discrete_pin_value(a));
        gate.write::<u8>(Write::discrete_pin_value(y));
        builder.function(gate);
        builder.freeze().expect("the faulty shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<BitFaulty>(&FAULTY, "faulty")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<BitFaulty>(&FAULTY, "faulty")
    }
}

impl DeviceImplementation for BitFaulty {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, BitFaulty::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((BitFaulty, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CallCounts::bump("faulty", false);
        match frame.read::<u8>(ReadPosition::at(0))? {
            1 => Err(Fault::new(7, "boom")),
            0 => Err(Fault::reshape("another shape")),
            _ => Ok(()),
        }
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Sampler ───────────────────────────────────────────────────────────────

/// A reaction that reads a continuous pin: its sample becomes an `F64` when `go` fires.
///
/// pins: v=0 (PORT continuous); go=1 (PORT event); s=2 (PORT F64)
/// reaction 0: on [go]  reads [v]  writes [S0 {s}]; s <- the sample, no delay
pub struct Sampler;
static SAMPLER: OnceLock<RawDeviceType> = OnceLock::new();

impl Sampler {
    /// The shape of `Sampler`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let v = builder.continuous_pin(ContinuousPinSpecification::new("v", Linkage::port(0)));
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(1)));
        let sample = builder.discrete_pin(DiscretePinSpecification::new("s", &F64, Linkage::port(2)));
        let mut sample_reaction = ReactionSpecification::new("sample");
        sample_reaction.triggered_by(go);
        sample_reaction.read::<f64>(Read::continuous_pin_value(v));
        sample_reaction.commit_site(CommitSiteSpecification::discrete_pin(sample, 0, 8));
        builder.reaction(sample_reaction);
        builder.freeze().expect("the sampler shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Sampler>(&SAMPLER, "sampler")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Sampler>(&SAMPLER, "sampler")
    }
}

impl DeviceImplementation for Sampler {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Sampler::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Sampler, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("sampler", true);
        let value = frame.read::<f64>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&value, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Stub ──────────────────────────────────────────────────────────────────

/// An emulator stub whose reaction is `IRREVERSIBLE` (ABI §7): it cannot be undone.
///
/// pins: go=0 (PORT event); out=1 (PORT BIT, init LOW)
/// reaction 0 "run" (IRREVERSIBLE): on [go]  writes [S0 {out}]; out <- HIGH, no delay
pub struct Stub;
static STUB: OnceLock<RawDeviceType> = OnceLock::new();

impl Stub {
    /// The shape of `Stub`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(0)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(1)).initial_value(&LOW));
        let mut run_reaction = ReactionSpecification::new("run");
        run_reaction.irreversible();
        run_reaction.triggered_by(go);
        run_reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        builder.reaction(run_reaction);
        builder.freeze().expect("the stub shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Stub>(&STUB, "stub")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Stub>(&STUB, "stub")
    }
}

impl DeviceImplementation for Stub {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Stub::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Stub, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("stub", true);
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Odd ───────────────────────────────────────────────────────────────────

/// A reaction that misbehaves in a way each event picks.
///
/// pins: out=0 (PORT BIT), least=1 (private F64, 1 ns); e0..e2=1..3 (PORT event)
/// reaction k on [e_k], sites [S0 {out}] (reaction 0: S0 {out, min_after 1 ns}):
///   0  commits after 0.5 ns through the site above
///   1  returns FINISH
///   2  returns a FAULT, code 9, "bang"
pub struct Odd;
static ODD: OnceLock<RawDeviceType> = OnceLock::new();

impl Odd {
    /// The shape of `Odd`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(0)));
        let nanosecond = 1e-9_f64.to_le_bytes();
        let least = builder.discrete_pin(DiscretePinSpecification::new("least", &F64, Linkage::private()).initial_value(&nanosecond));
        for position in 0..3u32 {
            let name = format!("e{position}");
            let event = builder.event_pin(EventPinSpecification::new(&name, Linkage::port(position + 1)));
            let mut odd = ReactionSpecification::new("odd");
            odd.triggered_by(event);
            let site = CommitSiteSpecification::discrete_pin(out, 0, 1);
            odd.commit_site(if position == 0 { site.minimum_delay(least) } else { site });
            builder.reaction(odd);
        }
        builder.freeze().expect("the odd shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Odd>(&ODD, "odd")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Odd>(&ODD, "odd")
    }
}

impl DeviceImplementation for Odd {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Odd::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Odd, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("odd", true);
        match reaction.position() {
            0 => frame.commit_site(CommitSiteIndex::at(0)).commit(&1u8, 0.5e-9)?,
            1 => return Ok(ReactionOutcome::Finish),
            _ => return Err(Fault::new(9, "bang")),
        }
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Rogue (a foreign device) ───────────────────────────────────────────────

/// A device written against the C contract directly, so nothing between it and the engine checks
/// its commits (the authoring surface refuses a commit longer than its commit site before the solver
/// sees it). Its commits break the commit site's range.
///
/// discrete pins: out=0 (port 0, BIT); event pins: go0=0, go1=1 (ports 1 and 2)
/// reaction 0 on [go0] commits three bytes through site 0 {out, 1 byte}
/// reaction 1 on [go1] commits through site 9, which does not exist
pub struct Rogue;
static ROGUE_SHAPE: OnceLock<SharedShape> = OnceLock::new();
static ROGUE: OnceLock<RawDeviceType> = OnceLock::new();

impl Rogue {
    /// The shape of the device.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(0)));
        for k in 0..2 {
            let name = format!("go{k}");
            let go = builder.event_pin(EventPinSpecification::new(&name, Linkage::port(k + 1)));
            let mut rogue = ReactionSpecification::new("rogue");
            rogue.triggered_by(go);
            rogue.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
            builder.reaction(rogue);
        }
        builder.freeze().expect("the shape of the rogue device is valid: only its commits break it")
    }

    /// `create`: the shape and a never-dereferenced instance.
    unsafe extern "C" fn create(_: *const RawDeviceType, _: List<RawParameterValue>, _: *mut RawFailureMessage) -> RawCreated {
        let shape = ROGUE_SHAPE.get_or_init(Rogue::shape).as_raw();
        RawCreated { status: status::OK, instance: std::ptr::NonNull::<RawInstance>::dangling().as_ptr(), shape }
    }

    /// `destroy`: frees nothing.
    unsafe extern "C" fn destroy(_: *mut RawInstance) {}

    /// `evaluate`: no function.
    unsafe extern "C" fn evaluate(_: *mut RawInstance, _: u32, _: *const RawFunctionFrame) -> u32 {
        status::OK
    }

    /// `react`: commits through a range the shape does not declare.
    unsafe extern "C" fn react(_: *mut RawInstance, k: u32, frame: *const RawReactionFrame) -> u32 {
        // SAFETY: ABI §8.5: `frame`, its `commit_queue` and its context are valid for this call.
        let (queue, context) = unsafe { (&*(*frame).commit_queue, (*frame).commit_queue_context) };
        let bytes = [1u8, 1, 1];
        let (commit_site, len) = if k == 0 { (0, 3) } else { (9, 2) };
        // SAFETY: ABI §8.6: `commit` is called inside `react` with the frame's own context; the target is a single
        // value, so the element is 0.
        unsafe { (queue.commit)(context, commit_site, 0, 0, len, bytes.as_ptr(), 0.0) }
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        let module = ROGUE.get_or_init(|| {
            // SAFETY: `Rogue::shape` is a valid shape that lives for the process (a `OnceLock` static), and the four
            // entries above keep the contracts of ABI §8.
            unsafe {
                RawDeviceType::from_raw_parts(
                    Str::from_static("rogue"),
                    ROGUE_SHAPE.get_or_init(Rogue::shape).as_raw(),
                    std::ptr::null(),
                    Rogue::create,
                    Rogue::destroy,
                    Rogue::evaluate,
                    Rogue::react,
                )
            }
        });
        DeviceHandle::create(module, &[]).expect("a fixture device creates")
    }
}


// ─── Setter ────────────────────────────────────────────────────────────────

/// A comparator's digital half: `out` goes high one microstep after `up` fires.
///
/// pins: up=0 (PORT event); out=1 (PORT BIT)   reaction 0: on [up] writes [S0 {out}]; out <- HIGH, no delay
pub struct Setter;
static SETTER: OnceLock<RawDeviceType> = OnceLock::new();

impl Setter {
    /// The shape of `Setter`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let up = builder.event_pin(EventPinSpecification::new("up", Linkage::port(0)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(1)));
        let mut set_reaction = ReactionSpecification::new("set");
        set_reaction.triggered_by(up);
        set_reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        builder.reaction(set_reaction);
        builder.freeze().expect("the setter shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Setter>(&SETTER, "setter")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Setter>(&SETTER, "setter")
    }
}

impl DeviceImplementation for Setter {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Setter::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Setter, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("setter", true);
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── PulseGenerator ────────────────────────────────────────────────────────

/// A pulse of one microstep, as `idtmod`'s `seat` makes one (docs/spec §22.2.9 rule 3): `out` goes
/// high one microstep after `up` fires and low again at the microstep after that.
///
/// pins: up=0 (PORT event); out=1 (PORT BIT, init LOW); rise=2 (PRIVATE event)
/// fn 0 "rise": reads [out, out.PREVIOUS, out.CHANGED] writes [rise.CHANGED]
/// reaction 0 "raise": on [up] writes [S0 {out}]; out <- HIGH, no delay
/// reaction 1 "lower": on [rise] writes [S0 {out}]; out <- LOW, no delay
pub struct PulseGenerator;
static PULSER: OnceLock<RawDeviceType> = OnceLock::new();

impl PulseGenerator {
    /// The shape of `PulseGenerator`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let up = builder.event_pin(EventPinSpecification::new("up", Linkage::port(0)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(1)).initial_value(&LOW));
        let rise = builder.event_pin(EventPinSpecification::new("rise", Linkage::private()));
        let mut edge = FunctionSpecification::new("rise");
        edge.read::<u8>(Read::discrete_pin_value(out));
        edge.read::<u8>(Read::discrete_pin_previous(out));
        edge.read::<u8>(Read::discrete_pin_changed(out));
        edge.write::<u8>(Write::event_pin_fired(rise));
        builder.function(edge);
        let mut raise_reaction = ReactionSpecification::new("raise");
        raise_reaction.triggered_by(up);
        raise_reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        builder.reaction(raise_reaction);
        let mut lower_reaction = ReactionSpecification::new("lower");
        lower_reaction.triggered_by(rise);
        lower_reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        builder.reaction(lower_reaction);
        builder.freeze().expect("the pulser shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<PulseGenerator>(&PULSER, "pulser")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<PulseGenerator>(&PULSER, "pulser")
    }
}

impl DeviceImplementation for PulseGenerator {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, PulseGenerator::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((PulseGenerator, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        CallCounts::bump("pulser", false);
        let rising = DeviceParts::rising(frame)?;
        frame.write(WritePosition::at(0), &(rising as u8))
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("pulser", true);
        let level = if reaction.position() == 0 { HIGH } else { LOW };
        frame.commit_site(CommitSiteIndex::at(0)).commit(&level, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Settler ───────────────────────────────────────────────────────────────

/// A reaction on `SETTLE` that commits after `delay` seconds.
///
/// pins: delay=0 (PARAM F64, default 0); out=1 (PORT BIT); settle=2 (GLOBAL SETTLE event)
/// reaction 0: on [settle] reads [delay] writes [S0 {out}]; out <- HIGH after delay
pub struct Settler;
static SETTLER: OnceLock<RawDeviceType> = OnceLock::new();

impl Settler {
    /// The shape of `Settler`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let delay = builder.discrete_pin(DiscretePinSpecification::new("delay", &F64, Linkage::parameter()));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(0)));
        let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
        let mut settle_reaction = ReactionSpecification::new("settle");
        settle_reaction.triggered_by(settle);
        settle_reaction.read::<f64>(Read::discrete_pin_value(delay));
        settle_reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        builder.reaction(settle_reaction);
        builder.freeze().expect("the settler shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Settler>(&SETTLER, "settler")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Settler>(&SETTLER, "settler")
    }
}

impl DeviceImplementation for Settler {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Settler::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Settler, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("settler", true);
        let delay = frame.read::<f64>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, delay)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── SettleEvent ───────────────────────────────────────────────────────────

/// `on settle() && en.high() { out <- HIGH after delay }` as the plan builds it (§13 rule 17): an
/// event function reads the `SETTLE` pin's `CHANGED` byte and the guard, and fires a private event
/// pin the reaction listens to; the reaction never names `SETTLE`.
///
/// pins: delay=0 (PARAM F64, default 0); en=1 (PORT BIT); out=2 (PORT BIT); settle=3 (GLOBAL SETTLE
///       event); seen=4 (PRIVATE event)
/// fn 0 "settle_event": reads [en.VALUE, settle.CHANGED] writes [seen]; fires when both hold
/// reaction 0: on [seen] reads [delay] writes [S0 {out}]; out <- HIGH after delay
pub struct SettleEvent;
static SETTLE_EVENT: OnceLock<RawDeviceType> = OnceLock::new();

impl SettleEvent {
    /// The shape of `SettleEvent`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let delay = builder.discrete_pin(DiscretePinSpecification::new("delay", &F64, Linkage::parameter()));
        let en = builder.discrete_pin(DiscretePinSpecification::new("en", &BIT, Linkage::port(0)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(1)));
        let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
        let seen = builder.event_pin(EventPinSpecification::new("seen", Linkage::private()));
        let mut watch = FunctionSpecification::new("settle_event");
        watch.read::<u8>(Read::discrete_pin_value(en));
        watch.read::<u8>(Read::event_pin_fired(settle));
        watch.write::<u8>(Write::event_pin_fired(seen));
        builder.function(watch);
        let mut on_seen_reaction = ReactionSpecification::new("on_seen");
        on_seen_reaction.triggered_by(seen);
        on_seen_reaction.read::<f64>(Read::discrete_pin_value(delay));
        on_seen_reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        builder.reaction(on_seen_reaction);
        builder.freeze().expect("the settle_event shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<SettleEvent>(&SETTLE_EVENT, "settle_event")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<SettleEvent>(&SETTLE_EVENT, "settle_event")
    }
}

impl DeviceImplementation for SettleEvent {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SettleEvent::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SettleEvent, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let guard_holds = frame.read::<u8>(ReadPosition::at(0))? == 1;
        let settling = frame.read::<u8>(ReadPosition::at(1))? == 1;
        frame.write(WritePosition::at(0), &((guard_holds && settling) as u8))
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("settle_event", true);
        let delay = frame.read::<f64>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, delay)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── LaterDelayed ──────────────────────────────────────────────────────────

/// A statement that promises a delay of at least 1 ns (`LATER`) and commits after 2 ns.
///
/// pins: go=0 (PORT event); out=1 (PORT BIT), least (private F64, 1 ns)
/// reaction 0: on [go] writes [S0 {out, min_after 1 ns}]; out <- HIGH after 2 ns
pub struct LaterDelayed;
static DELAYED: OnceLock<RawDeviceType> = OnceLock::new();

impl LaterDelayed {
    /// The shape of `LaterDelayed`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(0)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(1)));
        let mut later_reaction = ReactionSpecification::new("later");
        later_reaction.triggered_by(go);
        let nanosecond = 1e-9_f64.to_le_bytes();
        let least = builder.discrete_pin(DiscretePinSpecification::new("least", &F64, Linkage::private()).initial_value(&nanosecond));
        later_reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1).minimum_delay(least));
        builder.reaction(later_reaction);
        builder.freeze().expect("the delayed shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<LaterDelayed>(&DELAYED, "delayed")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<LaterDelayed>(&DELAYED, "delayed")
    }
}

impl DeviceImplementation for LaterDelayed {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, LaterDelayed::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LaterDelayed, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("delayed", true);
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 2e-9)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Lagged ────────────────────────────────────────────────────────────────

/// A statement that commits after 2 ns and promises nothing: its delay comes from an expression
/// the shape cannot bound (the buck's `Osc`, whose delay is `0.5 / f`), so it has no minimum delay.
///
/// pins: go=0 (PORT event); out=1 (PORT BIT)
/// reaction 0: on [go] writes [S0 {out}]; out <- HIGH after 2 ns
pub struct Lagged;
static LAGGED: OnceLock<RawDeviceType> = OnceLock::new();

impl Lagged {
    /// The shape of `Lagged`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(0)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(1)));
        let mut lagged_reaction = ReactionSpecification::new("lagged");
        lagged_reaction.triggered_by(go);
        lagged_reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        builder.reaction(lagged_reaction);
        builder.freeze().expect("the lagged shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Lagged>(&LAGGED, "lagged")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Lagged>(&LAGGED, "lagged")
    }
}

impl DeviceImplementation for Lagged {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Lagged::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Lagged, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("lagged", true);
        frame.commit_site(CommitSiteIndex::at(0)).commit(&HIGH, 2e-9)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── ClockWatch ────────────────────────────────────────────────────────────

/// Writes down the `TICK` and `HORIZON` it was given when `go` fires.
///
/// pins: go=0 (PORT event); seen=1 (PORT TICKS)
/// reaction 0: on [go] reads [TICK, HORIZON] writes [S0 {seen}]; seen <- (tick, horizon), no delay
pub struct ClockWatch;
static CLOCKWATCH: OnceLock<RawDeviceType> = OnceLock::new();

impl ClockWatch {
    /// The shape of `ClockWatch`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(0)));
        let seen = builder.discrete_pin(DiscretePinSpecification::new("seen", &TICKS, Linkage::port(1)));
        let mut watch_reaction = ReactionSpecification::new("watch");
        watch_reaction.triggered_by(go);
        watch_reaction.read::<u64>(Read::tick());
        watch_reaction.read::<u64>(Read::horizon());
        watch_reaction.commit_site(CommitSiteSpecification::discrete_pin(seen, 0, 16));
        builder.reaction(watch_reaction);
        builder.freeze().expect("the clockwatch shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<ClockWatch>(&CLOCKWATCH, "clockwatch")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<ClockWatch>(&CLOCKWATCH, "clockwatch")
    }
}

impl DeviceImplementation for ClockWatch {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ClockWatch::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ClockWatch, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("clockwatch", true);
        let mut bytes = [0u8; 16];
        bytes[..8].copy_from_slice(&frame.read::<u64>(ReadPosition::at(0))?.to_le_bytes());
        bytes[8..].copy_from_slice(&frame.read::<u64>(ReadPosition::at(1))?.to_le_bytes());
        frame.commit_site(CommitSiteIndex::at(0)).commit_bytes_at(0, &bytes, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Rearm ─────────────────────────────────────────────────────────────────

/// An `IRREVERSIBLE` reaction that fires its own event again 5 fs later.
///
/// pins: a=0 (PORT event)   reaction 0 (IRREVERSIBLE): on [a] writes [S0 {a}]; fires `a` after 5 fs
pub struct Rearm;
static REARM: OnceLock<RawDeviceType> = OnceLock::new();

impl Rearm {
    /// The shape of `Rearm`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.event_pin(EventPinSpecification::new("a", Linkage::port(0)));
        let mut rearm_reaction = ReactionSpecification::new("rearm");
        rearm_reaction.irreversible();
        rearm_reaction.triggered_by(a);
        rearm_reaction.commit_site(CommitSiteSpecification::event_pin(a));
        builder.reaction(rearm_reaction);
        builder.freeze().expect("the rearm shape freezes")
    }

    /// The module of the device.
    pub fn module() -> &'static RawDeviceType {
        DeviceParts::module_of::<Rearm>(&REARM, "rearm")
    }

    /// An instance of the device.
    pub fn handle() -> DeviceHandle {
        DeviceParts::make::<Rearm>(&REARM, "rearm")
    }
}

impl DeviceImplementation for Rearm {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Rearm::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Rearm, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        CallCounts::bump("rearm", true);
        frame.commit_site(CommitSiteIndex::at(0)).fire(5e-15)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// The per-thread count of the `eval` and `react` calls each fixture device received.
pub struct CallCounts;

impl CallCounts {
    /// Counts one `eval` (or, when `react` is set, one reaction) of the device called `device` on this thread.
    pub(crate) fn bump(device: &'static str, react: bool) {
        CALLS.with(|c| {
            let mut c = c.borrow_mut();
            let e = c.entry(device).or_default();
            if react { e.1 += 1 } else { e.0 += 1 }
        });
    }

    /// The `(eval, react)` calls this thread made on devices called `device`.
    pub fn of(device: &str) -> (u32, u32) {
        CALLS.with(|c| c.borrow().get(device).copied().unwrap_or_default())
    }

    /// Forgets every count of this thread.
    pub fn reset() {
        CALLS.with(|c| c.borrow_mut().clear());
    }
}
/// The bytes and checks every digital fixture is built from.
pub struct DeviceParts;

impl DeviceParts {
    /// A static `RawDeviceType` per device type.
    fn module_of<D: DeviceImplementation>(slot: &'static OnceLock<RawDeviceType>, name: &'static str) -> &'static RawDeviceType {
        ShapeParts::module_of::<D>(slot, name)
    }

    /// An instance of `D` with no param values.
    fn make<D: DeviceImplementation>(slot: &'static OnceLock<RawDeviceType>, name: &'static str) -> DeviceHandle {
        DeviceHandle::create(DeviceParts::module_of::<D>(slot, name), &[]).expect("a fixture device creates")
    }

    /// The edge test of a rising-edge function's frame: value, previous, changed.
    fn rising(frame: &FunctionFrameLens<'_>) -> Result<bool, Fault> {
        let (now, previous, changed) =
            (frame.read::<u8>(ReadPosition::at(0))?, frame.read::<u8>(ReadPosition::at(1))?, frame.read::<u8>(ReadPosition::at(2))?);
        Ok(changed == 1 && now == HIGH[0] && previous == LOW[0])
    }
}
