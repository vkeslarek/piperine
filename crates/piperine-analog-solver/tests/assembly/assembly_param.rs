//! `∂F/∂param` of an instance (abi.md §10 "Host procedures"): the declared partial of a `FLOW` term against a
//! discrete pin, scaled by the derivative of the pin's bytes with respect to
//! the param, as residual-shaped right-side stamps. Values are computed here
//! by hand.

use piperine_device_fixtures::analog::{FixtureModules};
use piperine_device_fixtures::assembly::Circuits;
use piperine_device_fixtures::assembly::{AssemblySolves};
use piperine_abi::shape::index::DiscretePinIndex;
use piperine_analog_solver::device::AnalogBinding::Discrete;
use piperine_analog_solver::device::{AnalogPlan, Assembly};
use piperine_analog_solver::math::linear::Stamp;

#[test]
fn a_flow_term_has_its_declared_derivative_against_a_param() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(2, &[]);
    let r = 2.0e3;
    let res = Circuits::instance("r1", m.resistor, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![res], &net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(r));
    let x = [0.7, 0.2];

    // F_p = (V_p - V_n)/r, so dF_p/dr = -(V_p - V_n)/r^2 and the opposite at n.
    let r_pin = DiscretePinIndex::at(0);
    let stamps = assembly.param_stamps(0, &[(r_pin, 1.0)], &x, AssemblySolves::at_rest()).expect("stamps");
    let want = -(x[0] - x[1]) / (r * r);
    let b = ParamCircuits::right_hand_side(&stamps, 2);
    AssemblySolves::close(b[0], want, 1e-14, "rhs(p)");
    AssemblySolves::close(b[1], -want, 1e-14, "rhs(n)");

    // The pin's bytes depend on the param with derivative 3: the chain scales the stamp.
    let chained = assembly.param_stamps(0, &[(r_pin, 3.0)], &x, AssemblySolves::at_rest()).expect("stamps");
    AssemblySolves::close(ParamCircuits::right_hand_side(&chained, 2)[0], 3.0 * want, 1e-14, "chained rhs(p)");

    // A continuous pin is never a param, and `wrt` names discrete pins only: a row past the resistor's one discrete pin gives no stamp.
    assert!(assembly.param_stamps(0, &[(DiscretePinIndex::at(1), 1.0)], &x, AssemblySolves::at_rest()).expect("stamps").is_empty());
}

#[test]
fn a_ddt_term_has_no_equilibrium_derivative() {
    let m = FixtureModules::all();
    let (net, n) = Circuits::netlist(2, &[]);
    let cap = Circuits::instance("c1", m.capacitor, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![cap], &net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(1e-6));
    assert!(assembly.param_stamps(0, &[(DiscretePinIndex::at(0), 1.0)], &[0.4, 0.1], AssemblySolves::at_rest()).expect("stamps").is_empty());
}

/// The circuits the param tests build.
pub struct ParamCircuits;

impl ParamCircuits {
    /// The right-side stamps as a dense vector.
    fn right_hand_side(stamps: &[Stamp<piperine_analog_solver::netlist::AnalogReference, f64>], size: usize) -> Vec<f64> {
        let mut b = vec![0.0; size];
        for s in stamps {
            match s {
                Stamp::RightHandSide(r, v) => b[r.index().expect("a row")] += v,
                Stamp::Matrix(..) => panic!("a parameter derivative stamps only the right side"),
            }
        }
        b
    }
}
