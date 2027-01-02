//! The tangent of each stage of a transient step, of its charges and of what the histories hold, against derivatives written by hand.

use piperine_device_fixtures::analog::FixtureModules;
use piperine_device_fixtures::assembly::{AssemblySolves, Circuits};
use piperine_device_fixtures::circuit::RampSource;
use piperine_device_fixtures::examples::{K_B, Q};
use piperine_device_fixtures::solver_devices::last_accepted::LastAcceptedSampler;
use piperine_device_fixtures::solver_devices::undeclared_slope::{PreviousLevel, UndeclaredSlope};
use piperine_analog_solver::device::AnalogBinding::{Discrete, Ground};
use piperine_analog_solver::device::{SlotMark, 
    AnalogPlan, Assembly, DdtStage, HistoryTangents, JumpPosition, LeafTangent, ObservedValue, PointTangent, ReadTangents, SolvedTangent, StageTangent,
    StepMotion,
};
use piperine_analog_solver::math::integration::{TrBdf2, TrBdf2Phase};

/// Agreement of two exact expressions of one number: rounding alone parts them.
const EXACT: f64 = 1e-9;
/// Agreement of a value with one that holds a central difference: of a relative step of 1e-6 in a param, or of 1e-4 in a lag,
/// whose square is the error.
const DIFFERENCED: f64 = 1e-6;
const US: f64 = 1e-6;

/// The values one direction moves in the RC tests, and how fast.
#[derive(Clone, Copy)]
struct TangentDirection {
    /// Of the resistance.
    resistance: f64,
    /// Of the capacitance.
    capacitance: f64,
    /// Of the time of each point, the first of the run first.
    times: [f64; 5],
}

/// One stage of the walk: its form, and the index of the step it is in.
#[derive(Clone, Copy)]
struct WalkedStage {
    stage: DdtStage,
    step: usize,
}

/// A resistor and a capacitor in parallel, discharged from 1 V, with every formula of the scheme written out: `i = c0*q + c1*q1 + c2*q2`,
/// less the current before it in a trapezoidal stage that has one, and `v/r + i = 0`.
struct DischargeByHand {
    resistance: f64,
    capacitance: f64,
    direction: TangentDirection,
    /// The charges of the last two rows, newest first, and the derivative of each.
    charge: [(f64, f64); 2],
    /// The current of the newest row and its derivative.
    current: (f64, f64),
}

impl DischargeByHand {
    /// The row at the start, whose voltage does not move.
    fn new(resistance: f64, capacitance: f64, direction: TangentDirection) -> Self {
        DischargeByHand { resistance, capacitance, direction, charge: [(capacitance, direction.capacitance), (0.0, 0.0)], current: (0.0, 0.0) }
    }

    /// The voltage of the next stage and its derivative; `subtracts` says whether it takes the current before it off.
    fn stage(&mut self, (c0, c1, c2): (f64, f64, f64), subtracts: bool, (h, h_moves): (f64, f64)) -> (f64, f64) {
        let (r, c) = (self.resistance, self.capacitance);
        let [(q1, dq1), (q2, dq2)] = self.charge;
        let (before, before_moves) = if subtracts { self.current } else { (0.0, 0.0) };
        let conductance = 1.0 / r + c0 * c;
        let v = (before - c1 * q1 - c2 * q2) / conductance;
        let i = c0 * c * v + c1 * q1 + c2 * q2 - before;
        // Each coefficient is a number over h, so it moves by -c * dh / h.
        let coefficients = -(c0 * c * v + c1 * q1 + c2 * q2) * h_moves / h;
        let held = c0 * self.direction.capacitance * v + c1 * dq1 + c2 * dq2 + coefficients - before_moves;
        let dv = (v * self.direction.resistance / (r * r) - held) / conductance;
        let di = held + c0 * c * dv;
        self.charge = [(c * v, self.direction.capacitance * v + c * dv), (q1, dq1)];
        self.current = (i, di);
        (v, dv)
    }
}

/// The circuits and the walks of these tests.
struct TangentCircuits;

impl TangentCircuits {
    /// One real at byte 0 that moves by `value`.
    fn real(value: f64) -> Vec<LeafTangent> {
        vec![LeafTangent { byte: 0, value }]
    }

    /// A resistor (slot 0) and a capacitor (slot 1) between unknown 0 and ground.
    fn discharge(resistance: f64, capacitance: f64) -> Assembly {
        let m = FixtureModules::all();
        let (mut net, n) = Circuits::netlist(1, &[]);
        let r = Circuits::instance("top.r", m.resistor, vec![Circuits::at(&n[0]), Ground], vec![Discrete(0)]);
        let c = Circuits::instance("top.c", m.capacitor, vec![Circuits::at(&n[0]), Ground], vec![Discrete(1)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![r, c], &mut net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(resistance));
        assembly.set_discrete(1, &Circuits::real_bytes(capacitance));
        assembly
    }

    /// A delay line from unknown 0 to the row of unknown 1, `td` in slot 0 and `max` in slot 1.
    fn delay_line(td: f64, max: f64) -> Assembly {
        let m = FixtureModules::all();
        let (mut net, n) = Circuits::netlist(2, &[]);
        let line = Circuits::instance("top.dl", m.delay_line, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![Discrete(0), Discrete(1)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![line], &mut net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(td));
        assembly.set_discrete(1, &Circuits::real_bytes(max));
        assembly
    }

    /// A low-pass kernel of time constant `tau` (slot 0) from unknown 0 to the row of unknown 1, compacted under `reltol`.
    fn low_pass(tau: f64, reltol: f64) -> Assembly {
        let m = FixtureModules::all();
        let (mut net, n) = Circuits::netlist(2, &[]);
        let discrete = vec![Discrete(0), Discrete(1), Discrete(2), Discrete(3)];
        let filter = Circuits::instance("top.k", m.exponential_kernel, vec![Circuits::at(&n[0]), Circuits::at(&n[1])], discrete);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![filter], &mut net).expect("bind"));
        for (slot, value) in [tau, 1.0, reltol, 1e-12].into_iter().enumerate() {
            assembly.set_discrete(slot as u32, &Circuits::real_bytes(value));
        }
        assembly
    }

    /// Accepts the ramp `v(0) = k * t/us` with `k = 1` at 0, 1, 2 and 3 us, and carries the tangent of `k` along.
    fn accept_ramp(assembly: &mut Assembly) -> HistoryTangents {
        Self::accept_scaled(assembly, [0.0, 1.0, 2.0, 3.0])
    }

    /// Accepts `v(0) = k * values` with `k = 1` at 0, 1, 2 and 3 us, and carries the tangent of `k` along.
    fn accept_scaled(assembly: &mut Assembly, values: [f64; 4]) -> HistoryTangents {
        let mut history = HistoryTangents::default();
        for (point, value) in values.into_iter().enumerate() {
            let v = [value, 0.0];
            let mut ambient = AssemblySolves::at_time(point as f64 * US);
            ambient.equilibrium = point == 0;
            let at = PointTangent { solution: &v, ambient, time: 0.0, reads: ReadTangents { slots: &[], scale: 1.0 } };
            // The unknown is proportional to k, so its derivative against k is its value at k = 1.
            if point == 0 {
                history = assembly.start_tangent(&at, &v).expect("start");
            } else {
                assembly.keep_accepted_tangent(&at, &v, &mut history).expect("keep");
            }
            assembly.accept(&v, ambient).expect("accept");
        }
        history
    }

    /// A regular second stage.
    fn second_stage() -> DdtStage {
        DdtStage { phase: TrBdf2Phase::Bdf2, time_step: US, prev_time_step: US, jump: JumpPosition::None }
    }

    /// The right side of the stage at `time` along `slots` and `motion`, the unknowns `x` held.
    fn right_side(assembly: &mut Assembly, history: &HistoryTangents, (x, time): (&[f64], f64), slots: &[Vec<LeafTangent>], motion: StepMotion, scale: f64) -> Vec<f64> {
        let at = StageTangent { stage: Self::second_stage(), solution: x, ambient: AssemblySolves::at_time(time), motion, reads: ReadTangents { slots, scale } };
        let mut side = vec![0.0; x.len()];
        assembly.stage_tangent(&at, history, &mut side).expect("the tangent of the stage");
        side
    }

    /// What the term adds to row 1 at `time` for the unknowns `x`: `A x - b`.
    fn flow(assembly: &mut Assembly, x: &[f64], time: f64) -> f64 {
        let stamps = assembly.assemble_tran(x, AssemblySolves::at_time(time), Self::second_stage()).expect("assemble");
        let (a, b) = AssemblySolves::dense(&stamps, 2);
        a[1][0] * x[0] + a[1][1] * x[1] - b[1]
    }

    /// The four forms a step takes, two stages each: restarted, regular, reading a jump, and after it.
    fn stages(ends: [f64; 5]) -> Vec<WalkedStage> {
        let forms = [(JumpPosition::None, false), (JumpPosition::None, true), (JumpPosition::Reads, false), (JumpPosition::After, true)];
        let of_step = |(step, (jump, follows)): (usize, (JumpPosition, bool))| {
            let time_step = ends[step + 1] - ends[step];
            let prev_time_step = if follows { ends[step] - ends[step - 1] } else { 0.0 };
            [TrBdf2Phase::Trapezoidal, TrBdf2Phase::Bdf2].map(|phase| WalkedStage { stage: DdtStage { phase, time_step, prev_time_step, jump }, step })
        };
        forms.into_iter().enumerate().flat_map(of_step).collect()
    }

    /// Walks the discharge through the four forms along `direction`, and holds each stage and each current to the one by hand.
    fn compare_walk(direction: TangentDirection) {
        let (r, c, ends) = (1.0e3, 1.0e-9, [0.0, 0.3 * US, 0.7 * US, 1.2 * US, 1.5 * US]);
        let slots = [Self::real(direction.resistance), Self::real(direction.capacitance)];
        let reads = ReadTangents { slots: &slots, scale: 1.0 };
        let mut assembly = Self::discharge(r, c);
        let mut hand = DischargeByHand::new(r, c, direction);
        let start = PointTangent { solution: &[1.0], ambient: AssemblySolves::at_time(0.0), time: direction.times[0], reads };
        let mut history = assembly.start_tangent(&start, &[0.0]).expect("start");
        assembly.push_stage(&[1.0], AssemblySolves::at_time(0.0)).expect("push");
        for WalkedStage { stage, step } in Self::stages(ends) {
            let what = format!("step {step}, {stage:?}");
            let trapezoidal = matches!(stage.phase, TrBdf2Phase::Trapezoidal);
            let time = if trapezoidal { ends[step] + TrBdf2::GAMMA * stage.time_step } else { ends[step + 1] };
            let ambient = AssemblySolves::at_time(time);
            let coefficients = match stage.jump {
                JumpPosition::Reads => TrBdf2::jump_coefficients(stage.phase, stage.time_step),
                _ => TrBdf2::stage_coefficients(stage.phase, stage.time_step, stage.prev_time_step),
            };
            let motion = StepMotion { start: direction.times[step], end: direction.times[step + 1] };
            let (v, dv) = hand.stage(coefficients, trapezoidal && stage.prev_time_step > 0.0, (stage.time_step, motion.end - motion.start));

            let (a, b) = AssemblySolves::dense(&assembly.assemble_tran(&[0.5], ambient, stage).expect("assemble"), 1);
            let solved = [b[0] / a[0][0]];
            AssemblySolves::close(solved[0], v, EXACT, &format!("{what}: the voltage"));
            let at = StageTangent { stage, solution: &solved, ambient, motion, reads };
            let mut side = [0.0];
            assembly.stage_tangent(&at, &history, &mut side).expect("the tangent of the stage");
            let moved = [side[0] / a[0][0]];
            AssemblySolves::close(moved[0], dv, EXACT, &format!("{what}: its derivative"));

            assembly.keep_stage_tangent(&at, &SolvedTangent { computed: &moved, kept: &moved }, &mut history).expect("keep");
            assembly.push_stage(&solved, ambient).expect("push");
            let point = PointTangent { solution: &solved, ambient, time: motion.end, reads };
            let observed = assembly.observed_tangent(ObservedValue::Flow { instance: "top.c", term: "q" }, &point, &moved, &history).expect("the current");
            AssemblySolves::close(observed, hand.current.1, EXACT, &format!("{what}: the derivative of the current"));
        }
    }
}

#[test]
fn each_stage_is_differentiated_as_computed() {
    let still = [0.0; 5];
    TangentCircuits::compare_walk(TangentDirection { resistance: 1.0, capacitance: 0.0, times: still });
    TangentCircuits::compare_walk(TangentDirection { resistance: 0.0, capacitance: 1.0e-9, times: still });
    // Every end moves, each by its own rate, with both params.
    TangentCircuits::compare_walk(TangentDirection { resistance: 200.0, capacitance: -3.0e-10, times: [0.0, 0.1 * US, -0.05 * US, 0.2 * US, 0.15 * US] });
}

#[test]
fn a_moving_end_alone_gives_the_time_direction() {
    // No param moves; the end of the first step does, by one second per unit.
    TangentCircuits::compare_walk(TangentDirection { resistance: 0.0, capacitance: 0.0, times: [0.0, 1.0, 1.0, 1.0, 1.0] });

    // A source `v = 1e3 * t`, which declares no partial against the time: its branch equation `v - 1e3 * t = 0` moves by -1e3.
    let (mut net, n) = Circuits::netlist(1, &["v1.f"]);
    let source = Circuits::instance("v1", RampSource::module(), vec![Circuits::at(&n[0]), Ground, Circuits::at(&n[1])], vec![]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![source], &mut net).expect("bind"));
    let history = HistoryTangents::still(&assembly);
    let motion = StepMotion { start: 0.0, end: 1.0 };
    let side = TangentCircuits::right_side(&mut assembly, &history, (&[2e-3, 0.0], 2.0 * US), &[], motion, US);
    assert_eq!(side[0], 0.0, "the current of the source does not read the time");
    AssemblySolves::close(side[1], 1.0e3, DIFFERENCED, "the slope of the source");
}

#[test]
fn a_read_that_cannot_be_differenced_is_named() {
    let (mut net, n) = Circuits::netlist(1, &["v1.f"]);
    let source = Circuits::instance("v1", RampSource::module(), vec![Circuits::at(&n[0]), Ground, Circuits::at(&n[1])], vec![]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![source], &mut net).expect("bind"));
    let history = HistoryTangents::still(&assembly);
    let reads = ReadTangents { slots: &[], scale: 0.0 };
    let motion = StepMotion { start: 0.0, end: 1.0 };
    let at = StageTangent { stage: TangentCircuits::second_stage(), solution: &[0.0, 0.0], ambient: AssemblySolves::at_time(US), motion, reads };
    let refused = assembly.stage_tangent(&at, &history, &mut [0.0, 0.0]).expect_err("no scale").to_string();
    assert!(refused.contains("`v1`") && refused.contains("the time"), "{refused}");
}

#[test]
fn a_difference_over_a_jump_or_a_corner_is_refused_and_a_steep_slope_is_not() {
    let slope = |law: f64| {
        let (mut net, n) = Circuits::netlist(1, &[]);
        let conductance = Circuits::instance("top.g", UndeclaredSlope::module(), vec![Circuits::at(&n[0])], vec![Discrete(0)]);
        let mut assembly = Assembly::new(AnalogPlan::bind(vec![conductance], &mut net).expect("bind"));
        assembly.set_discrete(0, &Circuits::real_bytes(law));
        let at = PointTangent { solution: &[0.5], ambient: AssemblySolves::at_rest(), time: 0.0, reads: ReadTangents { slots: &[], scale: 1.0 } };
        let still = HistoryTangents::still(&assembly);
        assembly.observed_tangent(ObservedValue::Flow { instance: "top.g", term: "i" }, &at, &[1.0], &still)
    };
    for (law, what) in [(UndeclaredSlope::STAIRS, "a jump"), (UndeclaredSlope::CORNER, "a corner")] {
        let refused = slope(law).expect_err(what).to_string();
        assert!(refused.contains("P0010") && refused.contains("`top.g`") && refused.contains("no derivative"), "{what}: {refused}");
    }
    // d exp(1e5 (v - 0.5)) / dv = 1e5 at 0.5
    AssemblySolves::close(slope(UndeclaredSlope::STEEP).expect("a smooth law"), 1e5, DIFFERENCED, "however steep");
}

#[test]
fn a_previous_value_is_refused_once_its_slot_has_moved() {
    let (mut net, n) = Circuits::netlist(1, &[]);
    let reader = Circuits::instance("top.l", PreviousLevel::module(), vec![Circuits::at(&n[0])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![reader], &mut net).expect("bind"));
    assembly.set_discrete(0, &Circuits::real_bytes(2.0));
    let mut tangent = |slot: Vec<LeafTangent>| {
        let slots = [slot];
        let mut side = [0.0];
        let at = PointTangent { solution: &[0.0], ambient: AssemblySolves::at_rest(), time: 0.0, reads: ReadTangents { slots: &slots, scale: 1.0 } };
        assembly.equilibrium_tangent(&at, &mut side).map(|_| side[0])
    };
    assert_eq!(tangent(vec![]).expect("a slot that never moved"), 0.0);
    // it stands still now, and what it held before may have moved
    let refused = tangent(TangentCircuits::real(0.0)).expect_err("a slot that moved before").to_string();
    assert!(refused.contains("P0010") && refused.contains("`level`"), "{refused}");
}

#[test]
fn a_chain_of_limits_moves_with_its_param() {
    // `y = k * x`, `x = k * v`, `i = k * y^2`: with no limiting `i = k^5 * v^2`, so `di/dk = 5 * k^4 * v^2`.
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &[]);
    let pair = Circuits::instance("top.x", m.limit_pair, vec![Circuits::at(&n[0])], vec![Discrete(0)]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![pair], &mut net).expect("bind"));
    let (k, v) = (1.5_f64, 0.4_f64);
    assembly.set_discrete(0, &Circuits::real_bytes(k));
    let slots = [TangentCircuits::real(1.0)];
    let at = PointTangent { solution: &[v], ambient: AssemblySolves::at_rest(), time: 0.0, reads: ReadTangents { slots: &slots, scale: k } };
    let mut side = [0.0];
    assembly.equilibrium_tangent(&at, &mut side).expect("the tangent");
    AssemblySolves::close(side[0], -5.0 * k.powi(4) * v * v, EXACT, "through both limits");
    assert_eq!(assembly.equations_reached(&[false], &[SlotMark::whole(0)]).expect("a slot of the circuit"), vec![0]);
    assert!(assembly.equations_reached(&[false], &[SlotMark::whole(1)]).is_err(), "no such slot");
}

#[test]
fn a_variable_moves_along_the_whole_point() {
    // `gd = is * exp(v / nvt) / nvt`: `dgd/dv = gd / nvt` and `dgd/dis = gd / is`.
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(1, &[]);
    let discrete = vec![Discrete(0), Discrete(1), Discrete(2), Discrete(3)];
    let diode = Circuits::instance("top.d", m.diode, vec![Circuits::at(&n[0]), Ground], discrete);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![diode], &mut net).expect("bind"));
    let (saturation, temperature, v) = (1e-14, 300.15, 0.6_f64);
    for (slot, value) in [saturation, 1.0, 1e-12, temperature].into_iter().enumerate() {
        assembly.set_discrete(slot as u32, &Circuits::real_bytes(value));
    }
    let nvt = K_B * temperature / Q;
    let conductance = saturation * (v / nvt).exp() / nvt;
    let slots = [TangentCircuits::real(saturation), vec![], vec![], vec![]];
    let at = PointTangent { solution: &[v], ambient: AssemblySolves::at_rest(), time: 0.0, reads: ReadTangents { slots: &slots, scale: 1.0 } };
    let variable = ObservedValue::Variable { instance: "top.d", name: "gd", byte: 0 };
    let still = HistoryTangents::still(&assembly);
    let moved = assembly.observed_tangent(variable, &at, &[0.01], &still).expect("the variable");
    AssemblySolves::close(moved, conductance * (0.01 / nvt + 1.0), DIFFERENCED, "along the voltage and the param together");
}

#[test]
fn three_rounds_give_the_rate_of_a_backward_euler_step() {
    // `x' = f = -a * x`, `z = a * h`: round k gives `f / (1 + z)^k`, and `3*r1 - 3*r2 + r3 = f - z^3 * f / (1 + z)^3`.
    let (r, c, h) = (1.0e3, 1.0e-9, 0.2 * US);
    let mut assembly = TangentCircuits::discharge(r, c);
    let stage = |phase| DdtStage { phase, time_step: h, prev_time_step: 0.0, jump: JumpPosition::Reads };
    assembly.push_stage(&[1.0], AssemblySolves::at_time(0.0)).expect("push");
    // The row between is not read by the second stage of a step that reads a jump: its weight there is 0.
    assembly.push_stage(&[0.9], AssemblySolves::at_time(TrBdf2::GAMMA * h)).expect("push");
    let last = stage(TrBdf2Phase::Bdf2);
    let ambient = AssemblySolves::at_time(h);
    let (a, b) = AssemblySolves::dense(&assembly.assemble_tran(&[0.5], ambient, last).expect("assemble"), 1);
    let solved = [b[0] / a[0][0]];
    let at = StageTangent { stage: last, solution: &solved, ambient, motion: StepMotion::default(), reads: ReadTangents { slots: &[], scale: h } };
    let mut rounds: Vec<[f64; 1]> = Vec::new();
    for _ in 0..3 {
        let mut side = [0.0];
        assembly.rate_right_side(&at, rounds.last().map(<[f64; 1]>::as_slice), &mut side).expect("a round");
        rounds.push([side[0] / a[0][0]]);
    }
    let (f, z) = (-solved[0] / (r * c), h / (r * c));
    let rate = 3.0 * rounds[0][0] - 3.0 * rounds[1][0] + rounds[2][0];
    AssemblySolves::close(rate, f - (z / (1.0 + z)).powi(3) * f, EXACT, "the rate");
}

#[test]
fn a_charge_keeps_the_state_and_its_current_what_was_computed() {
    // After a backward-Euler step over h whose end moved, the next trapezoidal stage over `s = GAMMA * h2` adds
    // `(2/s) * (q - q1) - i1`: its right side is `(2/s) * c * kept + c * computed / h`.
    let (c, h, next) = (1.0e-9, 0.2 * US, 0.3 * US);
    let mut assembly = TangentCircuits::discharge(1.0e3, c);
    assembly.push_stage(&[1.0], AssemblySolves::at_time(0.0)).expect("push");
    assembly.push_stage(&[0.9], AssemblySolves::at_time(TrBdf2::GAMMA * h)).expect("push");
    let mut history = HistoryTangents::still(&assembly);
    let reads = ReadTangents { slots: &[], scale: US };
    let stage = DdtStage { phase: TrBdf2Phase::Bdf2, time_step: h, prev_time_step: 0.0, jump: JumpPosition::Reads };
    let ambient = AssemblySolves::at_time(h);
    let at = StageTangent { stage, solution: &[0.8], ambient, motion: StepMotion::default(), reads };
    let (computed, kept) = (0.25, -0.75);
    assembly.keep_stage_tangent(&at, &SolvedTangent { computed: &[computed], kept: &[kept] }, &mut history).expect("keep");
    assert!(!history.is_still());
    assembly.push_stage(&[0.8], ambient).expect("push");
    let after = DdtStage { phase: TrBdf2Phase::Trapezoidal, time_step: next, prev_time_step: h, jump: JumpPosition::After };
    let at = StageTangent { stage: after, solution: &[0.7], ambient: AssemblySolves::at_time(h + TrBdf2::GAMMA * next), motion: StepMotion::default(), reads };
    let mut side = [0.0];
    assembly.stage_tangent(&at, &history, &mut side).expect("the next stage");
    AssemblySolves::close(side[0], 2.0 / (TrBdf2::GAMMA * next) * c * kept + c * computed / h, EXACT, "the state and the current");
}

#[test]
fn a_delayed_ramp_moves_with_its_slope_and_with_its_delay() {
    // `v(t - td) = k * (t - td)/us` with k = 1, t = 3.2 us and td = 0.9 us: 2.3 along k, and -1e6 per second of td. The line adds
    // it to row 1, whose right side takes the opposite sign. A bound of 0.95 us has dropped the point at 0 by then.
    for max in [10.0 * US, 0.95 * US] {
        let mut assembly = TangentCircuits::delay_line(0.9 * US, max);
        let history = TangentCircuits::accept_ramp(&mut assembly);
        let point = (&[3.2, 0.0][..], 3.2 * US);
        let along_slope = TangentCircuits::right_side(&mut assembly, &history, point, &[], StepMotion::default(), 1.0);
        AssemblySolves::close(along_slope[1], -2.3, EXACT, "along k");
        let still = HistoryTangents::still(&assembly);
        let slots = [TangentCircuits::real(1.0), vec![]];
        let along_delay = TangentCircuits::right_side(&mut assembly, &still, point, &slots, StepMotion::default(), 0.9 * US);
        AssemblySolves::close(along_delay[1], 1e6, DIFFERENCED, "along td");
        // The time read moves with the end of the step.
        let end = StepMotion { start: 0.0, end: 1.0 };
        let along_time = TangentCircuits::right_side(&mut assembly, &still, point, &[], end, US);
        AssemblySolves::close(along_time[1], -1e6, EXACT, "along the time");
    }
}

#[test]
fn a_delay_inside_the_step_moves_with_the_present_point() {
    // From (3 us, 3) to (t, v) the value at `t - td` is `3 + (v - 3) * (1 - td/(t - 3 us))`. With v = 3.5 held, t = 3.5 us and
    // td = 0.25 us, its derivative against t is `(v - 3) * td / (t - 3 us)^2 = 0.5e6`.
    let mut assembly = TangentCircuits::delay_line(0.25 * US, 10.0 * US);
    TangentCircuits::accept_ramp(&mut assembly);
    let still = HistoryTangents::still(&assembly);
    let end = StepMotion { start: 0.0, end: 1.0 };
    let side = TangentCircuits::right_side(&mut assembly, &still, (&[3.5, 0.0], 3.5 * US), &[], end, US);
    AssemblySolves::close(side[1], -0.5e6, EXACT, "along the time");
}

#[test]
fn a_convolution_moves_with_its_samples_its_kernel_and_the_time() {
    // A ramp, compacted to its two ends, and a waveform with corners, whose every sample is kept.
    for values in [[0.0, 1.0, 2.0, 3.0], [0.0, 1.0, 3.0, 3.5]] {
        let tau = 0.8 * US;
        let mut assembly = TangentCircuits::low_pass(tau, 1e-3);
        let history = TangentCircuits::accept_scaled(&mut assembly, values);
        let (x, now) = ([4.0, 0.0], 4.0 * US);
        // The convolution is linear in its input, so with the present value held its derivative against the scale k = 1 is what the
        // samples add: the flow at a present value of 0.
        let from_samples = TangentCircuits::flow(&mut assembly, &[0.0, 0.0], now);
        let side = TangentCircuits::right_side(&mut assembly, &history, (&x, now), &[], StepMotion::default(), 1.0);
        AssemblySolves::close(side[1], -from_samples, EXACT, "along the scale");

        // Along tau and along the time the flow itself is differenced, the unknowns and the samples held.
        let still = HistoryTangents::still(&assembly);
        let step = 1e-4 * tau;
        let slots = [TangentCircuits::real(1.0), vec![], vec![], vec![]];
        let side = TangentCircuits::right_side(&mut assembly, &still, (&x, now), &slots, StepMotion::default(), tau);
        let mut at_tau = |value: f64| {
            assembly.set_discrete(0, &Circuits::real_bytes(value));
            // what the samples add is computed once per time: another one between makes `now` new
            TangentCircuits::flow(&mut assembly, &x, now + US);
            TangentCircuits::flow(&mut assembly, &x, now)
        };
        let difference = (at_tau(tau + step) - at_tau(tau - step)) / (2.0 * step);
        at_tau(tau);
        AssemblySolves::close(side[1], -difference, DIFFERENCED, "along tau");
        let side = TangentCircuits::right_side(&mut assembly, &still, (&x, now), &[], StepMotion { start: 0.0, end: 1.0 }, US);
        let difference = (TangentCircuits::flow(&mut assembly, &x, now + step) - TangentCircuits::flow(&mut assembly, &x, now - step)) / (2.0 * step);
        AssemblySolves::close(side[1], -difference, DIFFERENCED, "along the time");
    }
}

#[test]
fn the_last_accepted_value_moves_as_it_did_at_its_point() {
    // The sampler adds `-v(input)` of the last accepted point: along the slope of a ramp, minus the time of that point, 3 us.
    let (mut net, n) = Circuits::netlist(2, &[]);
    let sampler = Circuits::instance("top.s", LastAcceptedSampler::module(), vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![]);
    let mut assembly = Assembly::new(AnalogPlan::bind(vec![sampler], &mut net).expect("bind"));
    let history = TangentCircuits::accept_ramp(&mut assembly);
    let side = TangentCircuits::right_side(&mut assembly, &history, (&[4.0, 3.0], 4.0 * US), &[], StepMotion::default(), 1.0);
    AssemblySolves::close(side[1], 3.0, EXACT, "the ramp at 3 us");
}

#[test]
fn two_directions_add_up_to_the_direction_of_their_sum() {
    // The history of `k` and that of nothing: a stage is linear in its history, so 3 times the first gives 3 times its right side.
    let mut assembly = TangentCircuits::delay_line(0.9 * US, 10.0 * US);
    let empty = HistoryTangents::still(&assembly);
    let along_slope = TangentCircuits::accept_ramp(&mut assembly);
    let mut sum = HistoryTangents::still(&assembly);
    sum.add_scaled(&along_slope, 1.0).expect("the same samples");
    assert_eq!(sum, along_slope);
    sum.add_scaled(&along_slope, 2.0).expect("the same samples");
    let side = TangentCircuits::right_side(&mut assembly, &sum, (&[3.2, 0.0], 3.2 * US), &[], StepMotion::default(), 1.0);
    AssemblySolves::close(side[1], -3.0 * 2.3, EXACT, "three times the ramp at 2.3 us");
    assert!(sum.add_scaled(&empty, 1.0).is_err(), "no samples");
}

#[test]
fn a_value_kept_for_a_later_solve_reaches_its_equation() {
    // The delay line reads unknown 0 into the row of unknown 1, where a stage later than its delay has no entry in the matrix.
    let line = TangentCircuits::delay_line(0.9 * US, 10.0 * US);
    assert_eq!(line.equations_reached(&[true, false], &[]).expect("told"), vec![1], "the output, from the input");
    assert_eq!(line.equations_reached(&[false, true], &[]).expect("told"), Vec::<usize>::new(), "nothing reads the output");
    // The convolution loads its output with a term of its own, and the sampler with its `FLOW` term.
    let filter = TangentCircuits::low_pass(0.8 * US, 1e-3);
    assert_eq!(filter.equations_reached(&[true, false], &[]).expect("told"), vec![1]);
    let (mut net, n) = Circuits::netlist(2, &[]);
    let sampler = Circuits::instance("top.s", LastAcceptedSampler::module(), vec![Circuits::at(&n[0]), Circuits::at(&n[1])], vec![]);
    let sampler = Assembly::new(AnalogPlan::bind(vec![sampler], &mut net).expect("bind"));
    assert_eq!(sampler.equations_reached(&[true, false], &[]).expect("told"), vec![1]);
    assert!(sampler.equations_reached(&[], &[]).is_err(), "no entry for the unknowns it reads");
}

#[test]
fn what_a_value_reads_is_told_where_its_partial_is_zero() {
    // `i = k^5 * v^2` through two limits has partials of 0 at v = 0, and still reads the unknown and the slot.
    let m = FixtureModules::all();
    let (mut net, n) = Circuits::netlist(2, &[]);
    let pair = Circuits::instance("top.x", m.limit_pair, vec![Circuits::at(&n[0])], vec![Discrete(0)]);
    let assembly = Assembly::new(AnalogPlan::bind(vec![pair], &mut net).expect("bind"));
    let flow = ObservedValue::Flow { instance: "top.x", term: "i" };
    let reads = |unknowns: &[bool], slots: &[SlotMark]| assembly.observed_reads(flow, unknowns, slots).expect("told");
    assert!(reads(&[true, false], &[]), "the unknown, through both limits");
    assert!(reads(&[false, false], &[SlotMark::whole(0)]), "the slot");
    assert!(!reads(&[false, true], &[]), "another unknown");
    assert!(assembly.observed_reads(flow, &[], &[]).is_err(), "no entry for the unknown it reads");

    // The current of a charge reads what the charge does; a delay reads its `td` (slot 0) and not its bound (slot 1).
    let charge = TangentCircuits::discharge(1.0e3, 1.0e-9);
    let flow = ObservedValue::Flow { instance: "top.c", term: "q" };
    assert!(charge.observed_reads(flow, &[true], &[]).expect("told"));
    assert!(charge.observed_reads(flow, &[false], &[SlotMark::whole(1)]).expect("told"), "its capacitance");
    assert!(!charge.observed_reads(flow, &[false], &[SlotMark::whole(0)]).expect("told"), "the resistance is another device's");
    let line = TangentCircuits::delay_line(0.9 * US, 10.0 * US);
    let flow = ObservedValue::Flow { instance: "top.dl", term: "d" };
    assert!(line.observed_reads(flow, &[false, false], &[SlotMark::whole(0)]).expect("told"), "td");
    assert!(!line.observed_reads(flow, &[false, true], &[SlotMark::whole(1)]).expect("told"), "its bound and its own row");
}

#[test]
fn tangents_of_another_moment_are_refused() {
    let mut assembly = TangentCircuits::delay_line(1.5 * US, 10.0 * US);
    let before = HistoryTangents::still(&assembly);
    TangentCircuits::accept_ramp(&mut assembly);
    let reads = ReadTangents { slots: &[], scale: 1.0 };
    let at = StageTangent { stage: TangentCircuits::second_stage(), solution: &[4.0, 0.0], ambient: AssemblySolves::at_time(4.0 * US), motion: StepMotion::default(), reads };
    let refused = assembly.stage_tangent(&at, &before, &mut [0.0, 0.0]).expect_err("no samples").to_string();
    assert!(refused.contains("another moment") && refused.contains("`top.dl`"), "{refused}");
}
