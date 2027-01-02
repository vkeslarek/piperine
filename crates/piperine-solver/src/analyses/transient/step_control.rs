//! The step controller of a transient: the TR-BDF2 step, its truncation test, the next step's size, the cut after a failure and the crossing locator.

use crate::protocol::RejectionCause;
use super::pulses::PulseWatch;
use piperine_analog_solver::crossing::{CrossDirection, Prediction};
use piperine_analog_solver::device::{JumpPosition, Rising, SolveEnvironment};
use piperine_analog_solver::math::integration::{TrBdf2, TrBdf2Phase};
use piperine_analog_solver::math::newton_raphson::NewtonRaphsonSolver;
use piperine_analog_solver::netlist::AnalogReference;
use piperine_analog_solver::tolerances::{Policy, RowScale};
use crate::circuit::result::{FastCounts, SolverStats};
use crate::protocol::ProposalBound;
use crate::prelude::TransientStep;

use super::TransientSolver;
use super::attempt::{DeviceRun, Located};

/// What a transient step reads, which decides how its truncation error is measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepKind {
    /// A step that reads no change: tested with Milne's estimate.
    Ordinary,
    /// The step that reads a jump (a delivery under a restart, §15.2 rule 6).
    ReadsJump,
    /// The step that reads a jump a settle commit made right after a step that read one (§15 S3): the integrator restarts as for any jump,
    /// and the controller sizes the step, which was cut already.
    ReadsJumpInTurn,
    /// The step taken again at the same time after its crossings changed what `analog` reads
    /// (§15.2 rule 4): exempt from the truncation-error test, since it cannot be retaken smaller.
    Retake,
}

impl StepKind {
    /// Whether the step reads a jump (a retaken step reads the change its crossings made).
    pub(super) fn reads_jump(self) -> bool {
        self != Self::Ordinary
    }
}

/// Phase 1 output — the candidate landing point chosen over the unified
/// breakpoint table from the PI-proposed step size.
pub(super) struct StepPrediction {
    /// Absolute landing time.
    pub(super) time_next: f64,
    /// The step size actually taken: `t_next − t_n`.
    pub(super) time_step_actual: f64,
    /// The step size the PI controller proposed (before breakpoint clamping).
    pub(super) time_step_proposed: f64,
    /// What the step reads.
    pub(super) kind: StepKind,
}

impl StepPrediction {
    /// Whether the step is one at `floor`: asked no longer than it, or come out no longer than it within a `tick`. The
    /// step asked for decides first: far from t = 0 neighbouring times are a good part of a tick apart, and the length
    /// of a step asked at the floor comes out more than a tick longer than it.
    fn is_at(&self, floor: f64, tick: f64) -> bool {
        self.time_step_proposed <= floor || self.time_step_actual <= floor + tick
    }
}

/// Phase 3 output — the Milne-LTE accept-gate verdict for a converged
/// candidate step.
pub(super) struct StepAssessment {
    /// The global Milne LTE over node-voltage unknowns (feeds the PI
    /// controller on accept).
    pub(super) milne: f64,
    /// Gate verdict: accept the candidate step.
    pub(super) accept: bool,
    /// The error of a step a fast run accepts without testing it.
    pub(super) untested: bool,
}

/// The stretch of a run the step budget is of: all of it, or what follows the stop moved last. What the loop had counted
/// when it began, so the numbers of the stretch are the difference.
#[derive(Debug, Clone, Copy)]
pub(super) struct Stretch {
    /// Its first time, in seconds since the start of the run.
    pub(super) from: f64,
    /// The steps accepted before it.
    pub(super) accepted: usize,
    /// The attempts rejected before it.
    pub(super) rejected: usize,
    /// The steps retaken at `dt_min` before it.
    pub(super) floor_hits: usize,
    /// The steps accepted at `dt_min` before it.
    pub(super) floor_accepts: usize,
    /// The smallest step of the stretch; infinite before its first.
    pub(super) smallest_time_step: f64,
}

impl Stretch {
    /// The stretch that begins at `from` with nothing counted.
    pub(super) fn at(from: f64) -> Stretch {
        Stretch { from, accepted: 0, rejected: 0, floor_hits: 0, floor_accepts: 0, smallest_time_step: f64::INFINITY }
    }
}

/// The adaptive time loop's mutable state: the clock, the current step
/// size, and the acceptance bookkeeping the phase methods read and
/// advance. Owned by [`TransientSolver::solve`]; the phase methods take it
/// as an explicit parameter.
#[derive(Clone)]
pub(super) struct TimeLoop {
    /// The accepted time, in seconds since `origin`.
    pub(super) current_time: f64,
    /// The time of the clock's origin since the start of the run: 0 until the protocol moves the
    /// origin forward (past 2^52 ticks, see `AnalogSide::rebase`), so that every time this loop
    /// holds stays small however long the run.
    pub(super) origin: f64,
    /// The stop time, in seconds since `origin`.
    pub(super) stop: f64,
    /// The time of the tick whose instant runs at the stop, in seconds since `origin`: `stop` itself but for an exact
    /// stop, which may lie to either side of it (§15).
    pub(super) stop_instant: f64,
    /// The stop since the start of the run, as the run is asked for it: what `stop` reads as, which `origin + stop`
    /// misses by rounding once the origin has moved (§15: a run ends at the stop itself).
    stop_seconds: f64,
    /// What `current_time` was told as when it was accepted: a stop the run moved on from keeps the time it was asked for.
    accepted_seconds: f64,
    pub(super) time_step: f64,
    pub(super) steps_accepted: usize,
    /// Attempts rejected by the truncation-error test.
    pub(super) rejected_truncation: usize,
    /// Attempts rejected because Newton did not converge.
    pub(super) rejected_newton: usize,
    /// Accepted steps that read a jump.
    pub(super) jump_steps: usize,
    /// Rejected attempts of a step that reads a jump.
    pub(super) jump_retakes: usize,
    /// Accepted steps of the size `max_step`.
    pub(super) steps_at_max_step: usize,
    /// Steps retaken at `dt_min` after a larger attempt failed (ngspice's `delta = delmin`).
    pub(super) min_time_step_floor_hits: usize,
    /// Steps accepted at `dt_min` although they fail the truncation test: nothing smaller is
    /// allowed, and ngspice does not fail those either (see [`TransientSolver::device_attempt`]).
    pub(super) floor_accepts: usize,
    /// Predictor gate: extrapolation history is only valid coming off an
    /// accepted step (a rejection leaves rejected rows in the buffer).
    pub(super) last_step_accepted: bool,
    /// What the step about to be attempted reads: a jump when a change was delivered (any `Restart::Integrator*`: an
    /// instant that changed a carrier or a param `analog` reads, a settle commit, a host `set`):
    /// its Milne window spans the discontinuity, so it is sized by §15.2 rule 6 and tested by
    /// the first-order jump estimate (`TrBdf2::jump_lte`) instead of the PI controller's error.
    pub(super) next_step: StepKind,
    pub(super) min_time_step_seen: f64,
    pub(super) max_time_step_seen: f64,
    /// Where the stretch the step budget is of began.
    pub(super) stretch: Stretch,
    /// What a fast run did not check.
    pub(super) fast: FastCounts,
    /// What a fast run keeps to count the pulses shorter than its step; `None` in a normal run.
    pub(super) pulse_watch: Option<Box<PulseWatch>>,
}

impl TimeLoop {
    /// The time `at` of this clock since the start of the run: the one rule for what a time of the loop is told as. The
    /// stop is told as the run was asked for it, bit for bit, and the accepted time as it was told. Past 2^52 ticks a number
    /// of seconds is wider than a tick: a time after the accepted one is told at least one number after it, and one before
    /// the stop before the stop, so no step is told as earlier than the one before it. With the origin at 0 it is `at`.
    pub(super) fn since_start(&self, at: f64) -> f64 {
        if at == self.current_time {
            return self.accepted_seconds;
        }
        if at == self.stop {
            return self.stop_seconds;
        }
        let mut told = self.origin + at;
        if at > self.current_time {
            told = told.max(self.accepted_seconds.next_up());
        }
        if at < self.stop { told.min(self.stop_seconds.next_down()) } else { told }
    }

    /// The step to `at` is accepted.
    pub(super) fn accept(&mut self, at: f64) {
        (self.current_time, self.accepted_seconds) = (at, self.since_start(at));
    }

    /// The run ends later: at `stop` of this clock, `seconds` since the start.
    pub(super) fn move_stop(&mut self, stop: f64, seconds: f64) {
        (self.stop, self.stop_instant, self.stop_seconds) = (stop, stop, seconds);
    }

    /// Takes the length `taken` of an accepted step into the smallest and the largest of the run, and the smallest of the
    /// stretch.
    pub(super) fn see_step(&mut self, taken: f64) {
        self.min_time_step_seen = self.min_time_step_seen.min(taken);
        self.stretch.smallest_time_step = self.stretch.smallest_time_step.min(taken);
        self.max_time_step_seen = self.max_time_step_seen.max(taken);
    }

    /// A new stretch begins at the last accepted time.
    pub(super) fn begin_stretch(&mut self) {
        self.stretch = Stretch {
            from: self.since_start(self.current_time),
            accepted: self.steps_accepted,
            rejected: self.steps_rejected(),
            floor_hits: self.min_time_step_floor_hits,
            floor_accepts: self.floor_accepts,
            smallest_time_step: f64::INFINITY,
        };
    }

    /// The origin moves `moved` seconds on, to `origin` since the start, with the stop at `stop` from there.
    pub(super) fn rebase(&mut self, moved: f64, origin: f64, stop: f64) {
        self.current_time -= moved;
        self.origin = origin;
        (self.stop, self.stop_instant) = (stop, stop);
    }

    /// The attempts rejected, by either cause.
    pub(super) fn steps_rejected(&self) -> usize {
        self.rejected_truncation + self.rejected_newton
    }

    /// The analog side's counts so far: this loop's steps and the iterations and times of `solver`.
    pub(super) fn counts(&self, solver: &NewtonRaphsonSolver<AnalogReference, f64>) -> SolverStats {
        SolverStats {
            newton_iterations: solver.total_iterations(),
            converged: true,
            steps_accepted: self.steps_accepted,
            steps_rejected: self.steps_rejected(),
            rejected_truncation: self.rejected_truncation,
            rejected_newton: self.rejected_newton,
            jump_steps: self.jump_steps,
            jump_retakes: self.jump_retakes,
            steps_at_max_step: self.steps_at_max_step,
            min_time_step_floor_hits: self.min_time_step_floor_hits,
            floor_accepts: self.floor_accepts,
            min_time_step: if self.min_time_step_seen.is_finite() { self.min_time_step_seen } else { 0.0 },
            max_time_step: self.max_time_step_seen,
            assembly_time_nanoseconds: solver.assembly_time_nanoseconds(),
            solve_time_nanoseconds: solver.solve_time_nanoseconds(),
            fast: self.fast,
            ..SolverStats::default()
        }
    }

    /// The loop at `start_time` with its first step `dt`, nothing accepted yet.
    pub(super) fn new(start_time: f64, stop_time: f64, time_step: f64) -> Self {
        Self {
            current_time: start_time,
            origin: 0.0,
            stop: stop_time,
            stop_instant: stop_time,
            stop_seconds: stop_time,
            accepted_seconds: start_time,
            time_step,
            steps_accepted: 0,
            rejected_truncation: 0,
            rejected_newton: 0,
            jump_steps: 0,
            jump_retakes: 0,
            steps_at_max_step: 0,
            min_time_step_floor_hits: 0,
            floor_accepts: 0,
            last_step_accepted: false,
            next_step: StepKind::Ordinary,
            min_time_step_seen: f64::INFINITY,
            stretch: Stretch::at(start_time),
            max_time_step_seen: 0.0,
            fast: FastCounts::default(),
            pulse_watch: None,
        }
    }
}

impl TransientSolver<'_> {
    /// Advance one TR-BDF2 step over `[t_n, t_n + dt]`, times in seconds since the clock's `origin`
    /// (devices read `origin` added back); the step it gives is told as at `told` ([`TimeLoop::since_start`]). Two Newton solves:
    /// phase 1 (Trapezoidal over `γ·dt`) → `x_{n+γ}`; phase 2 (BDF2 over
    /// `(1−γ)·dt`) → `x_{n+1}`. Each starts from the line through the two points before it. Either phase
    /// failing rejects the whole step. The Newton buffer's push
    /// semantics line the history up naturally: phase 1 reads `x_n` at
    /// `view(1)`; phase 2 reads `x_{n+γ}` at `view(1)` and `x_n` at `view(2)`.
    pub(super) fn execute_time_step(
        &mut self,
        origin: f64,
        t_n: f64,
        dt: f64,
        use_predictor: bool,
        told: f64,
    ) -> crate::circuit::result::Result<Option<TransientStep>> {
        let t_next = t_n + dt;

        // Phase 1 — Trapezoidal over γ·dt → intermediate point x_{n+γ}.
        self.system.phase = TrBdf2Phase::Trapezoidal;
        self.system.time_step = dt;
        self.system.time = origin + (t_n + TrBdf2::GAMMA * dt);
        // First-order predictor seed (CP-16): extrapolate the two newest
        // accepted rows — x_n at view(0), x_{n−1+γ} at view(1), separated by
        // (1−γ)·prev_h — forward γ·dt to the TR-stage target. Only when the
        // previous step was accepted and didn't land on a breakpoint
        // (prev_h > 0).
        if use_predictor && self.system.prev_time_step > 0.0 {
            let r = TrBdf2::GAMMA * dt / ((1.0 - TrBdf2::GAMMA) * self.system.prev_time_step);
            self.solver.set_predictor_ratio(r);
        }
        self.solve_stage()?;

        // Phase 2 — BDF2 over (1−γ)·dt → final point x_{n+1}.
        self.system.phase = TrBdf2Phase::Bdf2;
        self.system.time_step = dt;
        self.system.time = origin + t_next;
        // Its seed is the line through x_n and x_{n+γ}, on the same condition as phase 1's. From x_{n+γ} alone the first update
        // is of the order of the step: it passes the update test at once and leaves a nonlinear charge an error of the order of
        // the step squared, which the steps of a run add up to the first order. From the line it is of the order of the step
        // squared, and one iteration is enough for a second-order rule. An unknown that jumped at x_n is left where phase 1 put it.
        if use_predictor && self.system.prev_time_step > 0.0 {
            self.solver.follow_line_that_held((1.0 - TrBdf2::GAMMA) / TrBdf2::GAMMA);
        }
        self.solve_stage()?;

        // `prev_h` is set by the caller once the global-LTE accept gate passes.
        Ok(Some(self.snapshot(told)))
    }

    /// What the rows of the stage the system stands at are judged against (§17.1 rule 2). The line of an ordinary stage
    /// comes from the accepted points behind it, so it starts beside its solution and its stamps are enough. No such line
    /// leads to a stage with no step behind it: the step that reads a jump, the zero-width solve and the first step of a run
    /// (which a host's initial condition, or a re-entry from another solution, puts away from any solution). Its start may
    /// lie anywhere, as that of an equilibrium solve, so it is held to its flows.
    fn stage_row_scale(&self) -> RowScale {
        if self.system.prev_time_step > 0.0 { RowScale::Stamps } else { RowScale::Flows }
    }

    /// Solves the stage the system stands at. In a step that reads a jump of the design, the inputs of the convolutions are first
    /// taken as moving in a line; when one is found to jump, the stage is solved again with that jump, until no other is found
    /// (docs/spec §14.14.6): each round finds one more, so there are at most as many as convolutions. Every round starts from
    /// the seed of the first: the line of the history before the stage.
    pub(super) fn solve_stage(&mut self) -> crate::circuit::result::Result<()> {
        let policy = Policy { row_scale: self.stage_row_scale(), ..self.system.context.policy.clone() };
        let may_repeat = self.system.jump == JumpPosition::Reads && self.system.circuit.abi.analog.has_convolutions();
        let mut before = may_repeat.then(|| (self.solver.state_snapshot(), self.solver.seed_snapshot(), self.system.circuit.abi.analog.snapshot()));
        loop {
            self.solver.converge(&mut self.system, &self.unknown_tolerances, &policy)?;
            self.system.take_callback_error()?;
            let time = self.system.time;
            let analog = &mut self.system.circuit.abi.analog;
            let Some((newton, seed, histories)) = before.as_mut().filter(|_| analog.find_input_jumps(time)) else { return Ok(()) };
            // the solve recorded the states of its stage: both histories go back, with the jumps it found
            histories.take_input_jumps(analog);
            analog.restore(histories);
            self.solver.restore_state_from(newton);
            self.solver.restore_seed(seed);
        }
    }

    /// Phase 3 — assess: the accept gate over the truncation error of the step's
    /// `ddt` states (§15.2 rule 1, §17.2 Resolution), each normalized as ngspice's `CKTterr`
    /// does (`TrBdf2::state_lte`): Milne's difference of the state's three values over the two
    /// stages, against `max(h·(abstol + reltol·|i|), reltol·|q|, floor)`, the floor being `reltol·chgtol`, or the
    /// tolerance of the state itself when it has its own. A circuit with
    /// no `ddt` state has no truncation error, so the controller grows the step. Every step is
    /// tested, whether or not it ends on a landing; the step that reads a jump is tested with the
    /// first-order estimate of its own two stages (`TrBdf2::jump_lte`) against the same `trtol`.
    /// A fast run does not test a step at its fast step, as `is_at_floor` says of `dt_min`: one asked no longer than it,
    /// whatever the rounding of its two times makes of its length, or one that came out no longer (within a `tick`).
    /// The step is accepted and counted, and the controller reads no more than the error it aims at.
    pub(super) fn assess_step(&self, prediction: &StepPrediction, tick: f64) -> StepAssessment {
        let tolerances = &self.system.context.tolerances;
        let states = self.system.circuit.abi.analog.ddt_states();
        let error = match prediction.kind {
            StepKind::Ordinary => TrBdf2::state_lte(&states, tolerances, prediction.time_step_actual),
            StepKind::ReadsJump | StepKind::ReadsJumpInTurn => TrBdf2::jump_lte(&states, tolerances, prediction.time_step_actual),
            StepKind::Retake => return StepAssessment { milne: 0.0, accept: true, untested: false },
        };
        let floor = self.options.truncation_floor();
        if floor > 0.0 && prediction.is_at(floor, tick) {
            return StepAssessment { milne: error.min(1.0), accept: true, untested: true };
        }
        StepAssessment { milne: error, accept: error <= tolerances.trtol, untested: false }
    }

    /// The next step-size proposal after an accepted step. The PI
    /// controller grows/shrinks `dt` from the global Milne error (always
    /// adaptive — SPICE has been adaptive since v2); across a live-set
    /// edge the Milne value measures the jump, not integration error, so
    /// dt is held; when a set just applied the run restarts small (SPICE
    /// breakpoint convention — the next TR stage starts first-order with
    /// `prev_h = 0`) and the PI regrows from clean LTE readings; finally
    /// any reactive device's own LTE floor caps the proposal (audit P5). A fast run proposes no step under its fast step.
    /// Output interpolation onto a fixed print grid is a follow-up
    /// (ROADMAP): the recorded waveform is the adaptive time grid, and
    /// statistics weight by `dt` so they stay correct.
    pub(super) fn propose_time_step(
        &mut self,
        milne: f64,
        dt_actual: f64,
        dt_proposed: f64,
        kind: StepKind,
        sets_just_applied: bool,
    ) -> f64 {
        let mut dt = if matches!(kind, StepKind::ReadsJump | StepKind::Retake) {
            dt_proposed
        } else {
            // NOTE: the controller targets `lte == 1` while the accept gate
            // rejects only at `milne > trtol` (default 7). That gap is
            // deliberate, not a bug: the controller aims ~trtol deeper into the
            // accept region than the gate demands, so rejections stay rare.
            // Normalising `milne` by `trtol` here (tried, reverted) closes the
            // safety band and coarsens the grid enough to break `tran_rc`'s
            // ngspice parity at the steep part of the charging curve.
            self.stepper.propose_time_step(milne, dt_actual, &self.options.step_limits())
        };
        if sets_just_applied {
            dt = (Self::HOST_RESTART_FRACTION * dt_actual).max(self.options.min_time_step);
        }
        dt.max(self.options.truncation_floor())
    }

    /// The crossing time of a watch between the last accepted solution `(t0, e0)`, `e0 ≤ 0`, and the
    /// attempt `(t1, e1)`, `e1 > 0`. `prev` is this step's last attempt past the crossing and how
    /// many there were. The secant through the attempt and `prev` when it falls inside the
    /// bracket; else the bracket's secant, with `e0` halved once per earlier attempt past the
    /// crossing (the Illinois rule). The bracket's plain secant stalls on a curved `e`: each retake
    /// lands past the crossing again and closes in from one side; the two-point secant and the
    /// halving pull the estimate across it (Appendix C.2).
    pub(super) fn crossing_estimate(t0: f64, e0: f64, t1: f64, e1: f64, prev: Option<(f64, f64, u32)>) -> f64 {
        let mut halvings = 0;
        if let Some((tp, ep, n)) = prev {
            if tp > t1 && ep > e1 {
                let t = t1 - e1 * (tp - t1) / (ep - e1);
                if t > t0 && t < t1 {
                    return t;
                }
            }
            halvings = n.min(1000);
        }
        let e0 = e0 * 0.5f64.powi(halvings as i32);
        Prediction::from_samples(CrossDirection::Rising, t0, e0, t1, e1).map_or(t0, |p| p.crossing_time)
    }

    /// The end of the next step: the controller's proposal, at most the stop
    /// time and the smallest `CAP` of the last accepted solution. The step after a jump (a
    /// delivery under a restart) is at most a tenth of the last step and of the gap to the next
    /// scheduled time `next_due`, floored at `dt_min` (the step reads a discontinuity; ngspice
    /// breaks the same way, a tenth of the interval, `dctran.c`), unless it reads its jump in turn. A fast run takes
    /// that tenth, and the `CAP`, no shorter than its fast step; a step already cut under it by a Newton failure stays.
    pub(crate) fn device_propose(&mut self, run: &mut DeviceRun, next_due: Option<f64>) -> f64 {
        let st = &run.time_loop;
        let mut dt = st.time_step;
        if st.next_step == StepKind::ReadsJump {
            let last = (run.last_time_step > 0.0).then_some(run.last_time_step);
            let gap = next_due.map(|due| due - st.current_time).filter(|gap| *gap > 0.0);
            if let Some(span) = [last, gap].into_iter().flatten().reduce(f64::min) {
                dt = dt.min((Self::JUMP_FRACTION * span).max(self.options.truncation_floor())).max(self.options.min_time_step);
            }
        }
        let floor = self.options.truncation_floor();
        let cap = if floor > 0.0 { run.cap.max(floor) } else { run.cap };
        let cap_end = st.current_time + cap;
        let mut end = (st.current_time + dt).min(st.stop).min(cap_end);
        // A step that would end within two ticks short of the stop ends at the stop: the
        // remainder would be a step of a few femtoseconds, or less than a tick, which the
        // companion of a charge integrates as noise (a capped step after a jump can end there).
        // The `CAP` bound still holds after the snap: a step is never stretched past it.
        // A scheduled time is landed on in the same way: steps of 2 ps that add up to a due time can
        // stop 1e-19 s short of it, and no Newton solve settles a step of that size.
        for landing in next_due.into_iter().chain([st.stop]) {
            if landing > end && landing - end < 2.0 * run.sample_point {
                end = landing.min(st.stop).min(cap_end);
            }
        }
        run.proposed = end;
        run.bound = if end == cap_end && end < st.current_time + dt {
            ProposalBound::Cap
        } else if end == st.stop {
            ProposalBound::Stop
        } else if dt >= self.options.max_time_step {
            ProposalBound::MaxStep
        } else {
            ProposalBound::Controller
        };
        run.proposed
    }

    /// Whether the step `prediction` is at the floor `dt_min`: asked no longer than it, or within one tick of it (a step on
    /// the tick grid cannot be told apart from it).
    pub(super) fn is_at_floor(&self, run: &DeviceRun, prediction: &StepPrediction) -> bool {
        prediction.is_at(self.options.min_time_step, run.sample_point)
    }

    /// The step after a failed attempt (Newton, or the truncation test above the floor): the
    /// controller's smaller step. ngspice's `olddelta` rule (`dctran.c`): a smaller step that would
    /// be at or under `dt_min` is `dt_min` instead, and the attempt retaken there is counted in
    /// `min_time_step_floor_hits`, once; `true` when the failed attempt was itself at the floor, which has
    /// no retake left.
    pub(super) fn cut_after_failure(&mut self, run: &mut DeviceRun, prediction: &StepPrediction, cause: RejectionCause) -> bool {
        let at_floor = self.is_at_floor(run, prediction);
        run.refused_by = cause;
        let st = &mut run.time_loop;
        match cause {
            RejectionCause::Truncation => st.rejected_truncation += 1,
            RejectionCause::Newton => st.rejected_newton += 1,
        }
        st.jump_retakes += usize::from(st.next_step.reads_jump());
        st.last_step_accepted = false;
        // The step that reads a jump is clamped below the controller's proposal (§15.2 rule 6), so
        // its retake is an eighth of the step that failed, or it would be retaken at the same size.
        let failed_from = if prediction.kind.reads_jump() { prediction.time_step_actual } else { prediction.time_step_proposed };
        st.time_step = self.stepper.reject_time_step(failed_from, &self.options.step_limits());
        // A fast run asks for no step under its fast step for the truncation error; Newton's cut has no such floor.
        if matches!(cause, RejectionCause::Truncation) {
            st.time_step = st.time_step.max(self.options.truncation_floor());
        }
        let falls_to_floor = st.time_step <= self.options.min_time_step;
        if falls_to_floor && !at_floor {
            st.time_step = self.options.min_time_step;
            st.min_time_step_floor_hits += 1;
        }
        falls_to_floor && at_floor
    }

    /// The locator of §17.3 at the converged attempt `t1`: each `CROSS` watch and each crossing the host waits for that went from
    /// `≤ 0` at the last accepted solution to `> 0` here is within its tolerance when its value
    /// is under its `etol` or `t1` exceeds its estimated crossing by at most its `ttol` (a
    /// watch's own pins, else the session's `ttol` and potential `abstol`). When one is not, the
    /// step is retaken at the earliest landing (`landing_tick`): `Some(landing)`. `None` accepts
    /// the attempt: every crossing is within tolerance, or the earliest landing is the attempt's
    /// own tick; an attempt at a landing whose watches did not rise is a missed landing. A watch whose guard is false
    /// over the whole step is not located: it makes no time point (§13 rule 5).
    pub(super) fn device_locate(&mut self, run: &mut DeviceRun, t1: f64) -> crate::circuit::result::Result<Option<f64>> {
        let t0 = run.time_loop.current_time;
        if run.located.as_ref().is_some_and(|l| l.from != t0) {
            run.located = None;
        }
        let x = self.solver.current_guess().map(|g| g.to_vec()).unwrap_or_default();
        let amb = SolveEnvironment { time: run.time_loop.since_start(t1), ..self.system.ambient() };
        let (ttol, etol) = (self.options.ttol, self.system.context.tolerances.vntol);
        let mut rising = self.device_bound().analog.rising(&x, amb)?;
        let silent = self.silent_crossings(run, &rising)?;
        let waited = self.crossing_values(&run.host_crossings, &x, amb)?;
        rising.extend(run.host_crossings.rising(&waited));
        let (from, attempt) = ((t0 / run.sample_point).round(), (t1 / run.sample_point).round());
        if let Some(missed) = run.located.as_ref().and_then(|located| located.missed_at(from, attempt, &rising, run.missed.as_ref())) {
            run.missed = Some(missed);
        }
        let mut earliest = f64::INFINITY;
        for r in &rising {
            let key = (r.instance, r.watch);
            if silent.contains(&key) {
                continue;
            }
            let prev = run.located.as_ref().and_then(|l| l.past.iter().find(|(k, _)| *k == key).map(|(_, p)| *p));
            let estimate = Self::crossing_estimate(t0, r.before, t1, r.now, prev);
            let watch_ttol = r.ttol.unwrap_or(ttol);
            let within = r.now < r.etol.unwrap_or(etol) || t1 - estimate <= watch_ttol;
            if !within {
                let after_miss = run.missed.as_ref().is_some_and(|missed| missed.repeated_for(from, key));
                earliest = earliest.min(run.landing_tick(estimate, watch_ttol, after_miss));
            }
        }
        if !earliest.is_finite() || earliest >= attempt {
            run.located = None;
            return Ok(None);
        }
        run.retaken.get_or_insert(run.time_loop.time_step);
        let located = run.located.get_or_insert_with(|| Located { from: t0, past: Vec::new(), landing: earliest });
        located.landing = earliest;
        for r in &rising {
            let key = (r.instance, r.watch);
            match located.past.iter_mut().find(|(k, _)| *k == key) {
                Some((_, p)) => *p = (t1, r.now, p.2 + 1),
                None => located.past.push((key, (t1, r.now, 1))),
            }
        }
        Ok(Some(earliest * run.sample_point))
    }

    /// The `(instance, watch)` of each crossing of `rising` that nothing hears in the step being taken.
    fn silent_crossings(&mut self, run: &DeviceRun, rising: &[Rising]) -> crate::circuit::result::Result<Vec<(usize, usize)>> {
        let mut silent = Vec::new();
        if run.closed.is_empty() {
            return Ok(silent);
        }
        let bound = self.device_bound();
        for r in rising {
            let Some(event) = bound.analog.crossing_event(r.instance, r.watch) else { continue };
            if run.closed.contains(&bound.names.event_net(r.instance, event)?) {
                silent.push((r.instance, r.watch));
            }
        }
        Ok(silent)
    }

    /// The `REJECT` trace record of a step that failed the truncation test.
    pub(super) fn trace_rejection(&self, run: &DeviceRun, prediction: &StepPrediction, milne: f64) {
        if self.system.context.policy.trace.transient {
            self.system.context.policy.trace.sink.write(format!(
                "REJECT t={:.3e} dt={:.3e} milne={:.3e} (trtol={})",
                run.time_loop.since_start(run.time_loop.current_time),
                prediction.time_step_actual,
                milne,
                self.system.context.tolerances.trtol
            ));
        }
    }

    /// The step after a jump is at most this fraction of the last step and of the gap to the next
    /// scheduled time.
    pub(super) const JUMP_FRACTION: f64 = 0.1;

    /// The step that reads a host write restarts at this fraction of the last step, floored at
    /// `dt_min` (ngspice's first step after a breakpoint is about a sixth of the one before it, and the same tenth the landing restart takes).
    pub(super) const HOST_RESTART_FRACTION: f64 = 0.1;
}

#[cfg(test)]
mod tests {
    use super::TimeLoop;

    #[test]
    fn a_stop_keeps_its_time_and_no_later_one_is_told_before_it() {
        // past 2^52 ticks the origin and the time on the clock add up to a rounding off the stop: the stop, and the stop the
        // run moved on from, are still told as the run was asked for them, and the ticks beside it on their side of it
        let (origin, stop) = (9.035_f64, 9.035000000000007_f64);
        let mut clock = TimeLoop::new(0.0, 1.0, 1e-3);
        clock.rebase(0.0, origin, 6.0e-15);
        clock.move_stop(6.0e-15, stop);
        assert_ne!(origin + 6.0e-15, stop, "the sum is off the stop, or this tells nothing");
        assert!(clock.since_start(5.9e-15) < stop);
        clock.accept(6.0e-15);
        clock.move_stop(1e-3, 9.036);
        assert_eq!((clock.since_start(6.0e-15), clock.since_start(1e-3)), (stop, 9.036));
        clock.rebase(6.0e-15, stop.next_down(), 1e-3);
        assert_eq!((clock.since_start(0.0), clock.since_start(1.0e-15)), (stop, stop.next_up()));
    }
}
