//! Where Newton starts at a point of a DC sweep (Part V §16.1 rule 5): from the solution of the point before, and as at a
//! first point when it does not converge from there.

use std::sync::atomic::{AtomicUsize, Ordering};

use ndarray::{ArrayView1, ArrayViewMut1};
use piperine_analog_solver::convergence::{ConvergencePlan, DampContext, NewtonStrategy, NoDamping};
use piperine_analog_solver::math::circular_array::CircularArrayBuffer2;
use piperine_analog_solver::netlist::AnalogNetlist;
use piperine_analog_solver::tolerances::{Policy, Tolerances};
use piperine_device_fixtures::analog::FixtureModules;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::limiting_report::LimitedDiode;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{AnalogReference, AnalysisContext, CircuitBuilder, CircuitInstance};

/// A Newton strategy whose first solve gives up after one iteration; every later one is [`NoDamping`]'s.
struct GivesUpOnce(AtomicUsize);

impl NewtonStrategy for GivesUpOnce {
    fn damp_update(&self, previous: ArrayView1<f64>, update: ArrayViewMut1<f64>, context: &DampContext) {
        NoDamping.damp_update(previous, update, context);
    }

    fn is_converged(&self, state: &CircularArrayBuffer2<f64>, guess: &ArrayView1<f64>, residual: &[f64], scale: &[f64], netlist: &AnalogNetlist, tolerances: &Tolerances) -> bool {
        NoDamping.is_converged(state, guess, residual, scale, netlist, tolerances)
    }

    fn max_iter(&self, policy: &Policy) -> usize {
        if self.0.fetch_add(1, Ordering::SeqCst) == 0 { 1 } else { NoDamping.max_iter(policy) }
    }
}

/// A circuit whose source `v1` is swept, and its node `mid`.
struct SweptCircuit {
    /// The circuit.
    circuit: CircuitInstance,
    /// The node read at each point.
    mid: AnalogReference,
}

impl SweptCircuit {
    /// `v1` through 2 ohms into `i = v^3 - v`: `v1 = 2 v^3 - v`, three equilibria for `|v1| < 0.2722` and one beyond.
    fn bistable() -> SweptCircuit {
        SweptCircuit::with(2.0, |builder, mid, ground| {
            let ends = [BindPort::Node(mid.clone()), BindPort::Node(ground.clone())];
            builder.device(FixtureModules::all().cubic, "cube", &[("k", ParamValue::Real(1.0))], &ends);
            CircuitBuilding::add_resistor(builder, "negative", -1.0, mid, ground);
        })
    }

    /// `v1` through a kilohm into a diode.
    fn diode() -> SweptCircuit {
        SweptCircuit::with(1.0e3, |builder, mid, ground| CircuitBuilding::add_diode(builder, "d1", 1.0e-14, mid, ground))
    }

    /// `v1` through a kilohm into a diode whose junction voltage is limited, from its critical voltage when nothing is held.
    fn limited_diode() -> SweptCircuit {
        SweptCircuit::with(1.0e3, |builder, mid, ground| {
            let ends = [BindPort::Node(mid.clone()), BindPort::Node(ground.clone())];
            builder.device(LimitedDiode::module(), "d1", &[("is_sat", ParamValue::Real(1.0e-14))], &ends);
        })
    }

    /// `v1` through `series` ohms into what `load` places between `mid` and the ground.
    fn with(series: f64, load: impl FnOnce(&mut CircuitBuilder, &AnalogReference, &AnalogReference)) -> SweptCircuit {
        let mut builder = CircuitBuilder::new("swept");
        let (ground, top, mid) = (builder.ground(), builder.node("top"), builder.node("mid"));
        CircuitBuilding::add_voltage_source(&mut builder, "v1", 0.0, &top, &ground);
        CircuitBuilding::add_resistor(&mut builder, "r1", series, &top, &mid);
        load(&mut builder, &mid, &ground);
        SweptCircuit { circuit: builder.build().expect("build"), mid }
    }

    /// The voltage of `mid` and the Newton iterations of the point `value`, which follows another when `after` says so.
    fn point(&mut self, value: f64, after: bool, plan: ConvergencePlan) -> (f64, usize) {
        self.circuit.set("v1", "dc", ParamValue::Real(value)).expect("set");
        let solver = self.circuit.dc(AnalysisContext::default()).expect("dc").with_plan(plan);
        let result = solver.as_a_sweep_point().followed_by_another_point(true).after_another_point(after).solve().expect("solve");
        let voltage = result.get_node(&CircuitBuilding::node_id(&self.mid)).expect("mid");
        (voltage, result.stats.newton_iterations as usize)
    }

    /// The voltage and the iterations at each of `values`, one sweep.
    fn sweep(&mut self, values: &[f64]) -> Vec<(f64, usize)> {
        values.iter().enumerate().map(|(index, value)| self.point(*value, index > 0, ConvergencePlan::default())).collect()
    }
}

#[test]
fn a_sweep_follows_the_branch_of_the_point_before() {
    // v1 = 2 v^3 - v: the lower branch ends at v1 = 0.2722, the upper one at -0.2722
    let up: Vec<f64> = (-10..=10).map(|tenth| f64::from(tenth) / 10.0).collect();
    let down: Vec<f64> = up.iter().rev().copied().collect();
    let rising = SweptCircuit::bistable().sweep(&up);
    let falling = SweptCircuit::bistable().sweep(&down);
    for (value, (voltage, _)) in up.iter().zip(&rising).chain(down.iter().zip(&falling)) {
        let residual = 2.0 * voltage.powi(3) - voltage - value;
        assert!(residual.abs() < 1e-6, "{voltage} is an equilibrium at {value}: {residual}");
    }
    for (value, (voltage, _)) in up.iter().zip(&rising) {
        assert_eq!(*voltage > 0.0, *value > 0.2722, "rising, {value}: {voltage}");
    }
    for (value, (voltage, _)) in down.iter().zip(&falling) {
        assert_eq!(*voltage < 0.0, *value < -0.2722, "falling, {value}: {voltage}");
    }
}

#[test]
fn a_point_that_changes_nothing_needs_no_search() {
    let mut circuit = SweptCircuit::diode();
    let (cold, first) = circuit.point(1.0, false, ConvergencePlan::default());
    let (warm, again) = circuit.point(1.0, true, ConvergencePlan::default());
    assert!((warm - cold).abs() < 1e-9, "the same solution: {warm} and {cold}");
    assert!(first > 4, "the diode is searched for from zero: {first}");
    assert!(again <= 2, "Newton starts at the solution: {again}");
}

#[test]
fn a_limit_goes_on_from_the_value_it_held_at_the_point_before() {
    let mut circuit = SweptCircuit::limited_diode();
    // well below the critical voltage, where a limit that starts from its seed vetoes the first iterations
    circuit.point(0.3, false, ConvergencePlan::default());
    let (voltage, again) = circuit.point(0.3, true, ConvergencePlan::default());
    assert!((voltage - 0.3).abs() < 1e-5, "the diode is off: {voltage}");
    assert_eq!(again, 1, "the limit holds what the point before accepted");
}

#[test]
fn a_sweep_takes_fewer_iterations_than_its_points_alone() {
    let values: Vec<f64> = (50..=100).map(|hundredth| f64::from(hundredth) / 100.0).collect();
    let together: usize = SweptCircuit::diode().sweep(&values).iter().map(|(_, iterations)| iterations).sum();
    let alone: usize = values.iter().map(|value| SweptCircuit::diode().point(*value, false, ConvergencePlan::default()).1).sum();
    assert!(2 * together < alone, "{together} iterations against {alone}");
}

#[test]
fn a_point_newton_does_not_reach_from_the_one_before_is_solved_as_a_first_point() {
    let (alone, iterations) = SweptCircuit::diode().point(0.9, false, ConvergencePlan::default());
    let mut circuit = SweptCircuit::diode();
    circuit.point(1.0, false, ConvergencePlan::default());
    let plan = ConvergencePlan::default().with_newton(Box::new(GivesUpOnce(AtomicUsize::new(0))));
    let (voltage, taken) = circuit.point(0.9, true, plan);
    assert_eq!(voltage.to_bits(), alone.to_bits(), "the solution of the point alone");
    assert_eq!(taken, iterations + 1, "the one iteration given up, then those of the point alone");
}

impl SweptCircuit {
    /// The current through 1 ohm into the limited diode, whose junction voltage the first iterations put far from the solution.
    fn driven_hard() -> SweptCircuit {
        SweptCircuit::with(1.0, |builder, mid, ground| {
            let ends = [BindPort::Node(mid.clone()), BindPort::Node(ground.clone())];
            builder.device(LimitedDiode::module(), "d1", &[("is_sat", ParamValue::Real(1.0e-14))], &ends);
        })
    }

    /// Whether `strategy` takes a node that moved from 0 V to `update` volts, with an imbalance of `residual`, as converged.
    fn accepts(strategy: &dyn NewtonStrategy, update: f64, residual: f64) -> bool {
        let mut netlist = AnalogNetlist::new();
        netlist.connect_node(piperine_analog_solver::netlist::NodeIdentifier::Anonymous(0));
        let mut state = CircularArrayBuffer2::new(2, 1);
        state.push(&ndarray::Array1::from(vec![0.0]).view());
        let guess = ndarray::Array1::from(vec![update]);
        strategy.is_converged(&state, &guess.view(), &[residual], &[0.0], &netlist, &Tolerances::default())
    }
}

#[test]
fn damping_changes_the_path_and_not_what_counts_as_converged() {
    // §17.1 rule 5: 30 V through 1 ohm into a limited diode. The damping of Appendix C.2 shortens the steps over 10 V, so the solve takes another
    // number of iterations, and both end within the default tolerances of `v + is (exp(v / vt) - 1) = 30`, solved here by bisection
    let damped = ConvergencePlan::default().with_newton(Box::new(piperine_analog_solver::convergence::NodeDamping));
    let (without, straight) = SweptCircuit::driven_hard().point(30.0, false, ConvergencePlan::default());
    let (with, shortened) = SweptCircuit::driven_hard().point(30.0, false, damped);
    assert_ne!(straight, shortened, "the damping took part");
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for _ in 0..100 {
        let middle = 0.5 * (low + high);
        if middle + 1.0e-14 * ((middle / 0.02585).exp() - 1.0) > 30.0 { high = middle } else { low = middle }
    }
    let tolerances = Tolerances::default();
    let allowed = tolerances.vntol + tolerances.reltol * low;
    for (name, voltage) in [("without", without), ("with", with)] {
        assert!((voltage - low).abs() <= allowed, "{name} damping: {voltage}, not {low}");
    }
    // and the criterion itself, on both sides of the default 1 uV of rules 1 and 2
    for (update, residual, wanted) in [(9.0e-7, 9.0e-7, true), (1.1e-6, 0.0, false), (0.0, 1.1e-6, false)] {
        let strategies: [&dyn NewtonStrategy; 2] = [&NoDamping, &piperine_analog_solver::convergence::NodeDamping];
        assert_eq!(strategies.map(|strategy| SweptCircuit::accepts(strategy, update, residual)), [wanted; 2], "{update} V, {residual}");
    }
}
