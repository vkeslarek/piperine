//! What a corner or a jump under the solution takes (§23.3): a term whose value has another derivative on each side of the solution, along the
//! motion a param gives it. The tangent of the solve is then that of neither side. What it is off by is one more linear solve of the same
//! matrix, from the term's own equations: an unknown that moves by it has no derivative, and one it does not reach, or reaches by
//! less than two slopes that agree may differ by, keeps its number.
//!
//! The next solve may stand on no corner, so the loss is of the point alone, unless a term keeps the value for later: what that term
//! gives then has no derivative to the end of the run.

use std::collections::BTreeMap;

use piperine_analog_solver::device::{Assembly, DdtStage, ObservedValue, PointTangent, ReadTangents, SolveEnvironment, TermCorner};
use piperine_analog_solver::math::faer::FactoredMatrix;

use super::ForwardSensitivity;
use crate::circuit::result::Result;
use crate::protocol::MissingGradient;

/// The solve a point came from, as the corners under it are weighed over it.
pub(super) struct PointSolve<'a> {
    /// The stage; `None` of an equilibrium.
    pub(super) stage: Option<DdtStage>,
    /// Its matrix.
    pub(super) matrix: &'a FactoredMatrix,
    /// The rows held at a value.
    pub(super) held: &'a [usize],
}

impl ForwardSensitivity {
    /// Two derivatives that differ by this part agree, as those of a difference do.
    pub(super) const AGREES: f64 = 1e-6;

    /// Takes the derivatives by `param` that the corners under the point `at`, the end of `solve`, leave without one.
    pub(super) fn turn(&mut self, param: usize, at: (&[f64], SolveEnvironment), solve: &PointSolve<'_>, analog: &mut Assembly) -> Result<()> {
        let corners = self.corners_under(param, at, solve.stage, analog)?;
        for corner in corners {
            let reason = self.corner_reason(&corner.why);
            let reached = self.reached_by(param, &corner, at.0, solve)?;
            let is_counted = reached.contains(&true) || corner.apart == 0.0 || !corner.apart.is_finite();
            if solve.stage.is_some() && corner.keeps && is_counted {
                self.state.directions[param].turned.entry(corner.term).or_insert(reason);
            }
            self.state.directions[param].losses.turn(&reached, reason);
        }
        if solve.stage.is_some() { self.keep_turned(param, analog) } else { Ok(()) }
    }

    /// The same of the point `at` a run starts from, whose own derivatives its equilibrium has judged: what its terms keep for the first step.
    pub(super) fn turn_histories(&mut self, param: usize, at: (&[f64], SolveEnvironment), analog: &mut Assembly) -> Result<()> {
        for corner in self.corners_under(param, at, None, analog)?.into_iter().filter(|corner| corner.keeps) {
            let reason = self.corner_reason(&corner.why);
            self.state.directions[param].turned.entry(corner.term).or_insert(reason);
        }
        self.keep_turned(param, analog)
    }

    /// The number of the reason `why`.
    pub(super) fn corner_reason(&self, why: &str) -> u32 {
        self.reasons.number(MissingGradient::NoDerivative { why: why.to_string() })
    }

    /// Why `observed` has no derivative by `param`: a term it reads the past of kept a value on a corner; `None` when it reads none.
    pub(super) fn turned_term(&self, param: usize, observed: ObservedValue<'_>, analog: &Assembly) -> Result<Option<u32>> {
        for (term, reason) in &self.state.directions[param].turned {
            if analog.observes_kept(observed, *term)? {
                return Ok(Some(*reason));
            }
        }
        Ok(None)
    }

    /// The terms on a corner at the point `at` along the motion by `param`.
    fn corners_under(&self, param: usize, (solution, ambient): (&[f64], SolveEnvironment), stage: Option<DdtStage>, analog: &mut Assembly) -> Result<Vec<TermCorner>> {
        let direction = &self.state.directions[param];
        let time = if stage.is_some() { self.state.motion.times()[param] } else { 0.0 };
        let at = PointTangent { solution, ambient, time, reads: ReadTangents { slots: &direction.slots, scale: self.scale(param) } };
        Ok(analog.corners(&at, &direction.unknowns, stage, &direction.history)?)
    }

    /// The unknowns `corner` leaves without a derivative.
    fn reached_by(&mut self, param: usize, corner: &TermCorner, solution: &[f64], solve: &PointSolve<'_>) -> Result<Vec<bool>> {
        let size = self.linear.size();
        let ends = || corner.ends.into_iter().zip([1.0, -1.0]).filter_map(|(row, sign)| Some((row?, sign)));
        if corner.apart == 0.0 || (corner.apart.is_finite() && ends().next().is_none()) {
            return Ok(vec![false; size]);
        }
        if !corner.apart.is_finite() {
            // how much of it an unknown takes is not known: all that is solved together with it
            let rows: Vec<usize> = ends().map(|(row, _)| row).collect();
            return Ok(self.linear.blocks().together_with(&rows));
        }
        let mut right_side = vec![0.0; size];
        ends().filter(|(row, _)| !solve.held.contains(row)).for_each(|(row, sign)| right_side[row] += sign * corner.apart);
        self.state.directions[param].losses.clear_rows(&mut right_side);
        let share = self.linear.solve(solve.matrix, &right_side)?;
        Ok(self.which_count(param, &share, solution))
    }

    /// The unknowns whose derivative by `param` the change `share` is a part of that counts: more than two slopes that agree differ by, more
    /// than the rounding of the solve that gave both, and more than the value of `solution` tells when the param changes by its own size.
    fn which_count(&self, param: usize, share: &[f64], solution: &[f64]) -> Vec<bool> {
        let moved = &self.state.directions[param].unknowns;
        let kind = |unknown: usize| (self.linear.blocks().of_row(unknown), self.nodes[unknown]);
        let mut largest: BTreeMap<(usize, bool), f64> = BTreeMap::new();
        for unknown in 0..share.len() {
            let known = largest.entry(kind(unknown)).or_default();
            *known = known.max(share[unknown].abs()).max(moved[unknown].abs());
        }
        let scale = self.scale(param);
        let counts = |unknown: usize| {
            let part = share[unknown].abs();
            part > Self::AGREES * moved[unknown].abs() && part > Self::NOTHING * largest[&kind(unknown)] && part * scale > f64::EPSILON * solution[unknown].abs()
        };
        (0..share.len()).map(counts).collect()
    }

    /// Has each term that keeps for a later solve a value of an unknown the point took the derivative of lose its own.
    fn keep_turned(&mut self, param: usize, analog: &Assembly) -> Result<()> {
        for (reason, unknowns) in self.state.directions[param].losses.turned() {
            for term in analog.terms_that_keep(&unknowns)? {
                self.state.directions[param].turned.entry(term).or_insert(reason);
            }
        }
        Ok(())
    }
}
