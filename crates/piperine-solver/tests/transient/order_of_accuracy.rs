//! Scope: the order of the integration rule on a nonlinear charge (Appendix C.2, "truncation error" and "where a stage starts").
//! A source charges a nonlinear capacitor through a resistor, whose charging time has a closed form, at a step held fixed: the
//! error of a second-order rule falls four times when the step is halved, whatever number of iterations a stage takes.

use piperine_device_fixtures::circuits::{CircuitBuilding, NodeMap};
use piperine_device_fixtures::solver_devices::truncation::CubicCapacitor;
use piperine_solver::device_authoring::{BindPort, InitialValue, ParamValue};
use piperine_solver::prelude::{AnalysisContext, CircuitBuilder, TransientAnalysisOptions};

/// 1 V charging the charge `q = C0·v + C1·v³` from 0 V through `RESISTANCE`.
struct NonlinearCharging;

impl NonlinearCharging {
    const SOURCE: f64 = 1.0;
    const RESISTANCE: f64 = 1.0e3;
    const C0: f64 = 1.0e-10;
    const C1: f64 = 1.0e-9;
    const STOP: f64 = 1.0e-6;

    /// The time at which the capacitor reaches `voltage`: the integral of `R·(dq/dv)/(V − v)` from 0.
    fn time_to_reach(voltage: f64) -> f64 {
        let source = Self::SOURCE;
        let logarithm = -(-voltage / source).ln_1p();
        let cubic = source * source * logarithm - source * voltage - 0.5 * voltage * voltage;
        Self::RESISTANCE * (Self::C0 * logarithm + 3.0 * Self::C1 * cubic)
    }

    /// How far, in seconds, the voltage at the stop is from the exact curve in a run of `steps` equal steps.
    fn error(steps: usize) -> f64 {
        let mut builder = CircuitBuilder::new("charging");
        let ground = builder.ground();
        let top = builder.node("top");
        let out = builder.node("out");
        CircuitBuilding::add_voltage_source(&mut builder, "v1", Self::SOURCE, &top, &ground);
        CircuitBuilding::add_resistor(&mut builder, "r1", Self::RESISTANCE, &top, &out);
        let charge = [("c0", ParamValue::Real(Self::C0)), ("c1", ParamValue::Real(Self::C1))];
        builder.device(CubicCapacitor::module(), "c1", &charge, &[BindPort::Node(out.clone()), BindPort::Node(ground)]);
        let mut nodes = NodeMap::new();
        nodes.insert("out", out.clone());
        let mut circuit = builder.build().expect("build");
        let step = Self::STOP / steps as f64;
        let mut options = TransientAnalysisOptions::new(Self::STOP, step);
        options.max_time_step = step;
        // every step is taken: the order of the method is read at a held step
        let mut context = AnalysisContext::default();
        // a charge floor far over every charge here: the estimate reads nothing and no step is refused or shortened
        context.tolerances.chgtol = 1.0e9;
        let mut transient = circuit.transient(options, context).expect("transient");
        transient.apply_initial_conditions(vec![InitialValue { reference: out, value: 0.0 }]);
        let result = transient.solve().expect("the transient solves");
        assert!(result.len().abs_diff(steps) <= 2, "the step is held: {} points for {steps} steps", result.len());
        let last = result.last().expect("a last step");
        (Self::time_to_reach(last.get_node(&nodes.id("out")).expect("v(out)")) - last.time()).abs()
    }
}

#[test]
fn halving_the_step_divides_the_error_of_a_nonlinear_charge_by_four() {
    let errors = [1000, 2000, 4000].map(NonlinearCharging::error);
    for pair in errors.windows(2) {
        let ratio = pair[0] / pair[1];
        assert!((3.5..=4.5).contains(&ratio), "half the step divides the error by {ratio}: errors {errors:?} s");
    }
}
