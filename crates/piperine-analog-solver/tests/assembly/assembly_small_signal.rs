//! Small-signal assembly: at the
//! operating point each term adds its partials times 1 (`FLOW`), `jω`
//! (`DDT`) or `exp(−jω·td)` (`DELAY`) (C14), a `STIM` input adds
//! `−g·(RE + j·IM)` to the right side, and an RC low pass solved at one
//! frequency with this crate's sparse LU reads `1/√2` at `1/(2πRC)`.
//!
//! Numerically sensitive: each weight is computed here by hand.

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, FunctionSpecification, Linkage, Read, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, Write,
};
use piperine_device_fixtures::analog::{FixtureModules, G_LIMIT};
use piperine_device_fixtures::assembly::Circuits;
use piperine_device_fixtures::assembly::{AssemblySolves};
use piperine_device_fixtures::examples::ShapeParts;
use std::f64::consts::PI;
use std::sync::OnceLock;

use num_complex::Complex64;
use piperine_analog_solver::device::AnalogBinding::{Discrete, Ground};
use piperine_analog_solver::device::{AnalogPlan, Assembly, SolveEnvironment};

#[test]
fn small_signal_weights_each_operator() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(3, &[]);
    let t = Circuits::instance("t3", m.trio, vec![Circuits::at(&n[0]), Circuits::at(&n[1]), Circuits::at(&n[2])], vec![Discrete(0), Discrete(1), Discrete(2), Discrete(3)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![t], &mut net).expect("bind"));
    let (a, b, c, td) = (2e-3, 3e-9, 4e-3, 2.5e-7);
    for (slot, v) in [(0, a), (1, b), (2, c), (3, td)] {
        assembly.set_discrete(slot, &Circuits::real_bytes(v));
    }
    for freq in [1.0e3, 1.0e6] {
        let (matrix, rhs) = assembly.assemble_ac(&[0.4, 0.5, 0.6], AssemblySolves::at_frequency(freq)).expect("assemble");
        let (y, s) = AssemblySolves::dense_complex(&matrix, &rhs, 3);
        let w = 2.0 * PI * freq;
        SmallSignalCircuits::near(y[0][0], Complex64::new(a, 0.0), 1e-15, "FLOW: 1·a");
        SmallSignalCircuits::near(y[1][1], Complex64::new(0.0, w * b), 1e-15, "DDT: jω·b");
        SmallSignalCircuits::near(y[2][2], Complex64::new((w * td).cos() * c, -(w * td).sin() * c), 1e-14, "DELAY: exp(−jω·td)·c");
        assert_eq!((y[0][1], y[0][2], y[1][2]), (Complex64::default(), Complex64::default(), Complex64::default()));
        assert!(s.iter().all(|v| *v == Complex64::default()), "no stimulus");
    }
}

#[test]
fn a_stimulus_input_is_the_right_side() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &["v1.f"]);
    let v = Circuits::instance("v1", m.ac_voltage_source, vec![Circuits::at(&n[0]), Ground, Circuits::at(&n[1])], vec![Discrete(0), Discrete(1), Discrete(2)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![v], &mut net).expect("bind"));
    let (re, im) = (0.3, -0.4);
    for (slot, x) in [(0, 2.0), (1, re), (2, im)] {
        assembly.set_discrete(slot, &Circuits::real_bytes(x));
    }
    let (_, rhs) = assembly.assemble_ac(&[2.0, 0.0], AssemblySolves::at_frequency(1e3)).expect("assemble");
    let (_, s) = AssemblySolves::dense_complex(&[], &rhs, 2);
    // g = ∂eq/∂I0 = −1, so the branch row's right side is −g·(RE + j·IM).
    let g = -1.0;
    assert_eq!(s[1], -(g * Complex64::new(re, im)));
    assert_eq!(s[0], Complex64::default(), "the eq term's minus side is ground");
}

#[test]
fn an_rc_low_pass_has_its_corner() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(2, &["v1.f"]);
    let (inp, out, f) = (&n[0], &n[1], &n[2]);
    let (r, c) = (1.0e3, 1.0e-6);
    let v = Circuits::instance("v1", m.ac_voltage_source, vec![Circuits::at(inp), Ground, Circuits::at(f)], vec![Discrete(0), Discrete(1), Discrete(2)]);
    let r1 = Circuits::instance("r1", m.resistor, vec![Circuits::at(inp), Circuits::at(out)], vec![Discrete(3)]);
    let c1 = Circuits::instance("c1", m.capacitor, vec![Circuits::at(out), Ground], vec![Discrete(4)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![v, r1, c1], &mut net).expect("bind"));
    for (slot, x) in [(0, 0.0), (1, 1.0), (2, 0.0), (3, r), (4, c)] {
        assembly.set_discrete(slot, &Circuits::real_bytes(x));
    }
    let corner = 1.0 / (2.0 * PI * r * c);
    let (matrix, rhs) = assembly.assemble_ac(&vec![0.0; AssemblySolves::size(&net)], AssemblySolves::at_frequency(corner)).expect("assemble");
    let x = AssemblySolves::solve_complex(AssemblySolves::size(&net), matrix, rhs);
    let h = x[out.index().expect("out")];
    let want = 1.0 / 2.0_f64.sqrt();
    assert!((h.norm() - want).abs() <= 1e-9, "|H| = {} vs 1/√2", h.norm());
    assert!((h.arg() + PI / 4.0).abs() <= 1e-9, "arg H = {} vs −π/4", h.arg());
}

/// The circuits the small-signal tests build.
pub struct SmallSignalCircuits;

impl SmallSignalCircuits {
    /// The near helper `near`.
    fn near(a: Complex64, b: Complex64, rel: f64, what: &str) {
        assert!((a - b).norm() <= rel * a.norm().max(b.norm()), "{what}: {a} vs {b}");
    }
}

#[test]
fn a_limit_is_not_limited_in_a_small_signal_sweep() {
    // ABI §6.2: in a small-signal analysis x̂ = x. The clamp limits x = 0.7 to 0.4 at the operating point, where its slope 2·G·x̂ is
    // 2·G·0.4; the sweep linearizes at 0.7
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(2, &[]);
    let clamp = Circuits::instance("c1", m.clamp, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![clamp], &mut net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(-0.3));
    let x = [0.9, 0.2];
    let at_rest = SolveEnvironment { time: 0.0, frequency: 0.0, is_static: true, equilibrium: true, gmin: 1e-12, source_scale: 1.0 };
    assembly.evaluate(&x, at_rest).expect("evaluate");
    assert_eq!(assembly.limiting_active().len(), 1, "the operating point holds the limit away from x");

    let (matrix, rhs) = assembly.assemble_ac(&x, AssemblySolves::at_frequency(1e3)).expect("assemble");
    let (y, s) = AssemblySolves::dense_complex(&matrix, &rhs, 2);
    let slope = Complex64::new(2.0 * G_LIMIT * 0.7, 0.0);
    SmallSignalCircuits::near(y[0][0], slope, 1e-12, "the slope at x");
    SmallSignalCircuits::near(y[0][1], -slope, 1e-12, "against the other end");
    SmallSignalCircuits::near(y[1][1], slope, 1e-12, "in the other equation");
    assert!(s.iter().all(|v| *v == Complex64::default()), "no source: {s:?}");
}

/// A flow that reads a stimulus and a noise source whose strengths no function writes.
/// pins: p=0 (PORT continuous)     sources: ac (STIMULUS), noise (NOISE)
/// terms: T0 DIRECT {p, GROUND} "i" = ac + noise
/// fn 0 "i": reads [ac, noise] writes [T0] partials (0←0)=1 (0←1)=1
struct SilentSources;

impl SilentSources {
    /// The shape of `SilentSources`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let sources = [("ac", SmallSignalSourceKind::Stimulus), ("noise", SmallSignalSourceKind::Noise)]
            .map(|(name, kind)| builder.small_signal_source(SmallSignalSourceSpecification::new(name, kind)));
        let i = builder.term(ShapeParts::term_between("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let mut flow = FunctionSpecification::new("i");
        let reads = sources.map(|source| flow.read::<f64>(Read::small_signal_source_value(source)));
        let current = flow.write::<f64>(Write::term_value(i));
        for read in reads {
            flow.partial(current, read);
        }
        builder.function(flow);
        builder.freeze().expect("the shape of the silent sources freezes")
    }

    /// The module of the device.
    fn module() -> &'static RawDeviceType {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        ShapeParts::module_of::<SilentSources>(&MODULE, "silent_sources")
    }
}

impl DeviceImplementation for SilentSources {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, SilentSources::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((SilentSources, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        frame.write(WritePosition::at(0), &(ShapeParts::real(frame, 0)? + ShapeParts::real(frame, 1)?))?;
        frame.partials(&[1.0, 1.0])
    }
}

#[test]
fn a_strength_no_function_writes_is_zero() {
    // ABI §6.3: both sources reach the term with a partial of 1, so any strength but 0 would show
    let (mut net, n) = Circuits::netlist(1, &[]);
    let silent = Circuits::instance("s1", SilentSources::module(), vec![Circuits::at(&n[0])], vec![]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![silent], &mut net).expect("bind"));
    let (matrix, rhs) = assembly.assemble_ac(&[0.5], AssemblySolves::at_frequency(1e3)).expect("assemble");
    let (_, s) = AssemblySolves::dense_complex(&matrix, &rhs, 1);
    assert_eq!(s, [Complex64::default()], "the stimulus");
    let columns = assembly.noise_sources(&[0.5], AssemblySolves::at_frequency(1e3)).expect("noise");
    assert_eq!(columns.iter().map(|column| (column.name.as_str(), column.psd)).collect::<Vec<_>>(), [("s1.noise", 0.0)], "the density");
    assert_eq!(columns[0].rows.len(), 1, "the source does reach the equation of `p`");
}
