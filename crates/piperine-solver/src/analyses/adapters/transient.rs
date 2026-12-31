//! The analog side of a transient, over the transient driver and the device assembly.

use std::sync::PoisonError;

use piperine_analog_solver::error::Result;
use piperine_digital_solver::engine::EngineCheckpoint;

use super::digital::Settled;
use crate::analyses::transient::{DeviceMark, DeviceRun, TransientSolver};
use crate::circuit::result::{ReentryState, TransientStep};
use crate::protocol::{RejectionCause, 
    VariableReading,
    AcceptedSolution, AnalogSide, AttemptOutcome, DeliveredChange, EventNetId, HostCrossing, InstantMotion, Motion, PointMotions, ProposalBound,
    Restart, SideObservation, SideOrigin, SlotMotion, StepBudget, TangentSolve,
};

/// The analog side of a transient: the transient driver and the assembly.
pub(crate) struct TransientSide<'s, 'a> {
    pub(crate) tran: &'s mut TransientSolver<'a>,
    pub(crate) run: DeviceRun,
    /// The discrete side's state at the top of each step.
    pub(crate) settled: Settled,
}

impl TransientSide<'_, '_> {
    /// After the operating point: the history rows and the recorded start.
    pub(crate) fn begin(&mut self) -> Result<()> {
        self.tran.device_begin(&mut self.run)
    }

    /// Instead of the operating point: the captured step's solution and
    /// histories; returns the continuous values reactions read there.
    pub(crate) fn resume(&mut self, step: &TransientStep, state: &ReentryState) -> Result<Vec<f64>> {
        self.tran.device_resume(&mut self.run, step, state)
    }

    /// The recorded start carries the state a later run re-enters from.
    pub(crate) fn mark_start(&mut self, digital: EngineCheckpoint, nets: Vec<Vec<u8>>) {
        self.tran.device_mark_start(&mut self.run, digital, nets);
    }
}

impl AnalogSide for TransientSide<'_, '_> {
    type Mark = DeviceMark;

    fn has_unknowns(&self) -> bool {
        self.tran.device_has_unknowns()
    }

    fn only_observes(&self) -> bool {
        self.tran.device_only_observes() && !self.run.waits_on_a_term()
    }

    fn bounds_steps(&self) -> bool {
        self.has_unknowns() && (!self.only_observes() || self.tran.device_variables_read_time())
    }

    fn observe(&mut self, changes: &[DeliveredChange]) {
        let bound = self.tran.device_bound();
        for change in changes {
            bound.analog.set_discrete(change.slot.0, &change.bytes);
        }
    }

    fn refresh_variables(&mut self) -> Result<()> {
        self.tran.device_refresh_variables(&self.run)
    }

    fn close_crossings(&mut self, closed: &[EventNetId]) {
        self.run.close_crossings(closed);
    }

    /// The step's end; the stop's tick (`stop`) when the step ends at the stop, which may be exact and lie just
    /// before that tick (§15): the protocol floors a proposal, and would take the tick below it.
    fn propose(&mut self, _now: f64, stop: f64, next_due: Option<f64>) -> f64 {
        let end = self.tran.device_propose(&mut self.run, next_due);
        if end == self.run.stop() { stop } else { end }
    }

    fn proposal_bound(&self) -> ProposalBound {
        self.run.proposal_bound()
    }

    fn deliver(&mut self, boundary: &[DeliveredChange], restart: Restart) {
        self.tran.device_deliver(&mut self.run, boundary, restart);
    }

    fn attempt(&mut self, to: f64, landing: bool) -> Result<AttemptOutcome> {
        // Nothing has moved since the protocol's mark: the step accepted last
        // takes the settled state as its re-entry state.
        if let Some((digital, nets)) = self.settled.lock().unwrap_or_else(PoisonError::into_inner).take() {
            self.tran.device_capture(&mut self.run, digital, nets);
        }
        self.tran.device_attempt(&mut self.run, to, landing)
    }

    fn rejection_cause(&self) -> RejectionCause {
        self.run.rejection_cause()
    }

    fn exhausted_budget(&self) -> Option<StepBudget> {
        self.tran.device_exhausted_budget(&self.run)
    }

    fn accept(&mut self) -> Result<AcceptedSolution> {
        self.tran.device_accept(&mut self.run)
    }

    fn zero_width(&mut self) -> Result<Option<AcceptedSolution>> {
        self.tran.device_zero_width(&mut self.run)
    }

    fn equilibrium(&mut self) -> Result<AcceptedSolution> {
        let (x, amb) = self.tran.device_op_round(&mut self.run)?;
        let (acc, cap) = self.tran.device_bound().accepted(x.as_slice().expect("a contiguous solution"), amb)?;
        self.run.set_cap(cap);
        Ok(acc)
    }

    fn differentiate(&mut self, solve: TangentSolve, due: Option<&[Motion]>) -> Result<InstantMotion> {
        self.tran.device_differentiate(solve, due)
    }

    fn take_motions(&mut self, changed: &[DeliveredChange], motions: &[Vec<SlotMotion>]) -> Result<()> {
        self.tran.device_take_motions(changed, motions)
    }

    fn point_motions(&self) -> Option<PointMotions> {
        self.tran.gradients().map(|gradients| gradients.point().clone())
    }

    fn mark(&mut self) -> DeviceMark {
        self.tran.device_mark()
    }

    fn release(&mut self, mark: DeviceMark) {
        self.tran.device_release(mark);
    }

    fn restore(&mut self, mark: &DeviceMark) {
        self.tran.device_restore(mark);
    }

    fn rebase(&mut self, origin: SideOrigin) {
        self.run.rebase(origin);
    }

    fn retake(&mut self, mark: &DeviceMark) {
        self.tran.device_revoke_acceptance(&mut self.run);
        self.tran.device_restore(mark);
    }

    fn watch_crossings(&mut self, watches: &[(u32, HostCrossing)]) -> crate::circuit::result::Result<()> {
        self.tran.device_watch_crossings(&mut self.run, watches)
    }

    fn drain_traces(&mut self, out: &mut Vec<SideObservation>) {
        let time = self.run.attempted();
        self.tran.device_bound().drain_traces(time, out);
    }

    fn drain_warnings(&mut self, out: &mut Vec<SideObservation>) {
        let time = self.run.attempted();
        self.tran.device_bound().drain_warnings(time, out);
    }

    fn solution(&self) -> &[f64] {
        self.tran.device_solution()
    }

    fn operating_point_variable(&self, instance: &str, name: &str) -> Option<VariableReading<'_>> {
        self.tran.device_variable(instance, name)
    }

    fn term_value(&self, instance: &str, term: &str) -> Option<f64> {
        self.tran.device_flow(instance, term)
    }

    fn step_time(&self) -> Option<f64> {
        self.has_unknowns().then(|| self.run.accepted_time())
    }
}
