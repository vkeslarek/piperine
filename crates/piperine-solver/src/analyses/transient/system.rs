//! The nonlinear system of one transient stage: the device assembly and the solver's shunts.

use ndarray::ArrayView1;
use piperine_analog_solver::device::{DdtStage, LimitState, SolveEnvironment};
use piperine_analog_solver::math::circular_array::CircularArrayBuffer2;
use piperine_analog_solver::math::integration::TrBdf2Phase;
use piperine_analog_solver::math::linear::{Stamp, StampList};
use piperine_analog_solver::math::newton_raphson::NonLinearSystem;
use piperine_analog_solver::device::JumpPosition;
use piperine_analog_solver::netlist::AnalogReference;

use crate::analyses::AnalysisContext;
use crate::circuit::instance::CircuitInstance;

/// The nonlinear system of one transient stage: the circuit, the shared context, the stage's time
/// and TR-BDF2 phase.
pub struct TransientSystem<'a> {
    pub circuit: &'a mut CircuitInstance,
    pub context: AnalysisContext,
    /// Absolute time at the point this phase solves (t_{n+γ} for the TR stage,
    /// t_{n+1} for the BDF2 stage).
    pub time: f64,
    /// Which TR-BDF2 sub-step the next assemble stamps.
    pub phase: TrBdf2Phase,
    /// Full step size `h = t_{n+1} − t_n`.
    pub time_step: f64,
    /// Last accepted step size, so the TR stage can re-derive the previous
    /// capacitor current. Updated after each accepted BDF2 phase.
    pub prev_time_step: f64,
    /// Where the next step stands relative to a jump (§15.2.6): set by `device_attempt`.
    pub jump: JumpPosition,
    /// Whether the last accepted step read a jump: the step after it is `JumpPosition::After`.
    /// Time-loop state, kept by `AcceptUndo` and `AnalogResume`.
    pub last_read_jump: bool,
    pub tfinal: f64,
    /// An error a Newton callback met (they return nothing): the driver
    /// takes it after the solve that raised it.
    pub(super) callback_error: Option<piperine_analog_solver::error::AnalogError>,
}

impl<'a> NonLinearSystem<AnalogReference, f64> for TransientSystem<'a> {
    fn assemble(
        &mut self,
        state: &CircularArrayBuffer2<f64>,
    ) -> crate::circuit::result::Result<Vec<Stamp<AnalogReference, f64>>> {
        let mut stamps = StampList::default();
        self.assemble_device(state, &mut stamps)?;
        Ok(stamps.into_vec())
    }

    fn assemble_into(
        &mut self,
        state: &CircularArrayBuffer2<f64>,
        out: &mut StampList<AnalogReference, f64>,
    ) -> crate::circuit::result::Result<()> {
        self.assemble_device(state, out)
    }

    /// The positions the devices declare and those of the shunts: no device is called before the operating point.
    fn positions(&mut self, _state: &CircularArrayBuffer2<f64>) -> crate::circuit::result::Result<Vec<(AnalogReference, AnalogReference)>> {
        let mut positions = self.circuit.abi.analog.plan().pattern();
        positions.extend(self.shunted_nodes().into_iter().map(|node| (node.clone(), node)));
        Ok(positions)
    }

    fn netlist(&self) -> &piperine_analog_solver::netlist::AnalogNetlist {
        self.circuit.netlist()
    }

    fn seed_known(&self, guess: &mut ndarray::Array1<f64>) {
        if let Some(guess) = guess.as_slice_mut() {
            self.circuit.abi.analog.seed_last_accepted(guess);
        }
    }

    fn defined_unknowns(&self) -> std::sync::Arc<std::collections::BTreeSet<usize>> {
        self.circuit.abi.analog.plan().outputs()
    }

    fn limiting_report(&self) -> Vec<LimitState> {
        self.circuit.abi.analog.limiting_active()
    }

    /// Every Newton iteration but the first ends here (ABI §6.2).
    fn before_iter_callback(&mut self, _state: &CircularArrayBuffer2<f64>, iteration_number: usize) {
        if iteration_number > 0 {
            self.circuit.abi.analog.end_iteration();
        }
    }

    /// A converged stage gains a row of the Newton buffer: the assembly's term
    /// histories gain theirs, at the same point and in the same call.
    fn convergence_success_callback(
        &mut self,
        _state: &CircularArrayBuffer2<f64>,
        converged: &ArrayView1<f64>,
    ) {
        let amb = self.ambient();
        let bound = &mut self.circuit.abi;
        bound.analog.end_iteration();
        if let Err(e) = bound.analog.push_stage(&converged.to_vec(), amb) {
            self.callback_error.get_or_insert(e);
        }
    }
}

impl TransientSystem<'_> {
    /// The coordinates of the stage being solved (ABI §7.1).
    pub(super) fn ambient(&self) -> SolveEnvironment {
        SolveEnvironment {
            time: self.time,
            frequency: 0.0,
            is_static: false,
            equilibrium: false,
            gmin: self.context.tolerances.gmin,
            source_scale: 1.0,
        }
    }

    /// Fills `out` with the stamps of one stage of a circuit of devices: `FLOW` terms in their
    /// Norton form, `DDT` terms through the TR-BDF2 companion over their own
    /// history, `DELAY` terms from theirs, then the solver's shunts.
    pub(super) fn assemble_device(
        &mut self,
        state: &CircularArrayBuffer2<f64>,
        out: &mut StampList<AnalogReference, f64>,
    ) -> crate::circuit::result::Result<()> {
        let owned;
        let x: &[f64] = match state.latest().and_then(|row| row.to_slice()) {
            Some(row) => row,
            None => {
                owned = state.latest().map_or_else(|| vec![0.0; state.size()], |row| row.to_vec());
                &owned
            }
        };
        let stage = self.stage();
        let amb = self.ambient();
        let bound = &mut self.circuit.abi;
        bound.analog.assemble_tran_into(x, amb, stage, out)?;
        if !out.all_finite()
            && let Some(err) = piperine_analog_solver::stamp_validation::StampValidation::non_finite_error("devices", &out.to_vec())
        {
            return Err(err);
        }
        let gshunt = self.context.tolerances.gshunt;
        for node in self.shunted_nodes() {
            out.matrix(&node, &node, gshunt);
        }
        Ok(())
    }

    /// The stage the present solve integrates.
    fn stage(&self) -> DdtStage {
        DdtStage { phase: self.phase, time_step: self.time_step, prev_time_step: self.prev_time_step, jump: self.jump }
    }

    /// The nodes the user's `gshunt` ties to ground: every one, or none without a `gshunt`.
    fn shunted_nodes(&self) -> Vec<AnalogReference> {
        if self.context.tolerances.gshunt <= 0.0 {
            return Vec::new();
        }
        let references = self.circuit.netlist().all_references().into_iter();
        references.filter(|reference| reference.variable().is_node() && !reference.variable().is_ground()).cloned().collect()
    }

    /// The error a callback met during the solve just run, if any.
    pub(super) fn take_callback_error(&mut self) -> crate::circuit::result::Result<()> {
        self.callback_error.take().map_or(Ok(()), Err)
    }
}
