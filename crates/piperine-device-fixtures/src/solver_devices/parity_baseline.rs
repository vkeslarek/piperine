//! The devices of the solver target `parity_baseline`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage,
    Read, ReactionSpecification, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;
use crate::mixed_design::ReactionCounts;

const ORIGIN: &str = "parity_baseline.rs";
const ONE_VOLT: [u8; 8] = 1.0_f64.to_le_bytes();
const ONE_MS: [u8; 8] = 1e-3_f64.to_le_bytes();

// ─────────────────────────── Analog device doubles ───────────────────────────
// The resistor, capacitor, DC source, AC source and inductor are those of
// `helpers/abi_devices.rs`; the diode and the sine source keep this target's
// own constants (`vt = 0.025_852`, `std::f64::consts::PI`).

/// Shockley diode `i = is·(exp(v/vt) − 1)` between `p` and `n`, `vt = 0.025_852`.
/// pins: p=0, n=1 (PORT); terms T0 FLOW{p, n}; fn 0: reads [p, n] writes [T0] partials (0<-0) (0<-1)
pub struct FixedDiode;
const IS: f64 = 1e-14;
const VT: f64 = 0.025_852;

impl DeviceImplementation for FixedDiode {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ParityBaselineShapes::diode_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((FixedDiode, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let vd = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
        let ex = (vd / VT).exp();
        let gd = IS / VT * ex;
        frame.write(WritePosition::at(0), &(IS * (ex - 1.0)))?;
        frame.partials(&[gd, -gd])
    }
}

/// Sine voltage source `amp·sin(2π·freq·t)` on a private branch current `f`;
/// at the t=0 operating point it is `sin(0) = 0`.
/// pins: p=0, n=1 (PORT); f=2 (PRIVATE); terms T0 FLOW{p, n}, T1 FLOW{f, GROUND}
/// fn 0: reads [p, n, f, TIME] writes [T0, T1] partials (0<-f) (1<-p) (1<-n)
pub struct SineVoltageSource;
const AMP: f64 = 1.0;
const FREQ: f64 = 1000.0;

impl DeviceImplementation for SineVoltageSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ParityBaselineShapes::sine_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SineVoltageSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let v = AMP * (2.0 * std::f64::consts::PI * FREQ * ShapeParts::real(frame, 3)?).sin();
        let (p, n, f) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &f)?;
        frame.write(WritePosition::at(1), &(p - n - v))?;
        frame.partials(&[1.0, 1.0, -1.0])
    }
}

static DIODE: OnceLock<RawDeviceType> = OnceLock::new();
static SINE: OnceLock<RawDeviceType> = OnceLock::new();

// ────────────────────── T2 mixed-signal / digital baselines ──────────────────

/// Analog comparator that samples a node voltage and drives a digital net (A2D):
/// a reaction on `START` and on each crossing of `threshold` writes
/// `out = v ≥ threshold`.
/// pins: threshold=0 (PARAM F64, default 1.0); sense=1 (PORT continuous); out=2 (PORT BIT);
///       up=3, down=4 (PRIVATE event); start=5 (GLOBAL START)
/// crossings: W0 -> up (v − threshold), W1 -> down (threshold − v)
/// fn 0: reads [sense, threshold] writes [W0, W1] partials (0<-0) (1<-0)
/// reaction 0: on [start, up, down] reads [sense, threshold] writes [S0 {out}]
pub struct ThresholdComparator;
static CMP: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for ThresholdComparator {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ParityBaselineShapes::cmp_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ThresholdComparator, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let error = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &error)?;
        frame.write(WritePosition::at(1), &-error)?;
        frame.partials(&[1.0, -1.0])
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        ReactionCounts::bump("comparator");
        let level = if frame.read::<f64>(ReadPosition::at(0))? >= frame.read::<f64>(ReadPosition::at(1))? { HIGH } else { LOW };
        frame.commit_site(CommitSiteIndex::at(0)).commit(&level, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// Digital-gated conductance to ground: when `ctrl` is HIGH it adds `g` from
/// `node` to ground, otherwise nothing (D2A).
/// pins: g=0 (PARAM F64, default 1 mS); ctrl=1 (PORT BIT); node=2 (PORT continuous)
/// terms: T0 FLOW{node, GROUND}; fn 0: reads [ctrl, node, g] writes [T0] partials (0<-1)
pub struct GatedCurrentSink;
static SINK: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for GatedCurrentSink {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ParityBaselineShapes::sink_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((GatedCurrentSink, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let g = if frame.read::<u8>(ReadPosition::at(0))? == HIGH[0] { ShapeParts::real(frame, 2)? } else { 0.0 };
        let node = ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &(g * node))?;
        frame.partials(&[g])
    }
}

// ───────────────────── Digital scheduler snapshot (topology) ──────────────────

/// Constant digital source: `out` is HIGH from power-on (its `init`).
/// pins: out=0 (PORT BIT, init HIGH)
pub struct DigitalSource;
static SRC: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for DigitalSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ParityBaselineShapes::source_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((DigitalSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }
}

impl ThresholdComparator {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<ThresholdComparator>(&CMP, "Comparator")
    }
}

impl DigitalSource {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<DigitalSource>(&SRC, "DigitalSource")
    }
}

impl FixedDiode {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<FixedDiode>(&DIODE, "Diode")
    }
}

impl GatedCurrentSink {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<GatedCurrentSink>(&SINK, "GatedISink")
    }
}

impl SineVoltageSource {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<SineVoltageSource>(&SINE, "SineVsrc")
    }
}

/// The shapes the `parity_baseline` devices are built from.
pub struct ParityBaselineShapes;

impl ParityBaselineShapes {
    /// The `FLOW` term `name` between two term ends.
    fn flow(name: &'static str, plus: TermEnd, minus: TermEnd) -> TermSpecification<'static> {
        TermSpecification::new(name, TermOperator::Direct, plus, minus).origin(ORIGIN)
    }

    /// The shape of `FixedDiode`, built once and shared by every instance.
    pub fn diode_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = builder.term(ParityBaselineShapes::flow("i", TermEnd::Pin(p), TermEnd::Pin(n)));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_p);
        code.partial(write, read_n);
        builder.function(code);
        builder.freeze().expect("the fixed diode freezes")
    }

    /// The shape of `SineVoltageSource`, built once and shared by every instance.
    pub fn sine_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let f = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let current = builder.term(ParityBaselineShapes::flow("i", TermEnd::Pin(p), TermEnd::Pin(n)));
        let equation = builder.term(ParityBaselineShapes::flow("eq", TermEnd::Pin(f), TermEnd::Ground));
        let mut code = FunctionSpecification::new("v").origin(ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        let read_f = code.read::<f64>(Read::continuous_pin_value(f));
        code.read::<f64>(Read::time());
        let write_current = code.write::<f64>(Write::term_value(current));
        let write_equation = code.write::<f64>(Write::term_value(equation));
        code.partial(write_current, read_f);
        code.partial(write_equation, read_p);
        code.partial(write_equation, read_n);
        builder.function(code);
        builder.freeze().expect("the sine source freezes")
    }

    /// The shape of `ThresholdComparator`, built once and shared by every instance.
    pub fn cmp_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let threshold = ShapeParts::real_parameter(&mut builder, "threshold", Some(&ONE_VOLT));
        let sense = builder.continuous_pin(ContinuousPinSpecification::new("sense", Linkage::port(0)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(1)));
        let up = builder.event_pin(EventPinSpecification::new("up", Linkage::private()));
        let down = builder.event_pin(EventPinSpecification::new("down", Linkage::private()));
        let start = builder.event_pin(EventPinSpecification::new("start", Linkage::start()));
        let rise = builder.crossing(CrossingSpecification::new("rise", up).origin(ORIGIN));
        let fall = builder.crossing(CrossingSpecification::new("fall", down).origin(ORIGIN));
        let mut error = FunctionSpecification::new("e").origin(ORIGIN);
        let read_sense = error.read::<f64>(Read::continuous_pin_value(sense));
        error.read::<f64>(Read::discrete_pin_value(threshold));
        let write_rise = error.write::<f64>(Write::crossing_value(rise));
        let write_fall = error.write::<f64>(Write::crossing_value(fall));
        error.partial(write_rise, read_sense);
        error.partial(write_fall, read_sense);
        builder.function(error);
        let mut sample = ReactionSpecification::new("sample").origin(ORIGIN);
        sample.triggered_by(start);
        sample.triggered_by(up);
        sample.triggered_by(down);
        sample.read::<f64>(Read::continuous_pin_value(sense));
        sample.read::<f64>(Read::discrete_pin_value(threshold));
        sample.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
        builder.reaction(sample);
        builder.freeze().expect("the threshold comparator freezes")
    }

    /// The shape of `GatedCurrentSink`, built once and shared by every instance.
    pub fn sink_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let g = ShapeParts::real_parameter(&mut builder, "g", Some(&ONE_MS));
        let ctrl = builder.discrete_pin(DiscretePinSpecification::new("ctrl", &BIT, Linkage::port(0)));
        let node = builder.continuous_pin(ContinuousPinSpecification::new("node", Linkage::port(1)));
        let current = builder.term(ParityBaselineShapes::flow("i", TermEnd::Pin(node), TermEnd::Ground));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        code.read::<u8>(Read::discrete_pin_value(ctrl));
        let read_node = code.read::<f64>(Read::continuous_pin_value(node));
        code.read::<f64>(Read::discrete_pin_value(g));
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_node);
        builder.function(code);
        builder.freeze().expect("the gated current sink freezes")
    }

    /// The shape of `DigitalSource`, built once and shared by every instance.
    pub fn source_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(0)).initial_value(&HIGH));
        builder.freeze().expect("the digital source freezes")
    }
}
