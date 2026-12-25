//! The tangent of a solve as it was computed (LRM §23.3): what the right side of a stage, and of an equilibrium, gains when a
//! param moves, with everything the solve read moving along: its unknowns' history, the discrete values and its two ends in
//! time. The Jacobian is the solve's own, so the tangent of the unknowns is one linear solve of it.
//!
//! Every method of the assembly that takes these is called where the solve stood: the histories and the slots are those the solve read, and nothing of
//! the assembly but the cached calls of its functions changes. A host that walks an accepted step again sets the assembly aside
//! and puts it back ([`Assembly::set_aside`](super::assembly::Assembly::set_aside)). Contributions are summed into the right side with the sign of `J * D = right side`.
//!
//! A read that moves and has no declared partial (a param, a carrier or the time) is differenced along its motion, the function called
//! with only the reals that move changed; where that cannot be done it is an error that names the read. A tangent that is not computed
//! is an error, never 0.

use super::assembly::SolveEnvironment;
use super::ddt::DdtStage;
use super::history_tangent::HistoryTangents;
use super::read_motion::ReadMotion;

/// How a parameter derivative was computed (— always reported).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensitivityEngine {
    /// Analytic `∂F/∂p` from the partials the shape declares against the param.
    Analytic,
    /// Stamp perturbation at the operating point — no declared path reaches a term, or a function on the way declares no
    /// partial.
    StampPerturbation,
    /// The declared partials, and a central difference of the steady gain of a `CONVOLUTION` term, or in a transient of its
    /// kernel, whose functions declare none (ABI §7.3, condition 4): analytic but for that one difference.
    SteadyGainDifference,
}

impl SensitivityEngine {
    /// The engine of a derivative made of a part by `self` and one by `other`.
    pub(crate) fn with(self, other: SensitivityEngine) -> SensitivityEngine {
        match (self, other) {
            (SensitivityEngine::StampPerturbation, _) | (_, SensitivityEngine::StampPerturbation) => SensitivityEngine::StampPerturbation,
            (SensitivityEngine::SteadyGainDifference, _) | (_, SensitivityEngine::SteadyGainDifference) => SensitivityEngine::SteadyGainDifference,
            _ => SensitivityEngine::Analytic,
        }
    }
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
    /// By discrete slot of the assembly: the reals of its bytes that move, or that moved at some time of the run and now stand still, with
    /// a derivative of 0: what the slot held before its last change may still move, and nothing keeps how, so a read of it is refused. A slot
    /// with none never moved. Empty where nothing discrete moves, as in the time direction.
    pub slots: &'a [Vec<LeafTangent>],
    /// The change of the param (of the time, for the motion of an end alone) that a difference is relative to; above 0.
    pub scale: f64,
}

impl<'a> ReadTangents<'a> {
    /// The motion of these reals together with that of the unknowns, empty where they are held, and of the time.
    pub(super) fn along(&self, unknowns: &'a [f64], time: f64) -> ReadMotion<'a> {
        ReadMotion { unknowns, slots: self.slots, tolerances: &[], time, scale: self.scale }
    }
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

impl PointTangent<'_> {
    /// The tangents that hold how the outputs of the terms move at the point: `history` after a stage, and none at an equilibrium, where
    /// they are worked out from the point itself.
    pub(super) fn kept_outputs<'h>(&self, history: &'h HistoryTangents) -> Option<&'h HistoryTangents> {
        (!self.ambient.equilibrium).then_some(history)
    }
}

/// A value of an instance a host prints beside the unknowns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedValue<'a> {
    /// The flow of a term, as [`Assembly::accepted_flow`](super::assembly::Assembly::accepted_flow) gives it.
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

/// A term whose value stands on a corner or a jump along the motion of a solution: what it gives has another derivative on each side.
#[derive(Clone, Debug, PartialEq)]
pub struct TermCorner {
    /// The index of the instance and the position of the term in it.
    pub term: (usize, usize),
    /// The equations it adds to and takes from; `None` for ground, or for a term that names no pin.
    pub ends: [Option<usize>; 2],
    /// How far apart the two derivatives of what it adds to its equations in the solve are: 0 where it adds nothing there, infinite where that is
    /// not known.
    pub apart: f64,
    /// Whether a later solve reads the value.
    pub keeps: bool,
    /// What stands there, in words.
    pub why: String,
}
