//! `DDT` terms (ABI §6, design `DDT`): the solver owns the companion.
//! Each `DDT` term keeps a ring of its accepted values `q`, pushed once per
//! converged solve at the points the Newton state buffer gains a row, so
//! lookback `k` here is `states.view(k)` there. A transient stage adds the
//! TR-BDF2 companion current of `TrBdf2::stage_coefficients` over that ring, with
//! the trapezoidal stage's previous-derivative correction, exactly as the
//! hand-written capacitor of `piperine-solver/tests/helpers/devices.rs`
//! (`C::load_transient`) computes it with `c·v(row)` in place of the ring.
//! An equilibrium solve, or a step that is not positive, adds nothing.
//!
//! A term whose rule is not the companion alone (`DerivativeRule`, §17.2 Resolution "a derivative
//! of a derivative") also keeps a `Motion`: as many values as its rule reads, the time between them,
//! and how many belong to the present motion, so that it can take its derivative from the polynomial
//! through its last values and leave out the rows that are no sample of its motion.

use crate::math::integration::{BackwardDifference, TrBdf2, TrBdf2Phase};
use crate::math::linear::Stamp;
use crate::netlist::AnalogReference;

use super::differentiation::DerivativeRule;
use super::flow::{FlowStamp, Linear};
use super::plan::TermPlan;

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

    /// Whether the stage starts a motion: the trapezoidal stage of a step whose previous derivative is
    /// dropped (§15.2.6: after the operating point, a delivered change or a host `set`), whose newest row
    /// is the restart point.
    pub(crate) fn restarts(&self) -> bool {
        matches!(self.phase, TrBdf2Phase::Trapezoidal) && (self.prev_time_step <= 0.0 || self.jump == JumpPosition::Reads)
    }

    /// The time from the newest row to the solve of this stage: `γh` for the trapezoidal stage,
    /// `(1−γ)h` for the second.
    fn sub_step(&self) -> f64 {
        match self.phase {
            TrBdf2Phase::Trapezoidal => TrBdf2::GAMMA * self.time_step,
            TrBdf2Phase::Bdf2 => (1.0 - TrBdf2::GAMMA) * self.time_step,
        }
    }
}

/// A derivative as weights over values: `i = Σ weights[j]·q_j + constant`, `q_0` the value at the
/// solve, `q_j` the value `j` rows back.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DerivativeFormula {
    /// The weight of the value at the solve, then of each row back.
    pub weights: Vec<f64>,
    /// What the formula adds that is no value: the stored derivative a trapezoidal stage after a
    /// jump subtracts.
    pub constant: f64,
}

/// The rows of a term whose rule is not the companion alone (§17.2 Resolution "a derivative of a
/// derivative"): its values newest first, the time between each two, how many rows belong to the
/// present motion, and what the bound on its rounding reads.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Motion {
    /// The rule of the term.
    rule: DerivativeRule,
    /// The values, newest first.
    charge: Vec<f64>,
    /// `spacing[j]`: the time from row `j + 2` back to row `j + 1` back.
    spacing: Vec<f64>,
    /// How many rows are held, at most the capacity.
    stored: usize,
    /// How many rows the present motion has, its restart point included.
    rows: usize,
    /// Whether the present motion started at an equilibrium solve, whose derivatives are 0: then the rows
    /// before `rule.first_sample` are no samples and the derivative reads 0 there.
    hold: bool,
    /// Whether the restart being solved leaves every discrete slot the term's inputs read as it was: the
    /// motion then carries across it as across any step.
    carry: bool,
    /// The full step of the latest second stage; 0 before one.
    previous_step: f64,
    /// The bytes of the term's input slots at the latest converged solve.
    inputs: Vec<u8>,
    /// The sum of the magnitudes of the weights of the formula at the latest converged solve.
    gain: f64,
    /// The largest magnitude among the values that formula read.
    span: f64,
    /// The largest magnitude of the derivative over the rows held.
    scale: Vec<f64>,
    /// The rounding measured in the values over the latest `Motion::WINDOW` rows that could measure it:
    /// per row, how far the value lies from the polynomial through the `Motion::NOISE_ROWS − 1` rows before it,
    /// over the root sum of squares of that difference's weights.
    measured_noise: Vec<f64>,
    /// In the latest step that read a jump: the part of the step's change that no slope through its two stages
    /// accounts for, and the whole change; `None` after any other step.
    jump: Option<(f64, f64)>,
}

impl Motion {
    /// The rows the measure of the rounding reads: the value and the six before it.
    pub(super) const NOISE_ROWS: usize = 7;
    /// The rows over which the measured rounding is the largest.
    const WINDOW: usize = 8;

    /// The rows of a term of rule `rule`: as many as its formula reads, at least the three a TR-BDF2 companion
    /// reads, and for the first differentiation of a chain the `NOISE_ROWS` the measure of its rounding reads.
    fn of(rule: DerivativeRule) -> Motion {
        let capacity = if rule.points == 0 { 3 } else { rule.points.saturating_sub(1).max(Self::NOISE_ROWS) };
        Motion {
            rule,
            charge: vec![0.0; capacity],
            spacing: vec![0.0; capacity],
            stored: 0,
            rows: 0,
            hold: true,
            carry: false,
            previous_step: 0.0,
            inputs: Vec::new(),
            gain: 0.0,
            span: 0.0,
            scale: vec![0.0; capacity + 1],
            measured_noise: Vec::new(),
            jump: None,
        }
    }

    /// The stage as this motion takes it: a restart, or a step in or after a jump, whose inputs did not
    /// change is a regular step over the motion's own previous step (§17.2 Resolution "a derivative of a
    /// derivative"); any other stage as it is.
    fn effective(&self, stage: DdtStage) -> DdtStage {
        let special = stage.restarts() || stage.jump != JumpPosition::None;
        if special && self.carry && self.previous_step > 0.0 {
            DdtStage { prev_time_step: self.previous_step, jump: JumpPosition::None, ..stage }
        } else {
            stage
        }
    }

    /// Records the value `q` of a converged solve of `stage` (`None` for an equilibrium solve, which
    /// starts a motion that holds), its derivative `i` and the formula that gave it.
    fn push(&mut self, q: f64, i: f64, stage: Option<DdtStage>, formula: Option<&DerivativeFormula>) {
        self.span = formula.map_or(0.0, |formula| self.charge.iter().take(formula.weights.len() - 1).fold(q.abs(), |span, value| span.max(value.abs())));
        self.gain = formula.map_or(0.0, |formula| formula.weights.iter().map(|weight| weight.abs()).sum());
        self.charge.rotate_right(1);
        self.charge[0] = q;
        self.spacing.rotate_right(1);
        self.spacing[0] = stage.map_or(0.0, |stage| stage.sub_step());
        self.scale.rotate_right(1);
        self.scale[0] = i.abs();
        self.stored = (self.stored + 1).min(self.charge.len());
        let effective = stage.map(|stage| self.effective(stage));
        self.rows = match effective {
            None => {
                self.hold = true;
                1
            }
            Some(stage) if stage.restarts() => {
                self.hold &= self.rows <= 1;
                2
            }
            Some(_) => self.rows + 1,
        };
        if let Some(stage) = stage.filter(|stage| matches!(stage.phase, TrBdf2Phase::Bdf2)) {
            self.previous_step = stage.time_step;
        }
        self.measure_noise();
        self.measure_jump(effective);
    }

    /// Adds to the window the rounding the newest value shows, for the first differentiation of a chain (whose
    /// values are its argument, smooth between restarts: what lies off a polynomial through them is rounding)
    /// when the `NOISE_ROWS` newest rows all belong to the present motion. The second differentiation's values are
    /// derivatives, whose own truncation error such a measure would read as rounding; theirs is propagated instead.
    fn measure_noise(&mut self) {
        let rows = Self::NOISE_ROWS;
        if self.rule.points == 0 || self.stored < rows || self.rows < rows {
            return;
        }
        let mut offsets = Vec::with_capacity(rows);
        let mut time = 0.0;
        offsets.push(time);
        for spacing in &self.spacing[..rows - 1] {
            time -= spacing;
            offsets.push(time);
        }
        let weights = BackwardDifference::extrapolation(&offsets);
        // The weights sum to 1, so the distance from the extrapolation is their sum over each value's difference from
        // the newest, which keeps the roundoff of a large constant out of it.
        let distance: f64 = weights.iter().zip(&self.charge[1..rows]).map(|(weight, value)| weight * (value - self.charge[0])).sum();
        let norm = (1.0 + weights.iter().map(|weight| weight * weight).sum::<f64>()).sqrt();
        let measured = distance.abs() / norm;
        if measured.is_finite() {
            if self.measured_noise.len() == Self::WINDOW {
                self.measured_noise.remove(0);
            }
            self.measured_noise.push(measured);
        }
    }

    /// Records, at the second stage of a step that reads a jump (not carried), the part of the step's change that
    /// no slope accounts for: `(q_γ − q_n) − γ/(1−γ)·(q_{n+1} − q_γ)`, 0 for a value continuous with a corner and
    /// the jump for one that jumps; `None` after any other stage.
    fn measure_jump(&mut self, stage: Option<DdtStage>) {
        self.jump = stage.filter(|stage| matches!(stage.phase, TrBdf2Phase::Bdf2) && stage.jump == JumpPosition::Reads && self.stored >= 3).map(|_| {
            let [newest, middle, oldest] = [self.charge[0], self.charge[1], self.charge[2]];
            ((middle - oldest) - TrBdf2::GAMMA / (1.0 - TrBdf2::GAMMA) * (newest - middle), newest - oldest)
        });
    }

    /// The rounding the values carry: the unit roundoff of the largest value the formula read, or the rounding
    /// measured in the values themselves when larger (a value formed by cancellation, as `ln(1 + x)` for a small
    /// `x`, carries the roundoff of the larger operands it was formed from).
    fn value_rounding(&self) -> f64 {
        self.measured_noise.iter().copied().fold(f64::EPSILON * self.span, f64::max)
    }

    /// The bound on the rounding of the derivative at the latest converged solve when its state's values
    /// carry a rounding of `input` from the derivatives they read: the rounding of the values themselves
    /// ([`value_rounding`](Self::value_rounding)) plus `input`, times the sum of the magnitudes of the formula's
    /// weights.
    fn rounding(&self, input: f64) -> f64 {
        self.gain * (self.value_rounding() + input)
    }

    /// The largest magnitude of the derivative over the rows held.
    fn magnitude(&self) -> f64 {
        self.scale.iter().copied().fold(0.0, f64::max)
    }

    /// Whether the three newest rows, those the truncation test reads, are all samples of the motion.
    fn measured(&self) -> bool {
        self.rule.first_sample == 0 || self.rows >= self.rule.first_sample + 3
    }

    /// The derivative at the solve of `stage`, `None` when the term has no derivative there: the value
    /// at the solve is no sample of its motion yet, or no row before it is one. A motion that holds counts
    /// its samples from `rule.first_sample`; after a jump, the step that reads it differentiates from the
    /// restart point, as backward Euler does, and the steps after it from the rows after that point, the
    /// order climbing as they gather. `history` gives the stored derivative a trapezoidal stage after a
    /// jump subtracts.
    fn formula(&self, history: &History, stage: DdtStage) -> Option<DerivativeFormula> {
        let effective = self.effective(stage);
        let rows = if effective.restarts() { 1 } else { self.rows };
        let first = if self.hold {
            self.rule.first_sample
        } else if effective.jump == JumpPosition::Reads || effective.restarts() {
            0
        } else {
            1
        };
        if rows < first {
            return None;
        }
        let samples = (rows - first).min(self.stored);
        if samples == 0 {
            return None;
        }
        if let Some(formula) = self.companion(history, effective, samples) {
            return Some(formula);
        }
        let read = if self.rule.points == 0 { 2 } else { self.rule.points - 1 };
        Some(DerivativeFormula { weights: BackwardDifference::weights(&self.offsets(effective, samples.min(read))), constant: 0.0 })
    }

    /// The companion's own formula when every row it reads is a sample: for a term of the
    /// companion's rule always, and for any rule in the step that reads a jump (first order
    /// throughout, §15.2.6). `None` when the rule is another or a row it reads is no sample.
    fn companion(&self, history: &History, stage: DdtStage, samples: usize) -> Option<DerivativeFormula> {
        if self.rule.points != 0 && stage.jump != JumpPosition::Reads {
            return None;
        }
        let (c0, c1, c2) = stage.coefficients();
        let (weights, constant, needed) = match (stage.phase, stage.jump) {
            (TrBdf2Phase::Bdf2, _) => (vec![c0, c1, c2], 0.0, 2),
            (TrBdf2Phase::Trapezoidal, _) if stage.restarts() => (vec![c0, c1], 0.0, 1),
            (TrBdf2Phase::Trapezoidal, JumpPosition::After) => (vec![c0, c1], -history.current_back(1), 2),
            (TrBdf2Phase::Trapezoidal, _) => {
                let (d0, d1, d2) = TrBdf2::phase_coefficients(TrBdf2Phase::Bdf2, stage.prev_time_step);
                (vec![c0, c1 - d0, -d1, -d2], 0.0, 3)
            }
        };
        (samples >= needed).then_some(DerivativeFormula { weights, constant })
    }

    /// The times of the solve and of the `rows` newest rows, relative to the solve: 0, then
    /// negative.
    fn offsets(&self, stage: DdtStage, rows: usize) -> Vec<f64> {
        let mut offsets = Vec::with_capacity(rows + 1);
        let mut time = 0.0;
        offsets.push(time);
        time -= stage.sub_step();
        for row in 0..rows {
            offsets.push(time);
            time -= self.spacing[row];
        }
        offsets
    }

    /// The value `formula` gives with `q` at the solve. Its weights sum to zero (a derivative
    /// formula is exact for a constant), so each value enters as its difference from the newest
    /// stored one: the same sum, without the rounding of `|q|` times the weights that a constant
    /// of a large value leaves.
    fn current(&self, formula: &DerivativeFormula, q: f64) -> f64 {
        let newest = self.charge[0];
        let past: f64 = formula.weights.iter().skip(2).zip(&self.charge[1..]).map(|(weight, value)| weight * (value - newest)).sum();
        formula.weights[0] * (q - newest) + past + formula.constant
    }
}

/// The accepted values of one `DDT` term, newest first: lookbacks 1 to 3, as
/// a transient Newton buffer of depth 4 holds them behind its iterate, each with the
/// companion current (the term's derivative) its stage computed there: 0 for a row no stage
/// produced (an operating point, an initial condition).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct History {
    charge: [f64; 3],
    current: [f64; 3],
    len: usize,
    /// The rows of a rule other than the companion alone; `None` for the companion's.
    motion: Option<Box<Motion>>,
}

impl History {
    /// The history of a term of rule `rule`: empty, with a `Motion` when the rule is not the companion alone.
    pub fn of(rule: DerivativeRule) -> History {
        History { motion: (rule != DerivativeRule::default()).then(|| Box::new(Motion::of(rule))), ..History::default() }
    }

    /// Records the value of a converged solve of `stage` (`None` for an equilibrium solve) and the
    /// derivative at it.
    pub fn push(&mut self, q: f64, i: f64, stage: Option<DdtStage>) {
        let formula = match (&self.motion, stage) {
            (Some(motion), Some(stage)) if stage.time_step > 0.0 => motion.formula(self, stage),
            _ => None,
        };
        self.charge = [q, self.charge[0], self.charge[1]];
        self.current = [i, self.current[0], self.current[1]];
        self.len = (self.len + 1).min(3);
        if let Some(motion) = &mut self.motion {
            motion.push(q, i, stage, formula.as_ref());
        }
    }

    /// Whether the term keeps a motion (its rule is not the companion alone).
    pub fn moves(&self) -> bool {
        self.motion.is_some()
    }

    /// Records the bytes of the term's input slots at a converged solve.
    pub fn remember_inputs(&mut self, bytes: Vec<u8>) {
        if let Some(motion) = &mut self.motion {
            motion.inputs = bytes;
        }
    }

    /// Decides, at a restart, whether the motion carries across it: when `bytes`, the input slots now, are
    /// those of the latest converged solve.
    pub fn decide_carry(&mut self, bytes: &[u8]) {
        if let Some(motion) = &mut self.motion {
            motion.carry = motion.inputs == bytes;
        }
    }

    /// The bound on the rounding of the latest derivative when the state's values carry a rounding of
    /// `input`; 0 for the companion's rule.
    pub fn rounding(&self, input: f64) -> f64 {
        self.motion.as_ref().map_or(0.0, |motion| motion.rounding(input))
    }

    /// The jump the value made in the latest step that read a jump, with the largest magnitude of the value
    /// over that step and the rounding its values carry; `None` after any other step and for the companion's rule.
    pub fn jump(&self) -> Option<ValueJump> {
        let motion = self.motion.as_ref()?;
        let (jump, change) = motion.jump?;
        Some(ValueJump { jump, change, magnitude: self.charge.iter().fold(0.0, |most: f64, value| most.max(value.abs())), rounding: motion.value_rounding() })
    }

    /// The largest magnitude of the derivative over the rows the motion holds; that of the latest one for
    /// the companion's rule.
    pub fn magnitude(&self) -> f64 {
        self.motion.as_ref().map_or(self.current[0].abs(), |motion| motion.magnitude())
    }

    /// Whether the truncation test reads this term's three newest rows: always, except for a state
    /// that reads a derivative while one of them is no sample of its motion (§17.2 Resolution).
    pub fn measured(&self) -> bool {
        self.motion.as_ref().is_none_or(|motion| motion.measured())
    }

    /// The weight of the value at the solve of `stage` and the derivative there with value `q`; `None`
    /// when the term has no derivative at that solve. The companion's rule takes `stage.coefficients()`
    /// and `companion_current`.
    fn derivative(&self, stage: DdtStage, q: f64) -> Option<(f64, f64)> {
        match &self.motion {
            None => Some((stage.coefficients().0, self.companion_current(stage, q))),
            Some(motion) => motion.formula(self, stage).map(|formula| (formula.weights[0], motion.current(&formula, q))),
        }
    }

    /// The derivative at the solve of `stage` with value `q`: the companion current, or what the
    /// term's rule gives; 0 when the step is not positive or the term has no derivative there.
    pub fn derivative_at(&self, stage: DdtStage, q: f64) -> f64 {
        if stage.time_step <= 0.0 {
            return 0.0;
        }
        self.derivative(stage, q).map_or(0.0, |(_, i)| i)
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

/// The jump a value of a chain made in a step that read a jump (§17.2 Resolution "a derivative of a derivative",
/// rule 2), with what tells it from a corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueJump {
    /// The part of the step's change that no slope through its two stages accounts for.
    pub jump: f64,
    /// The whole change of the value over the step.
    pub change: f64,
    /// The largest magnitude of the value over the step.
    pub magnitude: f64,
    /// The rounding the values carry.
    pub rounding: f64,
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
    pub fn stamp(&self, x: &[f64], out: &mut Vec<Stamp<AnalogReference, f64>>) {
        let rows = FlowStamp::new(self.term, self.linear);
        if self.stage.time_step <= 0.0 {
            rows.rows(0.0, 0.0, out);
            return;
        }
        match self.history.derivative(self.stage, self.linear.value) {
            Some((c0, i)) => rows.rows(c0, c0 * self.linear.dot(x) - i, out),
            None => rows.rows(0.0, 0.0, out),
        }
    }
}
