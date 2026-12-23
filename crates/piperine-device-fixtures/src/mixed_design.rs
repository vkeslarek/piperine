//! Mixed-signal fixture devices on the authoring surface for the protocol tests
//! (`solver-abi-integration` Phase 3): the comparator, D flip-flop and DAC of
//! ABI Annex E, an inverter, a `SETTLE` counter, a probe of the
//! session globals, and the timer, recorder, stub and sampler of
//! `solver-abi-digital`'s fixtures. Each reaction bumps a per-thread counter
//! (`reactions`), so a test counts the calls its own run made.

use std::cell::RefCell;
use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, BYTE, F64, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage,
    OperatingPointVariableSpecification, Read, ReactionSpecification, TermEnd, TermOperator, TermSpecification, TraceSpecification, Write,
};

use crate::digital::CallCounts;
use crate::examples::ShapeParts;

const ORIGIN: &str = "abi_mixed.rs";

// ─── Comparator ────────────────────────────────────────────────────────────

/// pins: inp=0, inn=1 (PORT continuous); out=2 (PORT BIT, init LOW); up=3, down=4 (PRIVATE event)
/// crossings: W0 -> up, W1 -> down
/// fn 0: reads [inp, inn] writes [W0, W1] partials (0<-0) (0<-1) (1<-0) (1<-1)
/// reaction 0: on [up] writes [S0 {out}]; out <- HIGH.   reaction 1: on [down] writes [S0 {out}]; out <- LOW
pub struct Comparator;
static COMPARATOR: OnceLock<RawDeviceType> = OnceLock::new();

impl Comparator {
    /// The builder of the shape of `Comparator`, every row given: what the reading view of the shape is held to.
    pub fn builder() -> ShapeBuilder {
        let mut builder = ShapeBuilder::new();
        let inp = builder.continuous_pin(ContinuousPinSpecification::new("inp", Linkage::port(0)));
        let inn = builder.continuous_pin(ContinuousPinSpecification::new("inn", Linkage::port(1)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(2)).initial_value(&LOW));
        let up = builder.event_pin(EventPinSpecification::new("up", Linkage::private()));
        let down = builder.event_pin(EventPinSpecification::new("down", Linkage::private()));
        let rising = builder.crossing(CrossingSpecification::new("up", up).origin(ORIGIN));
        let falling = builder.crossing(CrossingSpecification::new("down", down).origin(ORIGIN));
        let mut error = FunctionSpecification::new("e").origin(ORIGIN);
        let (read_inp, read_inn) = (error.read::<f64>(Read::continuous_pin_value(inp)), error.read::<f64>(Read::continuous_pin_value(inn)));
        let (first, second) = (error.write::<f64>(Write::crossing_value(rising)), error.write::<f64>(Write::crossing_value(falling)));
        for (write, read) in [(first, read_inp), (first, read_inn), (second, read_inp), (second, read_inn)] {
            error.partial(write, read);
        }
        builder.function(error);
        for (name, event) in [("up", up), ("down", down)] {
            let mut reaction = ReactionSpecification::new(name).origin(ORIGIN);
            reaction.triggered_by(event);
            reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
            builder.reaction(reaction);
        }
        builder
    }

    /// The shape of `Comparator`, built once and shared by every instance.
    fn shape() -> SharedShape {
        Self::builder().freeze().expect("the Comparator shape freezes")
    }

    /// The module of `Comparator`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Comparator>(&COMPARATOR, "Comparator")
    }
}

impl DeviceImplementation for Comparator {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Comparator::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Comparator, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let error = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &error)?;
        frame.write(WritePosition::at(1), &-error)?;
        frame.partials(&[1.0, -1.0, -1.0, 1.0])
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        ReactionCounts::bump("comparator");
        let level = if reaction.position() == 0 { HIGH } else { LOW };
        frame.commit_site(CommitSiteIndex::at(0)).commit(&level, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── BitDigitalToAnalog ────────────────────────────────────────────────────

/// ABI Annex E's DAC with `code` a `BIT` (k = its value, 0 or 1), so a flip-flop or a
/// timer drives it directly.
///
/// pins: vref=0 (PARAM F64, default 1.0); code=1 (PORT BIT); out=2 (PORT continuous);
///       f=3 (PRIVATE continuous: the branch flow)
/// terms: T0 FLOW{out, GROUND} "i", T1 FLOW{f, GROUND} "eq"
/// fn 0: reads [code, out, f, vref] writes [T0, T1] partials (0<-f) (1<-out) (1<-vref)
pub struct BitDigitalToAnalog;
static DAC: OnceLock<RawDeviceType> = OnceLock::new();
const ONE_VOLT: [u8; 8] = 1.0_f64.to_le_bytes();

impl BitDigitalToAnalog {
    /// The shape of `BitDigitalToAnalog`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let vref = builder.discrete_pin(DiscretePinSpecification::new("vref", &F64, Linkage::parameter()).initial_value(&ONE_VOLT));
        let code = builder.discrete_pin(DiscretePinSpecification::new("code", &BIT, Linkage::port(0)));
        let out = builder.continuous_pin(ContinuousPinSpecification::new("out", Linkage::port(1)));
        let branch = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let current = builder.term(MixedShapes::term("i", TermOperator::Direct, TermEnd::Pin(out), TermEnd::Ground));
        let equation = builder.term(MixedShapes::term("eq", TermOperator::Direct, TermEnd::Pin(branch), TermEnd::Ground));
        let mut dac = FunctionSpecification::new("dac").origin(ORIGIN);
        dac.read::<u8>(Read::discrete_pin_value(code));
        let read_out = dac.read::<f64>(Read::continuous_pin_value(out));
        let read_branch = dac.read::<f64>(Read::continuous_pin_value(branch));
        let read_vref = dac.read::<f64>(Read::discrete_pin_value(vref));
        let write_current = dac.write::<f64>(Write::term_value(current));
        let write_equation = dac.write::<f64>(Write::term_value(equation));
        dac.partial(write_current, read_branch);
        dac.partial(write_equation, read_out);
        dac.partial(write_equation, read_vref);
        builder.function(dac);
        builder.freeze().expect("the Dac shape freezes")
    }

    /// The module of `BitDigitalToAnalog`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<BitDigitalToAnalog>(&DAC, "Dac")
    }
}

impl DeviceImplementation for BitDigitalToAnalog {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, BitDigitalToAnalog::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((BitDigitalToAnalog, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let k = frame.read::<u8>(ReadPosition::at(0))? as f64;
        let (out, branch, vref) = (ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?);
        frame.write(WritePosition::at(0), &branch)?;
        frame.write(WritePosition::at(1), &(out - k * vref))?;
        frame.partials(&[1.0, 1.0, -k])
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── SettleCount ───────────────────────────────────────────────────────────

/// Counts the `SETTLE` firings it sees (`reactions("settle")`).
/// pins: settle=0 (GLOBAL SETTLE event)   reaction 0: on [settle]
pub struct SettleCount;
static SETTLE: OnceLock<RawDeviceType> = OnceLock::new();

impl SettleCount {
    /// The shape of `SettleCount`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
        let mut count = ReactionSpecification::new("count").origin(ORIGIN);
        count.triggered_by(settle);
        builder.reaction(count);
        builder.freeze().expect("the SettleCount shape freezes")
    }

    /// The module of `SettleCount`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<SettleCount>(&SETTLE, "SettleCount")
    }
}

impl DeviceImplementation for SettleCount {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SettleCount::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SettleCount, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        ReactionCounts::bump("settle");
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Globals ───────────────────────────────────────────────────────────────

/// Reads the session globals in an analog function and shows them as `VAR` watches.
/// pins: temp=0 (GLOBAL TEMPERATURE F64); res=1 (GLOBAL RESOLUTION F64); dc=2 (GLOBAL DC BIT);
///       vdd=3 (GLOBAL NAMED F64)
/// watches: VAR temp, res, dc (1.0 when the flag is HIGH), vdd
/// fn 0: reads [temp, res, dc, vdd] writes [W0..W3]
pub struct Globals;
static GLOBALS: OnceLock<RawDeviceType> = OnceLock::new();

impl Globals {
    /// The shape of `Globals`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let temp = builder.discrete_pin(DiscretePinSpecification::new("temp", &F64, Linkage::temperature()));
        let res = builder.discrete_pin(DiscretePinSpecification::new("res", &F64, Linkage::resolution()));
        let dc = builder.discrete_pin(DiscretePinSpecification::new("dc", &BIT, Linkage::analysis_dc()));
        let vdd = builder.discrete_pin(DiscretePinSpecification::new("vdd", &F64, Linkage::session_parameter()));
        let mut show = FunctionSpecification::new("show").origin(ORIGIN);
        show.read::<f64>(Read::discrete_pin_value(temp));
        show.read::<f64>(Read::discrete_pin_value(res));
        show.read::<u8>(Read::discrete_pin_value(dc));
        show.read::<f64>(Read::discrete_pin_value(vdd));
        for name in ["temp", "res", "dc", "vdd"] {
            let variable = builder.operating_point_variable(OperatingPointVariableSpecification::new(name, &F64).origin(ORIGIN));
            show.write::<f64>(Write::operating_point_variable_value(variable));
        }
        builder.function(show);
        builder.freeze().expect("the Globals shape freezes")
    }

    /// The module of `Globals`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Globals>(&GLOBALS, "Globals")
    }
}

impl DeviceImplementation for Globals {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Globals::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Globals, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (temp, res, vdd) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 3)?);
        let dc = if frame.read::<u8>(ReadPosition::at(2))? == HIGH[0] { 1.0 } else { 0.0 };
        for (position, value) in [temp, res, dc, vdd].into_iter().enumerate() {
            frame.write(WritePosition::at(position as u32), &value)?;
        }
        Ok(())
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── SettleTime ────────────────────────────────────────────────────────────

/// Writes down, per thread, the time of each `SETTLE` it sees (`settle_times`).
/// pins: settle=0 (GLOBAL SETTLE event)
/// reaction 0: on [settle] reads [TIME]
pub struct SettleTime;
static SETTLE_TIME: OnceLock<RawDeviceType> = OnceLock::new();
thread_local! {
    static SETTLES: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}

impl SettleTime {
    /// The times of the `SETTLE` firings this thread's `SettleTime` devices saw.
    pub fn times() -> Vec<f64> {
        SETTLES.with(|settles| settles.borrow().clone())
    }

    /// The shape of `SettleTime`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let settle = builder.event_pin(EventPinSpecification::new("settle", Linkage::settle()));
        let mut stamp = ReactionSpecification::new("stamp").origin(ORIGIN);
        stamp.triggered_by(settle);
        stamp.read::<f64>(Read::time());
        builder.reaction(stamp);
        builder.freeze().expect("the SettleTime shape freezes")
    }

    /// The module of `SettleTime`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<SettleTime>(&SETTLE_TIME, "SettleTime")
    }
}

impl DeviceImplementation for SettleTime {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SettleTime::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SettleTime, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        ReactionCounts::bump("settle_time");
        let time = frame.read::<f64>(ReadPosition::at(0))?;
        SETTLES.with(|settles| settles.borrow_mut().push(time));
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Delay ─────────────────────────────────────────────────────────────────

/// Fires `out` once, `at` seconds after `START`.
/// pins: at=0 (PARAM F64, default 1 µs); start=1 (GLOBAL START event); out=2 (PORT event)
/// reaction 0: on [start] reads [at] writes [S0 {out}]; fires `out` after `at`
pub struct Delay;
static DELAY: OnceLock<RawDeviceType> = OnceLock::new();
const ONE_US: [u8; 8] = 1e-6f64.to_le_bytes();

impl Delay {
    /// The shape of `Delay`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let at = builder.discrete_pin(DiscretePinSpecification::new("at", &F64, Linkage::parameter()).initial_value(&ONE_US));
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()));
        let out = builder.event_pin(EventPinSpecification::new("out", Linkage::port(0)));
        let mut arm = ReactionSpecification::new("arm").origin(ORIGIN);
        arm.triggered_by(start);
        arm.read::<f64>(Read::discrete_pin_value(at));
        arm.commit_site(CommitSiteSpecification::event_pin(out));
        builder.reaction(arm);
        builder.freeze().expect("the Delay shape freezes")
    }

    /// The module of `Delay`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Delay>(&DELAY, "Delay")
    }
}

impl DeviceImplementation for Delay {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Delay::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Delay, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        ReactionCounts::bump("delay");
        let at = frame.read::<f64>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).fire(at)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Finisher ──────────────────────────────────────────────────────────────

/// Ends the analysis when `go` fires.
/// pins: go=0 (PORT event)   reaction 0: on [go]; returns FINISH
pub struct Finisher;
static FINISHER: OnceLock<RawDeviceType> = OnceLock::new();

impl Finisher {
    /// The shape of `Finisher`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let go = builder.event_pin(EventPinSpecification::new("go", Linkage::port(0)));
        let mut finish = ReactionSpecification::new("finish").origin(ORIGIN);
        finish.triggered_by(go);
        builder.reaction(finish);
        builder.freeze().expect("the Finisher shape freezes")
    }

    /// The module of `Finisher`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Finisher>(&FINISHER, "Finisher")
    }
}

impl DeviceImplementation for Finisher {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Finisher::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Finisher, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        ReactionCounts::bump("finisher");
        Ok(ReactionOutcome::Finish)
    }
}

// ─── ConductanceTracer ─────────────────────────────────────────────────────

/// A 1 mS conductance to ground that writes a `TRACE` record at every evaluation.
/// pins: p=0 (PORT continuous)   terms: T0 FLOW{p, GROUND}   traces: W0 (BYTE)
/// fn 0: reads [p] writes [T0, W0] partials (0<-0); W0 <- [1]
pub struct ConductanceTracer;
static TRACER: OnceLock<RawDeviceType> = OnceLock::new();
const TRACER_G: f64 = 1.0e-3;

impl ConductanceTracer {
    /// The shape of `ConductanceTracer`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let current = builder.term(MixedShapes::term("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let seen = builder.trace(TraceSpecification::new("seen", &BYTE).origin(ORIGIN));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let read = code.read::<f64>(Read::continuous_pin_value(p));
        let write = code.write::<f64>(Write::term_value(current));
        code.write::<u8>(Write::trace_record(seen));
        code.partial(write, read);
        builder.function(code);
        builder.freeze().expect("the ConductanceTracer shape freezes")
    }

    /// The module of `ConductanceTracer`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<ConductanceTracer>(&TRACER, "ConductanceTracer")
    }
}

impl DeviceImplementation for ConductanceTracer {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ConductanceTracer::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ConductanceTracer, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let voltage = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &(TRACER_G * voltage))?;
        frame.write(WritePosition::at(1), &1u8)?;
        frame.partials(&[TRACER_G])
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── FlakyConductance ──────────────────────────────────────────────────────

/// A 1 mS conductance whose function faults once (a Newton failure) when armed (`arm_fault`).
/// pins: p=0, n=1 (PORT)   terms: T0 FLOW{p, n}
/// fn 0: reads [p, n, TIME] writes [T0] partials (0<-0) (0<-1)
pub struct FlakyConductance;
static FLAKY: OnceLock<RawDeviceType> = OnceLock::new();
thread_local! {
    static FAULT_WINDOW: std::cell::Cell<Option<(f64, f64)>> = const { std::cell::Cell::new(None) };
    static FAULTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl FlakyConductance {
    /// Arms this thread's `FlakyConductance`s: the first evaluation with a time inside `window` faults.
    pub fn arm(window: (f64, f64)) {
        FAULT_WINDOW.with(|slot| slot.set(Some(window)));
        FAULTED.with(|faulted| faulted.set(false));
    }

    /// Whether an armed `FlakyConductance` has faulted on this thread.
    pub fn has_faulted() -> bool {
        FAULTED.with(|faulted| faulted.get())
    }

    /// The shape of `FlakyConductance`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = builder.term(MixedShapes::term("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        code.read::<f64>(Read::time());
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_p);
        code.partial(write, read_n);
        builder.function(code);
        builder.freeze().expect("the FlakyG shape freezes")
    }

    /// The module of `FlakyConductance`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<FlakyConductance>(&FLAKY, "FlakyG")
    }
}

impl DeviceImplementation for FlakyConductance {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, FlakyConductance::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((FlakyConductance, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let time = ShapeParts::real(frame, 2)?;
        let inside = FAULT_WINDOW.with(|window| window.get()).is_some_and(|(start, end)| time > start && time < end);
        if inside && !FAULTED.with(|faulted| faulted.replace(true)) {
            return Err(Fault::new(7, "once"));
        }
        let conductance = 1.0e-3;
        let (p, n) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &(conductance * p - conductance * n))?;
        frame.partials(&[conductance, -conductance])
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── Capped ────────────────────────────────────────────────────────────────

/// Bounds every step by its `cap` param through a `CAP` watch.
/// pins: cap=0 (PARAM F64, default 1 ns); p=1 (PORT continuous)
/// watches: W0 CAP;  fn 0: reads [p, cap] writes [W0]; W0 <- cap
pub struct Capped;
static CAPPED: OnceLock<RawDeviceType> = OnceLock::new();
const ONE_NS: [u8; 8] = 1e-9f64.to_le_bytes();

impl Capped {
    /// The shape of `Capped`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let cap = builder.discrete_pin(DiscretePinSpecification::new("cap", &F64, Linkage::parameter()).initial_value(&ONE_NS));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let mut code = FunctionSpecification::new("cap").origin(ORIGIN);
        code.read::<f64>(Read::continuous_pin_value(p));
        code.read::<f64>(Read::discrete_pin_value(cap));
        code.write::<f64>(Write::step_bound());
        builder.function(code);
        builder.freeze().expect("the Capped shape freezes")
    }

    /// The module of `Capped`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Capped>(&CAPPED, "Capped")
    }
}

impl DeviceImplementation for Capped {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Capped::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Capped, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let cap = ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &cap)
    }

    fn react(&self, _: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Ok(ReactionOutcome::Continue)
    }
}

// ─── ClockSource ───────────────────────────────────────────────────────────

/// ```verilog
/// module ClockSrc (inout electrical clk_a, inout electrical gnd);
///     parameter real period = 1.0e-3;
///     real ph;
///     analog begin
///         ph = $abstime - period * floor($abstime / period);
///         V(clk_a, gnd) <+ (ph > period * 0.25 && ph < period * 0.75) ? 1.0 : 0.0;
///     end
/// endmodule
/// ```
/// A timer reaction toggles the private phase pin `hi` at `period/4` and every
/// `period/2` after; the analog function drives `V(clk_a, gnd)` from it, so each
/// edge is a landing solved on the level before it (the user's order: at the
/// falling edge's own instant the source still reads 1, `ClockSrc::at` 0).
///
/// pins: period=0 (PARAM F64, default 1 ms); clk_a=1, gnd=2 (PORT); f=3 (PRIVATE continuous);
///       hi=4 (PRIVATE BIT, init LOW); tick=5 (PRIVATE event); start=6 (GLOBAL START)
/// terms: T0 FLOW{clk_a, gnd} "i", T1 FLOW{f, GROUND} "eq"
/// fn 0: reads [clk_a, gnd, f, hi] writes [T0, T1] partials (0<-f) (1<-clk_a) (1<-gnd)
/// reaction 0 "start": on [start] reads [period] writes [S0 {tick, REPLACE}]; tick after period/4
/// reaction 1 "edge": on [tick] reads [hi, period] writes [S0 {hi}, S1 {tick, REPLACE}];
///   hi <- not hi, no delay; tick after period/2
pub struct ClockSource;
static CLOCK: OnceLock<RawDeviceType> = OnceLock::new();
const ONE_MS: [u8; 8] = 1e-3f64.to_le_bytes();

impl ClockSource {
    /// The shape of `ClockSource`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let period = builder.discrete_pin(DiscretePinSpecification::new("period", &F64, Linkage::parameter()).initial_value(&ONE_MS));
        let a = builder.continuous_pin(ContinuousPinSpecification::new("clk_a", Linkage::port(0)));
        let g = builder.continuous_pin(ContinuousPinSpecification::new("gnd", Linkage::port(1)));
        let branch = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let hi = builder.discrete_pin(DiscretePinSpecification::new("hi", &BIT, Linkage::private()).initial_value(&LOW));
        let tick = builder.event_pin(EventPinSpecification::new("tick", Linkage::private()));
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()));
        let current = builder.term(MixedShapes::term("i", TermOperator::Direct, TermEnd::Pin(a), TermEnd::Pin(g)));
        let equation = builder.term(MixedShapes::term("eq", TermOperator::Direct, TermEnd::Pin(branch), TermEnd::Ground));
        let mut code = FunctionSpecification::new("v").origin(ORIGIN);
        let read_a = code.read::<f64>(Read::continuous_pin_value(a));
        let read_g = code.read::<f64>(Read::continuous_pin_value(g));
        let read_branch = code.read::<f64>(Read::continuous_pin_value(branch));
        code.read::<u8>(Read::discrete_pin_value(hi));
        let write_current = code.write::<f64>(Write::term_value(current));
        let write_equation = code.write::<f64>(Write::term_value(equation));
        code.partial(write_current, read_branch);
        code.partial(write_equation, read_a);
        code.partial(write_equation, read_g);
        builder.function(code);
        let mut begin = ReactionSpecification::new("start").origin(ORIGIN);
        begin.triggered_by(start);
        begin.read::<f64>(Read::discrete_pin_value(period));
        begin.commit_site(CommitSiteSpecification::event_pin(tick).replaces_pending());
        builder.reaction(begin);
        let mut edge = ReactionSpecification::new("edge").origin(ORIGIN);
        edge.triggered_by(tick);
        edge.read::<u8>(Read::discrete_pin_value(hi));
        edge.read::<f64>(Read::discrete_pin_value(period));
        edge.commit_site(CommitSiteSpecification::discrete_pin(hi, 0, 1));
        edge.commit_site(CommitSiteSpecification::event_pin(tick).replaces_pending());
        builder.reaction(edge);
        builder.freeze().expect("the ClockSrc shape freezes")
    }

    /// The module of `ClockSource`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<ClockSource>(&CLOCK, "ClockSrc")
    }
}

impl DeviceImplementation for ClockSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ClockSource::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ClockSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let level = if frame.read::<u8>(ReadPosition::at(3))? == HIGH[0] { 1.0 } else { 0.0 };
        let (a, g, branch) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &branch)?;
        frame.write(WritePosition::at(1), &(a - g - level))?;
        frame.partials(&[1.0, 1.0, -1.0])
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        ReactionCounts::bump("clock");
        if reaction.position() == 0 {
            let period = frame.read::<f64>(ReadPosition::at(0))?;
            frame.commit_site(CommitSiteIndex::at(0)).fire(0.25 * period)?;
        } else {
            let (hi, period) = (frame.read::<u8>(ReadPosition::at(0))?, frame.read::<f64>(ReadPosition::at(1))?);
            frame.commit_site(CommitSiteIndex::at(0)).commit(&((hi != HIGH[0]) as u8), 0.0)?;
            frame.commit_site(CommitSiteIndex::at(1)).fire(0.5 * period)?;
        }
        Ok(ReactionOutcome::Continue)
    }
}

// ─── ToggleFlipFlop ────────────────────────────────────────────────────────

/// ```verilog
/// module ToggleDff (input logic clk, output logic q);
///     integer st;
///     always begin
///         q <= (st % 2) > 0;
///         @(posedge clk) st = st + 1;
///     end
/// endmodule
/// ```
/// pins: clk=0 (PORT BIT); q=1 (PORT BIT, init LOW); rise=2 (PRIVATE event)
/// fn 0 "rise": as the flip-flop's, writes [rise]
/// reaction 0: on [rise] reads [q] writes [S0 {q}]; q <- not q, no delay
pub struct ToggleFlipFlop;
static TOGGLE: OnceLock<RawDeviceType> = OnceLock::new();

impl ToggleFlipFlop {
    /// The shape of `ToggleFlipFlop`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let clk = builder.discrete_pin(DiscretePinSpecification::new("clk", &BIT, Linkage::port(0)));
        let q = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(1)).initial_value(&LOW));
        let rise = builder.event_pin(EventPinSpecification::new("rise", Linkage::private()));
        let mut edge = FunctionSpecification::new("rise").origin(ORIGIN);
        edge.read::<u8>(Read::discrete_pin_value(clk));
        edge.read::<u8>(Read::discrete_pin_previous(clk));
        edge.read::<u8>(Read::discrete_pin_changed(clk));
        edge.write::<u8>(Write::event_pin_fired(rise));
        builder.function(edge);
        let mut toggle = ReactionSpecification::new("toggle").origin(ORIGIN);
        toggle.triggered_by(rise);
        toggle.read::<u8>(Read::discrete_pin_value(q));
        toggle.commit_site(CommitSiteSpecification::discrete_pin(q, 0, 1));
        builder.reaction(toggle);
        builder.freeze().expect("the ToggleDff shape freezes")
    }

    /// The module of `ToggleFlipFlop`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<ToggleFlipFlop>(&TOGGLE, "ToggleDff")
    }
}

impl DeviceImplementation for ToggleFlipFlop {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ToggleFlipFlop::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ToggleFlipFlop, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (now, previous, changed) = (frame.read::<u8>(ReadPosition::at(0))?, frame.read::<u8>(ReadPosition::at(1))?, frame.read::<u8>(ReadPosition::at(2))?);
        let rising = changed == 1 && now == HIGH[0] && previous == LOW[0];
        frame.write(WritePosition::at(0), &(rising as u8))
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        ReactionCounts::bump("toggle");
        let q = frame.read::<u8>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&((q != HIGH[0]) as u8), 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// The per-thread count of the reactions each fixture device ran: the react half of `digital::CallCounts`.
pub struct ReactionCounts;

impl ReactionCounts {
    /// Counts one reaction of the device called `device`.
    pub(crate) fn bump(device: &'static str) {
        CallCounts::bump(device, true);
    }

    /// The reactions this thread ran on devices called `device`.
    pub fn of(device: &str) -> u32 {
        CallCounts::of(device).1
    }
}

/// The terms and bytes every mixed-signal fixture device builds its shape from.
pub struct MixedParts;

impl MixedParts {
    /// An `F64` carrier: its value bytes.
    pub fn real(v: f64) -> [u8; 8] {
        v.to_le_bytes()
    }

    /// The `u32` held in a `COUNT` pin's bytes.
    pub fn count_of(bytes: &[u8]) -> u32 {
        u32::from_le_bytes(bytes[..4].try_into().expect("a COUNT is four bytes"))
    }
}

/// The terms the mixed-signal fixtures declare.
struct MixedShapes;

impl MixedShapes {
    /// The term `name` of operator `operator` between `plus` and `minus`, at this module's origin.
    fn term(name: &'static str, operator: TermOperator, plus: TermEnd, minus: TermEnd) -> TermSpecification<'static> {
        TermSpecification::new(name, operator, plus, minus).origin(ORIGIN)
    }
}
