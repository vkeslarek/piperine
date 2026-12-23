//! The tangent of a solve as it was computed (LRM §23.3): what the right side of a stage, and of an equilibrium, gains when a
//! param moves, with everything the solve read moving along: its unknowns' history, the discrete values and its two ends in
//! time. The Jacobian is the solve's own, so the tangent of the unknowns is one linear solve of it.
//!
//! Every method here is called where the solve stood: the histories and the slots are those the solve read, and nothing of
//! the assembly but the cached calls of its functions changes. A host that walks an accepted step again sets the assembly aside
//! and puts it back ([`Assembly::set_aside`]). Contributions are summed into the right side with the sign of `J * D = right side`.
//!
//! A read that moves and has no declared partial (a param, a carrier or the time) is differenced along its motion, the function called
//! with only the reals that move changed; where that cannot be done it is an error that names the read. A tangent that is not computed
//! is an error, never 0.

use crate::error::{AnalogError, SolverDomain};

use super::assembly::{Assembly, SolveEnvironment};
use super::ddt::DdtStage;
use super::history_tangent::HistoryTangents;

/// How a parameter derivative was computed (— always reported).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitivityEngine {
    /// Analytic `∂F/∂p` from the partials the shape declares against the param.
    Analytic,
    /// Stamp perturbation at the operating point — no declared path reaches a term, or a function on the way declares no
    /// partial.
    StampPerturbation,
    /// The declared partials, and a central difference of the steady gain of a `CONVOLUTION` term whose kernel
    /// functions declare none (ABI §7.3, condition 4): analytic but for that one difference.
    SteadyGainDifference,
}

/// How the ends of a step move with the param: `dt/dp` of each, in seconds per unit of the param.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepMotion {
    /// Of the time the step starts at.
    pub start: f64,
    /// Of the time the step ends at.
    pub end: f64,
}

/// How the unknowns of a converged stage move. Both are the same but at the end of a step that holds a backward-Euler
/// stage: there the solution depends on the length of the step to first order only, so what the scheme computes and what
/// the solution does part.
#[derive(Clone, Copy, Debug)]
pub struct SolvedTangent<'a> {
    /// The derivative of the stage as it was computed, its length moving: what the current of a charge moves by, which is
    /// a difference of the step's own rows.
    pub computed: &'a [f64],
    /// The derivative of the solution, moved along the end of the step by its rate: what the state moves by, and so what the
    /// next step starts from.
    pub kept: &'a [f64],
}

/// The tangent of one real of a value: the `f64` at a byte of its layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafTangent {
    /// Where the real is, in bytes from the start of the value, as a partial names it (ABI §7.4).
    pub byte: u32,
    /// Its derivative.
    pub value: f64,
}

/// The tangents of the discrete values a solve read, params and carriers alike.
#[derive(Clone, Copy, Debug)]
pub struct ReadTangents<'a> {
    /// By discrete slot of the assembly: the reals of its bytes that move. A slot with none does not move.
    pub slots: &'a [Vec<LeafTangent>],
    /// The change of the param (of the time, for the motion of an end alone) that a difference is relative to; above 0.
    pub scale: f64,
}

/// One converged transient stage and how what it read moves.
#[derive(Clone, Copy, Debug)]
pub struct StageTangent<'a> {
    /// The stage, as it was assembled.
    pub stage: DdtStage,
    /// Its converged solution.
    pub solution: &'a [f64],
    /// The environment it was solved in, its time included.
    pub ambient: SolveEnvironment,
    /// The motion of the step's ends.
    pub motion: StepMotion,
    /// The motion of the discrete values.
    pub reads: ReadTangents<'a>,
}

/// One solution of the circuit and how what it was solved over moves: an equilibrium, or an accepted point of a transient.
#[derive(Clone, Copy, Debug)]
pub struct PointTangent<'a> {
    /// The solution.
    pub solution: &'a [f64],
    /// The environment it was solved in.
    pub ambient: SolveEnvironment,
    /// `dt/dp` of the point's time: 0 at an operating point.
    pub time: f64,
    /// The motion of the discrete values.
    pub reads: ReadTangents<'a>,
}

/// A value of an instance a host prints beside the unknowns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedValue<'a> {
    /// The flow of a term, as [`Assembly::accepted_flow`] gives it.
    Flow {
        /// The instance's path.
        instance: &'a str,
        /// The term's name.
        term: &'a str,
    },
    /// A real of an operating-point variable.
    Variable {
        /// The instance's path.
        instance: &'a str,
        /// The variable's name.
        name: &'a str,
        /// Where the real is in the variable's bytes.
        byte: u32,
    },
}

impl Assembly {
    /// The refusal of a tangent nothing here computes: `what`, and the task that writes it.
    pub(super) fn no_tangent(what: &str, task: &str) -> AnalogError {
        AnalogError::simple(SolverDomain::Sensitivity, format!("{what} is not computed yet (gradients {task})"))
    }

    /// Adds to `right_side`, by equation, what moves in the stage `at` with its unknowns held: the partials of every term
    /// against the discrete values and the time, and the companion of each charge in its history and in its coefficients.
    /// Called before [`Assembly::push_stage`] of that stage, with the history tangents of the same moment. The time
    /// direction is the same call with a still history, no discrete motion and an end that moves by 1.
    pub fn stage_tangent(&mut self, _at: &StageTangent<'_>, _history: &HistoryTangents, _right_side: &mut [f64]) -> Result<SensitivityEngine, AnalogError> {
        Err(Assembly::no_tangent("the tangent of a transient stage", "T13"))
    }

    /// Records in `history` the tangents of the charges and of their currents at the stage `at`, whose unknowns move by
    /// `unknowns`: what [`Assembly::push_stage`] records of their values, and called beside it. The current kept is the derivative the
    /// next trapezoidal stage subtracts, whether it reads it stored or takes it again from the rows.
    pub fn keep_stage_tangent(&mut self, _at: &StageTangent<'_>, _unknowns: &SolvedTangent<'_>, _history: &mut HistoryTangents) -> Result<(), AnalogError> {
        Err(Assembly::no_tangent("the tangent of a charge", "T13"))
    }

    /// Adds to `right_side`, by equation, one round of the rate `dx/dt` of the unknowns at the last stage `at` of a step, solved with the
    /// Jacobian of that stage: with `c0` its weight of the present charge, `c0 * i - dF/dt` in the first round (`before` is `None`),
    /// `i` the current of each charge less what its own time dependence gives, and `c0 * dq/dx * before - dF/dt` in a round after
    /// it. Each round is the rate one more width `1 / c0` on. Called before [`Assembly::push_stage`] of that stage.
    pub fn rate_right_side(&mut self, _at: &StageTangent<'_>, _before: Option<&[f64]>, _right_side: &mut [f64]) -> Result<(), AnalogError> {
        Err(Assembly::no_tangent("the rate of a solution", "T13"))
    }

    /// Records in `history` the tangents of what an acceptance records: the samples of the delays and the convolutions and
    /// the values `LAST_ACCEPTED` terms keep. Called beside [`Assembly::accept`] of the point `at`, before it.
    pub fn keep_accepted_tangent(&mut self, _at: &PointTangent<'_>, _unknowns: &[f64], _history: &mut HistoryTangents) -> Result<(), AnalogError> {
        Err(Assembly::no_tangent("the tangent of a history", "T14"))
    }

    /// The history tangents of a transient that starts at the point `at`, whose unknowns move by `unknowns`.
    pub fn start_tangent(&mut self, _at: &PointTangent<'_>, _unknowns: &[f64]) -> Result<HistoryTangents, AnalogError> {
        Err(Assembly::no_tangent("the tangent of a start", "T14"))
    }

    /// Adds to `right_side`, by equation, what moves in the equilibrium `at` with its unknowns held.
    pub fn equilibrium_tangent(&mut self, _at: &PointTangent<'_>, _right_side: &mut [f64]) -> Result<SensitivityEngine, AnalogError> {
        Err(Assembly::no_tangent("the tangent of an equilibrium", "T13"))
    }

    /// The moving derivative of `observed` at the accepted point `at`, whose unknowns move by `unknowns`. A variable has no declared
    /// partial: it is the central difference of its function along the unknowns, the discrete reals and the time together.
    pub fn observed_tangent(&mut self, _observed: ObservedValue<'_>, _at: &PointTangent<'_>, _unknowns: &[f64], _history: &HistoryTangents) -> Result<f64, AnalogError> {
        Err(Assembly::no_tangent("the tangent of a printed value", "T13"))
    }

    /// The equations a read of any of `slots` reaches, by index and in order: those whose unknowns lose their tangent when
    /// the value there has none.
    pub fn equations_reading(&self, _slots: &[u32]) -> Result<Vec<usize>, AnalogError> {
        Err(Assembly::no_tangent("the reach of a discrete value", "T13"))
    }
}
