//! The outputs of the terms that name no pin and keep a history (ABI §6.1, "A term that names no pin"). Such a term adds to no
//! equation: its value is evaluated at the solution a solve has already found, its operator is applied to the history of the solutions
//! accepted before it, and what comes of it is what the functions that observe a solution read as `TERM_OUTPUT`. A solve calls none of
//! its functions, it adds no unknown, and the truncation test measures none of its states.

use std::sync::Arc;
use piperine_abi::shape::specification::TermOperator;

use super::{Assembly, AssemblyReads, InstanceState, Partials, SolveEnvironment};
use crate::device::convolution::CompactionTolerances;
use crate::device::ddt::{DdtStage, JumpPosition};
use crate::device::delay::DelayStamp;
use crate::device::limit::Limits;
use crate::device::plan::{DeviceInstancePlan, TermPlan};
use crate::device::slot_view::SlotView;
use crate::error::AnalogError;

/// What the outputs of an instance are computed from besides its own state.
#[derive(Clone, Copy)]
struct OutputReads<'a> {
    /// The solution.
    solution: &'a [f64],
    /// The coordinates it was solved at.
    ambient: SolveEnvironment,
    /// The transient stage it solves; `None` at an equilibrium.
    stage: Option<DdtStage>,
    /// The discrete slots.
    slots: SlotView<'a>,
    /// The discrete slots before their last change.
    previous: &'a [Arc<[u8]>],
    /// `Assembly::discrete_revision` of both.
    revision: u64,
    /// The run's compaction tolerances.
    compaction: CompactionTolerances,
}

impl Assembly {
    /// Computes the output of every term that names no pin and keeps a history, at the solution `x` of `stage` (`None` at an
    /// equilibrium), each after the outputs it reads. The histories are those of the solutions before `x`: none moves.
    pub(super) fn settle_outputs(&mut self, x: &[f64], ambient: SolveEnvironment, stage: Option<DdtStage>) -> Result<(), AnalogError> {
        let slots = SlotView { bytes: &self.slots, written: &self.written };
        let reads = OutputReads { solution: x, ambient, stage, slots, previous: &self.previous, revision: self.discrete_revision, compaction: self.compaction };
        for (instance, state) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            for &term in &instance.output_order {
                state.outputs[term] = state.settled_output(instance, term, &reads)?;
            }
        }
        Ok(())
    }

    /// Calls again, at the solution `x`, the functions of the terms whose output is kept, which reads the outputs as they stand: their
    /// partials are then those of a small-signal analysis there, and no output moves.
    pub(super) fn linearize_outputs(&mut self, x: &[f64], ambient: SolveEnvironment) -> Result<(), AnalogError> {
        for (instance, state) in self.plan.instances.iter().zip(self.state.iter_mut()) {
            for &term in &instance.output_order {
                let InstanceState { functions, held, outputs, .. } = state;
                let read = AssemblyReads { solution: x, ambient, slots: &self.slots, previous: &self.previous, revision: self.discrete_revision, held, outputs, lag: 0.0 };
                for (function, _) in [instance.terms[term].value, instance.terms[term].delay].into_iter().flatten() {
                    functions[function].call(instance, &instance.functions[function], &read, Partials::Seeded)?;
                }
            }
        }
        Ok(())
    }
}

impl InstanceState {
    /// The output of term `position` of `instance`, a term of `DeviceInstancePlan::output_order`, at what `reads` holds.
    fn settled_output(&mut self, instance: &DeviceInstancePlan, position: usize, reads: &OutputReads<'_>) -> Result<f64, AnalogError> {
        let term = &instance.terms[position];
        let written = [term.value, term.delay, term.kernel.steady_gain];
        for (function, _) in written.into_iter().flatten() {
            let InstanceState { functions, held, outputs, .. } = self;
            let read = AssemblyReads { solution: reads.solution, ambient: reads.ambient, slots: reads.slots.bytes, previous: reads.previous, revision: reads.revision, held, outputs, lag: 0.0 };
            functions[function].call(instance, &instance.functions[function], &read, Partials::Seeded)?;
        }
        let value = Limits::new(instance).linear(term, self).value;
        match (term.operator, reads.stage) {
            (TermOperator::Direct, _) => Ok(value),
            (TermOperator::TimeDerivative, stage) => Ok(stage.map_or(0.0, |stage| self.ddt[position].companion_current(stage, value))),
            (TermOperator::LastAccepted, stage) => Ok(self.last_accepted[position].contribution(stage.is_some())),
            (TermOperator::Delay, None) => Ok(value),
            (TermOperator::Delay, Some(_)) => self.delayed_output(instance, position, reads),
            (TermOperator::Convolution, None) => Ok(self.steady_gain(term).unwrap_or(f64::NAN) * value),
            (TermOperator::Convolution, Some(stage)) => self.convolved_output(instance, (position, value), (stage, reads)),
        }
    }

    /// The output of the `DELAY` term `position` in a transient stage.
    fn delayed_output(&self, instance: &DeviceInstancePlan, position: usize, reads: &OutputReads<'_>) -> Result<f64, AnalogError> {
        let term: &TermPlan = &instance.terms[position];
        let stamp = DelayStamp {
            path: &instance.path,
            term,
            linear: Limits::new(instance).linear(term, self),
            history: &self.delay[position],
            interpolation: term.interpolation,
            now: reads.ambient.time,
            delay: term.delay.map_or(0.0, |(function, write)| self.functions[function].f64(write)),
            max: reads.slots.bound_of(term),
        };
        stamp.delayed().map(|delayed| delayed.value)
    }

    /// The output of the `CONVOLUTION` term `position`, whose present value is `value`, in the stage `at.0`.
    fn convolved_output(&mut self, instance: &DeviceInstancePlan, (position, value): (usize, f64), at: (DdtStage, &OutputReads<'_>)) -> Result<f64, AnalogError> {
        let (stage, reads) = at;
        let read = AssemblyReads { solution: reads.solution, ambient: reads.ambient, slots: reads.slots.bytes, previous: reads.previous, revision: reads.revision, held: &[], outputs: &[], lag: 0.0 };
        let jump = stage.jump == JumpPosition::Reads;
        if jump {
            self.convolution[position].find_jump(reads.ambient.time, value, reads.slots.compaction_of(&instance.terms[position], reads.compaction));
        }
        let step = self.convolution_step(instance, position, jump, &read)?;
        Ok(step.past + step.weight * value)
    }
}
