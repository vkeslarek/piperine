//! The analog side's own fixture devices, each built for one rule of the analog assembly. The worked
//! examples they sit beside live in `examples`. Every shape lists its `PARAM` pins first (P5). The devices are
//! written on the authoring surface, except `BadLimit`, which breaks an ABI rule on purpose and so writes its
//! shape without the checks of `freeze`.

use std::ptr::NonNull;
use std::sync::{Mutex, OnceLock};

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::F64;
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{
    List, RawCreated, RawDeviceType, RawFailureMessage, RawFunctionFrame, RawInstance, RawParameterValue, RawReactionFrame, ShapeField, ShapeLayout,
    Str, status,
};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{
    CommitSiteIndex, ContinuousPinIndex, DiscretePinIndex, FunctionIndex, LimitIndex, ReactionIndex, ReadPosition, TermIndex, WritePosition,
};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, LimitSpecification,
    Linkage, Read, ReactionSpecification, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, ToleranceSource,
    TraceSpecification, Write,
};
use piperine_abi::shape::specification::Aspect;

use crate::circuit::{Capacitor, Resistor, VoltageSource};
use crate::digital::DataFlipFlop;
use crate::examples::{DigitalToAnalog, K_B, KF, LimitingDiode, Q, ShapeParts};
use crate::mixed_design::Comparator;

const SQRT_2: f64 = std::f64::consts::SQRT_2;

/// The pieces the shapes of these fixtures share.
struct AnalogShapes;

impl AnalogShapes {
    /// The continuous port `name` at port position `position`.
    fn port(builder: &mut ShapeBuilder, name: &'static str, position: u32) -> ContinuousPinIndex {
        builder.continuous_pin(ContinuousPinSpecification::new(name, Linkage::port(position)))
    }

    /// The two continuous ports `first` (position 0) and `second` (position 1).
    fn ports(builder: &mut ShapeBuilder, first: &'static str, second: &'static str) -> (ContinuousPinIndex, ContinuousPinIndex) {
        (Self::port(builder, first, 0), Self::port(builder, second, 1))
    }

    /// An `F64` parameter with no default.
    fn parameter(builder: &mut ShapeBuilder, name: &'static str) -> DiscretePinIndex {
        ShapeParts::real_parameter(builder, name, None)
    }

    /// The `FLOW` term `name` between pins `plus` and `minus`.
    fn flow(builder: &mut ShapeBuilder, name: &'static str, plus: ContinuousPinIndex, minus: ContinuousPinIndex) -> TermIndex {
        builder.term(ShapeParts::flow_between(name, plus, minus))
    }

    /// The `FLOW` term `name` between pin `plus` and the reference node.
    fn flow_to_ground(builder: &mut ShapeBuilder, name: &'static str, plus: ContinuousPinIndex) -> TermIndex {
        builder.term(ShapeParts::term_between(name, TermOperator::Direct, TermEnd::Pin(plus), TermEnd::Ground))
    }

    /// The function `name` reading `a`, `k` and `parameter`, writing `term`, with a partial against each read.
    fn through(builder: &mut ShapeBuilder, name: &'static str, term: TermIndex, ends: (ContinuousPinIndex, ContinuousPinIndex), parameter: DiscretePinIndex) {
        let mut code = FunctionSpecification::new(name);
        let reads = [
            code.read::<f64>(Read::continuous_pin_value(ends.0)),
            code.read::<f64>(Read::continuous_pin_value(ends.1)),
            code.read::<f64>(Read::discrete_pin_value(parameter)),
        ];
        let write = code.write::<f64>(Write::term_value(term));
        for read in reads {
            code.partial(write, read);
        }
        builder.function(code);
    }

    /// The function `limit`: reads `a`, `k` and `extra`; writes the proposed and the limited value of `limit`;
    /// partials of the proposed value against `a` and `k`.
    fn limit_function(builder: &mut ShapeBuilder, limit: LimitIndex, ends: (ContinuousPinIndex, ContinuousPinIndex), extra: &[Read]) {
        let mut code = FunctionSpecification::new("limit");
        let (a, k) = (code.read::<f64>(Read::continuous_pin_value(ends.0)), code.read::<f64>(Read::continuous_pin_value(ends.1)));
        for read in extra {
            code.read_bytes(*read, Self::read_length(*read));
        }
        let proposed = code.write::<f64>(Write::limit_proposed(limit));
        code.write::<f64>(Write::limit_value(limit));
        code.partial(proposed, a);
        code.partial(proposed, k);
        builder.function(code);
    }

    /// The byte length of an extra read of a limit function: a flag for the age, `STATIC` and `changed`, else a real.
    fn read_length(read: Read) -> u32 {
        match read.aspect() {
            Aspect::LimitAge | Aspect::Equilibrium => 1,
            _ => 8,
        }
    }

    /// The function `name` reading the value of `limit`, writing `term`, with a partial of the write against it.
    fn limit_term(builder: &mut ShapeBuilder, name: &'static str, limit: LimitIndex, term: TermIndex) {
        let mut code = FunctionSpecification::new(name);
        let value = code.read::<f64>(Read::limit_value(limit));
        let write = code.write::<f64>(Write::term_value(term));
        code.partial(write, value);
        builder.function(code);
    }
}

/// A capacitor whose `DDT` term gives its own `abstol` (§14).
/// pins: c=0, tol=1 (PARAM F64); p=2, n=3 (PORT)      terms: T0 DDT{p,n} "q", abstol = tol
pub struct TightCapacitor;

impl TightCapacitor {
    /// The shape of `TightCapacitor`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let c = AnalogShapes::parameter(&mut builder, "c");
        let tolerance = AnalogShapes::parameter(&mut builder, "tol");
        let ends = AnalogShapes::ports(&mut builder, "p", "n");
        let term = TermSpecification::new("q", TermOperator::TimeDerivative, TermEnd::Pin(ends.0), TermEnd::Pin(ends.1)).origin("ABI §11").state_tolerance(ToleranceSource::Pin(tolerance));
        let q = builder.term(term);
        AnalogShapes::through(&mut builder, "q", q, ends, c);
        builder.freeze().expect("the tight capacitor freezes")
    }
}

impl DeviceImplementation for TightCapacitor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TightCapacitor::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((TightCapacitor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (v, c) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(c * v))?;
        frame.partials(&[c, -c, v])
    }
}

/// Every fixture module, by name.
#[derive(Clone, Copy)]
pub struct FixtureModules {
    /// The module of the resistor fixture.
    pub resistor: &'static RawDeviceType,
    /// The module of the diode fixture.
    pub diode: &'static RawDeviceType,
    /// The module of the capacitor fixture.
    pub capacitor: &'static RawDeviceType,
    /// The module of the flip flop fixture.
    pub flip_flop: &'static RawDeviceType,
    /// The module of the comparator fixture.
    pub comparator: &'static RawDeviceType,
    /// The module of the dac fixture.
    pub digital_to_analog: &'static RawDeviceType,
    /// The module of the cubic fixture.
    pub cubic: &'static RawDeviceType,
    /// The module of the bad limit fixture.
    pub bad_limit: &'static RawDeviceType,
    /// The module of the source fixture.
    pub source: &'static RawDeviceType,
    /// The module of the counted fixture.
    pub counted: &'static RawDeviceType,
    /// The module of the probe fixture.
    pub probe: &'static RawDeviceType,
    /// The module of the faulty fixture.
    pub faulty: &'static RawDeviceType,
    /// The module of the plain diode fixture.
    pub plain_diode: &'static RawDeviceType,
    /// The module of the vsource fixture.
    pub voltage_source: &'static RawDeviceType,
    /// The module of the clamp fixture.
    pub clamp: &'static RawDeviceType,
    /// The module of the limit pair fixture.
    pub limit_pair: &'static RawDeviceType,
    /// The module of the limit pair whose limits read each other.
    pub limit_cycle: &'static RawDeviceType,
    /// The module of the owner fixture.
    pub owner: &'static RawDeviceType,
    /// The module of the reader fixture.
    pub reader: &'static RawDeviceType,
    /// The module of the tracker fixture.
    pub tracker: &'static RawDeviceType,
    /// The module of the delay line fixture.
    pub delay_line: &'static RawDeviceType,
    /// The module of the trio fixture.
    pub trio: &'static RawDeviceType,
    /// The module of the ac vsource fixture.
    pub ac_voltage_source: &'static RawDeviceType,
    /// The module of the noisy fixture.
    pub noisy: &'static RawDeviceType,
    /// The module of the split fixture.
    pub split: &'static RawDeviceType,
    /// The module of the flicker fixture.
    pub flicker: &'static RawDeviceType,
    /// The module of the capper fixture.
    pub cap_watch_device: &'static RawDeviceType,
    /// The module of the tracer fixture.
    pub tracer: &'static RawDeviceType,
    /// The module of the sample hold fixture.
    pub sample_hold: &'static RawDeviceType,
    /// The module of the charge diode fixture.
    pub charge_diode: &'static RawDeviceType,
    /// The module of the tight capacitor fixture.
    pub tight_capacitor: &'static RawDeviceType,
    /// The module of the exponential kernel fixture.
    pub exponential_kernel: &'static RawDeviceType,
}

/// pins: k=0 (PARAM F64); p=1, n=2 (PORT continuous)
/// terms: T0 FLOW {p, n} "i" = k·v³, whose partials vanish at v = 0
/// fn 0 "i": reads [p, n, k] writes [T0] partials (0←0) (0←1) (0←2)
pub struct Cubic;

impl Cubic {
    /// The shape of `Cubic`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let k = AnalogShapes::parameter(&mut builder, "k");
        let ends = AnalogShapes::ports(&mut builder, "p", "n");
        let i = AnalogShapes::flow(&mut builder, "i", ends.0, ends.1);
        AnalogShapes::through(&mut builder, "i", i, ends, k);
        builder.freeze().expect("the cubic freezes")
    }
}

impl DeviceImplementation for Cubic {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Cubic::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Cubic, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (v, k) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(k * v * v * v))?;
        let g = 3.0 * k * v * v;
        frame.partials(&[g, -g, v * v * v])
    }
}

/// A shape that breaks ABI §6.2: one function writes a limit and a term
/// without `OWNS_CORRECTION`.
/// continuous pins: a=0, k=1 (port)   limits: L0 "vd"   terms: T0 DIRECT {a, k} "i"
/// fn 0 "both": reads [a, k] writes [L0 proposed, L0 value, T0]
pub struct BadLimit;
static BAD_LIMIT: OnceLock<SharedShape> = OnceLock::new();

impl BadLimit {
    /// The shape that breaks the rule, written without the checks of `freeze`.
    pub fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let a = builder.continuous_pin(ContinuousPinSpecification::new("a", Linkage::port(0)));
        let k = builder.continuous_pin(ContinuousPinSpecification::new("k", Linkage::port(1)));
        let vd = builder.limit(LimitSpecification::new("vd").origin("fixture:bad_limit"));
        let i = builder.term(ShapeParts::flow_between("i", a, k));
        let mut both = FunctionSpecification::new("both").origin("fixture:bad_limit:fn0");
        both.read::<f64>(Read::continuous_pin_value(a));
        both.read::<f64>(Read::continuous_pin_value(k));
        both.write::<f64>(Write::limit_proposed(vd));
        both.write::<f64>(Write::limit_value(vd));
        both.write::<f64>(Write::term_value(i));
        builder.function(both);
        builder.written_unchecked()
    }

    /// A foreign device type whose `create` hands out the shape unchecked, as a C
    /// library could: the thunks of `piperine_abi::thunk` validate before they
    /// return a shape, so only a hand-written device type reaches bind with one that
    /// breaks a rule. Its instance is never called.
    pub fn module() -> RawDeviceType {
        // SAFETY: the default shape is a static shape that lives for the
        // process; `create` hands out that shape and a never-dereferenced
        // instance, `destroy` frees nothing, and `evaluate`/`react` read nothing.
        unsafe {
            RawDeviceType::from_raw_parts(
                Str::from_static("BadLimit"),
                BAD_LIMIT.get_or_init(BadLimit::shape).as_raw(),
                std::ptr::null(),
                BadLimit::create,
                BadLimit::destroy,
                BadLimit::evaluate,
                BadLimit::react,
            )
        }
    }

    /// `create`: hands out the unchecked shape and a never-dereferenced instance.
    extern "C" fn create(_: *const RawDeviceType, _: List<RawParameterValue>, _: *mut RawFailureMessage) -> RawCreated {
        let shape = BAD_LIMIT.get_or_init(BadLimit::shape).as_raw();
        RawCreated { status: status::OK, instance: NonNull::dangling().as_ptr(), shape }
    }

    /// `destroy`: frees nothing.
    extern "C" fn destroy(_: *mut RawInstance) {}

    /// `evaluate`: reads nothing and faults.
    extern "C" fn evaluate(_: *mut RawInstance, _: u32, _: *const RawFunctionFrame) -> u32 {
        status::FAULT
    }

    /// `react`: reads nothing and faults.
    extern "C" fn react(_: *mut RawInstance, _: u32, _: *const RawReactionFrame) -> u32 {
        status::FAULT
    }
}

// ─── Recording fixtures ─────────────────────────────────────────────────────

/// One call of a recording fixture: its tag, the bytes it read and which of
/// its partials were seeded.
#[derive(Clone, Debug)]
pub struct RecordedCall {
    /// The tag.
    pub tag: u64,
    /// The reads.
    pub reads: Vec<Vec<u8>>,
    /// The seed.
    pub seed: Vec<bool>,
}

static CALLS: Mutex<Vec<RecordedCall>> = Mutex::new(Vec::new());

/// pins: tag=0, idc=1 (PARAM F64); p=2, n=3 (PORT continuous)
/// terms: T0 FLOW {p, n} "i" = idc: a current source that reads only a param
/// fn 0 "i": reads [idc] writes [T0] partials (0←0)=1        (records every call)
pub struct CurrentSource {
    tag: u64,
}

impl CurrentSource {
    /// The shape of `CurrentSource`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        AnalogShapes::parameter(&mut builder, "tag");
        let idc = AnalogShapes::parameter(&mut builder, "idc");
        let ends = AnalogShapes::ports(&mut builder, "p", "n");
        let i = AnalogShapes::flow(&mut builder, "i", ends.0, ends.1);
        let mut code = FunctionSpecification::new("i");
        let read = code.read::<f64>(Read::discrete_pin_value(idc));
        let write = code.write::<f64>(Write::term_value(i));
        code.partial(write, read);
        builder.function(code);
        builder.freeze().expect("the current source freezes")
    }
}

impl DeviceImplementation for CurrentSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, CurrentSource::shape)
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((CurrentSource { tag: RecordedCall::tag_of(values) }, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        RecordedCall::record(self.tag, frame, 1, 1)?;
        let idc = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &idc)?;
        frame.partials(&[1.0])
    }
}

/// pins: tag=0, r=1 (PARAM F64); p=2, n=3 (PORT continuous)
/// terms: T0 FLOW {p, n} "i"
/// fn 0 "i": reads [p, n, r] writes [T0] partials (0←0) (0←1) (0←2)   (records every call)
pub struct CountedResistor {
    tag: u64,
}

impl CountedResistor {
    /// The shape of `CountedResistor`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        AnalogShapes::parameter(&mut builder, "tag");
        let r = AnalogShapes::parameter(&mut builder, "r");
        let ends = AnalogShapes::ports(&mut builder, "p", "n");
        let i = AnalogShapes::flow(&mut builder, "i", ends.0, ends.1);
        AnalogShapes::through(&mut builder, "i", i, ends, r);
        builder.freeze().expect("the counted resistor freezes")
    }
}

impl DeviceImplementation for CountedResistor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, CountedResistor::shape)
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((CountedResistor { tag: RecordedCall::tag_of(values) }, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        RecordedCall::record(self.tag, frame, 3, 3)?;
        let (v, r) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(v / r))?;
        frame.partials(&[1.0 / r, -1.0 / r, -v / (r * r)])
    }
}

/// pins: tag=0 (PARAM F64); p=1 (PORT continuous)
/// terms: T0 FLOW {p, GROUND} "g" = v(p): a 1 S conductance
/// fn 0 "g": reads [p, TIME, FREQ, STATIC, GMIN, SOURCE_SCALE] writes [T0] partials (0←0)=1   (records)
pub struct RecordingConductance {
    tag: u64,
}

impl RecordingConductance {
    /// The shape of `RecordingConductance`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        AnalogShapes::parameter(&mut builder, "tag");
        let p = AnalogShapes::port(&mut builder, "p", 0);
        let g = AnalogShapes::flow_to_ground(&mut builder, "g", p);
        let mut code = FunctionSpecification::new("g");
        let read = code.read::<f64>(Read::continuous_pin_value(p));
        code.read::<f64>(Read::time());
        code.read::<f64>(Read::frequency());
        code.read::<u8>(Read::equilibrium());
        code.read::<f64>(Read::minimum_conductance());
        code.read::<f64>(Read::source_scale());
        let write = code.write::<f64>(Write::term_value(g));
        code.partial(write, read);
        builder.function(code);
        builder.freeze().expect("the recording conductance freezes")
    }
}

impl DeviceImplementation for RecordingConductance {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, RecordingConductance::shape)
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((RecordingConductance { tag: RecordedCall::tag_of(values) }, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        RecordedCall::record(self.tag, frame, 6, 1)?;
        let v = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &v)?;
        frame.partials(&[1.0])
    }
}

/// pins: mode=0 (PARAM F64); p=1, n=2 (PORT continuous)
/// terms: T0 FLOW {p, n} "i" = v(p) − v(n), origin "fixture:faulty:T0"
/// fn 0 "i": reads [p, n, mode] writes [T0] partials (0←0) (0←1) (0←2)
/// mode 1: the value is NaN; 2: the seeded partial (0←0) is +inf; 3: the
/// partial against the param (never seeded in a Newton solve) is +inf;
/// 4: the call faults with code 7.
pub struct ModeFaulty;

impl ModeFaulty {
    /// The shape of `ModeFaulty`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let mode = AnalogShapes::parameter(&mut builder, "mode");
        let ends = AnalogShapes::ports(&mut builder, "p", "n");
        let i = builder.term(ShapeParts::flow_between("i", ends.0, ends.1).origin("fixture:faulty:T0"));
        let mut code = FunctionSpecification::new("i").origin("fixture:faulty:fn0");
        let reads = [
            code.read::<f64>(Read::continuous_pin_value(ends.0)),
            code.read::<f64>(Read::continuous_pin_value(ends.1)),
            code.read::<f64>(Read::discrete_pin_value(mode)),
        ];
        let write = code.write::<f64>(Write::term_value(i));
        for read in reads {
            code.partial(write, read);
        }
        builder.function(code);
        builder.freeze().expect("the faulty device freezes")
    }
}

impl DeviceImplementation for ModeFaulty {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ModeFaulty::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ModeFaulty, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let mode = ShapeParts::real(frame, 2)?;
        if mode == 4.0 {
            return Err(Fault::new(7, "mode four"));
        }
        let v = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &if mode == 1.0 { f64::NAN } else { v })?;
        let g = if mode == 2.0 { f64::INFINITY } else { 1.0 };
        let dm = if mode == 3.0 { f64::INFINITY } else { 0.0 };
        frame.partials(&[g, -1.0, dm])
    }
}

// ─── Plain devices for analytic circuits ────────────────────────────────────

/// The thermal voltage of the plain diode, as `tests/helpers/devices.rs` of
/// `piperine-solver` writes it.
pub const VT: f64 = 0.02585;

/// pins: is=0 (PARAM F64); a=1, k=2 (PORT continuous)
/// terms: T0 FLOW {a, k} "id" = is·(exp(v/VT) − 1), no limiting
/// fn 0 "id": reads [a, k, is] writes [T0] partials (0←0) (0←1) (0←2)
pub struct PlainDiode;

impl PlainDiode {
    /// The shape of `PlainDiode`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let is = AnalogShapes::parameter(&mut builder, "is");
        let ends = AnalogShapes::ports(&mut builder, "a", "k");
        let id = AnalogShapes::flow(&mut builder, "id", ends.0, ends.1);
        AnalogShapes::through(&mut builder, "id", id, ends, is);
        builder.freeze().expect("the plain diode freezes")
    }
}

impl DeviceImplementation for PlainDiode {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, PlainDiode::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((PlainDiode, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (v, is) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        let e = (v / VT).exp();
        frame.write(WritePosition::at(0), &(is * (e - 1.0)))?;
        let gd = is * e / VT;
        frame.partials(&[gd, -gd, e - 1.0])
    }
}

// ─── Limiting fixtures ──────────────────────────────────────────────────────

/// The conductance scale of the limiting fixtures.
pub const G_LIMIT: f64 = 1e-3;

/// A limit whose held iterate is offset from the proposed value by a param.
/// pins: off=0 (PARAM F64); a=1, k=2 (PORT continuous)
/// limits: x     terms: T0 FLOW {a, k} "i" = G_LIMIT·x̂²
/// fn 0 "limit": reads [a, k, off] writes [x.PROPOSED = v(a) − v(k), x.LIMITED = PROPOSED + off]
///               partials (0←0)=1 (0←1)=−1
/// fn 1 "i":     reads [x] writes [T0] partials (0←0)=2·G_LIMIT·x̂
pub struct Clamp;

impl Clamp {
    /// The shape of `Clamp`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let off = AnalogShapes::parameter(&mut builder, "off");
        let ends = AnalogShapes::ports(&mut builder, "a", "k");
        let x = builder.limit(LimitSpecification::new("x").origin("fixture:clamp:I0"));
        let i = AnalogShapes::flow(&mut builder, "i", ends.0, ends.1);
        AnalogShapes::limit_function(&mut builder, x, ends, &[Read::discrete_pin_value(off)]);
        AnalogShapes::limit_term(&mut builder, "i", x, i);
        builder.freeze().expect("the clamp freezes")
    }
}

impl DeviceImplementation for Clamp {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Clamp::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Clamp, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let x = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
            let off = ShapeParts::real(frame, 2)?;
            frame.write(WritePosition::at(0), &x)?;
            frame.write(WritePosition::at(1), &(x + off))?;
            frame.partials(&[1.0, -1.0])
        } else {
            let xh = ShapeParts::real(frame, 0)?;
            frame.write(WritePosition::at(0), &(G_LIMIT * xh * xh))?;
            frame.partials(&[2.0 * G_LIMIT * xh])
        }
    }
}

/// Two limits, the second of which reads the first, their functions listed in the other order (ABI §6.2). With `CYCLE` the
/// first reads the second too, which bind refuses.
/// pins: k=0 (PARAM F64); a=1 (PORT continuous)
/// limits: x, y     terms: T0 FLOW {a, GROUND} "i" = k·ŷ²
/// fn 0 "y": reads [x, k] writes [y.PROPOSED = k·x̂, y.LIMITED = k·x̂ + 0.3] partials (0←0) (0←1)
/// fn 1 "x": reads [a, k] (and y with `CYCLE`) writes [x.PROPOSED = k·v(a), x.LIMITED = k·v(a) − 0.1] partials (0←0) (0←1)
/// fn 2 "i": reads [y, k] writes [T0] partials (0←0) (0←1)
pub struct LimitPair<const CYCLE: bool>;

impl<const CYCLE: bool> LimitPair<CYCLE> {
    /// The shape of `LimitPair`.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let k = AnalogShapes::parameter(&mut builder, "k");
        let a = AnalogShapes::port(&mut builder, "a", 0);
        let x = builder.limit(LimitSpecification::new("x").origin("fixture:limit_pair:x"));
        let y = builder.limit(LimitSpecification::new("y").origin("fixture:limit_pair:y"));
        let i = AnalogShapes::flow_to_ground(&mut builder, "i", a);
        for (name, input, limit) in [("y", Read::limit_value(x), y), ("x", Read::continuous_pin_value(a), x)] {
            let mut code = FunctionSpecification::new(name);
            let (input, k) = (code.read::<f64>(input), code.read::<f64>(Read::discrete_pin_value(k)));
            if CYCLE && name == "x" {
                code.read::<f64>(Read::limit_value(y));
            }
            let proposed = code.write::<f64>(Write::limit_proposed(limit));
            code.write::<f64>(Write::limit_value(limit));
            code.partial(proposed, input);
            code.partial(proposed, k);
            builder.function(code);
        }
        let mut code = FunctionSpecification::new("i");
        let (input, k) = (code.read::<f64>(Read::limit_value(y)), code.read::<f64>(Read::discrete_pin_value(k)));
        let term = code.write::<f64>(Write::term_value(i));
        code.partial(term, input);
        code.partial(term, k);
        builder.function(code);
        builder.freeze().expect("the limit pair freezes")
    }
}

impl<const CYCLE: bool> DeviceImplementation for LimitPair<CYCLE> {
    fn default_shape() -> &'static SharedShape {
        static PLAIN: OnceLock<SharedShape> = OnceLock::new();
        static CYCLIC: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(if CYCLE { &CYCLIC } else { &PLAIN }, Self::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LimitPair, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (input, k) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        if function.position() == 2 {
            frame.write(WritePosition::at(0), &(k * input * input))?;
            return frame.partials(&[2.0 * k * input, input * input]);
        }
        let shift = if function.position() == 0 { 0.3 } else { -0.1 };
        frame.write(WritePosition::at(0), &(k * input))?;
        frame.write(WritePosition::at(1), &(k * input + shift))?;
        frame.partials(&[k, input])
    }
}

/// A function that writes a limit and the term depending on it in one call
/// (a compiled foreign model, ABI §6.2): flagged `OWNS_CORRECTION`.
/// pins: off=0 (PARAM F64); a=1, k=2 (PORT continuous)
/// limits: x     terms: T0 FLOW {a, k} "i" = G_LIMIT·(v(a) − v(k)) + 1e-3
/// fn 0 "all" OWNS_CORRECTION: reads [a, k, off]
///     writes [x.PROPOSED = v, x.LIMITED = v + off, T0]
///     partials (0←0)=1 (0←1)=−1 (2←0)=G_LIMIT (2←1)=−G_LIMIT
pub struct CorrectionOwner;

impl CorrectionOwner {
    /// The shape of `CorrectionOwner`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let off = AnalogShapes::parameter(&mut builder, "off");
        let ends = AnalogShapes::ports(&mut builder, "a", "k");
        let x = builder.limit(LimitSpecification::new("x").origin("fixture:owner:I0"));
        let i = AnalogShapes::flow(&mut builder, "i", ends.0, ends.1);
        let mut code = FunctionSpecification::new("all");
        code.owns_limit_correction();
        let (a, k) = (code.read::<f64>(Read::continuous_pin_value(ends.0)), code.read::<f64>(Read::continuous_pin_value(ends.1)));
        code.read::<f64>(Read::discrete_pin_value(off));
        let proposed = code.write::<f64>(Write::limit_proposed(x));
        code.write::<f64>(Write::limit_value(x));
        let term = code.write::<f64>(Write::term_value(i));
        code.partial(proposed, a);
        code.partial(proposed, k);
        code.partial(term, a);
        code.partial(term, k);
        builder.function(code);
        builder.freeze().expect("the correction owner freezes")
    }
}

impl DeviceImplementation for CorrectionOwner {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, CorrectionOwner::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((CorrectionOwner, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let v = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &v)?;
        frame.write(WritePosition::at(1), &(v + ShapeParts::real(frame, 2)?))?;
        frame.write(WritePosition::at(2), &(G_LIMIT * v + 1e-3))?;
        frame.partials(&[1.0, -1.0, G_LIMIT, -G_LIMIT])
    }
}

/// A limit that no function writes, read by one (ABI §6.2).
/// pins: tag=0 (PARAM F64); a=1 (PORT continuous)
/// limits: x     terms: T0 FLOW {a, GROUND} "i" = 2·x̂
/// fn 0 "i": reads [x] writes [T0] partials (0←0)=2        (records every call)
pub struct LimitReader {
    tag: u64,
}

impl LimitReader {
    /// The shape of `LimitReader`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        AnalogShapes::parameter(&mut builder, "tag");
        let a = AnalogShapes::port(&mut builder, "a", 0);
        let x = builder.limit(LimitSpecification::new("x").origin("fixture:reader:I0"));
        let i = AnalogShapes::flow_to_ground(&mut builder, "i", a);
        AnalogShapes::limit_term(&mut builder, "i", x, i);
        builder.freeze().expect("the limit reader freezes")
    }
}

impl DeviceImplementation for LimitReader {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, LimitReader::shape)
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LimitReader { tag: RecordedCall::tag_of(values) }, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        RecordedCall::record(self.tag, frame, 1, 1)?;
        let xh = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &(2.0 * xh))?;
        frame.partials(&[2.0])
    }
}

/// A limit that never limits, recording what its function reads of it.
/// pins: tag=0 (PARAM F64); a=1, k=2 (PORT continuous)
/// limits: x     terms: T0 FLOW {a, k} "i" = G_LIMIT·x̂
/// fn 0 "limit": reads [a, k, x.LAST, x.AGE, STATIC] writes [x.PROPOSED, x.LIMITED] = v, v
///               partials (0←0)=1 (0←1)=−1            (records every call)
/// fn 1 "i":     reads [x] writes [T0] partials (0←0)=G_LIMIT
pub struct Tracker {
    tag: u64,
}

impl Tracker {
    /// The shape of `Tracker`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        AnalogShapes::parameter(&mut builder, "tag");
        let ends = AnalogShapes::ports(&mut builder, "a", "k");
        let x = builder.limit(LimitSpecification::new("x").origin("fixture:tracker:I0"));
        let i = AnalogShapes::flow(&mut builder, "i", ends.0, ends.1);
        AnalogShapes::limit_function(&mut builder, x, ends, &[Read::limit_previous(x), Read::limit_age(x), Read::equilibrium()]);
        AnalogShapes::limit_term(&mut builder, "i", x, i);
        builder.freeze().expect("the tracker freezes")
    }
}

impl DeviceImplementation for Tracker {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Tracker::shape)
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Tracker { tag: RecordedCall::tag_of(values) }, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            RecordedCall::record(self.tag, frame, 5, 2)?;
            let v = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
            frame.write(WritePosition::at(0), &v)?;
            frame.write(WritePosition::at(1), &v)?;
            frame.partials(&[1.0, -1.0])
        } else {
            let xh = ShapeParts::real(frame, 0)?;
            frame.write(WritePosition::at(0), &(G_LIMIT * xh))?;
            frame.partials(&[G_LIMIT])
        }
    }
}

// ─── Delay fixture ──────────────────────────────────────────────────────────

/// pins: td=0, max=1 (PARAM F64); a=2, o=3 (PORT continuous)
/// terms: T0 DELAY {o, GROUND} "d" = v(a), delay td, bound `max`;  origin "fixture:delay:T0"
/// fn 0 "d": reads [a, td] writes [T0.VALUE, T0.TIME] partials (0←0)=1
pub struct DelayLine;

impl DelayLine {
    /// The shape of `DelayLine`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let td = AnalogShapes::parameter(&mut builder, "td");
        let max = AnalogShapes::parameter(&mut builder, "max");
        let (a, o) = AnalogShapes::ports(&mut builder, "a", "o");
        let delayed = TermSpecification::new("d", TermOperator::Delay, TermEnd::Pin(o), TermEnd::Ground)
            .origin("fixture:delay:T0")
            .maximum_delay(ToleranceSource::Pin(max));
        let d = builder.term(delayed);
        let mut code = FunctionSpecification::new("d");
        let read = code.read::<f64>(Read::continuous_pin_value(a));
        code.read::<f64>(Read::discrete_pin_value(td));
        let value = code.write::<f64>(Write::term_value(d));
        code.write::<f64>(Write::term_delay(d));
        code.partial(value, read);
        builder.function(code);
        builder.freeze().expect("the delay line freezes")
    }
}

impl DeviceImplementation for DelayLine {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, DelayLine::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((DelayLine, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (v, td) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &v)?;
        frame.write(WritePosition::at(1), &td)?;
        frame.partials(&[1.0])
    }
}

// ─── Convolution fixture ────────────────────────────────────────────────────

/// The output of a low-pass of order `order` (1 or 2) and time constant `tau`, written as the
/// convolution of its input with the filter's impulse response `k(t) = tⁿ⁻¹·e^(−t/τ)/(τⁿ·(n − 1)!)`
/// (ABI §6.1.1): `v(o) = (k ∗ v(a))(t)`.
/// pins: tau=0, order=1, reltol=2, abstol=3 (PARAM F64); a=4, o=5 (PORT continuous)
/// terms: T0 DIRECT {o, GROUND} "load" = v(o): a 1 S load;  T1 CONVOLUTION {o, GROUND} "y" = −v(a),
///        compacted under `reltol` and `abstol`;  origin "fixture:convolution:T1"
/// fn 0 "value": reads [o, a] writes [T0, T1] partials (0←0)=1 (1←1)=−1
/// fn 1 "kernel": reads [T1.LAG, tau, order] writes [T1.KERNEL]: `K(lag)`, `K'' = k`, `K(0) = K'(0) = 0`
/// fn 2 "steady": reads [order] writes [T1.STEADY]: 1
/// fn 3 "response": reads [FREQ, tau, order] writes [T1.RESPONSE]: `1/(1 + jωτ)ⁿ`
pub struct ExponentialKernel;

impl ExponentialKernel {
    /// The shape of `ExponentialKernel`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let [tau, order, reltol, abstol] = ["tau", "order", "reltol", "abstol"].map(|name| AnalogShapes::parameter(&mut builder, name));
        let (a, o) = AnalogShapes::ports(&mut builder, "a", "o");
        let load = AnalogShapes::flow_to_ground(&mut builder, "load", o);
        let convolved = TermSpecification::new("y", TermOperator::Convolution, TermEnd::Pin(o), TermEnd::Ground)
            .origin("fixture:convolution:T1")
            .compaction_relative_tolerance(ToleranceSource::Pin(reltol))
            .compaction_absolute_tolerance(ToleranceSource::Pin(abstol));
        let y = builder.term(convolved);
        let mut value = FunctionSpecification::new("value");
        let (read_o, read_a) = (value.read::<f64>(Read::continuous_pin_value(o)), value.read::<f64>(Read::continuous_pin_value(a)));
        let (write_load, write_y) = (value.write::<f64>(Write::term_value(load)), value.write::<f64>(Write::term_value(y)));
        value.partial(write_load, read_o);
        value.partial(write_y, read_a);
        builder.function(value);
        let mut kernel = FunctionSpecification::new("kernel");
        kernel.read::<f64>(Read::term_kernel_lag(y));
        kernel.read::<f64>(Read::discrete_pin_value(tau));
        kernel.read::<f64>(Read::discrete_pin_value(order));
        kernel.write::<f64>(Write::term_kernel_value(y));
        builder.function(kernel);
        let mut steady = FunctionSpecification::new("steady");
        steady.read::<f64>(Read::discrete_pin_value(order));
        steady.write::<f64>(Write::term_steady_gain(y));
        builder.function(steady);
        let mut response = FunctionSpecification::new("response");
        response.read::<f64>(Read::frequency());
        response.read::<f64>(Read::discrete_pin_value(tau));
        response.read::<f64>(Read::discrete_pin_value(order));
        response.write::<[f64; 2]>(Write::term_response(y));
        builder.function(response);
        builder.freeze().expect("the exponential kernel freezes")
    }

    /// `K(lag)` of the kernel of `order` and `tau`: `lag − τ·(1 − e^(−s))` for order 1,
    /// `lag·(1 + e^(−s)) − 2τ·(1 − e^(−s))` for order 2, with `s = lag/τ`.
    pub fn second_integral(lag: f64, tau: f64, order: f64) -> f64 {
        let s = lag / tau;
        if order == 2.0 {
            lag * (1.0 + (-s).exp()) + 2.0 * tau * (-s).exp_m1()
        } else {
            lag + tau * (-s).exp_m1()
        }
    }

    /// The frequency response `1/(1 + jωτ)ⁿ` at `frequency` hertz, as `[real, imaginary]`.
    pub fn response(frequency: f64, tau: f64, order: f64) -> [f64; 2] {
        let wt = 2.0 * std::f64::consts::PI * frequency * tau;
        let (mut real, mut imaginary) = (1.0, 0.0);
        for _ in 0..(order as usize) {
            let denominator = 1.0 + wt * wt;
            let (factor_real, factor_imaginary) = (1.0 / denominator, -wt / denominator);
            (real, imaginary) = (real * factor_real - imaginary * factor_imaginary, real * factor_imaginary + imaginary * factor_real);
        }
        [real, imaginary]
    }
}

impl DeviceImplementation for ExponentialKernel {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ExponentialKernel::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ExponentialKernel, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => {
                frame.write(WritePosition::at(0), &ShapeParts::real(frame, 0)?)?;
                frame.write(WritePosition::at(1), &-ShapeParts::real(frame, 1)?)?;
                frame.partials(&[1.0, -1.0])
            }
            1 => {
                let (lag, tau, order) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
                frame.write(WritePosition::at(0), &Self::second_integral(lag, tau, order))
            }
            2 => frame.write(WritePosition::at(0), &1.0_f64),
            _ => {
                let (frequency, tau, order) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
                frame.write(WritePosition::at(0), &Self::response(frequency, tau, order))
            }
        }
    }
}

// ─── Small-signal fixtures ──────────────────────────────────────────────────

/// One term of each operator, each on its own pin.
/// pins: a=0, b=1, c=2, td=3 (PARAM F64); p0=4, p1=5, p2=6 (PORT continuous)
/// terms: T0 FLOW {p0, GROUND} = a·v(p0);  T1 DDT {p1, GROUND} = b·v(p1);
///        T2 DELAY {p2, GROUND} = c·v(p2), delay td
/// fn 0 "all": reads [p0, p1, p2, a, b, c, td] writes [T0, T1, T2, T2.TIME]
///             partials (0←0)=a (1←1)=b (2←2)=c
pub struct Trio;

impl Trio {
    /// The shape of `Trio`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let parameters = [("a"), ("b"), ("c"), ("td")].map(|name| AnalogShapes::parameter(&mut builder, name));
        let pins = [("p0", 0), ("p1", 1), ("p2", 2)].map(|(name, position)| AnalogShapes::port(&mut builder, name, position));
        let f = AnalogShapes::flow_to_ground(&mut builder, "f", pins[0]);
        let q = builder.term(ShapeParts::term_between("q", TermOperator::TimeDerivative, TermEnd::Pin(pins[1]), TermEnd::Ground));
        let d = builder.term(ShapeParts::term_between("d", TermOperator::Delay, TermEnd::Pin(pins[2]), TermEnd::Ground));
        let mut code = FunctionSpecification::new("all");
        let reads = pins.map(|pin| code.read::<f64>(Read::continuous_pin_value(pin)));
        for parameter in parameters {
            code.read::<f64>(Read::discrete_pin_value(parameter));
        }
        let writes = [f, q, d].map(|term| code.write::<f64>(Write::term_value(term)));
        code.write::<f64>(Write::term_delay(d));
        for (write, read) in writes.into_iter().zip(reads) {
            code.partial(write, read);
        }
        builder.function(code);
        builder.freeze().expect("the trio freezes")
    }
}

impl DeviceImplementation for Trio {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Trio::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Trio, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (a, b, c, td) = (ShapeParts::real(frame, 3)?, ShapeParts::real(frame, 4)?, ShapeParts::real(frame, 5)?, ShapeParts::real(frame, 6)?);
        frame.write(WritePosition::at(0), &(a * ShapeParts::real(frame, 0)?))?;
        frame.write(WritePosition::at(1), &(b * ShapeParts::real(frame, 1)?))?;
        frame.write(WritePosition::at(2), &(c * ShapeParts::real(frame, 2)?))?;
        frame.write(WritePosition::at(3), &td)?;
        frame.partials(&[a, b, c])
    }
}

/// The potential source of ABI §4.1 and §6.1 with a small-signal stimulus.
/// pins: dc=0, re=1, im=2 (PARAM F64); p=3, n=4 (PORT continuous); f=5 (PRIVATE continuous)
/// sources: ac (STIM)
/// terms: T0 FLOW {p, n} "i" = f;  T1 FLOW {f, GROUND} "eq" = x(p) − x(n) − dc − ac
/// fn 0 "v":  reads [p, n, f, dc, ac] writes [T0, T1] partials (0←2)=1 (1←0)=1 (1←1)=−1 (1←4)=−1
/// fn 1 "ac": reads [re, im] writes [ac.RE, ac.IM]
pub struct AcVoltageSource;

impl AcVoltageSource {
    /// The shape of `AcVoltageSource`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let (dc, re, im) = (AnalogShapes::parameter(&mut builder, "dc"), AnalogShapes::parameter(&mut builder, "re"), AnalogShapes::parameter(&mut builder, "im"));
        let ends = AnalogShapes::ports(&mut builder, "p", "n");
        let f = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let ac = builder.small_signal_source(SmallSignalSourceSpecification::new("ac", SmallSignalSourceKind::Stimulus).origin("fixture:ac_vsource:I0"));
        let i = AnalogShapes::flow(&mut builder, "i", ends.0, ends.1);
        let equation = AnalogShapes::flow_to_ground(&mut builder, "eq", f);
        let mut voltage = FunctionSpecification::new("v");
        let (p, n, branch) = (
            voltage.read::<f64>(Read::continuous_pin_value(ends.0)),
            voltage.read::<f64>(Read::continuous_pin_value(ends.1)),
            voltage.read::<f64>(Read::continuous_pin_value(f)),
        );
        voltage.read::<f64>(Read::discrete_pin_value(dc));
        let stimulus = voltage.read::<f64>(Read::small_signal_source_value(ac));
        let (current, balance) = (voltage.write::<f64>(Write::term_value(i)), voltage.write::<f64>(Write::term_value(equation)));
        voltage.partial(current, branch);
        voltage.partial(balance, p);
        voltage.partial(balance, n);
        voltage.partial(balance, stimulus);
        builder.function(voltage);
        let mut small_signal = FunctionSpecification::new("ac");
        small_signal.read::<f64>(Read::discrete_pin_value(re));
        small_signal.read::<f64>(Read::discrete_pin_value(im));
        small_signal.write::<[f64; 2]>(Write::small_signal_source_strength(ac));
        builder.function(small_signal);
        builder.freeze().expect("the AC voltage source freezes")
    }
}

impl DeviceImplementation for AcVoltageSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, AcVoltageSource::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AcVoltageSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let f = ShapeParts::real(frame, 2)?;
            frame.write(WritePosition::at(0), &f)?;
            let balance = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)? - ShapeParts::real(frame, 3)? - ShapeParts::real(frame, 4)?;
            frame.write(WritePosition::at(1), &balance)?;
            frame.partials(&[1.0, 1.0, -1.0, -1.0])
        } else {
            let strength = [ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?];
            frame.write(WritePosition::at(0), &strength)
        }
    }
}

// ─── Noise fixtures ─────────────────────────────────────────────────────────

/// The temperature of the noise fixtures, kelvin.
pub const T_NOISE: f64 = 300.15;

/// pins: r=0 (PARAM F64); p=1, n=2 (PORT continuous)
/// sources: thermal (NOISE)       terms: T0 FLOW {p, n} "i" = v/r + thermal
/// fn 0 "i":   reads [p, n, r, thermal] writes [T0] partials (0←0)=1/r (0←1)=−1/r (0←2)=−v/r² (0←3)=1
/// fn 1 "psd": reads [r] writes [thermal.PSD] = 4·k·T/r
pub struct FixedTemperatureNoisyResistor;

impl FixedTemperatureNoisyResistor {
    /// The shape of `FixedTemperatureNoisyResistor`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = AnalogShapes::parameter(&mut builder, "r");
        let ends = AnalogShapes::ports(&mut builder, "p", "n");
        let thermal = builder.small_signal_source(SmallSignalSourceSpecification::new("thermal", SmallSignalSourceKind::Noise).origin("fixture:noisy:I0"));
        let i = AnalogShapes::flow(&mut builder, "i", ends.0, ends.1);
        let mut current = FunctionSpecification::new("i");
        let reads = [
            current.read::<f64>(Read::continuous_pin_value(ends.0)),
            current.read::<f64>(Read::continuous_pin_value(ends.1)),
            current.read::<f64>(Read::discrete_pin_value(r)),
            current.read::<f64>(Read::small_signal_source_value(thermal)),
        ];
        let write = current.write::<f64>(Write::term_value(i));
        for read in reads {
            current.partial(write, read);
        }
        builder.function(current);
        let mut density = FunctionSpecification::new("psd");
        density.read::<f64>(Read::discrete_pin_value(r));
        density.write::<f64>(Write::small_signal_source_strength(thermal));
        builder.function(density);
        builder.freeze().expect("the fixed-temperature noisy resistor freezes")
    }
}

impl DeviceImplementation for FixedTemperatureNoisyResistor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, FixedTemperatureNoisyResistor::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((FixedTemperatureNoisyResistor, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let (v, r) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
            frame.write(WritePosition::at(0), &(v / r + ShapeParts::real(frame, 3)?))?;
            frame.partials(&[1.0 / r, -1.0 / r, -v / (r * r), 1.0])
        } else {
            let psd = 4.0 * K_B * T_NOISE / ShapeParts::real(frame, 0)?;
            frame.write(WritePosition::at(0), &psd)
        }
    }
}

/// A noise response: a private pin that a source of noise alone moves, its rate as the output of a term, and a port that
/// reads both.
/// pins: tag=0 (PARAM F64); p=1 (PORT), response=2 (private)
/// sources: thermal (NOISE)
/// terms: T0 DIRECT {response, GROUND} "response" = response - thermal; T1 TIME_DERIVATIVE{GROUND, GROUND} "d0.rate" of
/// response; T2 DIRECT {p, GROUND} "i" = v(p) + response + d0.rate
/// fn 0 "i": reads [p, response, d0.rate, thermal] writes [T0, T1, T2]
///           partials (0←1) (0←3) (1←1) (2←0) (2←1) (2←2)        (records every call)
pub struct RecordingNoiseResponse {
    tag: u64,
}

impl RecordingNoiseResponse {
    /// The shape of `RecordingNoiseResponse`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        AnalogShapes::parameter(&mut builder, "tag");
        let p = AnalogShapes::port(&mut builder, "p", 0);
        let response = builder.continuous_pin(ContinuousPinSpecification::new("response", Linkage::private()));
        let thermal = builder.small_signal_source(SmallSignalSourceSpecification::new("thermal", SmallSignalSourceKind::Noise).origin("fixture:response:I0"));
        let node = AnalogShapes::flow_to_ground(&mut builder, "node", response);
        let rate = builder.term(ShapeParts::term_between("d0.rate", TermOperator::TimeDerivative, TermEnd::Ground, TermEnd::Ground));
        let current = AnalogShapes::flow_to_ground(&mut builder, "i", p);
        let mut code = FunctionSpecification::new("i");
        let port = code.read::<f64>(Read::continuous_pin_value(p));
        let value = code.read::<f64>(Read::continuous_pin_value(response));
        let output = code.read::<f64>(Read::term_output(rate));
        let noise = code.read::<f64>(Read::small_signal_source_value(thermal));
        let writes = [node, rate, current].map(|term| code.write::<f64>(Write::term_value(term)));
        for (write, read) in [(0, value), (0, noise), (1, value), (2, port), (2, value), (2, output)] {
            code.partial(writes[write], read);
        }
        builder.function(code);
        builder.freeze().expect("the recording noise response freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        ShapeParts::module_of::<RecordingNoiseResponse>(&MODULE, "RecordingNoiseResponse")
    }
}

impl DeviceImplementation for RecordingNoiseResponse {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, RecordingNoiseResponse::shape)
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((RecordingNoiseResponse { tag: RecordedCall::tag_of(values) }, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        RecordedCall::record(self.tag, frame, 4, 6)?;
        let (port, response, rate, noise) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?);
        frame.write(WritePosition::at(0), &(response - noise))?;
        frame.write(WritePosition::at(1), &response)?;
        frame.write(WritePosition::at(2), &(port + response + rate))?;
        frame.partials(&[1.0, -1.0, 1.0, 1.0, 1.0, 1.0])
    }
}

/// A resistor split into two parallel halves, each with a thermal source;
/// with `shared` = 1 the second half reads the first half's input with
/// partial −1 (one source on two paths), with `shared` = 0 its own input.
/// pins: r=0, shared=1 (PARAM F64); p=2, n=3 (PORT continuous)
/// sources: a (NOISE), b (NOISE)
/// terms: T0 FLOW {p, n} "ha" = v/(2r) + a;  T1 FLOW {p, n} "hb" = v/(2r) − shared·a + (1 − shared)·b
/// fn 0 "i":   reads [p, n, r, shared, a, b] writes [T0, T1]
///             partials (0←0) (0←1) (0←4)=1 (1←0) (1←1) (1←4)=−shared (1←5)=1−shared
/// fn 1 "psd": reads [r] writes [a.PSD, b.PSD] = 4·k·T/(2r) each
pub struct Split;

impl Split {
    /// The shape of `Split`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = AnalogShapes::parameter(&mut builder, "r");
        let shared = AnalogShapes::parameter(&mut builder, "shared");
        let ends = AnalogShapes::ports(&mut builder, "p", "n");
        let first = builder.small_signal_source(SmallSignalSourceSpecification::new("a", SmallSignalSourceKind::Noise).origin("fixture:split:I0"));
        let second = builder.small_signal_source(SmallSignalSourceSpecification::new("b", SmallSignalSourceKind::Noise).origin("fixture:split:I1"));
        let ha = AnalogShapes::flow(&mut builder, "ha", ends.0, ends.1);
        let hb = AnalogShapes::flow(&mut builder, "hb", ends.0, ends.1);
        let mut current = FunctionSpecification::new("i");
        let (p, n) = (current.read::<f64>(Read::continuous_pin_value(ends.0)), current.read::<f64>(Read::continuous_pin_value(ends.1)));
        current.read::<f64>(Read::discrete_pin_value(r));
        current.read::<f64>(Read::discrete_pin_value(shared));
        let (a, b) = (current.read::<f64>(Read::small_signal_source_value(first)), current.read::<f64>(Read::small_signal_source_value(second)));
        let (half_a, half_b) = (current.write::<f64>(Write::term_value(ha)), current.write::<f64>(Write::term_value(hb)));
        for (write, read) in [(half_a, p), (half_a, n), (half_a, a), (half_b, p), (half_b, n), (half_b, a), (half_b, b)] {
            current.partial(write, read);
        }
        builder.function(current);
        let mut density = FunctionSpecification::new("psd");
        density.read::<f64>(Read::discrete_pin_value(r));
        density.write::<f64>(Write::small_signal_source_strength(first));
        density.write::<f64>(Write::small_signal_source_strength(second));
        builder.function(density);
        builder.freeze().expect("the split resistor freezes")
    }
}

impl DeviceImplementation for Split {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Split::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Split, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let (v, r, shared) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?);
            let g = 1.0 / (2.0 * r);
            let (a, b) = (ShapeParts::real(frame, 4)?, ShapeParts::real(frame, 5)?);
            frame.write(WritePosition::at(0), &(g * v + a))?;
            frame.write(WritePosition::at(1), &(g * v - shared * a + (1.0 - shared) * b))?;
            frame.partials(&[g, -g, 1.0, g, -g, -shared, 1.0 - shared])
        } else {
            let psd = 4.0 * K_B * T_NOISE / (2.0 * ShapeParts::real(frame, 0)?);
            frame.write(WritePosition::at(0), &psd)?;
            frame.write(WritePosition::at(1), &psd)
        }
    }
}

/// A flicker source whose density reads `FREQ`.
/// pins: tag=0 (PARAM F64); p=1 (PORT continuous)
/// sources: flicker (NOISE)       terms: T0 FLOW {p, GROUND} "i" = G_LIMIT·v + flicker
/// fn 0 "i":   reads [p, flicker] writes [T0] partials (0←0)=G_LIMIT (0←1)=1
/// fn 1 "psd": reads [FREQ] writes [flicker.PSD] = KF/freq        (records every call)
pub struct Flicker {
    tag: u64,
}

impl Flicker {
    /// The shape of `Flicker`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        AnalogShapes::parameter(&mut builder, "tag");
        let p = AnalogShapes::port(&mut builder, "p", 0);
        let flicker = builder.small_signal_source(SmallSignalSourceSpecification::new("flicker", SmallSignalSourceKind::Noise).origin("fixture:flicker:I0"));
        let i = AnalogShapes::flow_to_ground(&mut builder, "i", p);
        let mut current = FunctionSpecification::new("i");
        let (voltage, noise) = (current.read::<f64>(Read::continuous_pin_value(p)), current.read::<f64>(Read::small_signal_source_value(flicker)));
        let write = current.write::<f64>(Write::term_value(i));
        current.partial(write, voltage);
        current.partial(write, noise);
        builder.function(current);
        let mut density = FunctionSpecification::new("psd");
        density.read::<f64>(Read::frequency());
        density.write::<f64>(Write::small_signal_source_strength(flicker));
        builder.function(density);
        builder.freeze().expect("the flicker device freezes")
    }
}

impl DeviceImplementation for Flicker {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Flicker::shape)
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Flicker { tag: RecordedCall::tag_of(values) }, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let value = G_LIMIT * ShapeParts::real(frame, 0)? + ShapeParts::real(frame, 1)?;
            frame.write(WritePosition::at(0), &value)?;
            frame.partials(&[G_LIMIT, 1.0])
        } else {
            RecordedCall::record(self.tag, frame, 1, 0)?;
            let density = KF / ShapeParts::real(frame, 0)?;
            frame.write(WritePosition::at(0), &density)
        }
    }
}

// ─── Watch fixtures ─────────────────────────────────────────────────────────

/// Two step-size caps.
/// pins: c1=0, c2=1 (PARAM F64); p=2 (PORT continuous)
/// watches: two step bounds = c1·(1 + v(p)), c2
/// fn 0 "caps": reads [p, c1, c2] writes [bound, bound]
pub struct CapWatch;

impl CapWatch {
    /// The shape of `CapWatch`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let (c1, c2) = (AnalogShapes::parameter(&mut builder, "c1"), AnalogShapes::parameter(&mut builder, "c2"));
        let p = AnalogShapes::port(&mut builder, "p", 0);
        let mut code = FunctionSpecification::new("caps").origin("fixture:capper");
        code.read::<f64>(Read::continuous_pin_value(p));
        code.read::<f64>(Read::discrete_pin_value(c1));
        code.read::<f64>(Read::discrete_pin_value(c2));
        code.write::<f64>(Write::step_bound());
        code.write::<f64>(Write::step_bound());
        builder.function(code);
        builder.freeze().expect("the capper freezes")
    }
}

impl DeviceImplementation for CapWatch {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, CapWatch::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((CapWatch, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (v, c1, c2) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(c1 * (1.0 + v)))?;
        frame.write(WritePosition::at(1), &c2)
    }
}

/// A conductance that traces its voltage whenever it exceeds 0.5 V.
/// pins: p=0 (PORT continuous)
/// terms: T0 FLOW {p, GROUND} "g" = v(p)     traces: "hi" (layout `HI`)
/// fn 0 "g": reads [p] writes [T0, hi] partials (0←0)=1; hi = {some: 1, v} when v > 0.5,
///           else left empty (all zero, A5)
pub struct ThresholdTracer;

static HI_FIELDS: [ShapeField; 2] = [
    ShapeField { name: Str::from_static("some"), leaf: piperine_abi::raw::leaf::BOOL, offset: 0, count: 1 },
    ShapeField { name: Str::from_static("v"), leaf: piperine_abi::raw::leaf::F64, offset: 8, count: 1 },
];
/// The record of `ThresholdTracer`: a `BOOL` presence field, then the traced `F64` (ABI §6.6).
pub static HI: ShapeLayout = ShapeLayout { size: 16, align: 8, fields: piperine_abi::raw::List::from_slice(&HI_FIELDS) };

impl ThresholdTracer {
    /// The shape of `ThresholdTracer`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = AnalogShapes::port(&mut builder, "p", 0);
        let g = AnalogShapes::flow_to_ground(&mut builder, "g", p);
        let hi = builder.trace(TraceSpecification::new("hi", &HI).origin("fixture:tracer:W0"));
        let mut code = FunctionSpecification::new("g");
        let read = code.read::<f64>(Read::continuous_pin_value(p));
        let write = code.write::<f64>(Write::term_value(g));
        code.write::<[u8; 16]>(Write::trace_record(hi));
        code.partial(write, read);
        builder.function(code);
        builder.freeze().expect("the tracer freezes")
    }
}

impl DeviceImplementation for ThresholdTracer {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ThresholdTracer::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ThresholdTracer, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let v = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &v)?;
        if v > 0.5 {
            frame.with_write_bytes(WritePosition::at(1), |record| {
                record[0] = 1;
                record[8..16].copy_from_slice(&v.to_le_bytes());
            })?;
        }
        frame.partials(&[1.0])
    }
}

/// A sample-and-hold: a reaction reads a continuous pin.
/// pins: inp=0 (PORT continuous); clk=1 (PORT event); out=2 (PORT F64)
/// reaction 0 "sample": on [clk] reads [inp] writes [S0 {out}]
pub struct SampleHold;

impl SampleHold {
    /// The shape of `SampleHold`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let input = AnalogShapes::port(&mut builder, "inp", 0);
        let clock = builder.event_pin(EventPinSpecification::new("clk", Linkage::port(1)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &F64, Linkage::port(2)));
        let mut sample = ReactionSpecification::new("sample");
        sample.triggered_by(clock);
        sample.read::<f64>(Read::continuous_pin_value(input));
        sample.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 8));
        builder.reaction(sample);
        builder.freeze().expect("the sample-and-hold freezes")
    }
}

impl DeviceImplementation for SampleHold {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SampleHold::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SampleHold, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, _: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        Ok(())
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let value = frame.read::<f64>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&value, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

// ─── A limited junction with a nonlinear charge ─────────────────────────────

/// A diode whose diffusion charge `tt·id` is nonlinear in the limited voltage.
/// pins:   is=0, n=1, tt=2 (PARAM F64); a=3, k=4 (PORT); temperature=5 (GLOBAL TEMPERATURE)
/// limits: vd     terms: T0 FLOW{a,k} "id", T1 DDT{a,k} "q" = tt·id
/// fn 0 "limit":   reads [a, k, is, n, temperature, vd.LAST, vd.AGE, STATIC]
///                 writes [vd.PROPOSED, vd.LIMITED]      partials (0←0)=1 (0←1)=−1
/// fn 1 "current": reads [vd, is, n, tt, temperature]    writes [T0, T1]
///                 partials (0←0) (1←0)
pub struct ChargeDiode;

impl ChargeDiode {
    /// The shape of `ChargeDiode`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let is = AnalogShapes::parameter(&mut builder, "is");
        let n = AnalogShapes::parameter(&mut builder, "n");
        let tt = AnalogShapes::parameter(&mut builder, "tt");
        let ends = AnalogShapes::ports(&mut builder, "a", "k");
        let temperature = builder.discrete_pin(DiscretePinSpecification::new("temperature", &F64, Linkage::temperature()));
        let vd = builder.limit(LimitSpecification::new("vd").origin("ABI §11.2"));
        let id = AnalogShapes::flow(&mut builder, "id", ends.0, ends.1);
        let q = builder.term(ShapeParts::term_between("q", TermOperator::TimeDerivative, TermEnd::Pin(ends.0), TermEnd::Pin(ends.1)));
        let mut limiting = FunctionSpecification::new("limit");
        let (a, k) = (limiting.read::<f64>(Read::continuous_pin_value(ends.0)), limiting.read::<f64>(Read::continuous_pin_value(ends.1)));
        for pin in [is, n, temperature] {
            limiting.read::<f64>(Read::discrete_pin_value(pin));
        }
        limiting.read::<f64>(Read::limit_previous(vd));
        limiting.read::<u8>(Read::limit_age(vd));
        limiting.read::<u8>(Read::equilibrium());
        let proposed = limiting.write::<f64>(Write::limit_proposed(vd));
        limiting.write::<f64>(Write::limit_value(vd));
        limiting.partial(proposed, a);
        limiting.partial(proposed, k);
        builder.function(limiting);
        let mut current = FunctionSpecification::new("current");
        let value = current.read::<f64>(Read::limit_value(vd));
        for pin in [is, n, tt, temperature] {
            current.read::<f64>(Read::discrete_pin_value(pin));
        }
        let (write_id, write_q) = (current.write::<f64>(Write::term_value(id)), current.write::<f64>(Write::term_value(q)));
        current.partial(write_id, value);
        current.partial(write_q, value);
        builder.function(current);
        builder.freeze().expect("the charge diode freezes")
    }
}

impl DeviceImplementation for ChargeDiode {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, ChargeDiode::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ChargeDiode, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let nvt = ShapeParts::real(frame, 3)? * K_B * ShapeParts::real(frame, 4)? / Q;
            let vcrit = nvt * (nvt / (SQRT_2 * ShapeParts::real(frame, 2)?)).ln();
            let v = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
            let (age, is_static) = (frame.read::<u8>(ReadPosition::at(6))?, frame.read::<u8>(ReadPosition::at(7))? != 0);
            // ngspice's INITJCT: the first evaluation, or the first of an equilibrium solve, starts at
            // the seed itself, unlimited; every later one limits from `LAST`.
            let limited = if age == 0 || (is_static && age == 1) { vcrit } else { LimitingDiode::limit_junction(v, ShapeParts::real(frame, 5)?, nvt, vcrit) };
            frame.write(WritePosition::at(0), &v)?;
            frame.write(WritePosition::at(1), &limited)?;
            frame.partials(&[1.0, -1.0])
        } else {
            let (vd, is, tt) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 3)?);
            let nvt = ShapeParts::real(frame, 2)? * K_B * ShapeParts::real(frame, 4)? / Q;
            let e = (vd / nvt).exp();
            frame.write(WritePosition::at(0), &(is * (e - 1.0)))?;
            frame.write(WritePosition::at(1), &(tt * is * (e - 1.0)))?;
            frame.partials(&[is * e / nvt, tt * is * e / nvt])
        }
    }
}

impl FixtureModules {
    /// Every module, in the order of the fields.
    pub fn each(&self) -> [&'static RawDeviceType; 32] {
        [
            self.resistor,
            self.diode,
            self.capacitor,
            self.flip_flop,
            self.comparator,
            self.digital_to_analog,
            self.cubic,
            self.bad_limit,
            self.source,
            self.counted,
            self.probe,
            self.faulty,
            self.plain_diode,
            self.voltage_source,
            self.clamp,
            self.owner,
            self.reader,
            self.tracker,
            self.delay_line,
            self.trio,
            self.ac_voltage_source,
            self.noisy,
            self.split,
            self.flicker,
            self.cap_watch_device,
            self.tracer,
            self.sample_hold,
            self.charge_diode,
            self.tight_capacitor,
            self.exponential_kernel,
            self.limit_pair,
            self.limit_cycle,
        ]
    }

    /// One module per fixture type, built once.
    pub fn all() -> FixtureModules {
        static M: [OnceLock<RawDeviceType>; 32] = [const { OnceLock::new() }; 32];
        FixtureModules {
            resistor: Resistor::module(),
            diode: ShapeParts::module_of::<LimitingDiode>(&M[1], "Diode"),
            capacitor: Capacitor::module(),
            flip_flop: DataFlipFlop::module(),
            comparator: Comparator::module(),
            digital_to_analog: ShapeParts::module_of::<DigitalToAnalog>(&M[5], "Dac"),
            cubic: ShapeParts::module_of::<Cubic>(&M[6], "Cubic"),
            bad_limit: M[7].get_or_init(BadLimit::module),
            source: ShapeParts::module_of::<CurrentSource>(&M[8], "CurrentSource"),
            counted: ShapeParts::module_of::<CountedResistor>(&M[9], "CountedResistor"),
            probe: ShapeParts::module_of::<RecordingConductance>(&M[10], "Probe"),
            faulty: ShapeParts::module_of::<ModeFaulty>(&M[11], "ModeFaulty"),
            plain_diode: ShapeParts::module_of::<PlainDiode>(&M[12], "PlainDiode"),
            voltage_source: VoltageSource::module(),
            clamp: ShapeParts::module_of::<Clamp>(&M[14], "Clamp"),
            owner: ShapeParts::module_of::<CorrectionOwner>(&M[15], "Owner"),
            reader: ShapeParts::module_of::<LimitReader>(&M[16], "Reader"),
            tracker: ShapeParts::module_of::<Tracker>(&M[17], "Tracker"),
            delay_line: ShapeParts::module_of::<DelayLine>(&M[18], "DelayLine"),
            trio: ShapeParts::module_of::<Trio>(&M[19], "Trio"),
            ac_voltage_source: ShapeParts::module_of::<AcVoltageSource>(&M[20], "AcVSource"),
            noisy: ShapeParts::module_of::<FixedTemperatureNoisyResistor>(&M[21], "FixedTemperatureNoisyResistor"),
            split: ShapeParts::module_of::<Split>(&M[22], "Split"),
            flicker: ShapeParts::module_of::<Flicker>(&M[23], "Flicker"),
            cap_watch_device: ShapeParts::module_of::<CapWatch>(&M[24], "Capper"),
            tracer: ShapeParts::module_of::<ThresholdTracer>(&M[25], "ThresholdTracer"),
            sample_hold: ShapeParts::module_of::<SampleHold>(&M[26], "SampleHold"),
            charge_diode: ShapeParts::module_of::<ChargeDiode>(&M[27], "ChargeDiode"),
            tight_capacitor: ShapeParts::module_of::<TightCapacitor>(&M[28], "TightCapacitor"),
            exponential_kernel: ShapeParts::module_of::<ExponentialKernel>(&M[29], "ExponentialKernel"),
            limit_pair: ShapeParts::module_of::<LimitPair<false>>(&M[30], "LimitPair"),
            limit_cycle: ShapeParts::module_of::<LimitPair<true>>(&M[31], "LimitCycle"),
        }
    }
}

impl RecordedCall {
    /// Appends to the recorded calls one call tagged `tag`: the bytes of each of its `reads` and which of its `partials` were seeded.
    fn record(tag: u64, frame: &FunctionFrameLens<'_>, reads: u32, partials: usize) -> Result<(), Fault> {
        let call = RecordedCall {
            tag,
            reads: (0..reads).map(|position| frame.with_bytes(ReadPosition::at(position), |bytes| bytes.to_vec())).collect::<Result<_, _>>()?,
            seed: (0..partials).map(|partial| frame.wanted(partial)).collect(),
        };
        CALLS.lock().unwrap_or_else(|e| e.into_inner()).push(call);
        Ok(())
    }

    /// Every recorded call of the fixture tagged `tag`, in order. Each test uses
    /// its own tags, so parallel tests do not see each other's calls.
    pub fn recorded(tag: u64) -> Vec<RecordedCall> {
        CALLS.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|c| c.tag == tag).cloned().collect()
    }

    /// The tag a recording fixture was created with (its `tag` param, pin 0).
    fn tag_of(values: &ParameterValues<'_>) -> u64 {
        values.real(DiscretePinIndex::at(0)).map_or(0, |tag| tag as u64)
    }
}
