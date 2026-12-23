//! What the solver of a transient holds beside its circuit and what a host lends it: moved out of a `TransientSolver` when
//! a run pauses and back into one when it goes on. The two methods here are the only places that list the fields, so one
//! added later does not compile until it is placed.

use piperine_analog_solver::convergence::ConvergencePlan;
use piperine_analog_solver::device::JumpPosition;
use piperine_analog_solver::error::AnalogError;
use piperine_analog_solver::math::initial_value::InitialValue;
use piperine_analog_solver::math::integration::TrBdf2Phase;
use piperine_analog_solver::math::newton_raphson::NewtonRaphsonSolver;
use piperine_analog_solver::netlist::AnalogReference;
use piperine_analog_solver::tolerances::Policy;

use super::scheduled_sets::{ScheduledSet, ScheduledWrite};
use super::{TransientAnalysisOptions, TransientSolver, TransientSystem, UicClamp};
use crate::analyses::AnalysisContext;
use crate::circuit::instance::CircuitInstance;
use crate::circuit::result::TransientStep;

/// The fields of a `TransientSolver` and of its `TransientSystem`, by the same names, but the circuit and the host's hooks.
pub(crate) struct SolverParts {
    /// The Newton solver, with the last solutions.
    pub(crate) solver: NewtonRaphsonSolver<AnalogReference, f64>,
    /// What the run was asked for.
    pub(crate) options: TransientAnalysisOptions,
    /// The run configuration, its tolerances tightened by the circuit's natures.
    pub(crate) context: AnalysisContext,
    /// The convergence plan.
    pub(crate) plan: ConvergencePlan,
    /// The convergence tunables.
    pub(crate) policy: Policy,
    /// Whether the terms hold the last accepted solution.
    pub(crate) terms_evaluated: bool,
    initial_conditions: Vec<InitialValue<AnalogReference, f64>>,
    sets: Vec<ScheduledSet>,
    net_writes: Vec<ScheduledWrite>,
    reentry_state: Option<TransientStep>,
    pauses: bool,
    time: f64,
    phase: TrBdf2Phase,
    time_step: f64,
    prev_time_step: f64,
    jump: JumpPosition,
    last_read_jump: bool,
    /// The stop of the run.
    pub(super) tfinal: f64,
    uic_clamps: Vec<UicClamp>,
    uic_hold: bool,
    callback_error: Option<AnalogError>,
}

impl<'a> TransientSolver<'a> {
    /// The solver of `circuit` in the state `parts`, with no hook of a host.
    pub(super) fn from_parts(circuit: &'a mut CircuitInstance, parts: SolverParts) -> TransientSolver<'a> {
        let SolverParts {
            solver,
            options,
            context,
            plan,
            policy,
            terms_evaluated,
            initial_conditions,
            sets,
            net_writes,
            reentry_state,
            pauses,
            time,
            phase,
            time_step,
            prev_time_step,
            jump,
            last_read_jump,
            tfinal,
            uic_clamps,
            uic_hold,
            callback_error,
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
            uic_clamps,
            uic_hold,
            callback_error,
        };
        TransientSolver {
            system,
            solver,
            options,
            initial_conditions,
            plan,
            policy,
            sets,
            net_writes,
            reentry_state,
            terms_evaluated,
            pauses,
            host: Default::default(),
        }
    }

    /// The state of the solver; the circuit and the host's hooks go back to who lent them.
    pub(super) fn into_parts(self) -> SolverParts {
        let TransientSolver {
            system,
            solver,
            options,
            initial_conditions,
            plan,
            policy,
            sets,
            net_writes,
            reentry_state,
            terms_evaluated,
            pauses,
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
            uic_clamps,
            uic_hold,
            callback_error,
        } = system;
        SolverParts {
            solver,
            options,
            context,
            plan,
            policy,
            terms_evaluated,
            initial_conditions,
            sets,
            net_writes,
            reentry_state,
            pauses,
            time,
            phase,
            time_step,
            prev_time_step,
            jump,
            last_read_jump,
            tfinal,
            uic_clamps,
            uic_hold,
            callback_error,
        }
    }
}
