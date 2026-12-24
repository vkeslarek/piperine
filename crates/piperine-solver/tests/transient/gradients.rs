//! The sensitivities of a transient on hand-written devices: an RC against its closed form, a source dropped at a crossing, the
//! steps after a jump, a step taken again, what is missing in one block, a delay and a convolution against their closed forms, the solves they take, and the memory of a long run.
//!
//! Every run here takes steps of one length but where an event ends one: the smallest and the largest step are the same, so an error
//! against a closed form is that of the integration at that length.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_device_fixtures::analog::FixtureModules;
use piperine_device_fixtures::circuit::{Inductor, RampSource, SineSource};
use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_device_fixtures::digital::Setter;
use piperine_device_fixtures::mixed_design::Delay;
use piperine_device_fixtures::solver_devices::jump_retake::Gate;
use piperine_device_fixtures::solver_devices::parity_baseline::{DigitalSource, ThresholdComparator};
use piperine_device_fixtures::solver_devices::protocol_crossings::ToleranceComparator;
use piperine_solver::device_authoring::InitialValue;
use piperine_solver::prelude::{
    AnalogReference, BindPort, CircuitBuilder, GradientParam, GradientRequest, Keep, MissingGradient, ParamTangent, ParamValue, RoundedPlace, RoundedRead, Solver, StepObserver, StepView, TangentCounts,
    TransientAnalysisOptions,
};

/// The supply of every RC, in volts.
const SUPPLY: f64 = 1.0;
/// The level the dropped source is dropped at, in volts.
const LEVEL: f64 = 0.6;
/// The resistance, in ohms.
const RESISTANCE: f64 = 1.0e3;
/// The capacitance, in farads.
const CAPACITANCE: f64 = 1.0e-6;
/// The time constant, in seconds.
const TAU: f64 = RESISTANCE * CAPACITANCE;
/// The length of a run: two time constants.
const STOP: f64 = 2.0e-3;

/// One accepted point as the observer saw it.
#[derive(Clone, Debug, PartialEq)]
struct Point {
    /// Its time.
    time: f64,
    /// Its unknowns.
    unknowns: Vec<f64>,
    /// By param and unknown: the derivative, or why there is none. Empty in a run asked for none.
    gradients: Vec<Vec<Result<f64, MissingGradient>>>,
}

/// Keeps every accepted point, with the derivatives of `params` params.
struct Keeper {
    /// How many params were asked.
    params: usize,
    /// The points so far.
    points: Rc<RefCell<Vec<Point>>>,
}

impl StepObserver for Keeper {
    fn step(&mut self, step: &StepView<'_>) {
        let unknowns: Vec<f64> = (0..).map_while(|index| step.unknown(index)).collect();
        let of_param = |param: usize| {
            let view = step.gradients().expect("a run that carries derivatives shows them at every point");
            let read = |index: usize| view.unknown(param, index).expect("each unknown has a derivative or a reason").map_err(Clone::clone);
            (0..unknowns.len()).map(read).collect()
        };
        let gradients = (0..self.params).map(of_param).collect();
        self.points.borrow_mut().push(Point { time: step.time(), unknowns, gradients });
    }
}

/// A finished run.
struct Run {
    /// Its points, the start included.
    points: Vec<Point>,
    /// The linear solves of its derivatives.
    counts: TangentCounts,
    /// What it carried at its end, printed.
    state: String,
    /// The accepted steps.
    steps: usize,
}

/// A circuit to run, with the nodes that start at 0 V.
struct Bench {
    /// The circuit.
    builder: CircuitBuilder,
    /// The nodes whose start is given.
    from_zero: Vec<AnalogReference>,
    /// The reads a cast rounds.
    rounded: Vec<RoundedRead>,
}

impl Bench {
    /// An empty circuit.
    fn new() -> Bench {
        Bench { builder: CircuitBuilder::new("gradients"), from_zero: Vec::new(), rounded: Vec::new() }
    }

    /// The param `param` of `label`, whose value is `value`: it alone moves.
    fn param(label: &str, param: &str, value: f64) -> GradientParam {
        GradientParam { name: format!("{label}.{param}"), value, moves: vec![ParamTangent { label: label.into(), param: param.into(), leaf: 0, value: 1.0 }] }
    }

    /// The port of the net `name`.
    fn net(name: &str) -> BindPort {
        BindPort::Net(name.to_string())
    }

    /// `r` and `c` in series from `drive` to the ground, named `r<name>` and `c<name>`, the capacitor from 0 V: the node between.
    fn rc(&mut self, name: &str, drive: &AnalogReference) -> AnalogReference {
        let (ground, charged) = (self.builder.ground(), self.builder.node(&format!("x{name}")));
        CircuitBuilding::add_resistor(&mut self.builder, &format!("r{name}"), RESISTANCE, drive, &charged);
        CircuitBuilding::add_capacitor(&mut self.builder, &format!("c{name}"), CAPACITANCE, &charged, &ground);
        self.from_zero.push(charged.clone());
        charged
    }

    /// A node held at `volts` by the source `name`.
    fn held(&mut self, name: &str, volts: f64) -> AnalogReference {
        let (ground, node) = (self.builder.ground(), self.builder.node(&format!("n{name}")));
        CircuitBuilding::add_voltage_source(&mut self.builder, name, volts, &node, &ground);
        node
    }

    /// A node of `scale * code + m1 + m2` volts, by the discrete nets of these names.
    fn gate(&mut self, scale: f64, [code, m1, m2]: [&str; 3]) -> AnalogReference {
        let drive = self.builder.node("drive");
        let ports = [Bench::net(code), Bench::net(m1), Bench::net(m2), Bench::net("never"), BindPort::Node(drive.clone())];
        self.builder.device(Gate::module(), "gate", &[("vref", ParamValue::Real(scale))], &ports);
        drive
    }

    /// Sets the net `out` for good when `above` rises over `below`, located to `ttol` seconds.
    fn latch(&mut self, name: &str, ttol: f64, [above, below]: [&AnalogReference; 2], out: &str) {
        let ports = [BindPort::Node(above.clone()), BindPort::Node(below.clone()), Bench::net(out)];
        self.builder.device(ToleranceComparator::module(), name, &[("ttol", ParamValue::Real(ttol))], &ports);
    }

    /// The RC of `reference/saltation.py`: a source of 1 V that drops to 0 V when the capacitor reaches [`LEVEL`]. `back` names a net
    /// that puts the source back. The node of the capacitor, and that of the source.
    fn dropped_source(&mut self, back: &str) -> (AnalogReference, AnalogReference) {
        self.builder.device(DigitalSource::module(), "one", &[], &[Bench::net("one")]);
        let drive = self.gate(-SUPPLY, ["drop", "one", back]);
        let charged = self.rc("", &drive);
        let level = self.held("level", LEVEL);
        self.latch("cmp", 1.0e-12, [&charged, &level], "drop");
        (charged, drive)
    }

    /// Runs a circuit whose sine touches a level, with a jump of the source behind the crossing at `jump`, and checks what is missing
    /// after it: the values the crossing moves, by the param that moves it, and nothing else.
    fn touch_a_level(jump: Option<f64>) {
        let mut bench = Bench::new();
        let (ground, sine) = (bench.builder.ground(), bench.builder.node("sine"));
        let wave = [("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(1.0e3))];
        bench.builder.device(SineSource::module(), "wave", &wave, &[BindPort::Node(sine.clone()), BindPort::Node(ground)]);
        let level = bench.held("level", 1.0 - 1.0e-5);
        bench.latch("cmp", 1.0e-6, [&sine, &level], "touched");
        let drive = bench.gate(1.0, ["touched", "stepped", "off"]);
        if let Some(at) = jump {
            bench.builder.device(Delay::module(), "timer", &[("at", ParamValue::Real(at))], &[Bench::net("due")]);
            bench.builder.device(Setter::module(), "set", &[], &[Bench::net("due"), Bench::net("stepped")]);
        }
        let touched = bench.rc("1", &drive);
        let supply = bench.held("supply", SUPPLY);
        let apart = bench.rc("2", &supply);
        let run = bench.run(5.0e-4, 1.0e-5, &[Bench::param("level", "dc", 1.0 - 1.0e-5), Bench::param("r2", "r", RESISTANCE)]);
        let last = run.points.len() - 1;
        match run.missing(last, 0, &touched) {
            Err(MissingGradient::Grazing { cross, time }) => {
                assert_eq!(cross, "cmp.rise");
                assert!((time - 2.5e-4).abs() < 1.0e-6, "the time of the event: {time}");
            }
            other => panic!("the capacitor behind the crossing has {other:?}, with a jump at {jump:?}"),
        }
        assert_eq!(run.missing(last, 1, &touched), Ok(0.0), "the resistance of the other circuit does not move the crossing");
        assert_eq!(run.gradient(last, 0, &apart), 0.0, "the level is nothing of the other circuit");
        let u = run.points[last].time / TAU;
        let (given, expected) = (run.gradient(last, 1, &apart), -SUPPLY * u * (-u).exp() / RESISTANCE);
        assert!((given / expected - 1.0).abs() < 1.0e-3, "{given} against {expected}");
        let before = run.points.iter().position(|point| point.time > 2.0e-4).expect("a point before the peak");
        assert_eq!(run.missing(before, 0, &touched), Ok(0.0), "nothing is missing before the event");
    }

    /// Runs to `stop` in steps of `step` seconds, carrying the derivatives by `params`.
    fn run(self, stop: f64, step: f64, params: &[GradientParam]) -> Run {
        let points = Rc::new(RefCell::new(Vec::new()));
        let keeper = Keeper { params: params.len(), points: Rc::clone(&points) };
        let mut options = Bench::steps_of(stop, step);
        if !params.is_empty() {
            options = options.with_gradients(GradientRequest { params: params.to_vec(), observed: Vec::new(), rounded: self.rounded.clone(), described: Vec::new(), immediate: Vec::new() });
        }
        let circuit = self.builder.build().expect("build");
        let mut solver = Solver::new(circuit).with_tran_opts(options).with_step_observer(Box::new(keeper)).build();
        let mut transient = solver.tran().expect("the transient");
        transient.apply_initial_conditions(self.from_zero.into_iter().map(|reference| InitialValue { reference, value: 0.0 }).collect());
        let steps = transient.solve().expect("the run").stats.steps_accepted;
        let (counts, state) = transient.gradients().map(|carried| (carried.counts(), format!("{:?}", carried.state()))).unwrap_or_default();
        let points = points.borrow().clone();
        Run { points, counts, state, steps }
    }

    /// The options of a run whose every step is `step` seconds long, unless an event ends it.
    fn steps_of(stop: f64, step: f64) -> TransientAnalysisOptions {
        TransientAnalysisOptions::new(stop, step).with_min_time_step(step).with_max_time_step(step).with_keep(Keep::Last)
    }
}

impl Run {
    /// The index of the first point after `time`, half a tick aside.
    fn first_after(&self, time: f64) -> usize {
        self.points.iter().position(|point| point.time > time + 5.0e-13).expect("a point after the event")
    }

    /// The index of the first point at which the source on `drive` is dropped. The one before it is the crossing, located in the solution
    /// as computed, which reaches the level some nanoseconds aside of the closed form.
    fn first_dropped(&self, drive: &AnalogReference) -> usize {
        let source = drive.index().expect("a solved node");
        self.points.iter().position(|point| point.unknowns[source] < 0.5 * SUPPLY).expect("a point after the drop")
    }

    /// The derivative of `node` by param `param` at point `point`.
    fn gradient(&self, point: usize, param: usize, node: &AnalogReference) -> f64 {
        self.missing(point, param, node).unwrap_or_else(|reason| panic!("no derivative at {}: {reason:?}", self.points[point].time))
    }

    /// The same, or why there is none.
    fn missing(&self, point: usize, param: usize, node: &AnalogReference) -> Result<f64, MissingGradient> {
        self.points[point].gradients[param][node.index().expect("a solved node")].clone()
    }
}

/// The closed forms of the dropped source, for the derivative by the resistance. The capacitor charges as `1 - exp(-t/tau)` to
/// [`LEVEL`] at `edge = tau ln(1 / (1 - LEVEL))`, which is proportional to the resistance, and then falls as `exp(-(t - edge)/tau)`.
struct Dropped;

impl Dropped {
    /// The instant of the crossing.
    fn edge() -> f64 {
        -TAU * (1.0 - LEVEL / SUPPLY).ln()
    }

    /// `d/dR` of `LEVEL exp(-(t - edge)/tau)`: with `d(edge)/dR = edge/R`, `LEVEL exp(-(t - edge)/tau) t / (R tau)`.
    fn falling(time: f64) -> f64 {
        LEVEL * ((Dropped::edge() - time) / TAU).exp() * time / (RESISTANCE * TAU)
    }

    /// `d/dR` of the charge again from the fixed time `back`: `1 + (a - 1) b` with `a` the fall to `back` and `b = exp(-(t - back)/tau)`,
    /// whose derivative is `(t - back) / (R tau) b`.
    fn charging_again(time: f64, back: f64) -> f64 {
        let reached = LEVEL * ((Dropped::edge() - back) / TAU).exp();
        let left = ((back - time) / TAU).exp();
        Dropped::falling(back) * left + (reached - 1.0) * left * (time - back) / (RESISTANCE * TAU)
    }
}

#[test]
fn an_rc_charge_follows_its_closed_form() {
    // x = V (1 - exp(-u)) and the current out of the source f = -(V/R) exp(-u), with u = t/(R C)
    let mut bench = Bench::new();
    let supply = bench.held("supply", SUPPLY);
    let charged = bench.rc("", &supply);
    let params = [Bench::param("r", "r", RESISTANCE), Bench::param("c", "c", CAPACITANCE), Bench::param("supply", "dc", SUPPLY)];
    let run = bench.run(STOP, STOP / 400.0, &params);
    assert_eq!(run.points.len(), run.steps + 1, "every accepted step and the start are shown");
    let (supply, charged) = (supply.index().expect("solved"), charged.index().expect("solved"));
    let current = (0..3).find(|index| *index != supply && *index != charged).expect("the current of the source");
    // the start of the capacitor is a number of the host's, so nothing moves it; the current there is still the operating point's
    for param in 0..3 {
        assert_eq!(run.points[0].gradients[param][charged], Ok(0.0));
    }
    for point in &run.points[1..] {
        let u = point.time / TAU;
        let left = (-u).exp();
        let scale = SUPPLY / RESISTANCE;
        // by param: of the source, of the capacitor, of the current, and what the last two are relative to
        let expected = [
            [0.0, -SUPPLY * u * left / RESISTANCE, scale / RESISTANCE * left * (1.0 - u)],
            [0.0, -SUPPLY * u * left / CAPACITANCE, -scale / CAPACITANCE * u * left],
            [1.0, 1.0 - left, -left / RESISTANCE],
        ];
        for (param, value) in [RESISTANCE, CAPACITANCE, SUPPLY].into_iter().enumerate() {
            let sizes = [SUPPLY / value, SUPPLY / value, scale / value];
            for ((unknown, expected), size) in [supply, charged, current].into_iter().zip(expected[param]).zip(sizes) {
                let given = point.gradients[param][unknown].clone().expect("a run with no event misses nothing");
                // the discretization of steps of tau/200 is 1.03e-5 of the size at its worst
                assert!((given - expected).abs() <= 1.0e-4 * size, "param {param}, unknown {unknown}, t = {}: {given} against {expected}", point.time);
            }
        }
    }
}

#[test]
fn each_stage_is_factored_once_whatever_the_params() {
    let counts = |params: &[GradientParam]| {
        let mut bench = Bench::new();
        let supply = bench.held("supply", SUPPLY);
        bench.rc("", &supply);
        let run = bench.run(STOP, STOP / 50.0, params);
        (run.counts, run.steps)
    };
    let all = [Bench::param("r", "r", RESISTANCE), Bench::param("c", "c", CAPACITANCE), Bench::param("supply", "dc", SUPPLY)];
    let ((one, steps), (three, again)) = (counts(&all[..1]), counts(&all));
    assert_eq!(steps, again);
    // two stages of each step and the equilibrium the run starts from; no end of a step moves, so each param is one solve over each
    for (counts, params) in [(one, 1), (three, 3)] {
        assert_eq!(counts, TangentCounts { factorizations: 2 * steps + 1, solves: params * (2 * steps + 1), transposed_solves: 0 });
    }
}

#[test]
fn a_run_with_derivatives_takes_the_same_steps_to_the_same_values() {
    let run = |params: &[GradientParam]| {
        let mut bench = Bench::new();
        bench.dropped_source("back");
        bench.run(STOP, STOP / 100.0, params).points.into_iter().map(|point| (point.time.to_bits(), point.unknowns.iter().map(|value| value.to_bits()).collect::<Vec<u64>>())).collect::<Vec<_>>()
    };
    assert_eq!(run(&[Bench::param("r", "r", RESISTANCE)]), run(&[]));
}

#[test]
fn the_memory_of_a_long_run_is_that_of_a_short_one() {
    let entries = |steps: usize| {
        let mut bench = Bench::new();
        let supply = bench.held("supply", SUPPLY);
        bench.rc("", &supply);
        let run = bench.run(STOP * steps as f64 / 1.0e5, STOP / 1.0e5, &[Bench::param("r", "r", RESISTANCE)]);
        assert!(run.steps >= steps, "{} steps of {steps}", run.steps);
        // every number and field but the last of its list is followed by a comma, whatever its digits
        run.state.matches(',').count()
    };
    let short = entries(1_000);
    assert!(short > 0, "the state holds something");
    assert_eq!(entries(100_000), short);
}

#[test]
fn a_source_dropped_at_the_crossing_carries_the_saltation() {
    let error = |parts: f64| {
        let mut bench = Bench::new();
        let (charged, _) = bench.dropped_source("back");
        let run = bench.run(STOP, STOP / parts, &[Bench::param("r", "r", RESISTANCE)]);
        run.gradient(run.points.len() - 1, 0, &charged) / Dropped::falling(STOP) - 1.0
    };
    // the closed form of reference/saltation.py
    assert!((Dropped::falling(STOP) / 4.060058497e-4 - 1.0).abs() < 1.0e-9);
    let errors = [50.0, 100.0, 200.0].map(|parts| error(parts).abs());
    // the integration is of second order: 2.3e-4, 6.3e-5 and 1.8e-5 with these steps
    assert!(errors[0] < 1.0e-3, "{errors:?}");
    assert!(errors[0] >= 3.0 * errors[1] && errors[1] >= 3.0 * errors[2], "the error falls by at least 3 at each halving: {errors:?}");
}

#[test]
fn the_row_at_the_crossing_is_that_of_the_solution_before_it() {
    let mut bench = Bench::new();
    let (charged, drive) = bench.dropped_source("back");
    let run = bench.run(STOP, STOP / 200.0, &[Bench::param("r", "r", RESISTANCE)]);
    let at = run.first_dropped(&drive) - 1;
    assert!((run.points[at].time - Dropped::edge()).abs() < 1.0e-7, "the step ends at the crossing: {}", run.points[at].time);
    // at the fixed time of the crossing the solution before it moves by -(V u / R) exp(-u), with exp(-u) = 1 - LEVEL
    let expected = -SUPPLY * Dropped::edge() / TAU * (1.0 - LEVEL / SUPPLY) / RESISTANCE;
    let given = run.gradient(at, 0, &charged);
    assert!((given / expected - 1.0).abs() < 1.0e-3, "{given} against {expected}");
}

#[test]
fn the_rows_after_a_jump_have_no_first_order_error() {
    let mut bench = Bench::new();
    let (charged, drive) = bench.dropped_source("back");
    let run = bench.run(STOP, STOP / 200.0, &[Bench::param("r", "r", RESISTANCE)]);
    let first = run.first_dropped(&drive);
    for point in first..run.points.len() {
        let (given, expected) = (run.gradient(point, 0, &charged), Dropped::falling(run.points[point].time));
        // 7.9e-5 at the first row; the secant of the step that reads the jump would leave 9.9e-3 (reference/rate.py)
        assert!((given / expected - 1.0).abs() < 1.0e-3, "row {} after the jump: {given} against {expected}", point - first);
    }
}

#[test]
fn a_timer_inside_the_step_after_a_jump_keeps_no_error_of_it() {
    // the source comes back at a time that does not move, 0.6 of a step after the crossing
    let step = STOP / 200.0;
    let back = Dropped::edge() + 0.6 * step;
    let mut bench = Bench::new();
    let (charged, _) = bench.dropped_source("back");
    bench.builder.device(Delay::module(), "timer", &[("at", ParamValue::Real(back))], &[Bench::net("due")]);
    bench.builder.device(Setter::module(), "set", &[], &[Bench::net("due"), Bench::net("back")]);
    let run = bench.run(STOP, step, &[Bench::param("r", "r", RESISTANCE)]);
    let first = run.first_after(back);
    for point in first..run.points.len() {
        let (given, expected) = (run.gradient(point, 0, &charged), Dropped::charging_again(run.points[point].time, back));
        // 4.4e-5 of V/R at the worst row; the secant leaves its first-order error in the run
        assert!((given - expected).abs() < 5.0e-4 / RESISTANCE, "row {} after the timer: {given} against {expected}", point - first);
    }
}

#[test]
fn a_step_taken_again_starts_from_the_derivatives_before_it() {
    // The drop makes the source fall under half a volt, and that crossing puts it back at the same step, which is taken again: no
    // accepted point has the dropped source, so the capacitor charges on as if nothing had happened.
    let mut bench = Bench::new();
    let (charged, drive) = bench.dropped_source("back");
    let half = bench.held("half", 0.5);
    bench.latch("again", 1.0e-12, [&half, &drive], "back");
    let run = bench.run(STOP, STOP / 200.0, &[Bench::param("r", "r", RESISTANCE)]);
    let source = drive.index().expect("solved");
    assert!(run.points.iter().skip(1).all(|point| (point.unknowns[source] - SUPPLY).abs() < 1.0e-9), "the source is never seen dropped");
    for point in run.first_after(Dropped::edge())..run.points.len() {
        let u = run.points[point].time / TAU;
        let (given, expected) = (run.gradient(point, 0, &charged), -SUPPLY * u * (-u).exp() / RESISTANCE);
        assert!((given - expected).abs() < 1.0e-3 / RESISTANCE, "t = {}: {given} against {expected}", run.points[point].time);
    }
}

#[test]
fn a_crossing_that_grazes_has_no_derivative_by_what_moves_it() {
    // A sine of 1 V and 1 kHz touches a level 10 uV under its peak at 250 us. Its curvature there is (2 pi 1e3)^2 = 3.9e7 V/s2, so the
    // crossing lies sqrt(2 * 1e-5 / 3.9e7) = 0.7 us from the peak: within its ttol of 1 us. The
    // same where the step that finds it is the first after a jump, whose curvature is told from the step alone.
    for jump in [None, Some(2.4e-4)] {
        Bench::touch_a_level(jump);
    }
}

/// A capacitor charged from 0 V by a source that drops to 0 V at `drop`, behind one resistor or two, and a crossing of a level it does not reach.
struct DroppedCharge {
    /// The circuits in series, each a resistor and a capacitor.
    sections: usize,
    /// The time of the drop, seconds: a whole number of steps.
    drop: f64,
}

impl DroppedCharge {
    /// The length of every step, seconds.
    const STEP: f64 = 1.0e-5;

    /// The value of the last capacitor at the drop, as the run computes it.
    fn at_the_drop(&self) -> f64 {
        let (run, watched, _) = self.run(10.0);
        let point = &run.points[run.first_after(self.drop) - 1];
        assert!((point.time - self.drop).abs() < 1.0e-12, "the drop is a point of the run, not {}", point.time);
        point.unknowns[watched.index().expect("a solved node")]
    }

    /// The derivative by the level `level` of what its crossing switches, two steps after the drop.
    fn by_the_level(&self, level: f64) -> Result<f64, MissingGradient> {
        let (run, _, behind) = self.run(level);
        let (before, after) = (run.first_after(self.drop) - 1, run.first_after(self.drop + 1.5 * Self::STEP));
        assert_eq!(run.missing(before, 0, &behind), Ok(0.0), "nothing is missing before the drop");
        run.missing(after, 0, &behind)
    }

    /// The run with the crossing at `level`, the node of the last capacitor and the one behind the crossing.
    fn run(&self, level: f64) -> (Run, AnalogReference, AnalogReference) {
        let mut bench = Bench::new();
        bench.builder.device(DigitalSource::module(), "one", &[], &[Bench::net("one")]);
        bench.builder.device(Delay::module(), "timer", &[("at", ParamValue::Real(self.drop))], &[Bench::net("due")]);
        bench.builder.device(Setter::module(), "set", &[], &[Bench::net("due"), Bench::net("dropped")]);
        let source = bench.gate(-SUPPLY, ["dropped", "one", "off"]);
        let watched = (0..self.sections).fold(source, |drive, section| bench.rc(&section.to_string(), &drive));
        let threshold = bench.held("level", level);
        bench.latch("cmp", 1.0e-12, [&watched, &threshold], "reached");
        let switched = bench.builder.node("switched");
        let ports = [Bench::net("reached"), Bench::net("off"), Bench::net("off"), Bench::net("never"), BindPort::Node(switched.clone())];
        bench.builder.device(Gate::module(), "behind", &[("vref", ParamValue::Real(1.0))], &ports);
        let behind = bench.rc("behind", &switched);
        (bench.run(self.drop + 5.0 * Self::STEP, Self::STEP, &[Bench::param("level", "dc", level)]), watched, behind)
    }
}

#[test]
fn a_capacitor_that_turns_just_under_a_level_at_a_jump_has_no_derivative_by_the_level() {
    // The charge rises to the drop and falls from there: the corner is the near miss, and no slope beside it is 0.
    let charge = DroppedCharge { sections: 1, drop: 1.0e-3 };
    let top = charge.at_the_drop();
    let reason = charge.by_the_level(top * (1.0 + 5.0e-7));
    assert!(matches!(&reason, Err(MissingGradient::EventAppears { event }) if event == "cmp.rise"), "{reason:?}");
    assert_eq!(charge.by_the_level(top + 1.0e-3), Ok(0.0), "a corner 1 mV under the level is no near miss");
}

#[test]
fn a_capacitor_that_touches_a_level_just_after_a_jump_has_no_derivative_by_the_level() {
    // Behind two equal sections the slope of the second capacitor is `x1 - x2 = 0.4472 exp(-0.382 u)` per time constant: 5 mV at u = 11.8. After
    // the drop `x1` falls by 1 V per time constant, so the slope is 0 after 5 us, inside the first step, and 12.5 uV higher.
    let charge = DroppedCharge { sections: 2, drop: 1.18e-2 };
    let top = charge.at_the_drop() + 1.25e-5;
    let reason = charge.by_the_level(top + 5.0e-6);
    let is_told = matches!(&reason, Err(MissingGradient::EventAppears { event } | MissingGradient::EventUndecided { event }) if event == "cmp.rise");
    assert!(is_told, "the first-order stages of the step leave out 50 uV, so it cannot tell 5 uV: {reason:?}");
    assert_eq!(charge.by_the_level(top + 1.0e-2), Ok(0.0), "a peak 10 mV under the level is no near miss");
}

/// A sine of 1 V and 1 kHz against a level, whose comparator switches the source of an RC on above the level and off below it: at every
/// crossing the reaction changes what the circuit reads, and the sine goes on.
struct SwitchedBySine;

impl SwitchedBySine {
    /// The level, in volts.
    const LEVEL: f64 = 0.3;
    /// The periods of a run, of 1 ms each.
    const PERIODS: u32 = 6;

    /// The derivative of the capacitor by the level at `time`. An edge at `t` that adds the step `s` adds `s (1 - exp(-(time - t)/tau))`, whose
    /// derivative is `-s exp(-(time - t)/tau) / tau * dt/dlevel`, and the edges move by `1 / (w sqrt(1 - level^2))` one way and the other.
    fn by_the_level(time: f64) -> f64 {
        let rate = 2.0e3 * std::f64::consts::PI;
        let (delay, moves) = (Self::LEVEL.asin() / rate, 1.0 / (rate * (1.0 - Self::LEVEL * Self::LEVEL).sqrt()));
        let edges = (0..Self::PERIODS).flat_map(|period| [f64::from(period) * 1.0e-3 + delay, f64::from(period) * 1.0e-3 + 5.0e-4 - delay]);
        // the step and the motion of an edge both change sign with it, so every edge adds the same way
        edges.filter(|edge| *edge < time).map(|edge| -SUPPLY * (-(time - edge) / TAU).exp() / TAU * moves).sum()
    }
}

#[test]
fn a_comparator_on_a_wave_that_goes_on_keeps_its_derivatives_at_every_crossing() {
    let mut bench = Bench::new();
    let (ground, sine) = (bench.builder.ground(), bench.builder.node("sine"));
    let wave = [("amp", ParamValue::Real(1.0)), ("freq", ParamValue::Real(1.0e3))];
    bench.builder.device(SineSource::module(), "wave", &wave, &[BindPort::Node(sine.clone()), BindPort::Node(ground)]);
    let ports = [BindPort::Node(sine), Bench::net("above")];
    bench.builder.device(ThresholdComparator::module(), "cmp", &[("threshold", ParamValue::Real(SwitchedBySine::LEVEL))], &ports);
    let drive = bench.gate(SUPPLY, ["above", "off", "idle"]);
    let charged = bench.rc("", &drive);
    let run = bench.run(f64::from(SwitchedBySine::PERIODS) * 1.0e-3, 1.0e-5, &[Bench::param("cmp", "threshold", SwitchedBySine::LEVEL)]);
    let largest = SwitchedBySine::by_the_level(4.8e-4).abs();
    for point in 0..run.points.len() {
        let time = run.points[point].time;
        let (given, expected) = (run.gradient(point, 0, &charged), SwitchedBySine::by_the_level(time));
        // the point of a crossing holds the solution before it
        let at_an_edge = (SwitchedBySine::by_the_level(time + 1.0e-8) - SwitchedBySine::by_the_level(time - 1.0e-8)).abs() > 1.0e-2 * largest;
        assert!(at_an_edge || (given - expected).abs() < 5.0e-3 * largest, "t = {time}: {given} against {expected}");
    }
}

#[test]
fn a_time_a_cast_rounds_takes_the_derivative_of_the_event_it_feeds_and_of_nothing_before() {
    // What the resistance of the dropped source says of the time is lost, so the slope at which its capacitor reaches the level is not known.
    let mut bench = Bench::new();
    let (charged, _) = bench.dropped_source("back");
    let supply = bench.held("supply", SUPPLY);
    let apart = bench.rc("2", &supply);
    bench.rounded.push(RoundedRead { label: "r".into(), place: RoundedPlace::Time, read: "the time".into(), written: "the flow".into() });
    let run = bench.run(STOP, 1.0e-5, &[Bench::param("r", "r", RESISTANCE), Bench::param("r2", "r", RESISTANCE)]);
    let last = run.points.len() - 1;
    let u = run.points[20].time / TAU;
    let (given, expected) = (run.gradient(20, 0, &charged), -SUPPLY * u * (-u).exp() / RESISTANCE);
    assert!((given / expected - 1.0).abs() < 1.0e-2, "no instant has moved yet: {given} against {expected}");
    assert!(matches!(run.missing(last, 0, &charged), Err(MissingGradient::Rounded { read, .. }) if read == "the time"));
    assert_eq!((run.missing(last, 1, &charged), run.missing(last, 0, &apart)), (Ok(0.0), Ok(0.0)), "neither circuit moves the other");
    let u = run.points[last].time / TAU;
    let (given, expected) = (run.gradient(last, 1, &apart), -SUPPLY * u * (-u).exp() / RESISTANCE);
    assert!((given / expected - 1.0).abs() < 1.0e-3, "{given} against {expected}");
}

/// A coil with a resistor to the ground, switched to 1 V, then to -1 V until its current is back at 0 and goes on below: a detector of the
/// zero of the current whose expression, the current turned round, starts at exactly 0 and falls from there.
struct ZeroCurrent;

impl ZeroCurrent {
    /// The inductance, in henries: a time constant of 100 us.
    const INDUCTANCE: f64 = 0.1;
    /// The times the coil is switched on and back at, in seconds.
    const SWITCHED: [f64; 2] = [1.0e-4, 2.0e-4];

    /// The run, with the derivatives by the inductance and by the level of the detector, and the node behind the detector.
    fn run() -> (Run, AnalogReference) {
        let mut bench = Bench::new();
        for (name, at) in ["on", "back"].into_iter().zip(Self::SWITCHED) {
            let due = format!("due_{name}");
            bench.builder.device(Delay::module(), &format!("timer_{name}"), &[("at", ParamValue::Real(at))], &[Bench::net(&due)]);
            bench.builder.device(Setter::module(), &format!("set_{name}"), &[], &[Bench::net(&due), Bench::net(name)]);
        }
        let drive = bench.gate(-2.0, ["back", "on", "off"]);
        let (ground, sense) = (bench.builder.ground(), bench.builder.node("sense"));
        let ends = [BindPort::Node(drive), BindPort::Node(sense.clone())];
        bench.builder.device(Inductor::module(), "coil", &[("l", ParamValue::Real(Self::INDUCTANCE))], &ends);
        CircuitBuilding::add_resistor(&mut bench.builder, "shunt", RESISTANCE, &sense, &ground);
        let level = bench.held("level", 0.0);
        bench.latch("cmp", 1.0e-12, [&level, &sense], "empty");
        let switched = bench.builder.node("switched");
        let ports = [Bench::net("empty"), Bench::net("off"), Bench::net("off"), Bench::net("never"), BindPort::Node(switched.clone())];
        bench.builder.device(Gate::module(), "behind", &[("vref", ParamValue::Real(SUPPLY))], &ports);
        let behind = bench.rc("behind", &switched);
        (bench.run(5.0e-4, 1.0e-6, &[Bench::param("coil", "l", Self::INDUCTANCE), Bench::param("level", "dc", 0.0)]), behind)
    }

    /// The derivative by the inductance of the capacitor behind the detector at `time`. The current reaches `x = 1 - exp(-T/c)` of its final
    /// value, `c = l / r`, and is back at 0 a time `c ln(1 + x)` after the second switch, which charges the capacitor from there.
    fn by_the_inductance(time: f64) -> f64 {
        let [on, back] = Self::SWITCHED;
        let constant = Self::INDUCTANCE / RESISTANCE;
        let left = (-(back - on) / constant).exp();
        let reached = 1.0 - left;
        let empty = back + constant * (1.0 + reached).ln();
        let moves = ((1.0 + reached).ln() - left * (back - on) / constant / (1.0 + reached)) / RESISTANCE;
        -SUPPLY * (-(time - empty) / TAU).exp() / TAU * moves
    }
}

#[test]
fn a_detector_that_starts_at_its_level_has_no_derivative_by_the_level_alone() {
    let (run, behind) = ZeroCurrent::run();
    let last = run.points.len() - 1;
    let (given, expected) = (run.gradient(last, 0, &behind), ZeroCurrent::by_the_inductance(run.points[last].time));
    assert!((given / expected - 1.0).abs() < 5.0e-3, "{given} against {expected}");
    let by_level = run.missing(last, 1, &behind);
    assert!(matches!(&by_level, Err(MissingGradient::EventAppears { event }) if event == "cmp.rise"), "a lower level is passed at the start: {by_level:?}");
}

#[test]
fn a_ramp_its_own_crossing_throws_back_keeps_its_derivative() {
    // A ramp of 1 V/ms crosses half a volt, and the reaction takes 1 mV off it: it is over the level again 1 us later, inside the first step of
    // 10 us. The crossing moves by 1 ms/V with the level, and the capacitor behind it charges from there as `1 - exp(-(t - t0)/tau)`.
    let mut bench = Bench::new();
    let (edge, ramp, switched) = (bench.builder.node("edge"), bench.builder.node("ramp"), bench.builder.node("switched"));
    for (name, volts, out) in [("back", -1.0e-3, &edge), ("behind", SUPPLY, &switched)] {
        let ports = [Bench::net("reached"), Bench::net("off"), Bench::net("off"), Bench::net("never"), BindPort::Node(out.clone())];
        bench.builder.device(Gate::module(), name, &[("vref", ParamValue::Real(volts))], &ports);
    }
    bench.builder.device(RampSource::module(), "wave", &[], &[BindPort::Node(ramp.clone()), BindPort::Node(edge)]);
    let level = bench.held("level", 0.5);
    bench.latch("cmp", 1.0e-12, [&ramp, &level], "reached");
    let behind = bench.rc("behind", &switched);
    let run = bench.run(1.0e-3, 1.0e-5, &[Bench::param("level", "dc", 0.5)]);
    for time in [5.2e-4, 7.0e-4, 9.9e-4] {
        let point = run.first_after(time);
        let (given, expected) = (run.gradient(point, 0, &behind), -SUPPLY * (-(run.points[point].time - 5.0e-4) / TAU).exp() / TAU * 1.0e-3);
        assert!((given / expected - 1.0).abs() < 1.0e-3, "t = {}: {given} against {expected}", run.points[point].time);
    }
}

#[test]
fn two_crossings_of_one_instant_that_move_apart_have_no_order() {
    // A ramp of 1 V/ms crosses two levels of half a volt at once; either level moves one crossing and not the other.
    let mut bench = Bench::new();
    let (ground, ramp) = (bench.builder.ground(), bench.builder.node("ramp"));
    bench.builder.device(RampSource::module(), "wave", &[], &[BindPort::Node(ramp.clone()), BindPort::Node(ground)]);
    let (first, second) = (bench.held("first", 0.5), bench.held("second", 0.5));
    bench.latch("one", 1.0e-12, [&ramp, &first], "m1");
    bench.latch("two", 1.0e-12, [&ramp, &second], "m2");
    let drive = bench.gate(1.0, ["off", "m1", "m2"]);
    let charged = bench.rc("", &drive);
    let run = bench.run(1.0e-3, 1.0e-5, &[Bench::param("first", "dc", 0.5), Bench::param("second", "dc", 0.5)]);
    for param in 0..2 {
        let reason = run.missing(run.points.len() - 1, param, &charged);
        assert!(matches!(&reason, Err(MissingGradient::EventAppears { event }) if event == "one.rise" || event == "two.rise"), "{reason:?}");
    }
}

#[test]
fn a_delay_reads_the_derivative_of_the_time_it_reads() {
    // One ohm turns the flow of the line into v(o) = -x(t - td), with x = V (1 - exp(-t/tau)) and s = t - td after it:
    // dv/dR = V (s/tau) exp(-s/tau) / R and dv/d(td) = V exp(-s/tau) / tau. Before it, the line reads the start, which nothing moves.
    let (late, step) = (5.0e-4, STOP / 200.0);
    let mut bench = Bench::new();
    let supply = bench.held("supply", SUPPLY);
    let charged = bench.rc("", &supply);
    let (ground, output) = (bench.builder.ground(), bench.builder.node("output"));
    let times = [("td", ParamValue::Real(late)), ("max", ParamValue::Real(2.0 * late))];
    bench.builder.device(FixtureModules::all().delay_line, "line", &times, &[BindPort::Node(charged), BindPort::Node(output.clone())]);
    CircuitBuilding::add_resistor(&mut bench.builder, "load", 1.0, &output, &ground);
    let run = bench.run(STOP, step, &[Bench::param("r", "r", RESISTANCE), Bench::param("line", "td", late)]);
    for point in 0..run.points.len() {
        let since = run.points[point].time - late;
        let (by_resistance, by_delay) = (run.gradient(point, 0, &output), run.gradient(point, 1, &output));
        if since < -0.5 * step {
            assert_eq!((by_resistance, by_delay), (0.0, 0.0), "{since} s before the delay is over");
        } else if since > 0.5 * step {
            let left = (-since / TAU).exp();
            let expected = SUPPLY * since / TAU * left / RESISTANCE;
            // the discretization of steps of tau/100: 4.1e-5 of V/R at its worst
            assert!((by_resistance - expected).abs() < 2.0e-4 / RESISTANCE, "by r, {since} s after: {by_resistance} against {expected}");
            // the line through two samples has the slope of its middle, half a step of tau/100 aside: 5e-3 of V/tau
            assert!((by_delay - SUPPLY * left / TAU).abs() < 6.0e-3 * SUPPLY / TAU, "by td, {since} s after: {by_delay} against {}", SUPPLY * left / TAU);
        }
    }
}

/// The closed form of the charge of the RC through a low-pass of time constant `kernel`: `y = V (1 - f(tau, kernel))` with
/// `f(a, b) = (a exp(-t/a) - b exp(-t/b)) / (a - b)`, the same for both orders of its two arguments.
struct Filtered;

impl Filtered {
    /// `df/da` at the time `time`.
    fn by_first(a: f64, b: f64, time: f64) -> f64 {
        let (of_a, of_b) = ((-time / a).exp(), (-time / b).exp());
        ((1.0 + time / a) * of_a * (a - b) - (a * of_a - b * of_b)) / ((a - b) * (a - b))
    }
}

#[test]
fn a_convolution_carries_the_derivatives_of_its_input_and_of_its_kernel() {
    let kernel = 0.5 * TAU;
    let mut bench = Bench::new();
    // the past of a convolution is the equilibrium, which the source must not have charged: it rises in the run
    let on = STOP / 200.0;
    bench.builder.device(Delay::module(), "timer", &[("at", ParamValue::Real(on))], &[Bench::net("due")]);
    bench.builder.device(Setter::module(), "set", &[], &[Bench::net("due"), Bench::net("on")]);
    let drive = bench.gate(SUPPLY, ["on", "off", "off"]);
    let charged = bench.rc("", &drive);
    let output = bench.builder.node("output");
    let values = [("tau", ParamValue::Real(kernel)), ("order", ParamValue::Real(1.0)), ("reltol", ParamValue::Real(0.0)), ("abstol", ParamValue::Real(0.0))];
    bench.builder.device(FixtureModules::all().exponential_kernel, "filter", &values, &[BindPort::Node(charged), BindPort::Node(output.clone())]);
    let run = bench.run(STOP, STOP / 200.0, &[Bench::param("r", "r", RESISTANCE), Bench::param("filter", "tau", kernel)]);
    for point in run.first_after(on)..run.points.len() {
        let time = run.points[point].time - on;
        // the time constant of the RC is R C
        let expected = [-SUPPLY * CAPACITANCE * Filtered::by_first(TAU, kernel, time), -SUPPLY * Filtered::by_first(kernel, TAU, time)];
        for ((param, expected), size) in expected.into_iter().enumerate().zip([SUPPLY / RESISTANCE, SUPPLY / kernel]) {
            let given = run.gradient(point, param, &output);
            // steps of tau/100 and lines between the samples are of second order, some 1e-4 of the size
            assert!((given - expected).abs() < 1.0e-3 * size, "param {param}, t = {time}: {given} against {expected}");
        }
    }
}
