//! What the solver of a transient holds beside its circuit and what a host lends it: moved out of a `TransientSolver` when
//! a run pauses and back into one when it goes on. The two methods here are the only places that list the fields, so one
//! added later does not compile until it is placed.

use piperine_analog_solver::convergence::PiController;
use piperine_analog_solver::device::JumpPosition;
use piperine_analog_solver::error::AnalogError;
use piperine_analog_solver::math::initial_value::InitialValue;
use piperine_analog_solver::math::integration::TrBdf2Phase;
use piperine_analog_solver::math::newton_raphson::NewtonRaphsonSolver;
use piperine_analog_solver::netlist::AnalogReference;
use piperine_analog_solver::tolerances::UnknownTolerances;

use super::{DeviceMark, TransientAnalysisOptions, TransientSolver, TransientSystem};
use crate::analyses::AnalysisContext;
use crate::analyses::gradient::ForwardSensitivity;
use crate::circuit::instance::CircuitInstance;
use crate::circuit::result::TransientStep;

/// The fields of a `TransientSolver` and of its `TransientSystem`, by the same names, but the circuit and the host's hooks.
pub(crate) struct SolverParts {
    /// The Newton solver, with the last solutions.
    pub(crate) solver: NewtonRaphsonSolver<AnalogReference, f64>,
    /// The tolerances of the run by unknown.
    unknown_tolerances: UnknownTolerances,
    /// What the run was asked for.
    pub(crate) options: TransientAnalysisOptions,
    /// The run configuration, its tolerances tightened by the circuit's natures.
    pub(crate) context: AnalysisContext,
    /// The timestep controller.
    pub(crate) stepper: PiController,
    /// Whether the terms hold the last accepted solution.
    pub(crate) terms_evaluated: bool,
    initial_conditions: Vec<InitialValue<AnalogReference, f64>>,
    reentry_state: Option<TransientStep>,
    time: f64,
    phase: TrBdf2Phase,
    time_step: f64,
    prev_time_step: f64,
    jump: JumpPosition,
    last_read_jump: bool,
    /// The stop of the run.
    pub(super) tfinal: f64,
    callback_error: Option<AnalogError>,
    /// The last checkpoint released, whose buffers the next one is written to.
    released_mark: Option<DeviceMark>,
    /// The derivatives the run carries.
    pub(super) gradients: Option<ForwardSensitivity>,
}

impl<'a> TransientSolver<'a> {
    /// The solver of `circuit` in the state `parts`, with no hook of a host.
    pub(super) fn from_parts(circuit: &'a mut CircuitInstance, parts: SolverParts) -> TransientSolver<'a> {
        let SolverParts {
            solver,
            unknown_tolerances,
            options,
            context,
            stepper,
            terms_evaluated,
            initial_conditions,
            reentry_state,
            time,
            phase,
            time_step,
            prev_time_step,
            jump,
            last_read_jump,
            tfinal,
            callback_error,
            released_mark,
            gradients,
        } = parts;
        let system = TransientSystem {
            circuit,
            context,
            time,
            phase,
            time_step,
            prev_time_step,
            jump,
            last_read_jump,
            tfinal,
            callback_error,
        };
        TransientSolver {
            system,
            solver,
            unknown_tolerances,
            options,
            initial_conditions,
            stepper,
            reentry_state,
            terms_evaluated,
            released_mark,
            // made again at the first step recorded, from the circuit lent now
            snapshot_values: Default::default(),
            gradients,
            host: Default::default(),
        }
    }

    /// The state of the solver; the circuit and the host's hooks go back to who lent them.
    pub(super) fn into_parts(self) -> SolverParts {
        let TransientSolver {
            system,
            solver,
            unknown_tolerances,
            options,
            initial_conditions,
            stepper,
            reentry_state,
            terms_evaluated,
            released_mark,
            snapshot_values: _,
            gradients,
            host: _,
        } = self;
        let TransientSystem {
            circuit: _,
            context,
            time,
            phase,
            time_step,
            prev_time_step,
            jump,
            last_read_jump,
            tfinal,
            callback_error,
        } = system;
        SolverParts {
            solver,
            unknown_tolerances,
            options,
            context,
            stepper,
            terms_evaluated,
            initial_conditions,
            reentry_state,
            time,
            phase,
            time_step,
            prev_time_step,
            jump,
            last_read_jump,
            tfinal,
            callback_error,
            released_mark,
            gradients,
        }
    }
}
