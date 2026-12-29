//! `∂F/∂param` of an instance (ABI Annex D): the declared partial of a `FLOW` term against a
//! discrete pin, scaled by the derivative of the pin's bytes with respect to
//! the param, as the tangent of an equilibrium adds it to each equation. Values are computed here
//! by hand.

use piperine_device_fixtures::analog::{FixtureModules};
use piperine_device_fixtures::assembly::Circuits;
use piperine_device_fixtures::assembly::{AssemblySolves};
use piperine_device_fixtures::examples::ShapeParts;
use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{ContinuousPinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, Write};
use piperine_analog_solver::device::AnalogBinding::Discrete;
use piperine_analog_solver::device::{AnalogPlan, Assembly, LeafTangent, PointTangent, ReadTangents};

use std::sync::OnceLock;

#[test]
fn a_flow_term_has_its_declared_derivative_against_a_param() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(2, &[]);
    let r = 2.0e3;
    let res = Circuits::instance("r1", m.resistor, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![res], &mut net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(r));
    let x = [0.7, 0.2];

    // F_p = (V_p - V_n)/r, so dF_p/dr = -(V_p - V_n)/r^2 and the opposite at n.
    let want = -(x[0] - x[1]) / (r * r);
    let moved = ParamCircuits::moved(&mut assembly, &x, 1.0);
    AssemblySolves::close(moved[0], want, 1e-14, "at p");
    AssemblySolves::close(moved[1], -want, 1e-14, "at n");

    // The pin's bytes depend on the param with derivative 3: the chain scales what the term adds.
    AssemblySolves::close(ParamCircuits::moved(&mut assembly, &x, 3.0)[0], 3.0 * want, 1e-14, "chained, at p");
}

#[test]
fn a_ddt_term_has_no_equilibrium_derivative() {
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(2, &[]);
    let cap = Circuits::instance("c1", m.capacitor, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![cap], &mut net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(1e-6));
    assert_eq!(ParamCircuits::moved(&mut assembly, &[0.4, 0.1], 1.0), [0.0, 0.0]);
}

#[test]
fn a_delay_term_has_the_derivative_of_its_present_value_at_an_equilibrium() {
    // At an equilibrium a delayed value is the present one: F = g*v + g*v, so dF/dg = 2*v, one half from the `DELAY` term.
    static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
    let (mut net, n) = Circuits::netlist(1, &[]);
    let module = ShapeParts::module_of::<DelayedConductance>(&MODULE, "DelayedConductance");
    let device = Circuits::instance("x1", module, vec![Circuits::at(&n[0])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![device], &mut net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(1.0e-3));
    AssemblySolves::close(ParamCircuits::moved(&mut assembly, &[0.7], 1.0)[0], 1.4, 1e-14, "both terms");
}

/// A conductance `g` and the same one read 1 us late.
/// pins: g=0 (PARAM F64); p=1 (PORT continuous)
/// terms: T0 FLOW{p, GROUND} "now", T1 DELAY{p, GROUND} "late", both g*v(p)
/// fn 0: reads [p, g] writes [T0, T1, T1.TIME] partials (0<-0) (0<-1) (1<-0) (1<-1)
struct DelayedConductance;

impl DelayedConductance {
    /// The shape of `DelayedConductance`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let g = ShapeParts::real_parameter(&mut builder, "g", None);
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let now = builder.term(ShapeParts::term_between("now", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground));
        let late = builder.term(ShapeParts::term_between("late", TermOperator::Delay, TermEnd::Pin(p), TermEnd::Ground));
        let mut code = FunctionSpecification::new("i");
        let (read_p, read_g) = (code.read::<f64>(Read::continuous_pin_value(p)), code.read::<f64>(Read::discrete_pin_value(g)));
        let writes = [code.write::<f64>(Write::term_value(now)), code.write::<f64>(Write::term_value(late))];
        code.write::<f64>(Write::term_delay(late));
        for write in writes {
            code.partial(write, read_p);
            code.partial(write, read_g);
        }
        builder.function(code);
        builder.freeze().expect("the delayed conductance freezes")
    }
}

impl DeviceImplementation for DelayedConductance {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, DelayedConductance::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((DelayedConductance, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (v, g) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &(g * v))?;
        frame.write(WritePosition::at(1), &(g * v))?;
        frame.write(WritePosition::at(2), &1.0e-6_f64)?;
        frame.partials(&[g, v, g, v])
    }
}

/// The circuits the param tests build.
pub struct ParamCircuits;

impl ParamCircuits {
    /// By how much the residual of each equation of `assembly` moves at the equilibrium `solution` when the real of slot 0 moves by
    /// `slot`: what the tangent adds to its right side, with the sign of the residual.
    fn moved<const N: usize>(assembly: &mut Assembly, solution: &[f64; N], slot: f64) -> [f64; N] {
        let slots = [vec![LeafTangent { byte: 0, value: slot }]];
        let at = PointTangent { solution, ambient: AssemblySolves::at_rest(), time: 0.0, reads: ReadTangents { slots: &slots, scale: 1.0 } };
        let mut side = [0.0; N];
        assembly.equilibrium_tangent(&at, &mut side).expect("the tangent");
        side.map(|value| 0.0 - value)
    }
}
