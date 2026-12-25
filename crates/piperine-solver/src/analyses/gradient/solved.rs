//! A solve as the driver left it, kept until it is accepted: what the derivatives of a run walk again, on an assembly set aside.

use piperine_analog_solver::device::{Assembly, AssemblySnapshot, DdtStage, JumpPosition, ReadTangents, SolveEnvironment, StageTangent, StepMotion};
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_analog_solver::math::integration::{TrBdf2, TrBdf2Phase};
use piperine_analog_solver::math::linear::Stamp;
use piperine_analog_solver::netlist::AnalogReference;

use crate::circuit::result::Result;

/// One converged stage of a step.
pub(crate) struct SolvedStage {
    /// Its phase.
    pub(crate) phase: TrBdf2Phase,
    /// The time it was solved at, seconds.
    pub(crate) time: f64,
    /// Its solution.
    pub(crate) solution: Vec<f64>,
}

/// A step of a transient, or a zero-width solve, which is one stage.
pub(crate) struct SolvedStep {
    /// The assembly before it.
    pub(crate) before: AssemblySnapshot,
    /// Its length, as its stages read it.
    pub(crate) time_step: f64,
    /// The length of the step before it, 0 after a restart.
    pub(crate) prev_time_step: f64,
    /// Where it stands relative to a jump.
    pub(crate) jump: JumpPosition,
    /// The environment of its stages, but for their times.
    pub(crate) ambient: SolveEnvironment,
    /// Its stages, in order.
    pub(crate) stages: Vec<SolvedStage>,
}

/// The solve of an equilibrium.
pub(crate) struct SolvedEquilibrium {
    /// Its solution.
    pub(crate) solution: Vec<f64>,
    /// Its environment.
    pub(crate) ambient: SolveEnvironment,
    /// What the solver adds to the stamps of the devices.
    pub(crate) added: Vec<Stamp<AnalogReference, f64>>,
    /// The rows of the nodes held at a value, which take nothing of the devices.
    pub(crate) held: Vec<usize>,
}

/// The stamps of a converged solve taken again.
struct Restamped;

impl Restamped {
    /// The bound on the iterations a limit takes to reach the solution it converged to.
    const ITERATIONS: usize = 100;

    /// The stamps `assemble` makes at a solution once every limit is there: the Jacobian of the solve is that of the functions at the
    /// solution, not at the point a limit held before.
    fn settled(analog: &mut Assembly, mut assemble: impl FnMut(&mut Assembly) -> Result<Vec<Stamp<AnalogReference, f64>>>) -> Result<Vec<Stamp<AnalogReference, f64>>> {
        let mut settled = false;
        for _ in 0..Self::ITERATIONS {
            let stamps = assemble(analog)?;
            let quiet = analog.limiting_active().is_empty();
            if quiet && settled {
                return Ok(stamps);
            }
            settled = quiet;
            analog.end_iteration();
        }
        let message = format!("a limit does not reach the converged solution in {} iterations, so its Jacobian there is not known", Self::ITERATIONS);
        Err(AnalogError::simple(SolverDomain::Sensitivity, message))
    }
}

impl SolvedStep {
    /// The stage `solved` is, as the assembly reads it.
    pub(super) fn stage_of(&self, solved: &SolvedStage) -> DdtStage {
        DdtStage { phase: solved.phase, time_step: self.time_step, prev_time_step: self.prev_time_step, jump: self.jump }
    }

    /// The environment of the stage `solved`.
    pub(crate) fn ambient_of(&self, solved: &SolvedStage) -> SolveEnvironment {
        SolveEnvironment { time: solved.time, ..self.ambient }
    }

    /// The stage `solved` whose step moves by `motion` and whose discrete values by `reads`.
    pub(crate) fn stage_tangent<'a>(&self, solved: &'a SolvedStage, motion: StepMotion, reads: ReadTangents<'a>) -> StageTangent<'a> {
        StageTangent { stage: self.stage_of(solved), solution: &solved.solution, ambient: self.ambient_of(solved), motion, reads }
    }

    /// The time of its first stage from its start, in lengths of the step.
    pub(crate) fn first_stage(&self) -> Result<f64> {
        let first = self.stages.first().ok_or_else(|| AnalogError::simple(SolverDomain::Sensitivity, "internal error: a step with no stage"))?;
        Ok((first.time - self.start()?) / self.time_step)
    }

    /// Whether a stage of it is of first order: the step reads a jump, or none came before it.
    pub(crate) fn holds_backward_euler(&self) -> bool {
        self.jump == JumpPosition::Reads || self.prev_time_step <= 0.0
    }

    /// The solution at its end and the environment there.
    pub(crate) fn end(&self) -> Result<(&[f64], SolveEnvironment)> {
        match self.stages.last() {
            Some(last) => Ok((&last.solution, self.ambient_of(last))),
            None => Err(AnalogError::simple(SolverDomain::Sensitivity, "internal error: a step with no stage")),
        }
    }

    /// The time it starts at.
    pub(crate) fn start(&self) -> Result<f64> {
        Ok(self.end()?.1.time - self.time_step)
    }

    /// A first-order step of its own from `from` to `from + width` seconds after the start of this one, not solved yet: it holds the solution of the first stage.
    /// The assembly stands where the part starts.
    pub(crate) fn part(&self, from: f64, width: f64, analog: &Assembly) -> Result<SolvedStep> {
        let (time, solution) = (self.start()? + from + width, self.stages.first().map(|first| first.solution.clone()).unwrap_or_default());
        Ok(SolvedStep {
            before: analog.snapshot(),
            time_step: width / TrBdf2::GAMMA,
            prev_time_step: 0.0,
            jump: if from > 0.0 { JumpPosition::None } else { JumpPosition::Reads },
            ambient: self.ambient,
            stages: vec![SolvedStage { phase: TrBdf2Phase::Trapezoidal, time, solution }],
        })
    }

    /// How the ends of a [part](Self::part) move as its stage reads it, where its start moves by `from` and the time it ends at by `to`.
    pub(crate) fn part_motion(from: f64, to: f64) -> StepMotion {
        StepMotion { start: from, end: from + (to - from) / TrBdf2::GAMMA }
    }

    /// The device stamps of the stage `solved` at its solution. The assembly stands before the stage.
    pub(crate) fn assembled(&self, solved: &SolvedStage, analog: &mut Assembly) -> Result<Vec<Stamp<AnalogReference, f64>>> {
        self.stamped((solved, self.stage_of(solved)), analog)
    }

    /// The device stamps of `solved` taken as `stage`.
    fn stamped(&self, (solved, stage): (&SolvedStage, DdtStage), analog: &mut Assembly) -> Result<Vec<Stamp<AnalogReference, f64>>> {
        Restamped::settled(analog, |analog| {
            let mut stamps = Vec::new();
            analog.assemble_tran_into(&solved.solution, self.ambient_of(solved), stage, &mut stamps)?;
            Ok(stamps)
        })
    }
}

impl SolvedEquilibrium {
    /// The stamps at its solution, the solver's own among them.
    pub(crate) fn assembled(&self, analog: &mut Assembly) -> Result<Vec<Stamp<AnalogReference, f64>>> {
        let mut stamps = Restamped::settled(analog, |analog| analog.assemble_dc(&self.solution, self.ambient))?;
        for stamp in &mut stamps {
            if let Stamp::Matrix(row, _, value) = stamp
                && row.index().is_some_and(|row| self.held.contains(&row))
            {
                *value = 0.0;
            }
        }
        stamps.extend(self.added.iter().cloned());
        Ok(stamps)
    }
}
