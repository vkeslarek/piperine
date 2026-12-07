//! The doubles the `tf`, `pz` and `sp` unit tests of the solver build their circuits from beside the
//! `circuit` resistor, capacitor, voltage source and inductor: a DC-only bias conductance, an ideal wire
//! and a device whose AC stamp is quadratic in frequency.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, FunctionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{ContinuousPinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write};

use crate::examples::ShapeParts;

// ── Bias: a 1 nS conductance to ground that exists at DC only ───────────

/// A 1 nS conductance to ground that exists at DC only.
pub struct Bias;
static BIAS_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl Bias {
    /// The module of a 1 nS conductance to ground that exists at DC only.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Bias>(&BIAS_MODULE, "Bias")
    }

    /// The shape of `Bias`, built once and shared by every instance.
    pub fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = AnalysisShapes::port(&mut builder, "p", 0);
        let current = builder.term(AnalysisShapes::flow("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let mut code = FunctionSpecification::new("i").origin(AnalysisShapes::ORIGIN);
        let read = code.read::<f64>(Read::continuous_pin_value(p));
        code.read::<u8>(Read::equilibrium());
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read);
        builder.function(code);
        builder.freeze().expect("the bias conductance freezes")
    }
}

impl DeviceImplementation for Bias {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Bias::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Bias, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let conductance = if frame.read::<u8>(ReadPosition::at(1))? != 0 { 1.0e-9 } else { 0.0 };
        let voltage = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &(conductance * voltage))?;
        frame.partials(&[conductance])
    }
}

// ── Wire: an ideal wire ─────────────────────────────────────────────────

/// An ideal wire between two nodes.
pub struct Wire;
static WIRE_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl Wire {
    /// The module of an ideal wire between two nodes.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Wire>(&WIRE_MODULE, "Wire")
    }

    /// The shape of a wire: a private branch current `f`, a FLOW term {p, n} of value `f` and a FLOW term
    /// {f, GROUND} of `V(p) - V(n)`.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = AnalysisShapes::port(&mut builder, "p", 0);
        let n = AnalysisShapes::port(&mut builder, "n", 1);
        let f = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let current = builder.term(AnalysisShapes::flow("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)));
        let equation = builder.term(AnalysisShapes::flow("eq", TermOperator::Direct, TermEnd::Pin(f), TermEnd::Ground));
        let mut code = FunctionSpecification::new("branch").origin(AnalysisShapes::ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        let read_f = code.read::<f64>(Read::continuous_pin_value(f));
        let write_current = code.write::<f64>(Write::term_value(current));
        let write_equation = code.write::<f64>(Write::term_value(equation));
        code.partial(write_current, read_f);
        code.partial(write_equation, read_p);
        code.partial(write_equation, read_n);
        builder.function(code);
        builder.freeze().expect("the wire freezes")
    }
}

impl DeviceImplementation for Wire {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Wire::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Wire, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vp, vn, f) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &f)?;
        frame.write(WritePosition::at(1), &(vp - vn))?;
        frame.partials(&[1.0, 1.0, -1.0])
    }
}

// ── Quadratic: an AC stamp `jω²k` at (n1, n2) ───────────────────────────

/// A device whose AC stamp is `jω²k`, not affine in `jω`.
pub struct Quadratic;
static QUAD_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl Quadratic {
    /// The module of a device whose AC stamp is `jω²k`, not affine in `jω`.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Quadratic>(&QUAD_MODULE, "Quadratic")
    }

    /// The shape of `Quadratic`, built once and shared by every instance.
    pub fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let k = ShapeParts::real_parameter(&mut builder, "k", None);
        let a = AnalysisShapes::port(&mut builder, "a", 0);
        let b = AnalysisShapes::port(&mut builder, "b", 1);
        let charge = builder.term(AnalysisShapes::flow("q", TermOperator::TimeDerivative, TermEnd::Pin(a), TermEnd::Ground));
        let mut code = FunctionSpecification::new("q").origin(AnalysisShapes::ORIGIN);
        let read_b = code.read::<f64>(Read::continuous_pin_value(b));
        code.read::<f64>(Read::discrete_pin_value(k));
        code.read::<f64>(Read::frequency());
        let write = code.write::<f64>(Write::term_value(charge));
        code.partial(write, read_b);
        builder.function(code);
        builder.freeze().expect("the quadratic device freezes")
    }
}

impl DeviceImplementation for Quadratic {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, Quadratic::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Quadratic, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        // The DDT term's response is jω; the partial `ω·k` makes the stamp `jω²k`.
        let (voltage, k, frequency) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        let omega = 2.0 * std::f64::consts::PI * frequency;
        let gain = omega * k;
        frame.write(WritePosition::at(0), &(gain * voltage))?;
        frame.partials(&[gain])
    }
}

/// The pins and terms every analysis fixture device builds its shape from.
struct AnalysisShapes;

impl AnalysisShapes {
    /// The origin every analysis fixture reports.
    const ORIGIN: &'static str = "test_devices.rs";

    /// A continuous port `name` at `position`.
    fn port(builder: &mut ShapeBuilder, name: &'static str, position: u32) -> ContinuousPinIndex {
        builder.continuous_pin(ContinuousPinSpecification::new(name, Linkage::port(position)))
    }

    /// The term `name` of operator `operator` between `plus` and `minus`.
    fn flow(name: &'static str, operator: TermOperator, plus: TermEnd, minus: TermEnd) -> TermSpecification<'static> {
        TermSpecification::new(name, operator, plus, minus).origin(Self::ORIGIN)
    }
}
