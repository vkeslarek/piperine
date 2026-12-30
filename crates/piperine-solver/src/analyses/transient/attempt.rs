//! The analog side of a transient of devices, as the owner protocol calls it: the operating point, re-entry, each attempt, its acceptance and the delivery of the discrete side's boundary.

use piperine_analog_solver::error::Seconds;
use piperine_analog_solver::device::{SolveEnvironment, AssemblySnapshot, JumpPosition, Rising, VariableValue};
use piperine_analog_solver::netlist::AnalogReference;
use crate::analyses::dc::DcSolver;
use crate::analyses::gradient::{PointState, SolvedStage, SolvedStep};
use crate::analyses::held_nodes::HeldNodes;
use piperine_analog_solver::math::circular_array::CircularArrayBuffer2;
use piperine_analog_solver::math::integration::{TrBdf2, TrBdf2Phase};
use piperine_analog_solver::math::initial_value::InitialValue;
use crate::protocol::{DeliveredChange, InstantMotion, Motion, ProposalBound, RefusingTest, SlotMotion, StepBudget, TangentSolve, VariableReading};
use crate::prelude::TransientStep;
use std::collections::HashMap;

use super::pulses::{AcceptedPoint, PulseWatch};
use super::{Keep, StopTick, TransientAnalysisOptions, TransientSolver};
use piperine_digital_solver::tick::TickResolution;
use super::host_crossing::HostCrossings;
use super::step_control::{StepKind, StepPrediction, TimeLoop};

/// What the protocol's analog side of a circuit of devices carries between
/// its calls (design "The two adapters"): the time loop, the recorded steps,
/// and the converged attempt waiting for its acceptance.
pub(crate) struct DeviceRun {
    pub(super) time_loop: TimeLoop,
    pub(super) steps: Vec<TransientStep>,
    pub(super) pending: Option<PendingStep>,
    /// The end of the step this side proposed last, on its own clock.
    pub(super) proposed: f64,
    /// What cut that proposal.
    pub(super) bound: ProposalBound,
    /// The time of the last attempt, for its trace records.
    pub(super) attempted: f64,
    /// The size of the last accepted step.
    pub(super) last_time_step: f64,
    /// Attempts made in this stretch (the `max_steps` budget).
    pub(super) attempts: usize,
    /// The test that refused the last refused attempt.
    pub(super) refused_by: RefusingTest,
    /// The last operating-point solution.
    pub(super) op: Option<ndarray::Array1<f64>>,
    /// A Newton failure at the step floor: reported by the next attempt, after
    /// the protocol restored its checkpoint for the rejection.
    pub(super) failed: Option<piperine_analog_solver::error::AnalogError>,
    /// The nets whose values the last delivery changed under a restart, until
    /// the step that reads them is accepted: what an `E0504` names.
    pub(super) delivered: Vec<String>,
    /// The session's tick length.
    pub(super) sample_point: f64,
    /// The smallest `CAP` of the last accepted solution: the next step's bound.
    pub(super) cap: f64,
    /// The digital nets' names, by net id (each step's digital values).
    pub(super) net_names: std::sync::Arc<[String]>,
    /// Whether each digital net is a record stream's, by net id.
    pub(super) net_records: std::sync::Arc<[bool]>,
    /// Whether the analog side computes with a device of the design (`DigitalPlan::analog`): kept here because the engine
    /// is out of the circuit while the run is on.
    pub(super) analog_devices: bool,
    /// The param nets among the run's nets.
    pub(super) net_params: std::sync::Arc<piperine_digital_solver::param_block::ParamBlocks>,
    /// A crossing is located, of a `CROSS` watch of the circuit or one the host waits for: every step ends on its tick.
    pub(super) locates: bool,
    /// The circuit has a `CROSS` watch.
    pub(super) design_locates: bool,
    /// The crossings the host waits for.
    pub(super) host_crossings: HostCrossings,
    /// The crossings nothing hears in the step being taken: they are not located.
    pub(super) closed: Vec<crate::protocol::EventNetId>,
    /// The attempts of the current step that went past a crossing.
    pub(super) located: Option<Located>,
    /// The last landing whose solution did not cross: the step from it, once it missed again,
    /// lands its watches late.
    pub(super) missed: Option<MissedLanding>,
    /// The controller's step when the current step was first retaken toward a crossing: the
    /// step after the landing starts from it, not from the landing's short step.
    pub(super) retaken: Option<f64>,
    /// What the last acceptance changed, until the next one: a step retaken after its crossings
    /// changed what `analog` reads takes it back (§15.2 rule 4).
    pub(super) undo: Option<AcceptUndo>,
    /// The last acceptance was taken back, and the step to be attempted next is its retake.
    pub(super) retaking: bool,
}

impl DeviceRun {
    /// A new stretch of the step budget begins: its attempts are counted from none.
    pub(crate) fn begin_stretch(&mut self) {
        self.attempts = 0;
        self.time_loop.begin_stretch();
    }

    /// The test that refused the last refused attempt.
    pub(crate) fn refusing_test(&self) -> RefusingTest {
        self.refused_by
    }

    /// The crossings the attempts from now on do not locate.
    pub(crate) fn close_crossings(&mut self, closed: &[crate::protocol::EventNetId]) {
        self.closed.clear();
        self.closed.extend_from_slice(closed);
    }

    /// The run of a transient with `options` before its first step: the clock at the start, the
    /// session's tick length `spt`, the digital nets' names, and whether a `CROSS` watch is located.
    pub(super) fn new(options: &TransientAnalysisOptions, sample_point: f64, net_names: std::sync::Arc<[String]>, locates: bool) -> DeviceRun {
        DeviceRun {
            time_loop: TimeLoop::new(options.start_time, options.stop_time, options.time_step),
            steps: Vec::new(),
            pending: None,
            proposed: options.start_time,
            bound: ProposalBound::Controller,
            attempted: options.start_time,
            last_time_step: 0.0,
            attempts: 0,
            refused_by: RefusingTest::default(),
            op: None,
            failed: None,
            delivered: Vec::new(),
            sample_point,
            cap: f64::INFINITY,
            net_names,
            net_records: std::sync::Arc::from([]),
            analog_devices: true,
            net_params: std::sync::Arc::default(),
            locates,
            design_locates: locates,
            host_crossings: HostCrossings::default(),
            closed: Vec::new(),
            located: None,
            missed: None,
            retaken: None,
            undo: None,
            retaking: false,
        }
    }
}

/// What `device_accept` changes in the run, kept so `device_revoke_acceptance` can put it back: the time
/// loop, the step controller's memory and the bookkeeping beside them.
pub(super) struct AcceptUndo {
    pub(super) time_loop: TimeLoop,
    pub(super) prev_time_step: f64,
    pub(super) last_read_jump: bool,
    pub(super) steps: usize,
    pub(super) cap: f64,
    pub(super) retaken: Option<f64>,
    pub(super) delivered: Vec<String>,
    pub(super) last_time_step: f64,
    pub(super) stepper: Option<f64>,
    pub(super) host_crossings: HostCrossings,
}

/// The attempts of one step that went past a crossing (§17.3): the accepted time the step
/// starts from, and each rising watch's `(instance, watch)` with its last attempt past the
/// crossing, `(time, value, attempts past it so far)`. It survives the protocol's restore; a
/// step from another accepted time drops it.
pub(super) struct Located {
    pub(super) from: f64,
    pub(super) past: Vec<((usize, usize), (f64, f64, u32))>,
    /// The tick the step was last retaken to, counted as `from` is.
    pub(super) landing: f64,
}

impl Located {
    /// The landing this record asked for, when the attempt at `tick` is that landing and none of
    /// the watches it located rose there (`rising`): the solution at the landing does not cross,
    /// so the attempt is accepted as an ordinary step and the landing is missed. `from` is the
    /// tick of the step's start and `earlier` the last missed landing, which this one repeats
    /// when the step started there.
    pub(super) fn missed_at(&self, from: f64, tick: f64, rising: &[Rising], earlier: Option<&MissedLanding>) -> Option<MissedLanding> {
        let watches: Vec<(usize, usize)> = self.past.iter().map(|(key, _)| *key).collect();
        let rose = rising.iter().any(|watch| watches.contains(&(watch.instance, watch.watch)));
        let repeated = earlier.is_some_and(|missed| missed.tick == from);
        (self.landing == tick && !rose).then_some(MissedLanding { tick, watches, repeated })
    }
}

/// A landing the locator retook a step to whose solution did not cross (§17.3 rule 3): the step
/// is accepted there as an ordinary one, and the watches it was meant for are located again from
/// it, at the next tick when the crossing is estimated there. A step of a few ticks can move no
/// state by as much as one unit in the last place (at the default 1 fs tick, 25 µA into 1 mF
/// moves a node 2.5e-17 V a tick, under half an ulp of 0.9 V), so that landing can miss again
/// with the same solution, and so on step after step. From a landing that missed again
/// (`repeated`), a watch it was meant for whose crossing is estimated within its `ttol` of the
/// landing is landed at the latest tick within that `ttol` of the estimate instead, which
/// §17.3's guarantee allows (the landing exceeds the crossing by at most `ttol` plus one tick).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct MissedLanding {
    /// The tick of the missed landing, counted as `Located::from` is.
    pub(super) tick: f64,
    /// The `(instance, watch)` of each watch the landing was meant for.
    pub(super) watches: Vec<(usize, usize)>,
    /// The step that missed this landing started at an earlier missed landing.
    pub(super) repeated: bool,
}

impl MissedLanding {
    /// Whether a step from `tick` locates `watch` from this landing, missed again.
    pub(super) fn repeated_for(&self, tick: f64, watch: (usize, usize)) -> bool {
        self.repeated && self.tick == tick && self.watches.contains(&watch)
    }
}


/// A converged attempt and its truncation verdict, until `device_accept`.
pub(super) struct PendingStep {
    pub(super) prediction: StepPrediction,
    pub(super) snapshot: TransientStep,
    pub(super) milne: f64,
    /// The attempt is at the step floor and fails the truncation test: it is accepted anyway.
    pub(super) over_error_at_floor: bool,
    /// A fast run accepts the step without testing its truncation error.
    pub(super) untested: bool,
}

/// A checkpoint of the analog side.
pub(crate) struct DeviceMark {
    /// The Newton history.
    newton: CircularArrayBuffer2<f64>,
    /// The assembly's histories.
    assembly: AssemblySnapshot,
    /// The derivatives the run carries.
    tangents: Option<PointState>,
}

impl TransientSolver<'_> {
    /// The solution as the Newton solver holds it (empty with no unknown), as `snapshot` reads it.
    pub(crate) fn device_solution(&self) -> &[f64] {
        self.solver.current_guess().and_then(|guess| guess.to_slice()).unwrap_or(&[])
    }

    /// What operating-point variable `name` of instance `instance` gave at the last accepted solution (ABI §6.5).
    pub(crate) fn device_variable(&self, instance: &str, name: &str) -> Option<VariableReading<'_>> {
        self.system.circuit.abi.analog.variable(instance, name).map(VariableValue::reading)
    }

    /// The flow of term `term` of instance `instance` at the last accepted solution; `None` for a term the circuit does
    /// not have, and before the terms are evaluated there.
    pub(crate) fn device_flow(&self, instance: &str, term: &str) -> Option<f64> {
        self.terms_evaluated.then(|| self.system.circuit.abi.analog.accepted_flow(instance, term, false)).flatten()
    }

    /// Whether the run evaluates the analog functions (a circuit of devices may have no unknown, and nothing of theirs to read).
    pub(crate) fn device_has_unknowns(&self) -> bool {
        self.system.circuit.evaluates_analog(self.system.context.reads_variables)
    }

    /// Whether the analog functions are evaluated for the variables the host reads alone.
    pub(crate) fn device_only_observes(&self) -> bool {
        !self.system.circuit.evaluates_analog(false)
    }

    /// Whether a variable the host may read moves with the time.
    pub(crate) fn device_variables_read_time(&self) -> bool {
        self.system.circuit.abi.analog.variables_read_time()
    }

    /// Evaluates the variables the host reads again at the last operating-point solution, on the discrete values as they stand.
    pub(crate) fn device_refresh_variables(&mut self, run: &DeviceRun) -> crate::circuit::result::Result<()> {
        let Some(x) = &run.op else { return Ok(()) };
        let amb = self.operating_point_ambient();
        self.device_bound().analog.refresh_variables(x.as_slice().unwrap_or_default(), amb)
    }

    /// What the functions read of the operating point a transient starts from.
    pub(super) fn operating_point_ambient(&self) -> SolveEnvironment {
        SolveEnvironment { time: self.options.start_time, is_static: true, equilibrium: true, ..self.system.ambient() }
    }

    /// One equilibrium round of the transient's operating point: the DC solve
    /// with the circuit's nodes held, started from each pin's `init` (the first round)
    /// or from the last round's solution; then the assembly accepts it.
    pub(crate) fn device_op_round(
        &mut self,
        run: &mut DeviceRun,
    ) -> crate::circuit::result::Result<(ndarray::Array1<f64>, SolveEnvironment)> {
        let guess: Vec<InitialValue<AnalogReference, f64>> = match &run.op {
            None => self.held_values(),
            Some(x) => self.system.circuit.netlist().initial_values(&self.values_of(x)),
        };
        let x = {
            // The session's context: its gmin, the one the transient's reactions read, and its
            // tolerances.
            let mut context = self.system.context.clone();
            context.cancel = self.cancel_flag();
            let held = HeldNodes::new(self.system.circuit.abi.initial_holds());
            let mut dc = DcSolver::holding(self.system.circuit, context, held)?;
            dc.system.time = self.options.start_time;
            dc.apply_initial_conditions(guess);
            let solved = dc.equilibrium(true);
            if let (Some(gradients), Ok(solution)) = (&mut self.gradients, &solved) {
                gradients.solved_equilibrium(dc.solved_equilibrium(solution));
            }
            solved?
        };
        run.op = Some(x.clone());
        Ok((x, self.operating_point_ambient()))
    }

    /// The solution vector `x` by variable, as a DC result holds it.
    pub(super) fn values_of(&self, x: &ndarray::Array1<f64>) -> HashMap<std::sync::Arc<piperine_analog_solver::netlist::AnalogVariable>, f64> {
        let mut values = HashMap::new();
        for reference in self.system.circuit.netlist().all_references() {
            if let Some(i) = reference.index() {
                values.insert(reference.variable().clone(), x[i]);
            }
        }
        values
    }

    /// After the operating point: its solution seeds the history rows as
    /// `compute_initial_conditions` does, and the start is recorded.
    pub(crate) fn device_begin(&mut self, run: &mut DeviceRun) -> crate::circuit::result::Result<()> {
        if let Some(x) = run.op.take() {
            let iv_dc = self.system.circuit.netlist().initial_values(&self.values_of(&x));
            let held = self.held_values();
            self.push_initial(iv_dc.clone())?;
            self.push_initial(iv_dc)?;
            if !held.is_empty() {
                self.push_initial(held.clone())?;
                self.push_initial(held)?;
            }
            if !self.initial_conditions.is_empty() {
                self.push_initial(self.initial_conditions.clone())?;
                self.push_initial(self.initial_conditions.clone())?;
            }
            self.begin_gradients()?;
        }
        self.terms_evaluated = true;
        self.device_record_start(run)?;
        Ok(())
    }

    /// The derivatives of the start: those of the operating point, and 0 of an unknown whose start the host gave.
    fn begin_gradients(&mut self) -> crate::circuit::result::Result<()> {
        let Some(gradients) = &mut self.gradients else { return Ok(()) };
        let given: Vec<usize> = self.initial_conditions.iter().filter_map(|initial| initial.reference.index()).collect();
        let solution = self.solver.current_guess().map(|guess| guess.to_vec()).unwrap_or_default();
        let ambient = SolveEnvironment { time: self.options.start_time, is_static: true, equilibrium: true, ..self.system.ambient() };
        gradients.begin(&solution, ambient, &given, &mut self.system.circuit.abi.analog)
    }

    /// Differentiates the solve accepted last (`AnalogSide::differentiate`).
    pub(crate) fn device_differentiate(&mut self, solve: TangentSolve, due: Option<&[Motion]>) -> crate::circuit::result::Result<InstantMotion> {
        match &mut self.gradients {
            Some(gradients) => gradients.differentiate(solve, due, &mut self.system.circuit.abi.analog),
            None => Ok(InstantMotion::default()),
        }
    }

    /// Takes how the discrete values move from now on (`AnalogSide::take_motions`).
    pub(crate) fn device_take_motions(&mut self, changed: &[DeliveredChange], motions: &[Vec<SlotMotion>]) -> crate::circuit::result::Result<()> {
        self.gradients.as_mut().map_or(Ok(()), |gradients| gradients.take_slots(changed, motions))
    }

    /// The assembly before a solve, for the derivatives of the solve; `None` in a run asked for none.
    fn before_solve(&self) -> Option<AssemblySnapshot> {
        self.gradients.is_some().then(|| self.system.circuit.abi.analog.snapshot())
    }

    /// Keeps the solve just made for its derivatives: its stages at `times`, in order, the last being the newest row of the
    /// Newton history.
    fn keep_solve(&mut self, before: Option<AssemblySnapshot>, times: &[(TrBdf2Phase, f64)]) {
        let (Some(gradients), Some(mut before)) = (&mut self.gradients, before) else { return };
        before.take_input_jumps(&self.system.circuit.abi.analog);
        let rows = self.solver.state();
        let stage = |(position, (phase, time)): (usize, &(TrBdf2Phase, f64))| {
            let solution = rows.view(times.len() - 1 - position).map(|row| row.to_vec()).unwrap_or_default();
            SolvedStage { phase: *phase, time: *time, solution }
        };
        let system = &self.system;
        gradients.solved_step(SolvedStep {
            before,
            time_step: system.time_step,
            prev_time_step: system.prev_time_step,
            jump: system.jump,
            ambient: system.ambient(),
            stages: times.iter().enumerate().map(stage).collect(),
        });
    }

    /// The start is recorded, and the crossings the host waits for are counted from it.
    pub(super) fn device_record_start(&mut self, run: &mut DeviceRun) -> crate::circuit::result::Result<()> {
        let waited = self.crossing_values_here(run, &run.host_crossings)?;
        run.host_crossings.follow(&waited);
        let start_time = self.options.start_time;
        run.time_loop.pulse_watch = self.watch_pulses(run.time_loop.since_start(run.time_loop.current_time));
        if self.options.keep == Keep::Every && start_time >= self.options.record_from {
            run.steps.push(self.snapshot(start_time));
            // the start follows the operating point (or the captured step a shot re-enters from), already accepted
            self.keep_variables(&mut run.steps, start_time);
            self.keep_terms(&mut run.steps, start_time);
        }
        self.solver.reset_iteration_counter();
        Ok(())
    }

    /// The watch of a fast run's nodes from `time`, where it starts; `None` for a normal run.
    fn watch_pulses(&self, time: f64) -> Option<Box<PulseWatch>> {
        let window = self.options.truncation_floor();
        let solution = self.solver.current_guess().filter(|_| window > 0.0)?.to_vec();
        // the nodes the design names, in the order of their places so that the first pulse does not depend on a hash
        let mut places: Vec<usize> = self.system.circuit.abi.names.node_unknowns.keys().copied().collect();
        places.sort_unstable();
        Some(Box::new(PulseWatch::new(places.into(), window, time, &solution)))
    }

    /// Re-entry from a captured step instead of an operating point (the PSS
    /// shooting seam), as `apply_reentry_state` does for elements: the
    /// assembly's histories and limit states come back, the captured solution
    /// seeds both history rows (no DC solve, no device or user seed), and the
    /// start is recorded. Returns the continuous values reactions read there.
    pub(crate) fn device_resume(
        &mut self,
        run: &mut DeviceRun,
        step: &TransientStep,
        state: &crate::circuit::result::ReentryState,
    ) -> crate::circuit::result::Result<Vec<f64>> {
        self.device_bound().analog.restore(&state.assembly);
        // The captured step's own solution: the Newton history, the time loop and the step
        // controller continue from where the continuous run stood. A shooting analysis
        // re-enters from a solution of its own with the state of another step: that run starts
        // from its solution as a restart, its histories rewritten to it.
        let analog = &state.analog;
        let own = self.system.circuit.netlist().all_references().iter().all(|reference| {
            let Some(i) = reference.index() else { return true };
            step.get(reference.variable().clone()).is_none_or(|value| {
                analog.newton().latest().is_some_and(|row| row[i].to_bits() == value.to_bits())
            })
        });
        if own {
            self.solver.restore_state(analog.newton().clone());
            run.last_time_step = analog.last_time_step();
            run.time_loop.time_step = analog.time_step();
            run.time_loop.last_step_accepted = analog.last_step_accepted();
            run.time_loop.next_step = analog.next_step();
            self.system.prev_time_step = analog.prev_time_step();
            self.system.last_read_jump = analog.last_read_jump();
            self.stepper.resume(analog.stepper());
            self.evaluate_recorded_terms()?;
        } else {
            let ivs: Vec<InitialValue<AnalogReference, f64>> = self
                .system
                .circuit
                .netlist()
                .all_references()
                .into_iter()
                .filter_map(|reference| {
                    step.get(reference.variable().clone()).map(|value| InitialValue { reference: reference.clone(), value })
                })
                .collect();
            self.push_initial(ivs.clone())?;
            self.keep_last_accepted()?;
            self.push_initial(ivs)?;
            self.terms_evaluated = true;
        }
        run.cap = state.cap;
        self.device_record_start(run)?;
        let x = self.solver.current_guess().map(|g| g.to_vec()).unwrap_or_default();
        Ok(self.device_bound().analog.samples(&x))
    }

    /// Gives the terms that keep their last accepted value the one they have at the start a run restarts from.
    fn keep_last_accepted(&mut self) -> crate::circuit::result::Result<()> {
        let x = self.device_solution().to_vec();
        let ambient = SolveEnvironment { time: self.options.start_time, is_static: true, equilibrium: true, ..self.system.ambient() };
        self.device_bound().analog.keep_last_accepted(&x, ambient)?;
        Ok(())
    }

    /// Evaluates the terms at the captured solution a run re-enters from, when the run records any: no solve does it
    /// before the start is recorded. A run that records none evaluates nothing here.
    fn evaluate_recorded_terms(&mut self) -> crate::circuit::result::Result<()> {
        if self.options.record_terms.is_empty() {
            return Ok(());
        }
        let x = self.device_solution().to_vec();
        let ambient = SolveEnvironment { time: self.options.start_time, ..self.system.ambient() };
        self.device_bound().analog.evaluate(&x, ambient)?;
        self.terms_evaluated = true;
        Ok(())
    }

    /// The re-entry state of this run's first recorded step, at the start.
    pub(crate) fn device_mark_start(&mut self, run: &mut DeviceRun, digital: piperine_digital_solver::engine::EngineCheckpoint, nets: Vec<Vec<u8>>) {
        if !self.options.reenters_every_step() || run.steps.len() != 1 {
            return;
        }
        let state = self.device_reentry_state(run, digital, nets);
        run.steps[0].set_reentry(Some(state));
    }

    /// The re-entry state of the step accepted last, taken at the top of the
    /// next step (its instant ran and its boundary was delivered, nothing has
    /// moved since): the discrete side's settled state, the assembly's and the
    /// step bound. A step already carrying one, or a time not recorded, is left.
    pub(crate) fn device_capture(&mut self, run: &mut DeviceRun, digital: piperine_digital_solver::engine::EngineCheckpoint, nets: Vec<Vec<u8>>) {
        let due = self.options.reenters_every_step() && run.steps.last().is_some_and(|s| s.reentry().is_none() && s.time() == run.time_loop.since_start(run.time_loop.current_time));
        if due {
            let state = self.device_reentry_state(run, digital, nets);
            run.steps.last_mut().expect("a recorded step").set_reentry(Some(state));
        }
    }

    /// The re-entry state of the step accepted last: the discrete side's `digital` checkpoint and
    /// `nets`, the assembly's snapshot, the step bound and the analog time loop.
    pub(super) fn device_reentry_state(
        &mut self,
        run: &DeviceRun,
        digital: piperine_digital_solver::engine::EngineCheckpoint,
        nets: Vec<Vec<u8>>,
    ) -> std::sync::Arc<crate::circuit::result::ReentryState> {
        let assembly = self.device_bound().analog.snapshot();
        let nets = std::sync::Arc::new(crate::circuit::result::DigitalNets::new(run.net_names.clone(), nets).with_records(run.net_records.clone()).with_params(run.net_params.clone()));
        let analog = self.analog_resume(run);
        std::sync::Arc::new(crate::circuit::result::ReentryState { digital, nets, assembly, cap: run.cap, analog })
    }

    /// The analog time loop as it stands between two steps.
    pub(super) fn analog_resume(&self, run: &DeviceRun) -> crate::circuit::result::AnalogResume {
        crate::circuit::result::AnalogResume::new(
            self.solver.state_snapshot(),
            run.time_loop.time_step,
            self.system.prev_time_step,
            run.last_time_step,
            run.time_loop.last_step_accepted,
            run.time_loop.next_step,
            self.system.last_read_jump,
            self.stepper.memory(),
        )
    }

    /// One step to `to`. The protocol puts every step's end on the tick grid;
    /// a step that is not a landing ends at this side's own proposal, which
    /// lies within one tick of `to`, so the time grid is the controller's.
    /// The step whose target is the stop ends at the stop itself, bit for bit,
    /// as a landing ends at its tick: a sum of controller steps falls ulps short.
    pub(crate) fn device_attempt(
        &mut self,
        run: &mut DeviceRun,
        to: f64,
        landing: bool,
    ) -> crate::circuit::result::Result<crate::protocol::AttemptOutcome> {
        use crate::protocol::AttemptOutcome;
        if let Some(e) = run.failed.take() {
            return Err(e);
        }
        run.attempts += 1;
        let t_next = Self::target_time(run, to, landing);
        let prediction = self.predict(run, t_next)?;
        let before = self.before_solve();
        let st = &mut run.time_loop;
        let told = st.since_start(t_next);
        let outcome = self.execute_time_step(st.origin, st.current_time, prediction.time_step_actual, st.last_step_accepted, told);
        if let Ok(Some(snapshot)) = outcome {
            let kind = prediction.kind;
            let assessment = self.assess_step(&prediction, run.sample_point);
            // The floor rule, ngspice's (`dctran.c`, "Timestep too small"): nothing smaller than
            // `dt_min` is tried, so an attempt already at it that only fails the truncation test
            // is accepted and counted; a Newton failure there ends the run (below).
            let over_error_at_floor = !assessment.accept && self.is_at_floor(run, &prediction);
            if assessment.accept || over_error_at_floor {
                let (origin, start, length) = (run.time_loop.origin, run.time_loop.current_time, prediction.time_step_actual);
                self.keep_solve(before, &[(TrBdf2Phase::Trapezoidal, origin + (start + TrBdf2::GAMMA * length)), (TrBdf2Phase::Bdf2, origin + (start + length))]);
                run.pending = Some(PendingStep { prediction, snapshot, milne: assessment.milne, over_error_at_floor, untested: assessment.untested });
                // §17.3 rule 8: a step that reads a jump does not locate its crossings.
                if run.locates && !kind.reads_jump()
                    && let Some(landing) = self.device_locate(run, t_next)?
                {
                    return Ok(AttemptOutcome::LandedEarlier(landing));
                }
                return Ok(AttemptOutcome::Converged);
            }
            self.trace_rejection(run, &prediction, assessment.milne);
            self.cut_after_failure(run, &prediction, RefusingTest::Truncation);
            return Ok(AttemptOutcome::Rejected);
        }
        // A Newton failure: ngspice cuts the step to an eighth; one that would fall to the floor is
        // retaken there once, and the attempt at the floor that fails again is "Timestep too small".
        let spent = self.cut_after_failure(run, &prediction, RefusingTest::Newton);
        if spent && let Err(e) = outcome {
            run.failed = Some(run.floor_error(e, t_next, prediction.kind.reads_jump()));
        }
        Ok(AttemptOutcome::Rejected)
    }

    /// What the step to `t_next` is expected to be, and the jump position the system reads it from. A step that does not
    /// advance is the solver's error.
    fn predict(&mut self, run: &mut DeviceRun, t_next: f64) -> crate::circuit::result::Result<StepPrediction> {
        run.attempted = t_next;
        let st = &mut run.time_loop;
        if t_next <= st.current_time {
            // A zero-length step integrates nothing (a `DDT` stamps no companion
            // at `h <= 0`): never attempted, never accepted.
            let [to, from] = Seconds::apart(st.origin + t_next, st.origin + st.current_time);
            return Err(piperine_analog_solver::error::AnalogError::simple(
                piperine_analog_solver::error::SolverDomain::Transient,
                format!("a step to t = {to} does not advance from t = {from}"),
            ));
        }
        let prediction = StepPrediction {
            time_next: t_next,
            time_step_actual: t_next - st.current_time,
            time_step_proposed: st.time_step,
            kind: if run.retaking { StepKind::Retake } else { st.next_step },
        };
        self.system.jump = if st.next_step.reads_jump() {
            JumpPosition::Reads
        } else if self.system.last_read_jump {
            JumpPosition::After
        } else {
            JumpPosition::None
        };
        Ok(prediction)
    }

    /// The numbers of the stretch once its attempts have used `max_steps` up; none before, or while a failure waits to be
    /// reported.
    pub(crate) fn device_exhausted_budget(&self, run: &DeviceRun) -> Option<StepBudget> {
        if run.failed.is_some() || run.attempts < self.options.max_steps {
            return None;
        }
        let st = &run.time_loop;
        let stretch = st.stretch;
        Some(StepBudget {
            attempts: self.options.max_steps,
            time: st.since_start(st.current_time),
            start: stretch.from,
            stop: self.options.stop_time,
            continued: stretch.from > self.options.start_time,
            time_step: st.time_step,
            smallest_time_step: if stretch.smallest_time_step.is_finite() { stretch.smallest_time_step } else { 0.0 },
            accepted: st.steps_accepted - stretch.accepted,
            rejected: st.steps_rejected() - stretch.rejected,
            floor_hits: st.min_time_step_floor_hits - stretch.floor_hits,
            floor_accepts: st.floor_accepts - stretch.floor_accepts,
        })
    }

    /// The time of the step toward `to`: the stop when `to` is the stop's tick, a landing there included (§15: an
    /// instant due on that tick reads the solution at the stop itself); `to` itself on any other landing; else the
    /// controller's own proposal when it lies within a tick of `to`.
    fn target_time(run: &DeviceRun, to: f64, landing: bool) -> f64 {
        let last = StopTick::new(run.time_loop.stop_instant, TickResolution { seconds_per_tick: run.sample_point });
        if last.reaches(to, last.seconds()) {
            run.time_loop.stop
        } else if landing {
            to
        } else if run.locates {
            // A design with a `CROSS` watch steps on the tick grid: a located crossing lands
            // on a tick (§15 T4). No parity oracle has one, so the deviation below stays theirs.
            to
        } else if (run.proposed - to).abs() < run.sample_point {
            run.proposed
        } else {
            to
        }
    }

    /// Accepts the converged attempt: `accept_step`'s bookkeeping without the
    /// old discrete engine; the restart comes with `device_deliver`.
    pub(crate) fn device_accept(&mut self, run: &mut DeviceRun) -> crate::circuit::result::Result<crate::protocol::AcceptedSolution> {
        let PendingStep { prediction, snapshot, milne, over_error_at_floor, untested } =
            run.pending.take().expect("accept follows a converged attempt");
        run.retaking = false;
        run.undo = Some(AcceptUndo {
            time_loop: run.time_loop.clone(),
            prev_time_step: self.system.prev_time_step,
            last_read_jump: self.system.last_read_jump,
            steps: run.steps.len(),
            cap: run.cap,
            retaken: run.retaken,
            delivered: run.delivered.clone(),
            last_time_step: run.last_time_step,
            stepper: self.stepper.memory(),
            host_crossings: run.host_crossings.clone(),
        });
        let StepPrediction { time_next: t_next, time_step_actual: dt_actual, time_step_proposed: dt_proposed, kind, .. } = prediction;
        let st = &mut run.time_loop;
        st.steps_accepted += 1;
        st.jump_steps += usize::from(kind.reads_jump());
        st.steps_at_max_step += usize::from(dt_actual + run.sample_point >= self.options.max_time_step);
        st.floor_accepts += usize::from(over_error_at_floor);
        st.last_step_accepted = true;
        st.min_time_step_seen = st.min_time_step_seen.min(dt_actual);
        st.stretch.smallest_time_step = st.stretch.smallest_time_step.min(dt_actual);
        st.max_time_step_seen = st.max_time_step_seen.max(dt_actual);
        let x = self.solver.current_guess().map(|g| g.to_vec()).unwrap_or_default();
        self.count_fast(run, dt_actual, t_next, &x, untested);
        let amb = SolveEnvironment { time: run.time_loop.since_start(t_next), ..self.system.ambient() };
        let (mut accepted, cap) = self.device_bound().accepted(&x, amb)?;
        let waited = self.crossing_values(&run.host_crossings, &x, amb)?;
        accepted.host_crossings = run.host_crossings.accept(&waited);
        run.cap = cap;
        let st = &mut run.time_loop;
        self.terms_evaluated = true;
        self.record_step(&mut run.steps, st.since_start(t_next), snapshot);
        self.keep_variables(&mut run.steps, run.time_loop.since_start(t_next));
        self.keep_terms(&mut run.steps, run.time_loop.since_start(t_next));
        let st = &mut run.time_loop;
        st.accept(t_next);
        self.system.prev_time_step = dt_actual;
        self.system.last_read_jump = st.next_step.reads_jump();
        // A design that locates crossings ends a step on the tick below the controller's
        // proposal: the controller grows from its proposal, or a step of a few ticks would
        // round down to the same tick forever.
        let grown_from = if run.locates && (run.proposed - t_next).abs() < run.sample_point {
            dt_actual + (run.proposed - t_next)
        } else {
            dt_actual
        };
        st.time_step = self.propose_time_step(milne, grown_from, dt_proposed, kind, false);
        // A step retaken toward a crossing is short for the crossing's sake, not the error's:
        // the next step starts from the controller's step before the retake.
        if let Some(before) = run.retaken.take() {
            st.time_step = st.time_step.max(before);
        }
        st.next_step = StepKind::Ordinary;
        run.delivered.clear();
        run.last_time_step = dt_actual;
        Ok(accepted)
    }

    /// What a fast run did not check in the step of `length` seconds it accepts at `t_next` with the solution `x`, taken
    /// under the `CAP` the run still holds, and the pulses its points show. A normal run counts nothing.
    fn count_fast(&self, run: &mut DeviceRun, length: f64, t_next: f64, x: &[f64], untested: bool) {
        let floor = self.options.truncation_floor();
        if floor > 0.0 {
            let tick = run.sample_point;
            let time_loop = &mut run.time_loop;
            // decided in ticks: far from t = 0 a length in seconds is off by a good part of one
            let resolution = TickResolution { seconds_per_tick: tick };
            let ticks = |seconds: f64| resolution.count(seconds).round();
            let short = ticks(t_next) - ticks(time_loop.current_time) + 1.0 < ticks(floor);
            time_loop.fast.count(length, short, floor, run.cap, untested);
            let time = time_loop.since_start(t_next);
            if let Some(pulse_watch) = &mut time_loop.pulse_watch {
                let point = AcceptedPoint { time, solution: x, short, tick };
                pulse_watch.take(point, &self.system.context.tolerances, &mut time_loop.fast);
            }
        }
    }

    /// Takes back the last `device_accept`: the time loop, the controller and the recorded step
    /// are as the attempt found them, so the same step can be attempted again (§15.2 rule 4).
    /// The solution history and the assembly come back with `device_restore`.
    pub(crate) fn device_revoke_acceptance(&mut self, run: &mut DeviceRun) {
        let undo = run.undo.take().expect("a retake follows an acceptance");
        run.retaking = true;
        run.time_loop = undo.time_loop;
        self.system.prev_time_step = undo.prev_time_step;
        self.system.last_read_jump = undo.last_read_jump;
        run.steps.truncate(undo.steps);
        run.cap = undo.cap;
        run.retaken = undo.retaken;
        run.delivered = undo.delivered;
        run.last_time_step = undo.last_time_step;
        run.host_crossings = undo.host_crossings;
        self.stepper.resume(undo.stepper);
    }

    /// The zero-width solve of docs/spec §15.2 rule 4 at the last accepted time `t`, on the discrete
    /// values delivered since: one backward-Euler solve from the solution at `t` over
    /// `ZERO_WIDTH_TICKS` of a tick, a width no tick tells from zero, with the time kept at `t`.
    /// Each `ddt` state is held to within that width times its derivative, so no integrand gains
    /// area, and a constraint the delivered values force (an `idt` held at its `ic`) moves its
    /// state there, the sum over each cut it closes conserved as in the step that reads a jump.
    /// The solution replaces the recorded one at `t` and is the history the next step starts
    /// from, which reads a jump. `None`: Newton did not converge.
    pub(crate) fn device_zero_width(
        &mut self,
        run: &mut DeviceRun,
    ) -> crate::circuit::result::Result<Option<crate::protocol::AcceptedSolution>> {
        let time = run.time_loop.since_start(run.time_loop.current_time);
        self.system.phase = TrBdf2Phase::Trapezoidal;
        self.system.time_step = Self::ZERO_WIDTH_TICKS * run.sample_point / TrBdf2::GAMMA;
        self.system.prev_time_step = 0.0;
        self.system.jump = JumpPosition::Reads;
        self.system.time = time;
        let before = self.before_solve();
        if self.solve_stage().is_err() {
            return Ok(None);
        }
        self.keep_solve(before, &[(TrBdf2Phase::Trapezoidal, time)]);
        if run.steps.last().is_some_and(|step| step.time() == time) {
            run.steps.pop();
        }
        let snapshot = self.snapshot(time);
        self.record_step(&mut run.steps, time, snapshot);
        let x = self.solver.current_guess().map(|g| g.to_vec()).unwrap_or_default();
        let amb = SolveEnvironment { time, ..self.system.ambient() };
        let (mut accepted, cap) = self.device_bound().accepted(&x, amb)?;
        let waited = self.crossing_values(&run.host_crossings, &x, amb)?;
        accepted.host_crossings = run.host_crossings.accept(&waited);
        self.keep_variables(&mut run.steps, time);
        self.terms_evaluated = true;
        self.keep_terms(&mut run.steps, time);
        run.cap = cap;
        run.time_loop.next_step = StepKind::ReadsJump;
        Ok(Some(accepted))
    }

    /// The width of a zero-width solve, in ticks.
    pub(super) const ZERO_WIDTH_TICKS: f64 = 1e-6;

    /// The analog copy takes the boundary; after a jump the next step starts
    /// first-order (`prev_h = 0`) and is sized and tested by the
    /// jump rule (§15.2 rule 6), as after a scheduled set; after a host write it is also
    /// `1e-3` of the last step, floored at `dt_min`.
    pub(crate) fn device_deliver(
        &mut self,
        run: &mut DeviceRun,
        boundary: &[crate::protocol::DeliveredChange],
        restart: crate::protocol::Restart,
    ) {
        use crate::protocol::Restart;
        let bound = &mut self.system.circuit.abi;
        for b in boundary {
            bound.analog.set_discrete(b.slot.0, &b.bytes);
        }
        run.delivered = match restart {
            Restart::None => Vec::new(),
            Restart::Integrator | Restart::IntegratorSettled | Restart::IntegratorSmall => boundary
                .iter()
                .filter_map(|b| bound.names.slot_nets.get(b.slot.position()))
                .filter_map(|net| run.net_names.get(net.0 as usize).cloned())
                .collect(),
        };
        match restart {
            Restart::None => {}
            Restart::Integrator => {
                self.system.prev_time_step = 0.0;
                run.time_loop.next_step = StepKind::ReadsJump;
            }
            Restart::IntegratorSettled => {
                self.system.prev_time_step = 0.0;
                // a jump delivered at the same time already asks for the cut
                if self.system.last_read_jump && run.time_loop.next_step != StepKind::ReadsJump {
                    run.time_loop.next_step = StepKind::ReadsJumpInTurn;
                } else {
                    run.time_loop.next_step = StepKind::ReadsJump;
                }
            }
            Restart::IntegratorSmall => {
                self.system.prev_time_step = 0.0;
                run.time_loop.time_step = (Self::HOST_RESTART_FRACTION * run.last_time_step).max(self.options.min_time_step).max(self.options.truncation_floor());
                run.time_loop.next_step = StepKind::ReadsJump;
            }
        }
    }

    /// A checkpoint of the analog side: the Newton history, the assembly's and the derivatives of a run that carries some.
    /// It is written over the last one released, when there is one.
    pub(crate) fn device_mark(&mut self) -> DeviceMark {
        let analog = &self.system.circuit.abi.analog;
        let tangents = self.gradients.as_ref().map(|gradients| gradients.state().clone());
        match self.released_mark.take() {
            Some(mut mark) => {
                let DeviceMark { newton, assembly, tangents: kept_tangents } = &mut mark;
                newton.clone_from(self.solver.state());
                analog.snapshot_into(assembly);
                *kept_tangents = tangents;
                mark
            }
            None => DeviceMark { newton: self.solver.state_snapshot(), assembly: analog.snapshot(), tangents },
        }
    }

    /// Keeps the buffers of `mark`, which nothing restores any more, for the next one.
    pub(crate) fn device_release(&mut self, mark: DeviceMark) {
        self.released_mark = Some(mark);
    }

    /// Puts the analog side back at the checkpoint `mark`.
    pub(crate) fn device_restore(&mut self, mark: &DeviceMark) {
        self.solver.restore_state_from(&mark.newton);
        if let (Some(gradients), Some(state)) = (&mut self.gradients, &mark.tangents) {
            gradients.restore(state);
        }
        let bound = &mut self.system.circuit.abi;
        bound.analog.restore(&mark.assembly);
    }

    /// The bound circuit the analog side stamps.
    pub(crate) fn device_bound(&mut self) -> &mut crate::circuit::bind::BindBound {
        &mut self.system.circuit.abi
    }
}

impl DeviceRun {
    /// The Newton failure `error` of the attempt to `time`, which is at the
    /// step floor: `E0508`, or `E0504` when it is the first step after a
    /// delivery under a restart (it reads a jump), naming the nets delivered.
    /// A failure with a code of its own (singular, non-finite) keeps it.
    pub(super) fn floor_error(
        &self,
        error: piperine_analog_solver::error::AnalogError,
        time: f64,
        reads_a_jump: bool,
    ) -> piperine_analog_solver::error::AnalogError {
        use piperine_analog_solver::error::{AnalogError, RunCode, SolverDomain};
        let AnalogError::Run(run) = &error else { return error };
        if run.code != RunCode::E0505 {
            return error.with_time(time);
        }
        let (code, what) = if reads_a_jump && !self.delivered.is_empty() {
            (
                RunCode::E0504,
                format!(
                    "the step after a jump fails at the smallest step; it reads the delivery of {}",
                    self.delivered.join(", ")
                ),
            )
        } else {
            (RunCode::E0508, "the step fails at the smallest step".to_string())
        };
        AnalogError::run(code, SolverDomain::Transient, format!("{what} ({})", run.detail))
            .with_time(time)
            .with_unknowns(run.unknowns.clone())
    }

    /// The stop of the run, on its own clock.
    pub(crate) fn stop(&self) -> f64 {
        self.time_loop.stop
    }

    /// What cut the proposal the last `device_propose` returned.
    pub(crate) fn proposal_bound(&self) -> ProposalBound {
        self.bound
    }

    /// The time of the last attempt, in seconds since the run's start.
    pub(crate) fn attempted(&self) -> f64 {
        self.time_loop.since_start(self.attempted)
    }

    /// The time of the last accepted step (the start before any), as the step records it.
    pub(crate) fn accepted_time(&self) -> f64 {
        self.time_loop.since_start(self.time_loop.current_time)
    }

    /// Whether the host waits on a crossing of a signal that has no unknown.
    pub(crate) fn waits_on_a_term(&self) -> bool {
        self.host_crossings.reads_a_term()
    }

    /// The tick a crossing estimated at `estimate` is landed on (§17.3 rule 3, §15): the
    /// estimate rounded up to a tick, and after the accepted time's tick. From a landing of its
    /// watch that missed again (`after_miss`, `MissedLanding`) with the estimate within `ttol` of
    /// it, the latest tick within `ttol` of the estimate, so that the step is long enough to move
    /// the solution across.
    pub(super) fn landing_tick(&self, estimate: f64, ttol: f64, after_miss: bool) -> f64 {
        let start = self.time_loop.current_time;
        let landing = (estimate / self.sample_point).ceil().max((start / self.sample_point).round() + 1.0);
        if after_miss && estimate - start < ttol {
            landing.max(((estimate + ttol) / self.sample_point).floor())
        } else {
            landing
        }
    }

    /// Moves the origin of this run's clock forward (`AnalogSide::rebase`): every time the run
    /// holds becomes seconds since the new origin, and what reads absolute time adds `origin.time`
    /// back. A step's history of times (`Located`) moves with them.
    pub(crate) fn rebase(&mut self, origin: crate::protocol::SideOrigin) {
        let moved = origin.moved;
        self.time_loop.rebase(moved, origin.time, origin.stop);
        self.proposed -= moved;
        self.attempted -= moved;
        let moved_ticks = (moved / self.sample_point).round();
        if let Some(missed) = &mut self.missed {
            missed.tick -= moved_ticks;
        }
        if let Some(located) = &mut self.located {
            located.from -= moved;
            located.landing -= moved_ticks;
            for (_, (time, _, _)) in &mut located.past {
                *time -= moved;
            }
        }
    }

    /// The smallest `CAP` of an accepted solution bounds the next step.
    pub(crate) fn set_cap(&mut self, cap: f64) {
        self.cap = cap;
    }
}
