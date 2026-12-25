//! `DDT` terms (ABI §6, design `DDT`): the solver owns the companion.
//! Each `DDT` term keeps a ring of its accepted values `q`, pushed once per
//! converged solve at the points the Newton state buffer gains a row, so
//! lookback `k` here is `states.view(k)` there. A transient stage adds the
//! TR-BDF2 companion current of `TrBdf2::stage_coefficients` over that ring, with
//! the trapezoidal stage's previous-derivative correction, exactly as the
//! hand-written capacitor of `piperine-solver/tests/helpers/devices.rs`
//! (`C::load_transient`) computes it with `c·v(row)` in place of the ring.
//! An equilibrium solve, or a step that is not positive, adds nothing.

use crate::math::integration::{TrBdf2, TrBdf2Phase};
use crate::math::linear::StampList;
use crate::netlist::AnalogReference;

use super::flow::{FlowStamp, Linear};
use super::plan::TermPlan;
use super::tangent::StepMotion;

/// Where a TR-BDF2 step stands relative to a jump (§15.2.6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JumpPosition {
    /// No jump is involved: a regular step.
    #[default]
    None,
    /// The step reads a jump: first order from end to end.
    Reads,
    /// The step follows the one that read a jump: its trapezoidal stage subtracts the
    /// derivative that step ended with.
    After,
}

/// One TR-BDF2 stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DdtStage {
    /// The integration phase within the TR-BDF2 step.
    pub phase: TrBdf2Phase,
    /// The full step `h` of the TR-BDF2 step this stage belongs to.
    pub time_step: f64,
    /// The previous accepted step; 0 after a discontinuity (restart).
    pub prev_time_step: f64,
    /// Where the step stands relative to a jump.
    pub jump: JumpPosition,
}

impl DdtStage {
    /// The companion coefficients `(c0, c1, c2)` of this stage: the first-order ones of
    /// `TrBdf2::jump_coefficients` in the step that reads a jump, `TrBdf2::stage_coefficients` otherwise.
    pub(crate) fn coefficients(&self) -> (f64, f64, f64) {
        match self.jump {
            JumpPosition::Reads => TrBdf2::jump_coefficients(self.phase, self.time_step),
            JumpPosition::None | JumpPosition::After => TrBdf2::stage_coefficients(self.phase, self.time_step, self.prev_time_step),
        }
    }

    /// Whether the companion subtracts the derivative the step before ended with, as [`History::companion_current`] does.
    pub(super) fn subtracts_previous_current(&self) -> bool {
        matches!(self.phase, TrBdf2Phase::Trapezoidal) && (self.jump == JumpPosition::After || self.prev_time_step > 0.0)
    }

    /// How the time of the stage moves when the ends of its step move by `motion`.
    pub(super) fn time_motion(&self, motion: StepMotion) -> f64 {
        match self.phase {
            TrBdf2Phase::Trapezoidal => motion.start + TrBdf2::GAMMA * (motion.end - motion.start),
            TrBdf2Phase::Bdf2 => motion.end,
        }
    }
}

/// The accepted values of one `DDT` term, newest first: lookbacks 1 to 3, as
/// a transient Newton buffer of depth 4 holds them behind its iterate, each with the
/// companion current (the term's derivative) its stage computed there: 0 for a row no stage
/// produced (an operating point, an initial condition).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct History {
    charge: [f64; 3],
    current: [f64; 3],
    len: usize,
}

impl History {
    /// Records the value of a converged solve and the companion current at it.
    pub fn push(&mut self, q: f64, i: f64) {
        self.charge = [q, self.charge[0], self.charge[1]];
        self.current = [i, self.current[0], self.current[1]];
        self.len = (self.len + 1).min(3);
    }

    /// The companion current `lookback` (1 to 3) solves back; 0 when the history is shorter.
    pub fn current_back(&self, lookback: usize) -> f64 {
        if lookback <= self.len { self.current[lookback - 1] } else { 0.0 }
    }

    /// The value `lookback` (1 to 3) solves back; 0 when the history is
    /// shorter, as a missing buffer row reads 0 in `C::load_transient`.
    pub fn back(&self, lookback: usize) -> f64 {
        if lookback <= self.len { self.charge[lookback - 1] } else { 0.0 }
    }

    /// The companion current `i = c0·q + c1·q₁ + c2·q₂` of a term whose value at the solve of `stage`
    /// is `q` (minus the previous derivative in a trapezoidal stage: the stored one after a jump step, the
    /// BDF2 re-derivation after a regular step); 0
    /// when the step is not positive.
    pub fn companion_current(&self, stage: DdtStage, q: f64) -> f64 {
        if stage.time_step <= 0.0 {
            return 0.0;
        }
        let (c0, c1, c2) = stage.coefficients();
        let mut i = c0 * q + c1 * self.back(1) + c2 * self.back(2);
        if matches!(stage.phase, TrBdf2Phase::Trapezoidal) && stage.jump == JumpPosition::After {
            i -= self.current_back(1);
        } else if matches!(stage.phase, TrBdf2Phase::Trapezoidal) && stage.prev_time_step > 0.0 {
            let (d0, d1, d2) = TrBdf2::phase_coefficients(TrBdf2Phase::Bdf2, stage.prev_time_step);
            i -= d0 * self.back(1) + d1 * self.back(2) + d2 * self.back(3);
        }
        i
    }
}

/// The companion stamps of one `DDT` term at the iterate: the part of the assembly its stage reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DdtStamp<'a> {
    /// The term whose rows are stamped.
    pub term: &'a TermPlan,
    /// The term's value (`linear.v = q`) and partials at the iterate.
    pub linear: Linear<'a>,
    /// The accepted values of the term.
    pub history: &'a History,
    /// The TR-BDF2 stage being stamped.
    pub stage: DdtStage,
}

impl DdtStamp<'_> {
    /// The companion stamps of a `DDT` term of value `lin.v = q` at iterate `x`:
    /// `i = c0·q + c1·q₁ + c2·q₂` (minus the previous BDF2 derivative in a
    /// trapezoidal stage after a regular step), the Jacobian `c0·∂q/∂x_j` and the
    /// right side `c0·Σ ∂q/∂x_j·x_j − i`. With `h ≤ 0` every position is stamped
    /// with 0.
    pub fn stamp(&self, x: &[f64], out: &mut StampList<AnalogReference, f64>) {
        let rows = FlowStamp::new(self.term, self.linear);
        if self.stage.time_step <= 0.0 {
            rows.rows(0.0, 0.0, out);
            return;
        }
        let (c0, ..) = self.stage.coefficients();
        let i = self.history.companion_current(self.stage, self.linear.value);
        rows.rows(c0, c0 * self.linear.dot(x) - i, out);
    }
}
