//! The analog device library of the solver's ABI tests on the authoring surface: the same equations and
//! constants as the Verilog-A models, each keeping the Verilog-A text it quotes. Every function declares
//! its partials against its continuous pins and against the params the sensitivity tests differentiate.
//! A voltage source is the potential-contribution form of ABI §4.1 and §6.1 (a private branch pin `f`).

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, FunctionIndex, TermIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinFlag, DiscretePinSpecification, FunctionSpecification, Linkage, Read, SmallSignalSourceKind, SmallSignalSourceSpecification,
    TermEnd, TermOperator, Write,
};

use crate::examples::ShapeParts;

/// The solver constant every junction module of the corpus uses.
const THERMAL_VOLTAGE: f64 = 0.02585;
/// The literal the Verilog-A sources write for pi.
const PI_LITERAL: f64 = 3.14159265358979;

/// The origin every term and function of this module reports: the worked examples of ABI Annex E.
const ORIGIN: &str = "ABI §11";

/// The pins of a two-terminal device (`p`, `n`) and the shared parts of the shapes built over them.
struct Terminals {
    /// The positive terminal.
    positive: ContinuousPinIndex,
    /// The negative terminal.
    negative: ContinuousPinIndex,
}

impl Terminals {
    /// Adds the ports `p` and `n` to `builder`.
    fn add(builder: &mut ShapeBuilder) -> Self {
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        Self { positive: p, negative: n }
    }

    /// The function `name` reading `p`, `n` and the parameter `parameter`, writing the term `term`, with a partial
    /// of the write against each of the three reads: the shape of the resistor, the capacitor and the diode.
    fn through(&self, builder: &mut ShapeBuilder, name: &'static str, term: TermIndex, parameter: DiscretePinIndex) {
        let mut code = FunctionSpecification::new(name).origin(ORIGIN);
        let reads = [
            code.read::<f64>(Read::continuous_pin_value(self.positive)),
            code.read::<f64>(Read::continuous_pin_value(self.negative)),
            code.read::<f64>(Read::discrete_pin_value(parameter)),
        ];
        let write = code.write::<f64>(Write::term_value(term));
        for read in reads {
            code.partial(write, read);
        }
        builder.function(code);
    }
}

/// The branch of a voltage source: ports `p` and `n`, the private current `f`, the terms `i` and `eq` (ABI §4.1, §6.1).
struct SourceBranch {
    /// The ports.
    ports: Terminals,
    /// The branch current.
    branch: ContinuousPinIndex,
    /// The term `i`, `FLOW{p, n}`.
    current: TermIndex,
    /// The term `eq`, `FLOW{f, GROUND}`.
    equation: TermIndex,
}

impl SourceBranch {
    /// Adds the pins and terms of the branch to `builder`.
    fn add(builder: &mut ShapeBuilder) -> Self {
        let ports = Terminals::add(builder);
        let f = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let current = builder.term(ShapeParts::flow_between("i", ports.positive, ports.negative));
        let equation = builder.term(ShapeParts::term_between("eq", TermOperator::Direct, TermEnd::Pin(f), TermEnd::Ground));
        Self { ports, branch: f, current, equation }
    }

    /// The function `v`: reads `p`, `n`, `f`, then `extra` in order; writes `i` and `eq`; partials `(0<-f) (1<-p) (1<-n)`
    /// and then `(1<-extra[k])` for each of the first `differentiated` extra reads.
    fn function(&self, builder: &mut ShapeBuilder, extra: &[Read], differentiated: usize) {
        let mut code = FunctionSpecification::new("v").origin(ORIGIN);
        let (p, n, f) = (
            code.read::<f64>(Read::continuous_pin_value(self.ports.positive)),
            code.read::<f64>(Read::continuous_pin_value(self.ports.negative)),
            code.read::<f64>(Read::continuous_pin_value(self.branch)),
        );
        let others: Vec<_> = extra.iter().map(|read| code.read::<f64>(*read)).collect();
        let (current, equation) = (code.write::<f64>(Write::term_value(self.current)), code.write::<f64>(Write::term_value(self.equation)));
        code.partial(current, f);
        code.partial(equation, p);
        code.partial(equation, n);
        for read in others.into_iter().take(differentiated) {
            code.partial(equation, read);
        }
        builder.function(code);
    }
}

// ---------------------------------------------------------------------------
// R
// ---------------------------------------------------------------------------

/// ```verilog
/// module R (inout electrical p, inout electrical n);
///     parameter real r = 1.0e3;
///     analog I(p, n) <+ V(p, n) / r;
/// endmodule
/// ```
/// pins: r=0 (PARAM F64, default 1e3); p=1, n=2 (PORT)
/// terms: T0 FLOW{p, n} "i"
/// fn 0 "i": reads [p, n, r] writes [T0] partials (0<-0) (0<-1) (0<-2)
///
/// The value is written as `g·V_p − g·V_n`, the same products the assembly's
/// Norton right side `−(v − Σ g_j·x_j)` subtracts, so that side is exactly 0
/// as the conductance-only stamp of the earlier hand-written double has none. Written
/// `(V_p − V_n)/r`, it carries a last-bit residue every solve, which the
/// step controller turns into diverging step times (the differential oracle).
pub struct Resistor;
static R_MODULE: OnceLock<RawDeviceType> = OnceLock::new();
const R_DEFAULT: [u8; 8] = 1.0e3_f64.to_le_bytes();

impl Resistor {
    /// The builder of the shape of `Resistor`, every row given: what the reading view of the shape is held to.
    pub fn builder() -> ShapeBuilder {
        let mut builder = ShapeBuilder::new();
        let r = ShapeParts::real_parameter(&mut builder, "r", Some(&R_DEFAULT));
        let ports = Terminals::add(&mut builder);
        let i = builder.term(ShapeParts::flow_between("i", ports.positive, ports.negative));
        ports.through(&mut builder, "i", i, r);
        builder
    }

    /// The shape of `Resistor`, built once and shared by every instance.
    fn shape() -> SharedShape {
        Self::builder().freeze().expect("the resistor freezes")
    }

    /// The module of `Resistor`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Resistor>(&R_MODULE, "R")
    }
}

impl DeviceImplementation for Resistor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Resistor::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Resistor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vp, vn, r) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        let g = 1.0 / r;
        frame.write(WritePosition::at(0), &(g * vp - g * vn))?;
        // `dF/dr = -(V_p - V_n) / r^2`: the sensitivity partial.
        frame.partials(&[g, -g, -(vp - vn) / (r * r)])
    }
}

// ---------------------------------------------------------------------------
// ROpt
// ---------------------------------------------------------------------------

/// ```verilog
/// module ROpt (inout electrical p, inout electrical n);
///     parameter real r = 1.0e3;
///     parameter real w = 1.0e-3;
///     real g;
///     analog begin
///         g = 1.0e-3;
///         if ($param_given("w")) g = w;
///         I(p, n) <+ V(p, n) * g;
///     end
/// endmodule
/// ```
/// `w` defaults to 1 mS; a structural param, so changing it is a rebuild.
/// pins: r=0 (PARAM F64); w=1 (PARAM F64, STRUCTURAL, default 1 mS); p=2, n=3 (PORT)
/// terms: T0 FLOW{p, n} "i"
/// fn 0 "i": reads [p, n, w] writes [T0] partials (0<-0) (0<-1); none against a param,
/// so a sensitivity to `w` or `r` takes the finite-difference fallback.
pub struct OptionalResistor;
/// The default of `ROpt`'s `w`: 1 mS, as little-endian bytes.
static W_DEFAULT: [u8; 8] = 1.0e-3f64.to_le_bytes();
static ROPT_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl OptionalResistor {
    /// The shape of `OptionalResistor`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        ShapeParts::real_parameter(&mut builder, "r", Some(&R_DEFAULT));
        let w = builder.discrete_pin(DiscretePinSpecification::new("w", &F64, Linkage::parameter()).flag(DiscretePinFlag::Structural).initial_value(&W_DEFAULT));
        let ports = Terminals::add(&mut builder);
        let i = builder.term(ShapeParts::flow_between("i", ports.positive, ports.negative));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let (p, n) = (code.read::<f64>(Read::continuous_pin_value(ports.positive)), code.read::<f64>(Read::continuous_pin_value(ports.negative)));
        code.read::<f64>(Read::discrete_pin_value(w));
        let write = code.write::<f64>(Write::term_value(i));
        code.partial(write, p);
        code.partial(write, n);
        builder.function(code);
        builder.freeze().expect("the optional resistor freezes")
    }

    /// The module of `OptionalResistor`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<OptionalResistor>(&ROPT_MODULE, "ROpt")
    }
}

impl DeviceImplementation for OptionalResistor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, OptionalResistor::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((OptionalResistor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let g = ShapeParts::real(frame, 2)?;
        let value = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?) * g;
        frame.write(WritePosition::at(0), &value)?;
        frame.partials(&[g, -g])
    }
}

// ---------------------------------------------------------------------------
// C
// ---------------------------------------------------------------------------

/// ```verilog
/// module C (inout electrical p, inout electrical n);
///     parameter real c = 1.0e-6;
///     analog I(p, n) <+ c * ddt(V(p, n));
/// endmodule
/// ```
/// The solver owns the TR-BDF2 companion; the device declares the charge.
/// pins: c=0 (PARAM F64, default 1e-6); p=1, n=2 (PORT)
/// terms: T0 DDT{p, n} "q"
/// fn 0 "q": reads [p, n, c] writes [T0] partials (0<-0) (0<-1) (0<-2)
pub struct Capacitor;
static C_MODULE: OnceLock<RawDeviceType> = OnceLock::new();
const C_DEFAULT: [u8; 8] = 1.0e-6_f64.to_le_bytes();

impl Capacitor {
    /// The builder of the shape of `Capacitor`, every row given: what the reading view of the shape is held to.
    pub fn builder() -> ShapeBuilder {
        let mut builder = ShapeBuilder::new();
        let c = ShapeParts::real_parameter(&mut builder, "c", Some(&C_DEFAULT));
        let ports = Terminals::add(&mut builder);
        let q = builder.term(ShapeParts::term_between("q", TermOperator::TimeDerivative, TermEnd::Pin(ports.positive), TermEnd::Pin(ports.negative)));
        ports.through(&mut builder, "q", q, c);
        builder
    }

    /// The shape of `Capacitor`, built once and shared by every instance.
    fn shape() -> SharedShape {
        Self::builder().freeze().expect("the capacitor freezes")
    }

    /// The module of `Capacitor`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Capacitor>(&C_MODULE, "C")
    }
}

impl DeviceImplementation for Capacitor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Capacitor::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Capacitor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (v, c) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(c * v))?;
        frame.partials(&[c, -c, v])
    }
}

// ---------------------------------------------------------------------------
// D
// ---------------------------------------------------------------------------

/// ```verilog
/// module D (inout electrical p, inout electrical n);
///     parameter real is_sat = 1.0e-14;
///     analog I(p, n) <+ is_sat * (exp(V(p, n) / 0.02585) - 1.0);
/// endmodule
/// ```
/// pins: is_sat=0 (PARAM F64, default 1e-14); p=1, n=2 (PORT)
/// terms: T0 FLOW{p, n} "i"
/// fn 0 "i": reads [p, n, is_sat] writes [T0] partials (0<-0) (0<-1) (0<-2)
pub struct Diode;
static D_MODULE: OnceLock<RawDeviceType> = OnceLock::new();
const D_DEFAULT: [u8; 8] = 1.0e-14_f64.to_le_bytes();

impl Diode {
    /// The shape of `Diode`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let is_sat = ShapeParts::real_parameter(&mut builder, "is_sat", Some(&D_DEFAULT));
        let ports = Terminals::add(&mut builder);
        let i = builder.term(ShapeParts::flow_between("i", ports.positive, ports.negative));
        ports.through(&mut builder, "i", i, is_sat);
        builder.freeze().expect("the diode freezes")
    }

    /// The module of `Diode`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Diode>(&D_MODULE, "D")
    }
}

impl DeviceImplementation for Diode {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Diode::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Diode, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vd, is_sat) = (ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        let ex = (vd / THERMAL_VOLTAGE).exp();
        let gd = is_sat / THERMAL_VOLTAGE * ex;
        frame.write(WritePosition::at(0), &(is_sat * (ex - 1.0)))?;
        // `dF/d is_sat = exp(vd / vt) - 1`.
        frame.partials(&[gd, -gd, ex - 1.0])
    }
}

// ---------------------------------------------------------------------------
// Voltage sources: Vsrc, Vsine, Vramp
// ---------------------------------------------------------------------------
//
// A potential contribution is a private continuous pin `f` (the branch
// current): a FLOW term {p, n} of value `f` and a FLOW term {f, GROUND} of
// value `V(p) - V(n) - value` (ABI §4.1, §6.1).

/// ```verilog
/// module Vsrc (inout electrical p, inout electrical n);
///     parameter real dc = 10.0;
///     analog V(p, n) <+ dc;
/// endmodule
/// ```
/// pins: dc=0 (PARAM F64, default 10); p=1, n=2 (PORT); f=3 (PRIVATE continuous)
/// terms: T0 FLOW{p, n} "i", T1 FLOW{f, GROUND} "eq"
/// fn 0: reads [p, n, f, dc, SOURCE_SCALE] writes [T0, T1]
///       partials (0<-f) (1<-p) (1<-n) (1<-dc)
pub struct VoltageSource;
static VSRC_MODULE: OnceLock<RawDeviceType> = OnceLock::new();
const VSRC_DEFAULT: [u8; 8] = 10.0_f64.to_le_bytes();

impl VoltageSource {
    /// The shape of `VoltageSource`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let dc = ShapeParts::real_parameter(&mut builder, "dc", Some(&VSRC_DEFAULT));
        let branch = SourceBranch::add(&mut builder);
        branch.function(&mut builder, &[Read::discrete_pin_value(dc), Read::source_scale()], 1);
        builder.freeze().expect("the voltage source freezes")
    }

    /// The module of `VoltageSource`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<VoltageSource>(&VSRC_MODULE, "Vsrc")
    }
}

impl DeviceImplementation for VoltageSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, VoltageSource::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((VoltageSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vp, vn, f, dc, scale) = (
            ShapeParts::real(frame, 0)?,
            ShapeParts::real(frame, 1)?,
            ShapeParts::real(frame, 2)?,
            ShapeParts::real(frame, 3)?,
            ShapeParts::real(frame, 4)?,
        );
        frame.write(WritePosition::at(0), &f)?;
        frame.write(WritePosition::at(1), &(vp - vn - dc * scale))?;
        // The branch row is `V_p - V_n - dc*scale`, so `dF/d dc = -scale`.
        frame.partials(&[1.0, 1.0, -1.0, -scale])
    }
}

/// ```verilog
/// module Vsine (inout electrical p, inout electrical n);
///     parameter real amp = 5.0;
///     parameter real freq = 1.0e3;
///     analog V(p, n) <+ amp * sin(2.0 * 3.14159265358979 * freq * $abstime);
/// endmodule
/// ```
/// pins: amp=0 (5), freq=1 (1e3) (PARAM F64); p=2, n=3 (PORT); f=4 (PRIVATE)
/// fn 0: reads [p, n, f, amp, freq, TIME] writes [T0, T1]
///       partials (0<-f) (1<-p) (1<-n) (1<-amp) (1<-freq)
pub struct SineSource;
static VSINE_MODULE: OnceLock<RawDeviceType> = OnceLock::new();
const VSINE_AMP: [u8; 8] = 5.0_f64.to_le_bytes();
const VSINE_FREQ: [u8; 8] = 1.0e3_f64.to_le_bytes();

impl SineSource {
    /// The shape of `SineSource`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let amp = ShapeParts::real_parameter(&mut builder, "amp", Some(&VSINE_AMP));
        let freq = ShapeParts::real_parameter(&mut builder, "freq", Some(&VSINE_FREQ));
        let branch = SourceBranch::add(&mut builder);
        branch.function(&mut builder, &[Read::discrete_pin_value(amp), Read::discrete_pin_value(freq), Read::time()], 2);
        builder.freeze().expect("the sine source freezes")
    }

    /// The module of `SineSource`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<SineSource>(&VSINE_MODULE, "Vsine")
    }
}

impl DeviceImplementation for SineSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SineSource::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SineSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vp, vn, f, amp, freq, t) = (
            ShapeParts::real(frame, 0)?,
            ShapeParts::real(frame, 1)?,
            ShapeParts::real(frame, 2)?,
            ShapeParts::real(frame, 3)?,
            ShapeParts::real(frame, 4)?,
            ShapeParts::real(frame, 5)?,
        );
        let arg = 2.0 * PI_LITERAL * freq * t;
        frame.write(WritePosition::at(0), &f)?;
        frame.write(WritePosition::at(1), &(vp - vn - amp * arg.sin()))?;
        frame.partials(&[1.0, 1.0, -1.0, -arg.sin(), -amp * arg.cos() * 2.0 * PI_LITERAL * t])
    }
}

/// ```verilog
/// module Vramp (inout electrical p, inout electrical n);
///     analog V(p, n) <+ 1.0e3 * $abstime;
/// endmodule
/// ```
/// pins: p=0, n=1 (PORT); f=2 (PRIVATE)
/// fn 0: reads [p, n, f, TIME] writes [T0, T1] partials (0<-f) (1<-p) (1<-n)
pub struct RampSource;
static VRAMP_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl RampSource {
    /// The shape of `RampSource`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let branch = SourceBranch::add(&mut builder);
        branch.function(&mut builder, &[Read::time()], 0);
        builder.freeze().expect("the ramp source freezes")
    }

    /// The module of `RampSource`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<RampSource>(&VRAMP_MODULE, "Vramp")
    }
}

impl DeviceImplementation for RampSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, RampSource::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((RampSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vp, vn, f, t) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?);
        frame.write(WritePosition::at(0), &f)?;
        frame.write(WritePosition::at(1), &(vp - vn - 1.0e3 * t))?;
        frame.partials(&[1.0, 1.0, -1.0])
    }
}

/// A device that draws no current and raises the flag it was armed with once the solve reaches the armed time: a
/// test's way to set a cancel flag at a chosen point of a run that takes no observer.
/// pins: p=0, n=1 (PORT); terms: T0 FLOW{p, n} "i"
/// fn 0: reads [p, n, TIME] writes [T0 = 0] partials (0<-p) (0<-n)
pub struct TripWire;
static TRIP_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

thread_local! {
    /// The flag the trip wires of this thread raise, and the time from which they do.
    static ARMED: RefCell<Option<(Arc<AtomicBool>, f64)>> = const { RefCell::new(None) };
}

impl TripWire {
    /// Arms the trip wires of this thread: `flag` is set by the first solve at or after `time` seconds.
    pub fn arm(flag: Arc<AtomicBool>, time: f64) {
        ARMED.with(|armed| *armed.borrow_mut() = Some((flag, time)));
    }

    /// The shape of `TripWire`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let ports = Terminals::add(&mut builder);
        let current = builder.term(ShapeParts::flow_between("i", ports.positive, ports.negative));
        let mut code = FunctionSpecification::new("trip").origin(ORIGIN);
        let p = code.read::<f64>(Read::continuous_pin_value(ports.positive));
        let n = code.read::<f64>(Read::continuous_pin_value(ports.negative));
        code.read::<f64>(Read::time());
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, p);
        code.partial(write, n);
        builder.function(code);
        builder.freeze().expect("the trip wire freezes")
    }

    /// The module of `TripWire`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<TripWire>(&TRIP_MODULE, "TripWire")
    }
}

impl DeviceImplementation for TripWire {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TripWire::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((TripWire, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let time = ShapeParts::real(frame, 2)?;
        ARMED.with(|armed| {
            if let Some((flag, from)) = armed.borrow().as_ref()
                && time >= *from
            {
                flag.store(true, Ordering::Relaxed);
            }
        });
        frame.write(WritePosition::at(0), &0.0_f64)?;
        frame.partials(&[0.0, 0.0])
    }
}

/// An AC current source injecting `i` amps into `p` (small-signal stimulus).
/// pins: i=0 (PARAM F64, default 1); p=1 (PORT)
/// sources: stim (STIM); terms: T0 FLOW{p, GROUND} "i"
/// fn 0 "stim": reads [i] writes [stim strength]
/// fn 1 "load": reads [stim.VALUE] writes [T0] partials (0<-0) = -1
pub struct AcCurrentSource;
static IAC_MODULE: OnceLock<RawDeviceType> = OnceLock::new();
const IAC_DEFAULT: [u8; 8] = 1.0_f64.to_le_bytes();

impl AcCurrentSource {
    /// The shape of `AcCurrentSource`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let amplitude = ShapeParts::real_parameter(&mut builder, "i", Some(&IAC_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let stimulus = builder.small_signal_source(SmallSignalSourceSpecification::new("stim", SmallSignalSourceKind::Stimulus).origin(ORIGIN));
        let current = builder.term(ShapeParts::term_between("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let mut inject = FunctionSpecification::new("stim").origin(ORIGIN);
        inject.read::<f64>(Read::discrete_pin_value(amplitude));
        inject.write::<[f64; 2]>(Write::small_signal_source_strength(stimulus));
        builder.function(inject);
        let mut load = FunctionSpecification::new("load").origin(ORIGIN);
        let value = load.read::<f64>(Read::small_signal_source_value(stimulus));
        let write = load.write::<f64>(Write::term_value(current));
        load.partial(write, value);
        builder.function(load);
        builder.freeze().expect("the AC current source freezes")
    }

    /// The module of `AcCurrentSource`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<AcCurrentSource>(&IAC_MODULE, "Iac")
    }
}

impl DeviceImplementation for AcCurrentSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, AcCurrentSource::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AcCurrentSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let amplitude = ShapeParts::real(frame, 0)?;
            frame.write(WritePosition::at(0), &[amplitude, 0.0_f64])
        } else {
            let value = ShapeParts::real(frame, 0)?;
            frame.write(WritePosition::at(0), &-value)?;
            frame.partials(&[-1.0])
        }
    }
}

/// An inductor, `V(p, n) = l * ddt(I)`, on a private branch current `f`.
/// pins: l=0 (PARAM F64, default 1e-3); p=1, n=2 (PORT); f=3 (PRIVATE)
/// terms: T0 FLOW{p, n} "i", T1 FLOW{f, GROUND} "eq", T2 DDT{f, GROUND} "flux"
/// fn 0: reads [p, n, f, l] writes [T0, T1, T2]
///       partials (0<-f) (1<-p) (1<-n) (2<-f) (2<-l)
pub struct Inductor;
static L_MODULE: OnceLock<RawDeviceType> = OnceLock::new();
const L_DEFAULT: [u8; 8] = 1.0e-3_f64.to_le_bytes();

impl Inductor {
    /// The shape of `Inductor`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let l = ShapeParts::real_parameter(&mut builder, "l", Some(&L_DEFAULT));
        let branch = SourceBranch::add(&mut builder);
        let flux = builder.term(ShapeParts::term_between("flux", TermOperator::TimeDerivative, TermEnd::Pin(branch.branch), TermEnd::Ground));
        let mut code = FunctionSpecification::new("l").origin(ORIGIN);
        let (p, n, f) = (
            code.read::<f64>(Read::continuous_pin_value(branch.ports.positive)),
            code.read::<f64>(Read::continuous_pin_value(branch.ports.negative)),
            code.read::<f64>(Read::continuous_pin_value(branch.branch)),
        );
        let inductance = code.read::<f64>(Read::discrete_pin_value(l));
        let (current, equation, stored) =
            (code.write::<f64>(Write::term_value(branch.current)), code.write::<f64>(Write::term_value(branch.equation)), code.write::<f64>(Write::term_value(flux)));
        code.partial(current, f);
        code.partial(equation, p);
        code.partial(equation, n);
        code.partial(stored, f);
        code.partial(stored, inductance);
        builder.function(code);
        builder.freeze().expect("the inductor freezes")
    }

    /// The module of `Inductor`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Inductor>(&L_MODULE, "L")
    }
}

impl DeviceImplementation for Inductor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Inductor::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Inductor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vp, vn, f, l) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?);
        frame.write(WritePosition::at(0), &f)?;
        frame.write(WritePosition::at(1), &(vp - vn))?;
        frame.write(WritePosition::at(2), &(-l * f))?;
        frame.partials(&[1.0, 1.0, -1.0, -l, -f])
    }
}

// ---------------------------------------------------------------------------
// Noise: a resistor with thermal noise, and a correlated pair
// ---------------------------------------------------------------------------

/// Boltzmann's constant, J/K.
pub const K_B: f64 = 1.380649e-23;

/// `R` with its thermal noise: a current density `4kT/r` through the branch.
/// pins: r=0 (PARAM F64, 1e3); p=1, n=2 (PORT); temp=3 (GLOBAL TEMPERATURE)
/// sources: thermal (NOISE); terms: T0 FLOW{p, n} "i"
/// fn 0 "i": reads [p, n, r, thermal.VALUE] writes [T0] partials (0<-p) (0<-n) (0<-r) (0<-thermal) = 1
/// fn 1 "thermal": reads [r, temp] writes [thermal.PSD]
pub struct NoisyResistor;
static RN_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl NoisyResistor {
    /// The shape of `NoisyResistor`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = ShapeParts::real_parameter(&mut builder, "r", Some(&R_DEFAULT));
        let ports = Terminals::add(&mut builder);
        let temperature = builder.discrete_pin(DiscretePinSpecification::new("temp", &F64, Linkage::temperature()));
        let thermal = builder.small_signal_source(SmallSignalSourceSpecification::new("thermal", SmallSignalSourceKind::Noise).origin(ORIGIN));
        let i = builder.term(ShapeParts::flow_between("i", ports.positive, ports.negative));
        let mut current = FunctionSpecification::new("i").origin(ORIGIN);
        let reads = [
            current.read::<f64>(Read::continuous_pin_value(ports.positive)),
            current.read::<f64>(Read::continuous_pin_value(ports.negative)),
            current.read::<f64>(Read::discrete_pin_value(r)),
            current.read::<f64>(Read::small_signal_source_value(thermal)),
        ];
        let write = current.write::<f64>(Write::term_value(i));
        for read in reads {
            current.partial(write, read);
        }
        builder.function(current);
        let mut density = FunctionSpecification::new("thermal").origin(ORIGIN);
        density.read::<f64>(Read::discrete_pin_value(r));
        density.read::<f64>(Read::discrete_pin_value(temperature));
        density.write::<f64>(Write::small_signal_source_strength(thermal));
        builder.function(density);
        builder.freeze().expect("the noisy resistor freezes")
    }

    /// The module of `NoisyResistor`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<NoisyResistor>(&RN_MODULE, "Rn")
    }
}

impl DeviceImplementation for NoisyResistor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, NoisyResistor::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((NoisyResistor, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let (vp, vn, r, noise) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?);
            let g = 1.0 / r;
            frame.write(WritePosition::at(0), &(g * vp - g * vn + noise))?;
            frame.partials(&[g, -g, -(vp - vn) / (r * r), 1.0])
        } else {
            let density = 4.0 * K_B * ShapeParts::real(frame, 1)? / ShapeParts::real(frame, 0)?;
            frame.write(WritePosition::at(0), &density)
        }
    }
}

/// One noise source injected through two terms of one node with gains `1` and
/// `k`: fully correlated (ABI §6.3), so `k = -1` cancels it.
/// pins: k=0 (PARAM F64, default -1); p=1 (PORT)
/// sources: n (NOISE); terms: T0 FLOW{p, GROUND}, T1 FLOW{p, GROUND}
/// fn 0 "a": reads [n.VALUE] writes [T0] partials (0<-0) = 1
/// fn 1 "b": reads [n.VALUE, k] writes [T1] partials (0<-0) = k
/// fn 2 "psd": reads [] writes [n.PSD] = 1e-18
pub struct NoisePair;
static PAIR_MODULE: OnceLock<RawDeviceType> = OnceLock::new();
const PAIR_DEFAULT: [u8; 8] = (-1.0_f64).to_le_bytes();

impl NoisePair {
    /// The shape of `NoisePair`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let k = ShapeParts::real_parameter(&mut builder, "k", Some(&PAIR_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let noise = builder.small_signal_source(SmallSignalSourceSpecification::new("n", SmallSignalSourceKind::Noise).origin(ORIGIN));
        let first = builder.term(ShapeParts::term_between("a", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let second = builder.term(ShapeParts::term_between("b", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let mut a = FunctionSpecification::new("a").origin(ORIGIN);
        let value = a.read::<f64>(Read::small_signal_source_value(noise));
        let write = a.write::<f64>(Write::term_value(first));
        a.partial(write, value);
        builder.function(a);
        let mut b = FunctionSpecification::new("b").origin(ORIGIN);
        let value = b.read::<f64>(Read::small_signal_source_value(noise));
        b.read::<f64>(Read::discrete_pin_value(k));
        let write = b.write::<f64>(Write::term_value(second));
        b.partial(write, value);
        builder.function(b);
        let mut psd = FunctionSpecification::new("psd").origin(ORIGIN);
        psd.write::<f64>(Write::small_signal_source_strength(noise));
        builder.function(psd);
        builder.freeze().expect("the noise pair freezes")
    }

    /// The module of `NoisePair`, built once from its shape.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<NoisePair>(&PAIR_MODULE, "Pair")
    }
}

impl DeviceImplementation for NoisePair {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, NoisePair::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((NoisePair, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => {
                let noise = ShapeParts::real(frame, 0)?;
                frame.write(WritePosition::at(0), &noise)?;
                frame.partials(&[1.0])
            }
            1 => {
                let (noise, gain) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
                frame.write(WritePosition::at(0), &(gain * noise))?;
                frame.partials(&[gain])
            }
            _ => frame.write(WritePosition::at(0), &1.0e-18_f64),
        }
    }
}
