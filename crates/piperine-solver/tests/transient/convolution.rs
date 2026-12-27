//! `CONVOLUTION` terms through the owner (ABI §6.1.1, Annex D): a device whose output is its input
//! convolved with the impulse response of a first-order low-pass is the exact response of that
//! low-pass, and follows the RC it is, driven by a square wave whose edges are jumps, through the transient driver's operating point,
//! steps, landings and acceptances; and bind refuses a kernel function that reads a port, naming
//! the function.

use piperine_device_fixtures::analog::FixtureModules;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::mixed_design;
use piperine_device_fixtures::solver_devices::bind::PortKernel;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{AnalysisContext, CircuitBuilder, TransientAnalysisOptions};

/// A square wave into an RC and, beside it, the same response as a convolution with an exponential kernel.
struct ConvolutionAgainstRc;

impl ConvolutionAgainstRc {
    const PERIOD: f64 = 1.0e-3;
    const TAU: f64 = 1.0e-4;

    /// The worst distance of the convolution from the exact response and from the RC, and of the RC from the exact
    /// response, over the accepted points of a run at `relative` (`reltol`).
    fn worst_errors(relative: f64) -> (f64, f64, f64) {
        let (period, tau) = (Self::PERIOD, Self::TAU);
        let mut b = CircuitBuilder::new("convolution");
        let gnd = b.ground();
        let (clk, rc, out) = (b.node("clk"), b.node("rc"), b.node("out"));
        b.device(mixed_design::ClockSource::module(), "ck", &[("period", ParamValue::Real(period))], &[BindPort::Node(clk.clone()), BindPort::Node(gnd.clone())]);
        CircuitBuilding::add_resistor(&mut b, "r1", 1.0e3, &clk, &rc);
        CircuitBuilding::add_capacitor(&mut b, "c1", tau / 1.0e3, &rc, &gnd);
        let values = [("tau", ParamValue::Real(tau)), ("order", ParamValue::Real(1.0)), ("reltol", ParamValue::Real(0.0)), ("abstol", ParamValue::Real(0.0))];
        b.device(FixtureModules::all().exponential_kernel, "k1", &values, &[BindPort::Node(clk.clone()), BindPort::Node(out.clone())]);
        let mut circuit = b.build().expect("build");
        let mut context = AnalysisContext::default();
        context.tolerances.reltol = relative;
        let result = circuit.transient(TransientAnalysisOptions::new(3.0e-3, 1.0e-5), context).expect("tran").solve().expect("solve");
        let (mut against_exact, mut against_rc, mut rc_against_exact) = (0.0_f64, 0.0_f64, 0.0_f64);
        for s in result.iter() {
            let read = |r| s.get_node(&CircuitBuilding::node_id(r)).expect("a node");
            let exact = SquareWaveResponse { period, tau }.at(s.time());
            against_exact = against_exact.max((read(&out) - exact).abs());
            against_rc = against_rc.max((read(&out) - read(&rc)).abs());
            rc_against_exact = rc_against_exact.max((read(&rc) - exact).abs());
        }
        (against_exact, against_rc, rc_against_exact)
    }
}

#[test]
fn a_convolution_follows_its_rc_through_the_transient_driver() {
    // `reltol` is 1e-4 here, not the default: the comparison with the RC reads an error accumulated over many steps, and
    // the step control holds each step's own error alone, so a bound of the size of `reltol` is promised by neither.
    let (against_exact, against_rc, _) = ConvolutionAgainstRc::worst_errors(1.0e-4);
    // The square wave is piecewise constant and each edge is a jump the history keeps, so the
    // convolution is exact up to rounding; the RC carries TR-BDF2's truncation error.
    assert!(against_exact <= 1e-6, "the convolution against the exact response: {against_exact}");
    assert!(against_rc <= 1e-3, "the convolution against its RC: {against_rc}");
}

#[test]
fn an_rc_behind_a_square_wave_is_within_two_reltol_at_the_default() {
    let relative = AnalysisContext::default().tolerances.reltol;
    let (_, _, rc_against_exact) = ConvolutionAgainstRc::worst_errors(relative);
    assert!(rc_against_exact <= 2.0 * relative, "the RC against the exact response: {rc_against_exact}");
}

#[test]
fn a_kernel_function_that_reads_a_port_is_refused_at_bind_naming_it() {
    let mut b = CircuitBuilder::new("port_kernel");
    let (a, o) = (b.node("a"), b.node("o"));
    b.device(PortKernel::module(), "x1", &[], &[BindPort::Net("scale".into()), BindPort::Node(a), BindPort::Node(o)]);
    let error = b.build().err().expect("a kernel that reads a port").to_string();
    for part in ["x1", "function `kernel`", "condition 4"] {
        assert!(error.contains(part), "`{error}` does not name {part}");
    }
}

/// The exact response of a first-order low-pass of time constant `tau`, at rest at 0, to the 1 V
/// square wave of `ClockSource` (low, then high from a quarter to three quarters of each period).
struct SquareWaveResponse {
    period: f64,
    tau: f64,
}

impl SquareWaveResponse {
    /// The response at `t`: each edge starts an exponential toward the new level.
    fn at(&self, t: f64) -> f64 {
        let (mut value, mut since, mut level) = (0.0, 0.0, 0.0);
        let mut edge = 0.25 * self.period;
        while edge < t {
            value = level + (value - level) * (-(edge - since) / self.tau).exp();
            (since, level) = (edge, 1.0 - level);
            edge += 0.5 * self.period;
        }
        level + (value - level) * (-(t - since) / self.tau).exp()
    }
}
