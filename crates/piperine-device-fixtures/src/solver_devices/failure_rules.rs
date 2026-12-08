//! The devices of the solver target `failure_rules`, one type per device.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::BIT;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "failure_rules.rs";
const LATE_SOURCE_AT: f64 = 2.0e-7;

/// The §15 trigger: a contribution that is not finite.
pub struct NanSource;
static NAN: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for NanSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, FailureRulesShapes::two_port_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((NanSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        frame.write(WritePosition::at(0), &f64::NAN)?;
        frame.partials(&[1.0, -1.0])
    }
}

/// A pathological device: its conductance flips sign every evaluation, so no
/// Newton iteration can settle and no homotopy ramp helps. Nothing in the
/// stdlib behaves like this — it exists to reach §9's "every strategy failed"
/// path, which is otherwise only reachable by a real convergence disaster.
pub struct Oscillator {
    flip: AtomicBool,
}
static OSC: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Oscillator {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, FailureRulesShapes::two_port_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Oscillator { flip: AtomicBool::new(false) }, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let flip = !self.flip.fetch_xor(true, Ordering::SeqCst);
        let g = if flip { 1e-3 } else { 1e3 };
        let rhs = if flip { 1.0 } else { -1.0 };
        let v = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
        frame.write(WritePosition::at(0), &(g * v - rhs))?;
        frame.partials(&[g, -g])
    }
}

// ─── §17.1 E0508 / E0504 — a step that fails Newton at the floor ──────────────

/// A resistor that turns into the oscillator (its conductance flips sign every
/// evaluation, so no Newton iteration settles) once it trips: after 2e-7 s
/// (`LateOscillator`) or while its `go` pin is HIGH in a run (`JumpOscillator`).
pub struct LateOscillator {
    flip: AtomicBool,
}

/// A resistor that turns into the oscillator while its `go` pin is HIGH in a run: the jump-time twin of
/// `LateOscillator`.
pub struct JumpOscillator {
    flip: AtomicBool,
}
static LATE: OnceLock<RawDeviceType> = OnceLock::new();
static JUMP: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for LateOscillator {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, || FailureRulesShapes::tripping_shape(false))
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LateOscillator { flip: AtomicBool::new(false) }, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let trips = ShapeParts::real(frame, 2)? > 2.0e-7;
        FailureRulesShapes::tripping_current(&self.flip, trips, frame)
    }
}

impl DeviceImplementation for JumpOscillator {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, || FailureRulesShapes::tripping_shape(true))
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((JumpOscillator { flip: AtomicBool::new(false) }, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        // `go` HIGH once the run is under way (the operating point is at time 0).
        let trips = frame.read::<u8>(ReadPosition::at(2))? != 0 && ShapeParts::real(frame, 3)? > 0.0;
        FailureRulesShapes::tripping_current(&self.flip, trips, frame)
    }
}

/// A potential source that exists only from `LATE_SOURCE_AT` on: before it the branch carries no
/// current (`f = 0`), after it `V(p, n) = 1 V` is imposed, so a second source across the same nodes
/// makes the Jacobian singular at a transient step while the operating point is fine.
/// pins: p=0, n=1 (PORT); f=2 (PRIVATE branch current)
/// terms: T0 FLOW{p, n} "i" = f, T1 FLOW{f, ground} "eq"
/// fn 0 "v": reads [p, n, f, TIME] writes [T0, T1] partials (0<-f) (1<-p) (1<-n) (1<-f)
pub struct LateSource;
static LATE_SOURCE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for LateSource {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, FailureRulesShapes::late_source_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LateSource, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vp, vn, f, t) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?);
        frame.write(WritePosition::at(0), &f)?;
        if t > LATE_SOURCE_AT {
            frame.write(WritePosition::at(1), &(vp - vn - 1.0))?;
            frame.partials(&[1.0, 1.0, -1.0, 0.0])
        } else {
            frame.write(WritePosition::at(1), &f)?;
            frame.partials(&[1.0, 0.0, 0.0, 1.0])
        }
    }
}

/// A 1 mS conductance at DC that is open at any frequency: a node it alone holds is fine at the
/// operating point and has a zero row in the small-signal system.
/// pins: p=0, n=1 (PORT); fn 0 "i": reads [p, n, FREQ] writes [T0] partials (0<-p) (0<-n)
pub struct OpenAboveDc;
static OPEN: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for OpenAboveDc {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, FailureRulesShapes::open_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((OpenAboveDc, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let g = if ShapeParts::real(frame, 2)? > 0.0 { 0.0 } else { 1.0e-3 };
        let (p, n) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &(g * (p - n)))?;
        frame.partials(&[g, -g])
    }
}

impl JumpOscillator {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<JumpOscillator>(&JUMP, "JumpOscillator")
    }
}

impl LateOscillator {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<LateOscillator>(&LATE, "LateOscillator")
    }
}

impl LateSource {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<LateSource>(&LATE_SOURCE, "LateSource")
    }
}

impl NanSource {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<NanSource>(&NAN, "NanSource")
    }
}

impl OpenAboveDc {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<OpenAboveDc>(&OPEN, "OpenAboveDc")
    }
}

impl Oscillator {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Oscillator>(&OSC, "Oscillator")
    }
}

/// The shapes the `failure_rules` devices are built from.
pub struct FailureRulesShapes;

impl FailureRulesShapes {
    /// The term `i`, a `FLOW` from `p` to `n`.
    fn flow(name: &'static str, plus: TermEnd, minus: TermEnd) -> TermSpecification<'static> {
        TermSpecification::new(name, TermOperator::Direct, plus, minus).origin(ORIGIN)
    }

    /// The shape of a two-port device `I(p, n) = f(V(p, n))`: one `FLOW` term and
    /// the partials against both ports.
    pub fn two_port_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = builder.term(FailureRulesShapes::flow("i", TermEnd::Pin(p), TermEnd::Pin(n)));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_p);
        code.partial(write, read_n);
        builder.function(code);
        builder.freeze().expect("the two-port device freezes")
    }

    /// pins: p, n (PORT continuous), go (PORT BIT, jump variant only); one FLOW term.
    /// The function reads [p, n, TIME] or [p, n, go, TIME].
    pub fn tripping_shape(reads_go: bool) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let go = reads_go.then(|| builder.discrete_pin(DiscretePinSpecification::new("go", &BIT, Linkage::port(2))));
        let current = builder.term(FailureRulesShapes::flow("i", TermEnd::Pin(p), TermEnd::Pin(n)));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        if let Some(go) = go {
            code.read::<u8>(Read::discrete_pin_value(go));
        }
        code.read::<f64>(Read::time());
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_p);
        code.partial(write, read_n);
        builder.function(code);
        builder.freeze().expect("the tripping resistor freezes")
    }

    /// The current of a resistor of 1 kOhm, or of the oscillator when `trips`.
    pub fn tripping_current(flip: &AtomicBool, trips: bool, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let v = ShapeParts::real(frame, 0)? - ShapeParts::real(frame, 1)?;
        let (g, rhs) = if trips {
            let flipped = !flip.fetch_xor(true, Ordering::SeqCst);
            if flipped { (1e-3, 1.0) } else { (1e3, -1.0) }
        } else {
            (1e-3, 0.0)
        };
        frame.write(WritePosition::at(0), &(g * v - rhs))?;
        frame.partials(&[g, -g])
    }

    /// The shape of `LateSource`, built once and shared by every instance.
    pub fn late_source_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let f = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let current = builder.term(FailureRulesShapes::flow("i", TermEnd::Pin(p), TermEnd::Pin(n)));
        let equation = builder.term(FailureRulesShapes::flow("eq", TermEnd::Pin(f), TermEnd::Ground));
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
        code.partial(write_equation, read_f);
        builder.function(code);
        builder.freeze().expect("the late source freezes")
    }

    /// The shape of `OpenAboveDc`, built once and shared by every instance.
    pub fn open_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = builder.term(FailureRulesShapes::flow("i", TermEnd::Pin(p), TermEnd::Pin(n)));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        code.read::<f64>(Read::frequency());
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_p);
        code.partial(write, read_n);
        builder.function(code);
        builder.freeze().expect("the open-above-dc device freezes")
    }
}
