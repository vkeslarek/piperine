//! The analog side of an operating point, over the DC driver and the device assembly.

use piperine_analog_solver::device::{AssemblySnapshot, VariableValue};
use piperine_analog_solver::error::Result;

use crate::analyses::dc::DcSolver;
use crate::circuit::bind::BindBound;
use crate::protocol::{RejectionCause, AcceptedSolution, AnalogSide, AttemptOutcome, DeliveredChange, HostCrossing, InstantMotion, Motion, PointMotions, Restart, SideObservation, SlotMotion, TangentSolve, VariableReading};

/// The analog side of an operating point: the DC driver's plan and the assembly.
pub(crate) struct EquilibriumSide<'s, 'c> {
    pub(crate) dc: &'s mut DcSolver<'c>,
    /// The last equilibrium solution.
    pub(crate) solution: Option<ndarray::Array1<f64>>,
}

impl EquilibriumSide<'_, '_> {
    /// The bound device assembly used by the equilibrium driver.
    fn bound(&mut self) -> &mut BindBound {
        &mut self.dc.system.circuit.abi
    }
}

impl AnalogSide for EquilibriumSide<'_, '_> {
    type Mark = AssemblySnapshot;

    fn has_unknowns(&self) -> bool {
        self.dc.system.circuit.evaluates_analog(self.dc.system.context.reads_variables)
    }

    fn only_observes(&self) -> bool {
        !self.dc.system.circuit.evaluates_analog(false)
    }

    /// The operating point is solved, not stepped: what refuses it is Newton.
    fn rejection_cause(&self) -> RejectionCause {
        RejectionCause::Newton
    }

    fn observe(&mut self, changes: &[DeliveredChange]) {
        self.deliver(changes, Restart::None);
    }

    fn refresh_variables(&mut self) -> Result<()> {
        let Some(x) = self.solution.take() else { return Ok(()) };
        let amb = self.dc.system.ambient();
        let refreshed = self.bound().analog.refresh_variables(x.as_slice().unwrap_or_default(), amb);
        self.solution = Some(x);
        refreshed
    }

    fn propose(&mut self, _now: f64, _stop: f64, _next_due: Option<f64>) -> f64 {
        unreachable!("an operating point takes no step")
    }

    fn deliver(&mut self, boundary: &[DeliveredChange], _restart: Restart) {
        let bound = self.bound();
        for b in boundary {
            bound.analog.set_discrete(b.slot.0, &b.bytes);
        }
    }

    fn attempt(&mut self, _to: f64, _landing: bool) -> Result<AttemptOutcome> {
        unreachable!("an operating point takes no step")
    }

    fn accept(&mut self) -> Result<AcceptedSolution> {
        unreachable!("an operating point takes no step")
    }

    fn zero_width(&mut self) -> Result<Option<AcceptedSolution>> {
        unreachable!("an operating point reads no passed value (an equilibrium holds no state)")
    }

    fn equilibrium(&mut self) -> Result<AcceptedSolution> {
        let x = self.dc.equilibrium(self.solution.is_none())?;
        self.dc.keep_equilibrium(&x);
        let amb = self.dc.system.ambient();
        let (acc, _cap) = self.bound().accepted(x.as_slice().expect("a contiguous solution"), amb)?;
        self.solution = Some(x);
        Ok(acc)
    }

    fn differentiate(&mut self, solve: TangentSolve, due: Option<&[Motion]>) -> Result<InstantMotion> {
        self.dc.differentiate(solve, due)
    }

    fn take_motions(&mut self, changed: &[DeliveredChange], motions: &[Vec<SlotMotion>]) -> Result<()> {
        self.dc.take_motions(changed, motions)
    }

    fn point_motions(&self) -> Option<PointMotions> {
        self.dc.sensitivity().map(|gradients| gradients.point().clone())
    }

    fn mark(&mut self) -> AssemblySnapshot {
        self.dc.system.circuit.abi.analog.snapshot()
    }

    fn restore(&mut self, mark: &AssemblySnapshot) {
        self.bound().analog.restore(mark);
    }

    fn watch_crossings(&mut self, _watches: &[(u32, HostCrossing)]) -> crate::circuit::result::Result<()> {
        unreachable!("an operating point on its own does not pause for the host")
    }

    fn drain_traces(&mut self, out: &mut Vec<SideObservation>) {
        let time = self.dc.system.time;
        self.bound().drain_traces(time, out);
    }

    fn drain_warnings(&mut self, out: &mut Vec<SideObservation>) {
        let time = self.dc.system.time;
        self.bound().drain_warnings(time, out);
    }

    fn solution(&self) -> &[f64] {
        self.solution.as_ref().and_then(|solution| solution.as_slice()).unwrap_or_default()
    }

    fn operating_point_variable(&self, instance: &str, name: &str) -> Option<VariableReading<'_>> {
        self.dc.system.circuit.abi.analog.variable(instance, name).map(VariableValue::reading)
    }

    fn term_value(&self, instance: &str, term: &str) -> Option<f64> {
        self.dc.system.circuit.abi.analog.accepted_flow(instance, term, true)
    }
}
