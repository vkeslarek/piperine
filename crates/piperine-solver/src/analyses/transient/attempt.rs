//! The analog side of a transient of devices, as the owner protocol calls it: the operating point, re-entry, each attempt, its acceptance and the delivery of the discrete side's boundary.

use piperine_analog_solver::device::{SolveEnvironment, AssemblySnapshot, JumpPosition, Rising};
use piperine_analog_solver::netlist::AnalogReference;
use crate::analyses::dc::DcSolver;
use piperine_analog_solver::math::circular_array::CircularArrayBuffer2;
use piperine_analog_solver::math::integration::{TrBdf2, TrBdf2Phase};
use piperine_analog_solver::math::initial_value::InitialValue;
use crate::protocol::ProposalBound;
use crate::prelude::TransientStep;
use std::collections::HashMap;

use super::{Keep, TransientAnalysisOptions, TransientSolver, UicClamp};
use super::step_control::{StepControlRejection, StepKind, StepPrediction, TimeLoop};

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
    /// Attempts made (the `max_steps` budget).
    pub(super) attempts: usize,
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
    /// The circuit has a `CROSS` watch: every step ends on its tick and a crossing is located.
    pub(super) locates: bool,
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
    /// The smallest step at which every chain of derivatives keeps the bound on its rounding within half its
    /// tolerance (§17.2 Resolution "a derivative of a derivative", rule 4); 0 in a circuit with none.
    pub(super) chain_floor: f64,
    /// A Newton failure cut the step being attempted, since the last acceptance.
    pub(super) newton_cut: bool,
}

impl DeviceRun {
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
            op: None,
            failed: None,
            delivered: Vec::new(),
            sample_point,
            cap: f64::INFINITY,
            net_names,
            net_records: std::sync::Arc::from([]),
            locates,
            located: None,
            missed: None,
            retaken: None,
            undo: None,
            retaking: false,
            chain_floor: 0.0,
            newton_cut: false,
        }
    }
}

/// What `device_accept` changes in the run, kept so `device_revoke_acceptance` can put it back: the time
/// loop, the step controller's memory and the bookkeeping beside them.
pub(super) struct AcceptUndo {
    pub(super) time_loop: TimeLoop,
    pub(super) prev_time_step: f64,
    pub(super) last_read_jump: bool,
    pub(super) uic_hold: bool,
    pub(super) steps: usize,
    pub(super) cap: f64,
    pub(super) retaken: Option<f64>,
    pub(super) delivered: Vec<String>,
    pub(super) last_time_step: f64,
    pub(super) stepper: piperine_analog_solver::convergence::StepperMemory,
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
}

/// A checkpoint of the analog side: the Newton history and the assembly's.
pub(crate) type DeviceMark = (CircularArrayBuffer2<f64>, AssemblySnapshot);

impl TransientSolver<'_> {
    /// The solution as the Newton solver holds it (empty with no unknown), as `snapshot` reads it.
    pub(crate) fn device_solution(&self) -> &[f64] {
        self.solver.current_guess().and_then(|guess| guess.to_slice()).unwrap_or(&[])
    }

    /// The bytes of operating-point variable `name` of instance `instance` at the last accepted solution (ABI §6.5).
    pub(crate) fn device_variable(&self, instance: &str, name: &str) -> Option<&[u8]> {
        self.system.circuit.abi.analog.var(instance, name)
    }

    /// Whether the circuit has an analog unknown (a circuit of devices may have none).
    pub(crate) fn device_has_unknowns(&self) -> bool {
        self.system.circuit.netlist().max_index().is_some()
    }

    /// One equilibrium round of the transient's operating point: the DC plan
    /// with the hold clamps, started from each pin's `init` (the first round)
    /// or from the last round's solution; then the assembly accepts it.
    pub(crate) fn device_op_round(
        &mut self,
        run: &mut DeviceRun,
    ) -> crate::circuit::result::Result<(ndarray::Array1<f64>, SolveEnvironment)> {
        let uic_clamps: Vec<UicClamp> = self
            .initial_seeds()
            .into_iter()
            .filter_map(|(plus, minus, ic)| plus.map(|plus| UicClamp { plus, minus, initial_condition: ic }))
            .collect();
        let guess: Vec<InitialValue<AnalogReference, f64>> = match &run.op {
            None => uic_clamps
                .iter()
                .filter(|c| c.minus.is_none())
                .map(|c| InitialValue { reference: c.plus.clone(), value: c.initial_condition })
                .collect(),
            Some(x) => self.system.circuit.netlist().initial_values(&self.values_of(x)),
        };
        let x = {
            // The session's context: its gmin, the one the transient's reactions read, and its
            // tolerances.
            let context = self.system.context.clone();
            // The operating point iterates with the transient's own plan (its Newton strategy and
            // homotopies); the plan comes back whatever the solve returned.
            let plan = std::mem::take(&mut self.plan);
            let mut dc = DcSolver::new(self.system.circuit, context)?.with_plan(plan);
            dc.system.uic_clamps = uic_clamps.clone();
            dc.system.time = self.options.start_time;
            dc.apply_initial_conditions(guess);
            let solved = dc.equilibrium(true);
            self.plan = dc.into_plan();
            solved?
        };
        self.system.uic_clamps = uic_clamps;
        run.op = Some(x.clone());
        let amb = SolveEnvironment { time: self.options.start_time, is_static: true, ..self.system.ambient() };
        Ok((x, amb))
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
        self.system.uic_hold = false;
        if let Some(x) = run.op.take() {
            let iv_dc = self.system.circuit.netlist().initial_values(&self.values_of(&x));
            let device_ic = self.device_initial_conditions(&iv_dc);
            self.push_initial(iv_dc.clone())?;
            self.push_initial(iv_dc)?;
            if !device_ic.is_empty() {
                self.push_initial(device_ic.clone())?;
                self.push_initial(device_ic)?;
            }
            if !self.initial_conditions.is_empty() {
                self.push_initial(self.initial_conditions.clone())?;
                self.push_initial(self.initial_conditions.clone())?;
            }
        }
        self.device_record_start(run);
        Ok(())
    }

    /// The start is recorded.
    pub(super) fn device_record_start(&mut self, run: &mut DeviceRun) {
        let start_time = self.options.start_time;
        if self.options.keep == Keep::Every && start_time >= self.options.record_from {
            run.steps.push(self.snapshot(start_time));
            // the start follows the operating point (or the captured step a shot re-enters from), already accepted
            self.keep_variables(&mut run.steps, start_time);
        }
        self.solver.reset_iteration_counter();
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
        self.system.uic_hold = false;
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
            run.time_loop.sets_just_applied = analog.restart_pending();
            self.system.prev_time_step = analog.prev_time_step();
            self.system.last_read_jump = analog.last_read_jump();
            self.plan.stepper_mut().resume(analog.stepper());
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
            self.push_initial(ivs)?;
        }
        run.cap = state.cap;
        self.device_record_start(run);
        let x = self.solver.current_guess().map(|g| g.to_vec()).unwrap_or_default();
        Ok(self.device_bound().analog.samples(&x))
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
        let due = self.options.reenters_every_step() && run.steps.last().is_some_and(|s| s.reentry().is_none() && s.time() == run.time_loop.origin + run.time_loop.current_time);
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
        let nets = std::sync::Arc::new(crate::circuit::result::DigitalNets::new(run.net_names.clone(), nets).with_records(run.net_records.clone()));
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
            run.time_loop.sets_just_applied,
            self.system.last_read_jump,
            self.plan.stepper().memory(),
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
        self.refuse_exhausted_budget(run)?;
        let t_next = Self::target_time(run, to, landing);
        let prediction = self.predict(run, t_next)?;
        let st = &mut run.time_loop;
        let outcome = self.execute_time_step(st.origin, st.current_time, prediction.time_step_actual, st.last_step_accepted);
        if let Ok(Some(snapshot)) = outcome {
            let kind = prediction.kind;
            let assessment = self.assess_step(&prediction);
            // The floor rule, ngspice's (`dctran.c`, "Timestep too small"): nothing smaller than
            // `dt_min` is tried, so an attempt already at it that only fails the truncation test
            // is accepted and counted; a Newton failure there ends the run (below).
            let over_error_at_floor = !assessment.accept && (self.is_at_floor(run, prediction.time_step_actual) || self.is_at_chain_floor(run, prediction.time_step_actual));
            if assessment.accept || over_error_at_floor {
                if self.chain_verdict(run, &prediction, landing)? {
                    self.retake_at_chain_floor(run);
                    return Ok(AttemptOutcome::Rejected);
                }
                run.pending = Some(PendingStep { prediction, snapshot, milne: assessment.milne, over_error_at_floor });
                // §17.3 rule 8: a step that reads a jump does not locate its crossings.
                if run.locates && !kind.reads_jump()
                    && let Some(landing) = self.device_locate(run, t_next)?
                {
                    return Ok(AttemptOutcome::LandedEarlier(landing));
                }
                return Ok(AttemptOutcome::Converged);
            }
            self.trace_rejection(run, &prediction, assessment.milne);
            self.cut_after_failure(run, &prediction, StepControlRejection::Truncation);
            return Ok(AttemptOutcome::Rejected);
        }
        // A Newton failure: ngspice cuts the step to an eighth; one that would fall to the floor is
        // retaken there once, and the attempt at the floor that fails again is "Timestep too small".
        let spent = self.cut_after_failure(run, &prediction, StepControlRejection::Newton);
        if spent && let Err(e) = outcome {
            run.failed = Some(run.floor_error(e, t_next, prediction.kind.reads_jump()));
        }
        Ok(AttemptOutcome::Rejected)
    }

    /// Tests the chains of derivatives at the converged attempt `prediction` (§17.2 Resolution "a derivative of a
    /// derivative", rules 2 to 4) and sets the run's chain floor. A first differentiation whose argument jumped in a
    /// step that read a jump stops the run with `E0512`: the derivative of its derivative is a Dirac. A chain whose
    /// rounding bound exceeds its tolerance, `reltol` of its magnitude plus the `vntol` of a potential or the
    /// `abstol` of a flow, asks for the attempt to be retaken at the step that brings the bound within half of it
    /// (`true`) when only the controller chose the attempt's size, and stops the run with `E0512` naming the cause
    /// that forced the size otherwise.
    fn chain_verdict(&mut self, run: &mut DeviceRun, prediction: &StepPrediction, landing: bool) -> crate::circuit::result::Result<bool> {
        use piperine_analog_solver::error::{AnalogError, RunCode, SolverDomain};
        let tolerances = self.system.context.tolerances.clone();
        let analog = &self.system.circuit.abi.analog;
        for chain in analog.chain_jumps() {
            let jump = chain.jump;
            let continuous = (tolerances.reltol * jump.magnitude + Self::JUMP_ROUNDINGS * jump.rounding).max(0.5 * jump.change.abs());
            if jump.jump.abs() > continuous {
                let detail = format!(
                    "the argument of term `{}` of `{}`, the first of a chain of two `ddt`s, jumps by {:e}: the derivative of its derivative is a Dirac, which a transient does not form",
                    chain.term, chain.instance, jump.jump
                );
                return Err(AnalogError::run(RunCode::E0512, SolverDomain::Transient, detail).with_time(self.system.time));
            }
        }
        let step = prediction.time_step_actual;
        let mut floor: f64 = 0.0;
        let mut exceeded = None;
        for chain in analog.chain_roundings() {
            let allowed = tolerances.reltol * chain.magnitude + if chain.branch { tolerances.vntol } else { tolerances.abstol };
            let target = 0.5 * allowed;
            let needed = if chain.bound <= target { step * (chain.bound / target).sqrt() } else { step * chain.bound / target };
            floor = floor.max(needed);
            if chain.bound > allowed && exceeded.is_none() {
                exceeded = Some((chain, allowed));
            }
        }
        let Some((chain, allowed)) = exceeded else {
            run.chain_floor = floor;
            return Ok(false);
        };
        let Some(cause) = self.forced_step_cause(run, prediction, landing) else {
            run.chain_floor = run.chain_floor.max(floor);
            return Ok(true);
        };
        let detail = format!(
            "the derivative of the chain of `ddt`s that ends in term `{}` of `{}` cannot be formed to the run's tolerance at a step of {:e} s, which {cause}: its rounding bound {:e} exceeds {:e}, and a step of {:e} s would keep it within",
            chain.term, chain.instance, step, chain.bound, allowed, floor
        );
        Err(AnalogError::run(RunCode::E0512, SolverDomain::Transient, detail).with_time(self.system.time))
    }

    /// How many times the rounding of its values a jump of a chain's argument must exceed, beside `reltol` of its
    /// magnitude, to be told from the rounding of a continuous value; it must also be more than half the step's
    /// whole change, which a continuous value's slope makes, however short the step.
    const JUMP_ROUNDINGS: f64 = 64.0;

    /// What forced the size of the attempt `prediction`, in words, or `None` when the step controller chose it
    /// alone: the user's largest step, a `bound_step` cap, the stop time, a landing on a crossing or a scheduled
    /// time, or a Newton failure that cut it.
    fn forced_step_cause(&self, run: &DeviceRun, prediction: &StepPrediction, landing: bool) -> Option<String> {
        if run.newton_cut {
            return Some("Newton's failures cut".to_string());
        }
        if landing || (prediction.time_next - run.proposed).abs() >= run.sample_point {
            return Some("a landing on a crossing or on a scheduled time forced".to_string());
        }
        match run.bound {
            ProposalBound::Controller => None,
            ProposalBound::MaxStep => Some(format!("the largest step `max_step` of {:e} s forced", self.options.max_time_step)),
            ProposalBound::Cap => Some(format!("a `bound_step` cap of {:e} s forced", run.cap)),
            ProposalBound::Stop => Some("the landing on the stop time forced".to_string()),
        }
    }

    /// Takes back the converged attempt that `chain_verdict` asked to retake: the next attempt starts from the
    /// chain floor, which the step controller keeps from then on.
    fn retake_at_chain_floor(&mut self, run: &mut DeviceRun) {
        let st = &mut run.time_loop;
        st.rejected_truncation += 1;
        st.last_step_accepted = false;
        st.time_step = run.chain_floor;
    }

    /// Whether an attempt of `step` is at the chain floor: within one tick of it.
    fn is_at_chain_floor(&self, run: &DeviceRun, step: f64) -> bool {
        run.chain_floor > 0.0 && step <= run.chain_floor + run.sample_point
    }

    /// Refuses a transient of a circuit whose chain of derivatives it cannot form (§17.2 Resolution "a derivative of
    /// a derivative", rules 3 and 6): `E0512`, naming the `ddt`. Its first attempt fails, before any step.
    fn refuse_chain(&self) -> crate::circuit::result::Result<()> {
        use piperine_analog_solver::error::{AnalogError, RunCode, SolverDomain};
        let Some(detail) = self.system.circuit.abi.analog.chain_refusal() else { return Ok(()) };
        Err(AnalogError::run(RunCode::E0512, SolverDomain::Transient, detail).with_time(self.system.time))
    }

    /// What the step to `t_next` is expected to be, and the jump position the system reads it from. A step that does not
    /// advance is the solver's error.
    fn predict(&mut self, run: &mut DeviceRun, t_next: f64) -> crate::circuit::result::Result<StepPrediction> {
        self.refuse_chain()?;
        run.attempted = t_next;
        let st = &mut run.time_loop;
        if t_next <= st.current_time {
            // A zero-length step integrates nothing (a `DDT` stamps no companion
            // at `h <= 0`): never attempted, never accepted.
            return Err(piperine_analog_solver::error::AnalogError::simple(
                piperine_analog_solver::error::SolverDomain::Transient,
                format!("a step to t = {:e} s does not advance from t = {:e} s", st.origin + t_next, st.origin + st.current_time),
            ));
        }
        let prediction = StepPrediction {
            time_next: t_next,
            time_step_actual: t_next - st.current_time,
            time_step_proposed: st.time_step,
            kind: if run.retaking { StepKind::Retake } else { StepKind::of(st.sets_just_applied) },
        };
        self.system.jump = if st.sets_just_applied {
            JumpPosition::Reads
        } else if self.system.last_read_jump {
            JumpPosition::After
        } else {
            JumpPosition::None
        };
        Ok(prediction)
    }

    /// The failure of a run whose attempts passed `max_steps`: the timestep has collapsed, and the report says where.
    fn refuse_exhausted_budget(&self, run: &DeviceRun) -> crate::circuit::result::Result<()> {
        if run.attempts > self.options.max_steps {
            let st = &run.time_loop;
            let progress = (st.origin + st.current_time - self.options.start_time)
                / (self.options.stop_time - self.options.start_time).max(f64::MIN_POSITIVE);
            return Err(piperine_analog_solver::error::AnalogError::simple(
                piperine_analog_solver::error::SolverDomain::Transient,
                format!(
                    "exceeded the {} step budget at t = {:.6e} s of {:.6e} s \
                     ({:.2}% of the run) with dt = {:.3e} s \
                     (accepted {}, rejected {}, step floor hits {}, \
                     smallest dt seen {:.3e} s). \
                     The timestep has collapsed: the circuit is either stiff \
                     at a switching edge or has a discontinuity the stepper \
                     cannot land on. Raise `max_steps` to let it run longer, \
                     or soften the discontinuity (a source that jumps, a hard step \
                     across a capacitor, a switch with no transition time).",
                    self.options.max_steps,
                    st.origin + st.current_time,
                    self.options.stop_time,
                    progress * 100.0,
                    st.time_step,
                    st.steps_accepted,
                    st.steps_rejected(),
                    st.min_time_step_floor_hits,
                    if st.min_time_step_seen.is_finite() { st.min_time_step_seen } else { 0.0 },
                ),
            ));
        }
        Ok(())
    }

    /// The time of the step toward `to`: `to` itself on a landing; the stop when `to` is within a tick of it; else the
    /// controller's own proposal when it lies within a tick of `to`.
    fn target_time(run: &DeviceRun, to: f64, landing: bool) -> f64 {
        let stop = run.time_loop.stop;
        if landing {
            to
        } else if (stop - to).abs() < run.sample_point {
            stop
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
        let PendingStep { prediction, snapshot, milne, over_error_at_floor } =
            run.pending.take().expect("accept follows a converged attempt");
        run.retaking = false;
        run.newton_cut = false;
        run.undo = Some(AcceptUndo {
            time_loop: run.time_loop.clone(),
            prev_time_step: self.system.prev_time_step,
            last_read_jump: self.system.last_read_jump,
            uic_hold: self.system.uic_hold,
            steps: run.steps.len(),
            cap: run.cap,
            retaken: run.retaken,
            delivered: run.delivered.clone(),
            last_time_step: run.last_time_step,
            stepper: self.plan.stepper().memory(),
        });
        let StepPrediction { time_next: t_next, time_step_actual: dt_actual, time_step_proposed: dt_proposed, kind, .. } = prediction;
        let st = &mut run.time_loop;
        st.steps_accepted += 1;
        st.jump_steps += usize::from(kind.reads_jump());
        st.steps_at_max_step += usize::from(dt_actual + run.sample_point >= self.options.max_time_step);
        st.floor_accepts += usize::from(over_error_at_floor);
        st.last_step_accepted = true;
        self.system.uic_hold = false;
        st.min_time_step_seen = st.min_time_step_seen.min(dt_actual);
        st.max_time_step_seen = st.max_time_step_seen.max(dt_actual);
        let x = self.solver.current_guess().map(|g| g.to_vec()).unwrap_or_default();
        let amb = SolveEnvironment { time: run.time_loop.origin + t_next, ..self.system.ambient() };
        let (accepted, cap) = self.device_bound().accepted(&x, amb)?;
        run.cap = cap;
        let st = &mut run.time_loop;
        self.record_step(&mut run.steps, st.origin + t_next, snapshot);
        self.keep_variables(&mut run.steps, run.time_loop.origin + t_next);
        let st = &mut run.time_loop;
        st.current_time = t_next;
        self.system.prev_time_step = dt_actual;
        self.system.last_read_jump = st.sets_just_applied;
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
        st.sets_just_applied = false;
        run.delivered.clear();
        run.last_time_step = dt_actual;
        Ok(accepted)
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
        self.system.uic_hold = undo.uic_hold;
        run.steps.truncate(undo.steps);
        run.cap = undo.cap;
        run.retaken = undo.retaken;
        run.delivered = undo.delivered;
        run.last_time_step = undo.last_time_step;
        self.plan.stepper_mut().resume(&undo.stepper);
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
        let time = run.time_loop.origin + run.time_loop.current_time;
        self.system.phase = TrBdf2Phase::Trapezoidal;
        self.system.time_step = Self::ZERO_WIDTH_TICKS * run.sample_point / TrBdf2::GAMMA;
        self.system.prev_time_step = 0.0;
        self.system.jump = JumpPosition::Reads;
        self.system.time = time;
        let (policy, tolerances) = (self.policy.clone(), self.system.context.tolerances.clone());
        let solved = self.solver.solve_with_strategy(&mut self.system, self.plan.newton(), &tolerances, &policy);
        if solved.is_err() || self.system.take_callback_error().is_err() {
            return Ok(None);
        }
        if run.steps.last().is_some_and(|step| step.time() == time) {
            run.steps.pop();
        }
        let snapshot = self.snapshot(time);
        self.record_step(&mut run.steps, time, snapshot);
        let x = self.solver.current_guess().map(|g| g.to_vec()).unwrap_or_default();
        let amb = SolveEnvironment { time, ..self.system.ambient() };
        let (accepted, cap) = self.device_bound().accepted(&x, amb)?;
        self.keep_variables(&mut run.steps, time);
        run.cap = cap;
        run.time_loop.sets_just_applied = true;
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
            Restart::Integrator | Restart::IntegratorSmall => boundary
                .iter()
                .filter_map(|b| bound.names.slot_nets.get(b.slot.position()))
                .filter_map(|net| run.net_names.get(net.0 as usize).cloned())
                .collect(),
        };
        match restart {
            Restart::None => {}
            Restart::Integrator => {
                self.system.prev_time_step = 0.0;
                run.time_loop.sets_just_applied = true;
            }
            Restart::IntegratorSmall => {
                self.system.prev_time_step = 0.0;
                run.time_loop.time_step = (Self::HOST_RESTART_FRACTION * run.last_time_step).max(self.options.min_time_step);
                run.time_loop.sets_just_applied = true;
            }
        }
    }

    /// A checkpoint of the analog side: the Newton history and the assembly's.
    pub(crate) fn device_mark(&self) -> DeviceMark {
        let bound = &self.system.circuit.abi;
        (self.solver.state_snapshot(), bound.analog.snapshot())
    }

    /// Puts the analog side back at the checkpoint `mark`.
    pub(crate) fn device_restore(&mut self, mark: &DeviceMark) {
        self.solver.restore_state(mark.0.clone());
        let bound = &mut self.system.circuit.abi;
        bound.analog.restore(&mark.1);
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

    /// What cut the proposal the last `device_propose` returned.
    pub(crate) fn proposal_bound(&self) -> ProposalBound {
        self.bound
    }

    /// The time of the last attempt, in seconds since the run's start.
    pub(crate) fn attempted(&self) -> f64 {
        self.time_loop.origin + self.attempted
    }

    /// The time of the last accepted step (the start before any), as the step records it.
    pub(crate) fn accepted_time(&self) -> f64 {
        self.time_loop.origin + self.time_loop.current_time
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
        self.time_loop.current_time -= moved;
        self.time_loop.origin = origin.time;
        self.time_loop.stop = origin.stop;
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
