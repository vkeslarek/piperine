//! Where Newton starts at a point of a DC sweep (Part V §16.1 rule 5): from the solution of the point before, and as at a
//! first point when it does not converge from there. And where it starts at a point given a start value for a node (§16 step 3).

use ndarray::Array1;
use piperine_analog_solver::math::initial_value::InitialValue;
use piperine_analog_solver::netlist::{AnalogNetlist, NodeIdentifier};
use piperine_analog_solver::tolerances::Tolerances;
use piperine_device_fixtures::analog::FixtureModules;
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::solver_devices::limiting_report::LimitedDiode;
use piperine_solver::device_authoring::{BindPort, ParamValue};
use piperine_solver::prelude::{AnalogReference, AnalysisContext, BranchIdentifier, CircuitBuilder, CircuitInstance};

/// A circuit whose source `v1` is swept, and its node `mid`.
struct SweptCircuit {
    /// The circuit.
    circuit: CircuitInstance,
    /// The node read at each point.
    mid: AnalogReference,
    /// The start value the host gives `mid`, if it gives one.
    nodeset: Option<f64>,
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

    /// `v1` through 1 ohm into a diode beside a conductance of 1e-12 S, which carries most of the reverse current.
    fn diode_with_leak() -> SweptCircuit {
        SweptCircuit::with(1.0, |builder, mid, ground| {
            CircuitBuilding::add_diode(builder, "d1", 1.0e-14, mid, ground);
            CircuitBuilding::add_resistor(builder, "leak", 1.0e12, mid, ground);
        })
    }

    /// The current of `v1` at each of `values`, one sweep.
    fn source_currents(&mut self, values: &[f64]) -> Vec<f64> {
        let source = BranchIdentifier::new("v1", "f");
        let mut current = |index: usize, value: f64| {
            self.circuit.set("v1", "dc", ParamValue::Real(value)).expect("set");
            let solver = self.circuit.dc(AnalysisContext::default()).expect("dc");
            let result = solver.as_a_sweep_point().followed_by_another_point(true).after_another_point(index > 0).solve().expect("solve");
            result.get_branch(source.clone()).expect("the source current")
        };
        values.iter().enumerate().map(|(index, value)| current(index, *value)).collect()
    }

    /// `v1` through a kilohm into a diode whose junction voltage is limited, from its critical voltage when nothing is held.
    fn limited_diode() -> SweptCircuit {
        SweptCircuit::with(1.0e3, |builder, mid, ground| {
            let ends = [BindPort::Node(mid.clone()), BindPort::Node(ground.clone())];
            builder.device(LimitedDiode::module(), "d1", &[("is_sat", ParamValue::Real(1.0e-14))], &ends);
        })
    }

    /// `v1` through 2 ohms into the limited diode beside -1 ohm: with `v1` at -0.2 V, `mid` rests at 0.2 V, where the diode is
    /// off, or at 0.8 V, where it conducts.
    fn diode_with_latch() -> SweptCircuit {
        SweptCircuit::with(2.0, |builder, mid, ground| {
            let ends = [BindPort::Node(mid.clone()), BindPort::Node(ground.clone())];
            builder.device(LimitedDiode::module(), "d1", &[("is_sat", ParamValue::Real(1.0e-14))], &ends);
            CircuitBuilding::add_resistor(builder, "negative", -1.0, mid, ground);
        })
    }

    /// `v1` through `series` ohms into what `load` places between `mid` and the ground.
    fn with(series: f64, load: impl FnOnce(&mut CircuitBuilder, &AnalogReference, &AnalogReference)) -> SweptCircuit {
        let mut builder = CircuitBuilder::new("swept");
        let (ground, top, mid) = (builder.ground(), builder.node("top"), builder.node("mid"));
        CircuitBuilding::add_voltage_source(&mut builder, "v1", 0.0, &top, &ground);
        CircuitBuilding::add_resistor(&mut builder, "r1", series, &top, &mid);
        load(&mut builder, &mid, &ground);
        SweptCircuit { circuit: builder.build().expect("build"), mid, nodeset: None }
    }

    /// The voltage of `mid` and the Newton iterations of the point `value`, which follows another when `after` says so.
    fn point(&mut self, value: f64, after: bool) -> (f64, usize) {
        self.point_within(value, after, AnalysisContext::default().policy.max_iter)
    }

    /// [`point`](Self::point) with every Newton solve bounded by `max_iter` iterations.
    fn point_within(&mut self, value: f64, after: bool, max_iter: usize) -> (f64, usize) {
        self.circuit.set("v1", "dc", ParamValue::Real(value)).expect("set");
        let mut context = AnalysisContext::default();
        context.policy.max_iter = max_iter;
        context.nodeset = self.nodeset.iter().map(|value| InitialValue { reference: self.mid.clone(), value: *value }).collect();
        let solver = self.circuit.dc(context).expect("dc");
        let result = solver.as_a_sweep_point().followed_by_another_point(true).after_another_point(after).solve().expect("solve");
        let voltage = result.get_node(&CircuitBuilding::node_id(&self.mid)).expect("mid");
        (voltage, result.stats.newton_iterations as usize)
    }

    /// The voltage and the iterations at each of `values`, one sweep.
    fn sweep(&mut self, values: &[f64]) -> Vec<(f64, usize)> {
        values.iter().enumerate().map(|(index, value)| self.point(*value, index > 0)).collect()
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
fn a_reverse_current_keeps_its_digits_behind_a_large_voltage() {
    // the saturation current and the conductance, -1 V to -20 V: 1e-12 A to 2e-11 A, where the last digit of 20 V is
    // 3.6e-15 A through the ohm
    let values: Vec<f64> = (1..=20).map(|volts| -f64::from(volts)).collect();
    let currents = SweptCircuit::diode_with_leak().source_currents(&values);
    for (value, current) in values.iter().zip(&currents) {
        let expected = (1.0e-14 - value * 1.0e-12) / (1.0 + 1.0e-12);
        assert!((current - expected).abs() < 1e-18, "{value} V: {current:e} A for {expected:e} A");
    }
}

#[test]
fn a_point_that_changes_nothing_needs_no_search() {
    let mut circuit = SweptCircuit::diode();
    let (cold, first) = circuit.point(1.0, false);
    let (warm, again) = circuit.point(1.0, true);
    assert!((warm - cold).abs() < 1e-9, "the same solution: {warm} and {cold}");
    assert!(first > 4, "the diode is searched for from zero: {first}");
    assert!(again <= 2, "Newton starts at the solution: {again}");
}

#[test]
fn a_limit_goes_on_from_the_value_it_held_at_the_point_before() {
    let mut circuit = SweptCircuit::limited_diode();
    // well below the critical voltage, where a limit that starts from its seed vetoes the first iterations
    circuit.point(0.3, false);
    let (voltage, again) = circuit.point(0.3, true);
    assert!((voltage - 0.3).abs() < 1e-5, "the diode is off: {voltage}");
    assert_eq!(again, 1, "the limit holds what the point before accepted");
}

#[test]
fn a_sweep_takes_fewer_iterations_than_its_points_alone() {
    let values: Vec<f64> = (50..=100).map(|hundredth| f64::from(hundredth) / 100.0).collect();
    let together: usize = SweptCircuit::diode().sweep(&values).iter().map(|(_, iterations)| iterations).sum();
    let alone: usize = values.iter().map(|value| SweptCircuit::diode().point(*value, false).1).sum();
    assert!(2 * together < alone, "{together} iterations against {alone}");
}

#[test]
fn a_point_newton_does_not_reach_from_the_one_before_is_solved_as_a_first_point() {
    let (alone, iterations) = SweptCircuit::diode().point(0.2, false);
    let mut circuit = SweptCircuit::diode();
    circuit.point(100.0, false);
    // from the forward drop of 100 V the junction comes down by about a thermal voltage an iteration, more than `iterations` of them
    let (voltage, taken) = circuit.point_within(0.2, true, iterations);
    assert_eq!(voltage.to_bits(), alone.to_bits(), "the solution of the point alone");
    assert_eq!(taken, 2 * iterations, "the iterations given up, then those of the point alone");
}

#[test]
fn a_given_start_value_chooses_the_solution_of_a_limited_device() {
    let start = |nodeset| {
        let mut circuit = SweptCircuit::diode_with_latch();
        circuit.nodeset = nodeset;
        circuit.point(-0.2, false)
    };
    // the junction starts from its critical voltage, in conduction
    assert!((start(None).0 - 0.8).abs() < 0.05, "{:?}", start(None));
    assert!((start(Some(0.2)).0 - 0.2).abs() < 1e-6, "{:?}", start(Some(0.2)));
    // a start value is let go: it is near a solution, not one
    assert!((start(Some(0.25)).0 - 0.2).abs() < 1e-6, "{:?}", start(Some(0.25)));
    assert!((start(Some(0.8)).0 - start(None).0).abs() < 1e-6, "the same solution as with no value given");
}

/// Whether a node that moved from 0 V to `update` volts, with an imbalance of `residual`, is taken as converged.
struct Criterion;

impl Criterion {
    /// The test of the default tolerances on a circuit of one node.
    fn accepts(update: f64, residual: f64) -> bool {
        let mut netlist = AnalogNetlist::new();
        netlist.connect_node(NodeIdentifier::Anonymous(0));
        let previous = Array1::from(vec![0.0]);
        let guess = Array1::from(vec![update]);
        Tolerances::default().of_unknowns(&netlist).newton_converged(previous.view(), &guess.view(), &[residual], &[0.0], &[0.0])
    }
}

#[test]
fn converged_is_the_update_and_the_residual_within_the_tolerance() {
    // both sides of the default 1 uV of §17.1 rules 1 and 2
    for (update, residual, wanted) in [(9.0e-7, 9.0e-7, true), (1.1e-6, 0.0, false), (0.0, 1.1e-6, false)] {
        assert_eq!(Criterion::accepts(update, residual), wanted, "{update} V, {residual}");
    }
}
