//! The `Assembly` methods of `device::tangent`: the right side a moving param gives a solve, and the tangents a run keeps.

use piperine_abi::shape::specification::TermOperator;

use crate::device::assembly::{Assembly, Need, SolveEnvironment};
use crate::device::cell::RealCell;
use crate::device::convolution::ConvolutionMotion;
use crate::device::ddt::{DdtStage, JumpPosition};
use crate::device::delay::{DelayMotion, DelayRead};
use crate::device::force::ForceRow;
use crate::device::history_tangent::{ChargeMotion, HistoryTangents, SampleTangent};
use crate::device::limit::Limits;
use crate::device::plan::{DeviceInstancePlan, TermPlan};
use crate::device::read_motion::{InstanceMotion, ReadMotion};
use crate::device::slot_view::SlotView;
use crate::device::tangent::*;
use crate::error::{AnalogError, SolverDomain};

/// What the terms of a transient stage read of the motion of its step.
#[derive(Clone, Copy, Debug)]
struct StageMotion<'a> {
    /// The stage.
    stage: DdtStage,
    /// Its time.
    now: f64,
    /// How that time moves.
    time: f64,
    /// How the length of the step moves.
    length: f64,
    /// How the histories move.
    history: &'a HistoryTangents,
}

/// The right side of a tangent, by equation.
struct TangentRightSide<'a> {
    /// One entry per equation.
    rows: &'a mut [f64],
}

impl TangentRightSide<'_> {
    /// Adds the motion `flow` of what `term` adds to its equations: the term's side of `J * D = -dF`.
    fn take(&mut self, term: &TermPlan, flow: f64) {
        if let Some(row) = term.plus.as_ref().and_then(|plus| plus.index()) {
            self.rows[row] -= flow;
        }
        if let Some(row) = term.minus.as_ref().and_then(|minus| minus.index()) {
            self.rows[row] += flow;
        }
    }
}

impl Assembly {
    /// Adds to `right_side`, by equation, what moves in the stage `at` with its unknowns held: the partials of every term
    /// against the discrete values and the time, and the companion of each charge in its history and in its coefficients.
    /// Called before [`Assembly::push_stage`] of that stage, with the history tangents of the same moment. The time
    /// direction is the same call with a still history, no discrete motion and an end that moves by 1.
    pub fn stage_tangent(&mut self, at: &StageTangent<'_>, history: &HistoryTangents, right_side: &mut [f64]) -> Result<SensitivityEngine, AnalogError> {
        self.check_direction(at.solution, &at.reads, &[&*right_side])?;
        history.check_moment(self)?;
        self.evaluate_at_solution(at.solution, at.ambient, false)?;
        let time = at.stage.time_motion(at.motion);
        let motion = StageMotion { stage: at.stage, now: at.ambient.time, time, length: at.motion.end - at.motion.start, history };
        let mut side = TangentRightSide { rows: right_side };
        let mut engine = SensitivityEngine::Analytic;
        for (index, instance) in self.plan.instances.iter().enumerate() {
            let mut moved = self.instance_motion(index, (at.solution, at.ambient), at.reads.along(&[], time))?;
            for (position, term) in Self::solved_terms(instance) {
                side.take(term, self.stage_flow((index, position), &mut moved, &motion)?);
            }
            engine = engine.with(moved.engine());
        }
        self.take_forces(&at.reads, at.ambient, &mut side);
        Ok(engine)
    }

    /// Records in `history` the tangents of the charges and of their currents at the stage `at`, whose unknowns move by
    /// `unknowns`: what [`Assembly::push_stage`] records of their values, and called beside it, before it. The current kept is the
    /// derivative the next trapezoidal stage subtracts, whether it reads it stored or takes it again from the rows.
    pub fn keep_stage_tangent(&mut self, at: &StageTangent<'_>, unknowns: &SolvedTangent<'_>, history: &mut HistoryTangents) -> Result<(), AnalogError> {
        self.check_direction(at.solution, &at.reads, &[unknowns.computed, unknowns.kept])?;
        history.check_moment(self)?;
        self.evaluate_at_solution(at.solution, at.ambient, false)?;
        self.settle_outputs(at.solution, at.ambient, Some(at.stage))?;
        let (time, length) = (at.stage.time_motion(at.motion), at.motion.end - at.motion.start);
        let solve = (at.solution, at.ambient);
        for (index, instance) in self.plan.instances.iter().enumerate() {
            let charges = Self::recorded_terms(instance, &[TermOperator::TimeDerivative]);
            if charges.is_empty() && instance.output_order.is_empty() {
                continue;
            }
            let mut computed = self.instance_motion(index, solve, at.reads.along(unknowns.computed, time))?;
            let mut kept = self.instance_motion(index, solve, at.reads.along(unknowns.kept, time))?;
            let outputs = self.output_motions(index, &mut computed, Some(&StageMotion { stage: at.stage, now: at.ambient.time, time, length, history }))?;
            for (term, moved) in &outputs {
                kept.note_output(*term, *moved);
            }
            for (position, (function, write)) in charges {
                let value = self.state[index].functions[function].f64(write);
                let charge = ChargeMotion { stage: at.stage, length, value, moved: computed.derivative(function, write, 0)? };
                let tangent = &mut history.term_mut(index, position).charge;
                let current = tangent.companion_current(&self.state[index].ddt[position], &charge);
                let state = if unknowns.kept == unknowns.computed { charge.moved } else { kept.derivative(function, write, 0)? };
                tangent.push(state, current);
            }
            for (term, moved) in outputs {
                history.term_mut(index, term).output = moved;
            }
        }
        Ok(())
    }

    /// Adds to `right_side`, by equation, one round of the rate `dx/dt` of the unknowns at the last stage `at` of a step, solved with the
    /// Jacobian of that stage: with `c0` its weight of the present charge, `c0 * i - dF/dt` in the first round (`before` is `None`),
    /// `i` the current of each charge less what its own time dependence gives, and `c0 * dq/dx * before - dF/dt` in a round after
    /// it. Each round is the rate one more width `1 / c0` on. Called before [`Assembly::push_stage`] of that stage. The motion and the
    /// discrete tangents of `at` are not read: the time moves by 1 and nothing discrete does; the scale of `at.reads` is one of time.
    pub fn rate_right_side(&mut self, at: &StageTangent<'_>, before: Option<&[f64]>, right_side: &mut [f64]) -> Result<(), AnalogError> {
        self.check_direction(at.solution, &at.reads, &[&*right_side, before.unwrap_or(at.solution)])?;
        self.evaluate_at_solution(at.solution, at.ambient, false)?;
        let still = HistoryTangents::still(self);
        let motion = StageMotion { stage: at.stage, now: at.ambient.time, time: 1.0, length: 0.0, history: &still };
        let clock = ReadTangents { slots: &[], scale: at.reads.scale };
        let solve = (at.solution, at.ambient);
        let mut side = TangentRightSide { rows: right_side };
        for (index, instance) in self.plan.instances.iter().enumerate() {
            let mut moved = self.instance_motion(index, solve, clock.along(&[], 1.0))?;
            let mut carried = self.instance_motion(index, solve, clock.along(before.unwrap_or(&[]), 0.0))?;
            for (position, term) in Self::solved_terms(instance) {
                let flow = match (term.operator, term.value) {
                    (TermOperator::TimeDerivative, None) => 0.0,
                    (TermOperator::TimeDerivative, Some(_)) if at.stage.time_step <= 0.0 => 0.0,
                    (TermOperator::TimeDerivative, Some((function, write))) => {
                        let rate = if before.is_some() {
                            carried.derivative(function, write, 0)?
                        } else {
                            let state = &self.state[index];
                            state.ddt[position].companion_current(at.stage, state.functions[function].f64(write)) - moved.derivative(function, write, 0)?
                        };
                        -at.stage.coefficients().0 * rate
                    }
                    _ => self.stage_flow((index, position), &mut moved, &motion)?,
                };
                side.take(term, flow);
            }
        }
        Ok(())
    }

    /// Records in `history` the tangents of what an acceptance records: the samples of the delays and the convolutions and
    /// the values `LAST_ACCEPTED` terms keep. Called beside [`Assembly::accept`] of the point `at`, before it. A delay that moves with
    /// the unknowns is refused by name: the solver has no Jacobian of it, and the tangent of a stage would leave it out.
    pub fn keep_accepted_tangent(&mut self, at: &PointTangent<'_>, unknowns: &[f64], history: &mut HistoryTangents) -> Result<(), AnalogError> {
        self.check_direction(at.solution, &at.reads, &[unknowns])?;
        history.check_moment(self)?;
        if at.ambient.equilibrium {
            self.settle_outputs(at.solution, at.ambient, None)?;
        }
        let mut convolved = self.accepted_convolutions(at)?.into_iter();
        self.evaluate_at_solution(at.solution, at.ambient, false)?;
        for (index, instance) in self.plan.instances.iter().enumerate() {
            let terms = Self::recorded_terms(instance, &[TermOperator::Delay, TermOperator::Convolution, TermOperator::LastAccepted]);
            if terms.is_empty() {
                continue;
            }
            self.refuse_moving_delays(index, at, unknowns, at.kept_outputs(history))?;
            let mut moved = self.instance_motion(index, (at.solution, at.ambient), at.reads.along(unknowns, at.time))?;
            self.note_outputs(index, &mut moved, at.kept_outputs(history))?;
            let (state, slots) = (&self.state[index], self.slot_view());
            for (position, (function, write)) in terms {
                let term = &instance.terms[position];
                let sample = SampleTangent { time: at.time, value: moved.derivative(function, write, 0)? };
                let kept = history.term_mut(index, position);
                match term.operator {
                    TermOperator::Delay => kept.admit_delayed(state.delay[position].admission(at.ambient.time, slots.bound_of(term)), sample),
                    TermOperator::Convolution => {
                        let value = convolved.next().ok_or_else(|| self.refusal(instance, term, "has no accepted value to record the tangent of"))?;
                        let tolerances = slots.compaction_of(term, self.compaction);
                        let history = &state.convolution[position];
                        let admission = history.admission(at.ambient.time, value, at.ambient.equilibrium, history.jumps_at(at.ambient.time, self.jump_read), tolerances);
                        kept.admit_convolved(admission, sample);
                    }
                    _ => kept.last_accepted = sample.value,
                }
            }
        }
        Ok(())
    }

    /// The history tangents of a transient that starts at the point `at`, whose unknowns move by `unknowns`: each charge has one row
    /// with no current, and each delay and convolution one sample, as [`Assembly::push_stage`] and [`Assembly::accept`] leave the
    /// values at the first point of a run.
    pub fn start_tangent(&mut self, at: &PointTangent<'_>, unknowns: &[f64]) -> Result<HistoryTangents, AnalogError> {
        self.check_direction(at.solution, &at.reads, &[unknowns])?;
        self.evaluate_at_solution(at.solution, at.ambient, false)?;
        self.settle_outputs(at.solution, at.ambient, None)?;
        let mut history = HistoryTangents::unrecorded(self);
        for (index, instance) in self.plan.instances.iter().enumerate() {
            self.refuse_moving_delays(index, at, unknowns, None)?;
            let mut moved = self.instance_motion(index, (at.solution, at.ambient), at.reads.along(unknowns, at.time))?;
            for (term, output) in self.output_motions(index, &mut moved, None)? {
                history.term_mut(index, term).output = output;
            }
            for (position, term) in instance.terms.iter().enumerate().filter(|(_, term)| !term.unlinked || term.keeps_output()) {
                let value = term.value.map_or(Ok(0.0), |(function, write)| moved.derivative(function, write, 0));
                let kept = history.term_mut(index, position);
                match term.operator {
                    TermOperator::Direct => {}
                    TermOperator::TimeDerivative => kept.charge.push(value?, 0.0),
                    TermOperator::LastAccepted => kept.last_accepted = value?,
                    TermOperator::Delay | TermOperator::Convolution => kept.samples = vec![SampleTangent { time: at.time, value: value? }],
                }
            }
        }
        Ok(history)
    }

    /// Adds to `right_side`, by equation, what moves in the equilibrium `at` with its unknowns held: the value of a `FLOW` and of a
    /// `DELAY` term, that of a `CONVOLUTION` term times its steady gain, and nothing of the others.
    pub fn equilibrium_tangent(&mut self, at: &PointTangent<'_>, right_side: &mut [f64]) -> Result<SensitivityEngine, AnalogError> {
        self.check_direction(at.solution, &at.reads, &[&*right_side])?;
        self.evaluate_at_solution(at.solution, at.ambient, false)?;
        let mut side = TangentRightSide { rows: right_side };
        let mut engine = SensitivityEngine::Analytic;
        for (index, instance) in self.plan.instances.iter().enumerate() {
            let mut moved = self.instance_motion(index, (at.solution, at.ambient), at.reads.along(&[], at.time))?;
            for (position, _) in Self::terms_of(instance, &[TermOperator::Direct, TermOperator::Delay, TermOperator::Convolution]) {
                side.take(&instance.terms[position], self.equilibrium_flow((index, position), &mut moved)?);
            }
            engine = engine.with(moved.engine());
        }
        self.take_forces(&at.reads, at.ambient, &mut side);
        Ok(engine)
    }

    /// The moving derivative of `observed` at the accepted point `at`, whose unknowns move by `unknowns`; `history` is that of the
    /// point, where the current of a charge is read. A variable has no declared
    /// partial: it is the central difference of its function along the unknowns, the discrete reals and the time together.
    pub fn observed_tangent(&mut self, observed: ObservedValue<'_>, at: &PointTangent<'_>, unknowns: &[f64], history: &HistoryTangents) -> Result<f64, AnalogError> {
        self.check_direction(at.solution, &at.reads, &[unknowns])?;
        if at.ambient.equilibrium {
            self.settle_outputs(at.solution, at.ambient, None)?;
        }
        self.evaluate_at_solution(at.solution, at.ambient, true)?;
        let motion = at.reads.along(unknowns, at.time);
        match observed {
            ObservedValue::Flow { instance, term } => {
                let (index, position) = self.term_index(instance, term)?;
                let (instance, term) = (&self.plan.instances[index], &self.plan.instances[index].terms[position]);
                match (term.operator, term.value) {
                    (TermOperator::Direct, Some((function, write))) => self.instance_motion(index, (at.solution, at.ambient), motion)?.derivative(function, write, 0),
                    (TermOperator::TimeDerivative, Some(_)) if at.ambient.equilibrium => Ok(0.0),
                    (TermOperator::TimeDerivative, Some(_)) => {
                        let charge = history.charge(index, position);
                        charge.map(|charge| charge.current()).ok_or_else(|| self.refusal(instance, term, "is not in the history tangents given: they are of another circuit"))
                    }
                    _ => Err(self.refusal(instance, term, "gives no flow of a branch")),
                }
            }
            ObservedValue::Variable { instance, name, byte } => {
                let index = self.instance_index(instance)?;
                let (function, write) = self.variable_real(index, name, byte as usize)?;
                let mut moved = self.instance_motion(index, (at.solution, at.ambient), motion)?;
                self.note_outputs(index, &mut moved, at.kept_outputs(history))?;
                moved.derivative(function, write, byte as usize)
            }
        }
    }

    /// Refuses a discrete slot the assembly does not have.
    pub(super) fn check_slots(&self, slots: &[u32]) -> Result<(), AnalogError> {
        match slots.iter().find(|slot| **slot as usize >= self.slots.len()) {
            Some(outside) => Err(AnalogError::simple(SolverDomain::Sensitivity, format!("internal error: discrete slot {outside} is not one of the assembly's {}", self.slots.len()))),
            None => Ok(()),
        }
    }

    /// Refuses a direction that is not one of this circuit: tangents of another number of slots, or vectors of another number of
    /// unknowns. What is left out would be read as 0.
    pub(super) fn check_direction(&self, solution: &[f64], reads: &ReadTangents<'_>, vectors: &[&[f64]]) -> Result<(), AnalogError> {
        let refused = |what: String| Err(AnalogError::simple(SolverDomain::Sensitivity, format!("internal error: {what}")));
        if !reads.slots.is_empty() && reads.slots.len() != self.slots.len() {
            return refused(format!("the tangents of {} discrete slots are given, and the circuit has {}", reads.slots.len(), self.slots.len()));
        }
        match vectors.iter().find(|vector| vector.len() != solution.len()) {
            Some(vector) => refused(format!("a tangent over {} unknowns is given, and the circuit has {}", vector.len(), solution.len())),
            None => Ok(()),
        }
    }

    /// Instance `index` along `motion` at the solution and in the environment of `solve`, for which it was evaluated.
    pub(super) fn instance_motion<'a>(&'a self, index: usize, solve: (&'a [f64], SolveEnvironment), motion: ReadMotion<'a>) -> Result<InstanceMotion<'a>, AnalogError> {
        let state = &self.state[index];
        let motion = ReadMotion { tolerances: &self.tolerances, ..motion };
        InstanceMotion::new(&self.plan.instances[index], state, self.reads_at(solve.0, solve.1, state), motion)
    }

    /// The terms of `instance` that add to an equation, each with its position. An unlinked one (`TermPlan::unlinked`) moves no
    /// solution, and its function is not called at a solve, so it has no motion to take.
    fn solved_terms(instance: &DeviceInstancePlan) -> impl Iterator<Item = (usize, &TermPlan)> {
        instance.terms.iter().enumerate().filter(|(_, term)| !term.unlinked)
    }

    /// The terms of `instance` of one of `operators` that a function writes: the position of each and where its value is written.
    fn terms_of(instance: &DeviceInstancePlan, operators: &[TermOperator]) -> Vec<(usize, (usize, usize))> {
        let written = Self::solved_terms(instance).filter(|(_, term)| operators.contains(&term.operator));
        written.filter_map(|(position, term)| term.value.map(|value| (position, value))).collect()
    }

    /// The terms of `instance` of one of `operators`, each one that keeps a history, whose history a run records, as [`terms_of`](Self::terms_of)
    /// gives them: those of the equations and those whose output is kept beside the solve.
    fn recorded_terms(instance: &DeviceInstancePlan, operators: &[TermOperator]) -> Vec<(usize, (usize, usize))> {
        let recorded = instance.terms.iter().enumerate().filter(|(_, term)| operators.contains(&term.operator));
        recorded.filter_map(|(position, term)| term.value.map(|value| (position, value))).collect()
    }

    /// How the output of each term of instance `index` that keeps one moves, by term: in the stage of `motion`, or at an equilibrium.
    /// `moved`, the motion of the instance, is told each before the terms that read it are asked.
    fn output_motions(&self, index: usize, moved: &mut InstanceMotion<'_>, motion: Option<&StageMotion<'_>>) -> Result<Vec<(usize, f64)>, AnalogError> {
        let mut outputs = Vec::new();
        for &term in &self.plan.instances[index].output_order {
            let flow = match motion {
                Some(motion) => self.stage_flow((index, term), moved, motion)?,
                None => self.equilibrium_flow((index, term), moved)?,
            };
            moved.note_output(term, flow);
            outputs.push((term, flow));
        }
        Ok(outputs)
    }

    /// Tells `moved`, the motion of instance `index` at a point, how its outputs move there: as `history` keeps them from the last
    /// stage, or worked out at an equilibrium, which gives none.
    pub(super) fn note_outputs(&self, index: usize, moved: &mut InstanceMotion<'_>, history: Option<&HistoryTangents>) -> Result<(), AnalogError> {
        let Some(history) = history else { return self.output_motions(index, moved, None).map(drop) };
        for &term in &self.plan.instances[index].output_order {
            moved.note_output(term, history.term(index, term).output);
        }
        Ok(())
    }

    /// How what the term at `place` gives at an equilibrium moves: its value for a `FLOW` and a `DELAY` term, that times its steady gain
    /// for a `CONVOLUTION` term, and nothing for the others.
    fn equilibrium_flow(&self, place: (usize, usize), moved: &mut InstanceMotion<'_>) -> Result<f64, AnalogError> {
        let (index, position) = place;
        let term = &self.plan.instances[index].terms[position];
        let Some((function, write)) = term.value else { return Ok(0.0) };
        match term.operator {
            TermOperator::TimeDerivative | TermOperator::LastAccepted => Ok(0.0),
            TermOperator::Direct | TermOperator::Delay => moved.derivative(function, write, 0),
            TermOperator::Convolution => {
                let flow = moved.derivative(function, write, 0)?;
                let (gain, gain_moves) = self.steady_gain_motion(place, moved)?;
                Ok(gain * flow + gain_moves * self.state[index].functions[function].f64(write))
            }
        }
    }

    /// How what the term at `place` adds to its equations in the stage of `motion` moves, `moved` being the motion of its instance.
    fn stage_flow(&self, place: (usize, usize), moved: &mut InstanceMotion<'_>, motion: &StageMotion<'_>) -> Result<f64, AnalogError> {
        let (index, position) = place;
        let (term, state) = (&self.plan.instances[index].terms[position], &self.state[index]);
        let Some((function, write)) = term.value else { return Ok(0.0) };
        let history = motion.history.term(index, position);
        if term.operator == TermOperator::LastAccepted {
            return Ok(history.last_accepted);
        }
        let flow = moved.derivative(function, write, 0)?;
        let value = state.functions[function].f64(write);
        match term.operator {
            TermOperator::Direct | TermOperator::LastAccepted => Ok(flow),
            TermOperator::TimeDerivative => {
                let charge = ChargeMotion { stage: motion.stage, length: motion.length, value, moved: flow };
                Ok(history.charge.companion_current(&state.ddt[position], &charge))
            }
            TermOperator::Delay => self.delay_flow(place, moved, motion, (value, flow)),
            TermOperator::Convolution => self.convolution_flow(place, moved, motion, (value, flow)),
        }
    }

    /// [`stage_flow`](Self::stage_flow) of a `DELAY` term whose present value is `value` and moves by `flow`: the time read
    /// moves with the time of the stage and against the delay.
    fn delay_flow(&self, (index, position): (usize, usize), moved: &mut InstanceMotion<'_>, motion: &StageMotion<'_>, (value, flow): (f64, f64)) -> Result<f64, AnalogError> {
        let instance = &self.plan.instances[index];
        let (term, state) = (&instance.terms[position], &self.state[index]);
        let (delay, delay_moves) = match term.delay {
            Some((function, write)) => (state.functions[function].f64(write), moved.derivative(function, write, 0)?),
            None => (0.0, 0.0),
        };
        let read = DelayRead { at: motion.now - delay, now: motion.now, interpolation: term.interpolation, current: value };
        let samples = &motion.history.term(index, position).samples;
        let moves = DelayMotion { read: motion.time - delay_moves, now: SampleTangent { time: motion.time, value: flow }, samples };
        state.delay[position].motion(read, &moves).ok_or_else(|| self.without_gradient(instance, term, "has a delay of 0 that moves at a jump: it has no derivative there"))
    }

    /// [`stage_flow`](Self::stage_flow) of a `CONVOLUTION` term whose present value is `value` and moves by `flow`.
    fn convolution_flow(&self, place: (usize, usize), moved: &mut InstanceMotion<'_>, motion: &StageMotion<'_>, (value, flow): (f64, f64)) -> Result<f64, AnalogError> {
        let (index, position) = place;
        let instance = &self.plan.instances[index];
        let term = &instance.terms[position];
        let (gain, gain_moves) = self.steady_gain_motion(place, moved)?;
        let kernel = term.kernel.second_integral.ok_or_else(|| self.without_gradient(instance, term, "has no function that writes its kernel value (ABI §7.3, condition 5)"))?;
        let samples = &motion.history.term(index, position).samples;
        let moves = ConvolutionMotion { now: SampleTangent { time: motion.time, value: flow }, gain: gain_moves, samples };
        let jump = motion.stage.jump == JumpPosition::Reads;
        let history = &self.state[index].convolution[position];
        history.motion(motion.now, (gain, value), history.jumps_at(motion.now, jump), &moves, moved.kernel(kernel))
    }

    /// The steady gain of the `CONVOLUTION` term at `place`, and how it moves.
    fn steady_gain_motion(&self, (index, position): (usize, usize), moved: &mut InstanceMotion<'_>) -> Result<(f64, f64), AnalogError> {
        let instance = &self.plan.instances[index];
        let term = &instance.terms[position];
        let (function, write) = term.kernel.steady_gain.ok_or_else(|| self.without_gradient(instance, term, "has no function that writes its steady gain (ABI §7.3, condition 5)"))?;
        Ok((self.state[index].functions[function].f64(write), moved.derivative(function, write, 0)?))
    }

    /// Adds the motion of the voltage of each node the host holds.
    fn take_forces(&self, reads: &ReadTangents<'_>, ambient: SolveEnvironment, side: &mut TangentRightSide<'_>) {
        for force in self.plan.forces.iter().filter(|force| ForceRow::held(&self.slots[force.slot()]).is_some()) {
            let voltage = reads.slots.get(force.slot()).into_iter().flatten().filter(|leaf| leaf.byte == 0).map(|leaf| leaf.value);
            if let Some(row) = force.row().index() {
                side.rows[row] += voltage.sum::<f64>() * ambient.source_scale;
            }
        }
    }

    /// The value [`Assembly::accept`] records of each `CONVOLUTION` term at the point `at`, in instance and term order: compaction
    /// depends on it, and a tangent has to drop the samples the history drops.
    fn accepted_convolutions(&mut self, at: &PointTangent<'_>) -> Result<Vec<f64>, AnalogError> {
        let convolutions = |instance: &DeviceInstancePlan| Self::recorded_terms(instance, &[TermOperator::Convolution]);
        if self.plan.instances.iter().all(|instance| convolutions(instance).is_empty()) {
            return Ok(Vec::new());
        }
        self.evaluate_unrecorded(at.solution, at.ambient, Need::ACCEPT)?;
        let mut values = Vec::new();
        for (instance, state) in self.plan.instances.iter().zip(&self.state) {
            values.extend(convolutions(instance).into_iter().map(|(position, _)| Limits::new(instance).linear(&instance.terms[position], state).value));
        }
        Ok(values)
    }

    /// Refuses a `DELAY` term of instance `index` whose delay moves with the unknowns at the point `at`.
    fn refuse_moving_delays(&self, index: usize, at: &PointTangent<'_>, unknowns: &[f64], history: Option<&HistoryTangents>) -> Result<(), AnalogError> {
        let instance = &self.plan.instances[index];
        if instance.terms.iter().all(|term| term.delay.is_none()) {
            return Ok(());
        }
        let alone = ReadTangents { slots: &[], scale: at.reads.scale };
        let mut moved = self.instance_motion(index, (at.solution, at.ambient), alone.along(unknowns, 0.0))?;
        self.note_outputs(index, &mut moved, history)?;
        for term in &instance.terms {
            let Some((function, write)) = term.delay else { continue };
            if moved.derivative(function, write, 0)? != 0.0 {
                return Err(self.without_gradient(instance, term, "has a delay that moves with the unknowns of the circuit, which has no gradient"));
            }
        }
        Ok(())
    }

    /// Where the real at `byte` of operating-point variable `name` of instance `index` is written.
    pub(super) fn variable_real(&self, index: usize, name: &str, byte: usize) -> Result<(usize, usize), AnalogError> {
        let instance = &self.plan.instances[index];
        let refused = |detail: &str| AnalogError::simple(SolverDomain::Sensitivity, format!("instance `{}`: operating-point variable `{name}` {detail}", instance.path));
        let variable = instance.variables.iter().find(|variable| variable.name == name).ok_or_else(|| refused("does not exist"))?;
        let (function, write) = variable.value.ok_or_else(|| refused("is written by no function"))?;
        let length = instance.functions[function].write_lengths[write];
        if byte + RealCell::WIDTH > length {
            return Err(refused(&format!("has {length} bytes and no real at byte {byte}")));
        }
        Ok((function, write))
    }

    /// The assembly's discrete slots, read-only.
    fn slot_view(&self) -> SlotView<'_> {
        SlotView { bytes: &self.slots, written: &self.written }
    }

    /// The refusal of a derivative of `term` of `instance`, which has none.
    fn without_gradient(&self, instance: &DeviceInstancePlan, term: &TermPlan, detail: &str) -> AnalogError {
        AnalogError::without_gradient(format!("instance `{}`: term `{}` ({}) {detail}", instance.path, term.name, term.origin))
    }

    /// The error of tangents that do not fit `term` of `instance`.
    fn refusal(&self, instance: &DeviceInstancePlan, term: &TermPlan, detail: &str) -> AnalogError {
        AnalogError::simple(SolverDomain::Sensitivity, format!("instance `{}`: term `{}` ({}) {detail}", instance.path, term.name, term.origin))
    }
}
