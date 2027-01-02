//! `CONVOLUTION` terms (ABI §6.1.1, Annex D "A convolution in a transient step"): each keeps the
//! accepted `(t, x)` of its value since the operating point, pushed by `accept` and compacted under
//! the term's tolerances. A transient stage at `t` adds
//! `y = g·x₀ + Σⱼ sⱼ·(eⱼ − eⱼ₋₁) + s·(x − x_last)`, where `eⱼ = xⱼ − x₀`, `sⱼ` is the secant slope of
//! the kernel's second integral `K` over the piece of the history between samples `j − 1` and `j`
//! (the exact integral of the kernel against that linear piece, per unit of change), and `s = K(h)/h`
//! is the slope over the piece from the last accepted sample to the present one: the weight of the
//! present value and the factor on its partials. The history part is computed once per solve time.
//! An equilibrium solve adds `g·x`.

use piperine_abi::difference::{CentralDifference, OwnFunction};
use piperine_abi::shape::specification::DelayInterpolation;

use super::flow::{FlowStamp, Linear};
use super::delay::Delayed;
use super::history_period::{HistoryRead, PeriodRepeat};
use super::history_tangent::SampleTangent;
use super::plan::TermPlan;
use crate::error::AnalogError;
use crate::math::linear::StampList;
use crate::netlist::AnalogReference;
use crate::tolerances::Tolerances;

/// The tolerances under which a sample of a convolution's history that lies on the line through
/// its neighbours is dropped (ABI §6.1.1): a sample `x` may move by `relative·|x| + absolute`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompactionTolerances {
    /// The part of the allowed distance proportional to the sample's magnitude.
    pub relative: f64,
    /// The part of the allowed distance that does not depend on the sample.
    pub absolute: f64,
}

impl CompactionTolerances {
    /// The tolerances of a run that sets none: the run's default relative tolerance and flow `abstol`.
    pub const RUN_DEFAULT: CompactionTolerances = CompactionTolerances { relative: Tolerances::DEFAULT_RELTOL, absolute: Tolerances::DEFAULT_ABSTOL };

    /// How far sample value `x` may lie from the line that replaces it.
    fn allowed(&self, x: f64) -> f64 {
        self.relative * x.abs() + self.absolute
    }
}

/// What one transient solve time adds besides the present value: `y = past + weight·x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ConvolutionStep {
    /// The solve time this step was computed for.
    time: f64,
    /// Whether it was computed for a value that jumps.
    jump: bool,
    /// The part of `y` the history gives, with the present value's line through the last sample.
    pub past: f64,
    /// `K(h)/h`: the weight of the present value.
    pub weight: f64,
}

/// What recording one accepted value does to the samples of a `Convolved`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum ConvolutionAdmission {
    /// The history starts over with it.
    Restarts,
    /// It takes the place of the second sample of a jump at its time.
    ReplacesNewest,
    /// It joins the newest sample at that one's time, as the value after a jump.
    JoinsNewest,
    /// It joins the newest sample at that one's time, and follows at its own: the value jumped in the step.
    FollowsJump,
    /// It follows the newest sample.
    Follows {
        /// The newest sample is dropped first.
        drops_newest: bool,
        /// The corridor of the samples dropped since the one before it.
        corridor: (f64, f64),
    },
}

/// How what a convolution stands on moves at a transient solve.
#[derive(Clone, Copy, Debug)]
pub(super) struct ConvolutionMotion<'a> {
    /// Of the time of the solve and of the present value.
    pub(super) now: SampleTangent,
    /// Of the steady gain.
    pub(super) gain: f64,
    /// Of each kept sample, oldest first.
    pub(super) samples: &'a [SampleTangent],
}

/// The second integral of a kernel at one lag.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct KernelValue {
    /// `K`.
    pub(super) value: f64,
    /// Its derivative against the param with the lag held.
    pub(super) moved: f64,
}

/// The second integral `K` of a kernel, as a motion reads it.
pub(super) trait KernelRead {
    /// `K(lag)`.
    fn value(&self, lag: f64) -> Result<f64, AnalogError>;

    /// `K(lag)` and its derivative, the lag held.
    fn moved(&mut self, lag: f64) -> Result<KernelValue, AnalogError>;

    /// The refusal of a derivative of the kernel, which `detail` explains.
    fn refusal(&self, detail: &str) -> AnalogError;
}

/// A kernel read along a motion: its second integral at a lag and the slope of that, and how both move with the lag and the param.
struct KernelMotion<K> {
    /// The kernel.
    kernel: K,
}

impl<K: KernelRead> KernelMotion<K> {
    /// `K(lag)` and its derivative, the lag moving by `motion`.
    fn value(&mut self, lag: f64, motion: f64) -> Result<KernelValue, AnalogError> {
        let KernelValue { value, moved } = self.kernel.moved(lag)?;
        let along = if motion == 0.0 { 0.0 } else { self.lag_slope(lag)? * motion };
        Ok(KernelValue { value, moved: moved + along })
    }

    /// The slope over the piece of a jump, the difference [`Convolved::derivative`] takes, and its derivative, the lag moving by
    /// `motion`.
    fn slope(&mut self, lag: f64, motion: f64) -> Result<KernelValue, AnalogError> {
        let delta = Convolved::JUMP_DIFFERENCE * lag;
        let (above, below) = (self.kernel.moved(lag + delta)?, self.kernel.moved(lag - delta)?);
        let curvature = if motion == 0.0 { 0.0 } else { self.curvature(lag)? };
        Ok(KernelValue { value: (above.value - below.value) / (2.0 * delta), moved: (above.moved - below.moved) / (2.0 * delta) + curvature * motion })
    }

    /// `K'(lag)`; an error where `K` has none, as at the delay of an impulse in the kernel.
    fn lag_slope(&self, lag: f64) -> Result<f64, AnalogError> {
        let middle = self.kernel.value(lag)?;
        let first = CentralDifference::RELATIVE_STEP * lag;
        let real = |change: f64| match self.kernel.value(lag + change) {
            // a kernel may refuse a lag far from this one: that step then tells nothing
            Err(_) if change.abs() > first => Ok(f64::NAN),
            given => given,
        };
        let slope = CentralDifference { step: first, middle }.slope(&mut OwnFunction { value: lag, real })?;
        slope.ok_or_else(|| self.kernel.refusal(&format!("has no derivative along its lag, which moves, at {lag}")))
    }

    /// `K''(lag)`, the bend over the width of [`Convolved::derivative`]; an error where a corner or a jump lies inside that width.
    ///
    /// A corner `c` of the way from the lag to the width `d`, by which `K'` changes by `D`, adds `D (1 - c) / d` to the bend over `d`,
    /// `D (8 - c) / (64 d)` to that over `8 d` and `D / (2 d)` to the change of `K'` from end to end. The first is within a factor of 2 of
    /// the third only for `c` up to 3/4, and of the second only from 24/31 on: one of the two always tells it from a curve, where all
    /// three are `K''`.
    fn curvature(&self, lag: f64) -> Result<f64, AnalogError> {
        let delta = Convolved::JUMP_DIFFERENCE * lag;
        let middle = self.kernel.value(lag)?;
        let bend = |width: f64| Ok::<f64, AnalogError>((self.kernel.value(lag + width)? - 2.0 * middle + self.kernel.value(lag - width)?) / (width * width));
        let (narrow, wide) = (bend(delta)?, bend(8.0 * delta)?);
        let (above, below) = (self.lag_slope(lag + delta)?, self.lag_slope(lag - delta)?);
        let ends = (above - below) / (2.0 * delta);
        // each slope is told to a part of 1e-6, and a bend to 16 roundings in each of its four values
        let rounding = CentralDifference::AGREES * above.abs().max(below.abs()) / delta + 64.0 * f64::EPSILON * middle.abs() / (delta * delta);
        let agrees = |other: f64| (narrow - other).abs() <= 0.5 * narrow.abs().max(other.abs()) + rounding;
        if agrees(wide) && agrees(ends) {
            Ok(narrow)
        } else {
            Err(self.kernel.refusal(&format!("has a corner or a jump beside the lag {lag} of a jump of its input, and that lag moves")))
        }
    }
}

/// The accepted samples of one `CONVOLUTION` term, in time order, the first at the operating point.
#[derive(Debug, PartialEq)]
pub(crate) struct Convolved {
    /// The kept `(t, x)` samples.
    samples: Vec<(f64, f64)>,
    /// The slopes from the sample before the newest one through which a line passes within the
    /// tolerance of every sample dropped since it: what decides whether the newest one can go too.
    corridor: (f64, f64),
    /// The history part of the last solve time, computed once per time.
    step: Option<ConvolutionStep>,
    /// The solve times of the step being taken at which the value was found to jump ([`Self::find_jump`]), and that of the
    /// last accepted one.
    jumps: Vec<f64>,
}

impl Clone for Convolved {
    fn clone(&self) -> Self {
        let Self { samples, corridor, step, jumps } = self;
        Self { samples: samples.clone(), corridor: *corridor, step: *step, jumps: jumps.clone() }
    }

    /// Copies into the buffers it has: a checkpoint is taken at every step.
    fn clone_from(&mut self, source: &Self) {
        let Self { samples, corridor, step, jumps } = source;
        self.samples.clone_from(samples);
        (self.corridor, self.step) = (*corridor, *step);
        self.jumps.clone_from(jumps);
    }
}

impl Default for Convolved {
    fn default() -> Self {
        Self { samples: Vec::new(), corridor: Self::OPEN, step: None, jumps: Vec::new() }
    }
}

impl Convolved {
    /// The relative width of the central difference that gives `K'` at a jump: small enough that the
    /// truncation, `K'''·δ²/6`, is below rounding at the lags a step reaches, large enough that the
    /// rounding of `K`, about `ε·K/δ`, stays near `1e-12` of `K'`.
    const JUMP_DIFFERENCE: f64 = 1e-4;

    /// A value jumps in a step that reads a jump when it changes more than this many times what its last slope gives over the
    /// step, as a settle commit does (docs/spec §15 S3).
    const JUMP_RATIO: f64 = 10.0;

    /// A corridor no dropped sample narrows.
    const OPEN: (f64, f64) = (f64::NEG_INFINITY, f64::INFINITY);

    /// Whether this history, the one a period starts with, repeats, `ends` being the ones the period and the second period
    /// end with (§16.3 rule 4). A convolution reaches all of its past, from the operating point on.
    pub(super) fn repeats(&self, ends: [&Convolved; 2], repeat: &PeriodRepeat) -> bool {
        let Some(&(origin, _)) = self.samples.first() else { return ends.iter().all(|end| end.samples.is_empty()) };
        let [first, second, third] = [self, ends[0], ends[1]].map(|history| Delayed::of(&history.samples));
        let read = |history| HistoryRead { history, interpolation: DelayInterpolation::Linear };
        repeat.repeats([read(&first), read(&second), read(&third)], origin - (repeat.end - repeat.start))
    }

    /// The kept samples, oldest first.
    pub fn samples(&self) -> &[(f64, f64)] {
        &self.samples
    }

    /// Whether the value jumped in the solve at `now` of a step that reads a jump of the design (`jump`).
    pub(super) fn jumps_at(&self, now: f64, jump: bool) -> bool {
        jump && self.jumps.contains(&now)
    }

    /// Whether the value `x` of the solution at `now`, of a step that reads a jump, jumped with it and was not known to: the solve
    /// took it as moving in a line from the last sample, and is to be made again with the jump. A jump of the design is one of
    /// this value when it changed by more than `tolerances` allow a sample to move, and by more than `JUMP_RATIO` times what the last piece
    /// of the history that has a width gives over the step. A value found to jump at `now` stays so for that time.
    pub(super) fn find_jump(&mut self, now: f64, x: f64, tolerances: CompactionTolerances) -> bool {
        if self.jumps.contains(&now) {
            return false;
        }
        let used = self.samples.iter().rposition(|(time, _)| *time < now).map_or(1, |last| last + 1);
        let Some(&(last_time, last_value)) = self.samples.get(used - 1) else { return false };
        let slope = self.samples[..used].windows(2).rev().find(|piece| piece[1].0 > piece[0].0).map_or(0.0, |piece| (piece[1].1 - piece[0].1) / (piece[1].0 - piece[0].0));
        let change = (x - last_value).abs();
        let jumped = change > tolerances.allowed(x) && change > Self::JUMP_RATIO * slope.abs() * (now - last_time);
        if jumped {
            self.jumps.retain(|time| *time > last_time);
            self.jumps.push(now);
        }
        jumped
    }

    /// Takes the jumps `other`, a later state of this history, found in the step it was solved for.
    pub(super) fn take_jumps(&mut self, other: &Convolved) {
        self.jumps.clone_from(&other.jumps);
    }

    /// Records the value `x` of an accepted solution at `t`. An equilibrium solution starts the history
    /// over with its value as the operating point's. A value at the time of the newest sample (a
    /// zero-width solve, which follows a jump) is a jump of the history: it joins the newest sample as
    /// a second one at the same time, or replaces the second of such a pair; the history keeps the
    /// value from before the jump (§15.2.5). Otherwise the newest sample is dropped when the line from
    /// the sample before it to the new one passes within `tolerances` of it and of every sample dropped
    /// since that one (the first is never dropped, nor a sample at a jump).
    /// A step in which the value jumped (`jump`, [`Self::jumps_at`]) took the value as constant since the newest sample, from which
    /// it jumped: the history keeps that jump as a pair of samples at the newest one's time.
    pub fn accept(&mut self, t: f64, x: f64, equilibrium: bool, jump: bool, tolerances: CompactionTolerances) {
        self.step = None;
        let admission = self.admission(t, x, equilibrium, jump, tolerances);
        match admission {
            ConvolutionAdmission::Restarts => self.samples = vec![(t, x)],
            ConvolutionAdmission::ReplacesNewest => {
                if let Some(newest) = self.samples.last_mut() {
                    newest.1 = x;
                }
                return;
            }
            ConvolutionAdmission::JoinsNewest => self.join_newest(x),
            ConvolutionAdmission::FollowsJump => {
                self.join_newest(x);
                self.samples.push((t, x));
            }
            ConvolutionAdmission::Follows { drops_newest, corridor } => {
                if drops_newest {
                    self.samples.pop();
                }
                self.corridor = corridor;
                self.samples.push((t, x));
                return;
            }
        }
        self.corridor = Self::OPEN;
    }

    /// Adds `x` as a second sample at the time of the newest one.
    fn join_newest(&mut self, x: f64) {
        if let Some(&(newest, _)) = self.samples.last() {
            self.samples.push((newest, x));
        }
    }

    /// What recording the value `x` of a solution accepted at `t` does to the samples: [`accept`](Self::accept) does it to the
    /// values, and a tangent of the history to its own samples.
    pub(super) fn admission(&self, t: f64, x: f64, equilibrium: bool, jump: bool, tolerances: CompactionTolerances) -> ConvolutionAdmission {
        let count = self.samples.len();
        if equilibrium || count == 0 {
            ConvolutionAdmission::Restarts
        } else if self.samples[count - 1].0 >= t {
            let paired = count > 1 && self.samples[count - 2].0 >= t;
            if paired { ConvolutionAdmission::ReplacesNewest } else { ConvolutionAdmission::JoinsNewest }
        } else if jump {
            ConvolutionAdmission::FollowsJump
        } else if count >= 2 {
            self.compacted(t, x, tolerances)
        } else {
            ConvolutionAdmission::Follows { drops_newest: false, corridor: self.corridor }
        }
    }

    /// Whether the newest sample is dropped, as the line from the one before it to `(t, x)` stays within the corridor
    /// narrowed by the newest sample's own tolerance; else that sample becomes the anchor.
    fn compacted(&self, t: f64, x: f64, tolerances: CompactionTolerances) -> ConvolutionAdmission {
        let count = self.samples.len();
        let ((anchor_time, anchor_value), (newest_time, newest_value)) = (self.samples[count - 2], self.samples[count - 1]);
        let allowed = tolerances.allowed(newest_value);
        let span = newest_time - anchor_time;
        if span <= 0.0 {
            return ConvolutionAdmission::Follows { drops_newest: false, corridor: Self::OPEN };
        }
        let low = self.corridor.0.max((newest_value - allowed - anchor_value) / span);
        let high = self.corridor.1.min((newest_value + allowed - anchor_value) / span);
        let slope = (x - anchor_value) / (t - anchor_time);
        let drops_newest = low <= slope && slope <= high;
        ConvolutionAdmission::Follows { drops_newest, corridor: if drops_newest { (low, high) } else { Self::OPEN } }
    }

    /// The step computed for a transient solve at `now`, if the last one was.
    pub fn step_at(&self, now: f64, jump: bool) -> Option<ConvolutionStep> {
        self.step.filter(|step| step.time == now && step.jump == jump)
    }

    /// The step of a transient solve at `now`: computed once per time from the steady gain `gain`
    /// and `kernel`, which gives `K` at a lag. The present value replaces a sample at `now` or later
    /// (a zero-width solve), unless that sample is the operating point's. The piece of a jump has no
    /// width: its slope is `K'` at its lag, the limit of the secant, by a central difference. A step in
    /// which the value jumps (`jump`, [`Self::jumps_at`]) takes the present value as constant since the newest sample, from which it
    /// jumped: its weight is `K'(h)`, the response to a unit step `h` ago, in place of `K(h)/h`.
    pub fn step(&mut self, now: f64, gain: f64, jump: bool, mut kernel: impl FnMut(f64) -> Result<f64, AnalogError>) -> Result<ConvolutionStep, AnalogError> {
        if let Some(step) = self.step_at(now, jump) {
            return Ok(step);
        }
        let Some(&(_, origin)) = self.samples.first() else {
            // No operating point yet: the history is the present value, held since forever.
            let step = ConvolutionStep { time: now, jump, past: 0.0, weight: gain };
            self.step = Some(step);
            return Ok(step);
        };
        let mut used = self.samples.len();
        while used > 1 && self.samples[used - 1].0 >= now {
            used -= 1;
        }
        let (last_time, last_value) = self.samples[used - 1];
        let h = now - last_time;
        let newest = if h > 0.0 { kernel(h)? } else { 0.0 };
        let mut past = gain * origin;
        let mut later = newest;
        for j in (1..used).rev() {
            let lag = now - self.samples[j - 1].0;
            let earlier = kernel(lag)?;
            let width = self.samples[j].0 - self.samples[j - 1].0;
            let slope = if width > 0.0 { (earlier - later) / width } else { Self::derivative(&mut kernel, lag)? };
            past += slope * (self.samples[j].1 - self.samples[j - 1].1);
            later = earlier;
        }
        let weight = match (h > 0.0, jump) {
            (false, _) => 0.0,
            (true, false) => newest / h,
            (true, true) => Self::derivative(&mut kernel, h)?,
        };
        let step = ConvolutionStep { time: now, jump, past: past - weight * last_value, weight };
        self.step = Some(step);
        Ok(step)
    }

    /// The derivative of what a transient solve at `now` adds, `past + weight * x`, along `motion`: of [`step`](Self::step) as it
    /// is computed, in the samples, in their times and in `kernel`, which gives `K` at a lag. `jump` as there.
    pub(super) fn motion(
        &self,
        now: f64,
        (gain, x): (f64, f64),
        jump: bool,
        motion: &ConvolutionMotion<'_>,
        kernel: impl KernelRead,
    ) -> Result<f64, AnalogError> {
        let Some(&(_, origin)) = self.samples.first() else { return Ok(gain * motion.now.value + motion.gain * x) };
        let mut kernel = KernelMotion { kernel };
        let mut used = self.samples.len();
        while used > 1 && self.samples[used - 1].0 >= now {
            used -= 1;
        }
        let (last, last_moves) = (self.samples[used - 1], motion.samples[used - 1]);
        let (h, h_moves) = (now - last.0, motion.now.time - last_moves.time);
        let newest = if h > 0.0 { kernel.value(h, h_moves)? } else { KernelValue::default() };
        let mut moved = gain * motion.samples[0].value + motion.gain * origin;
        let mut later = newest;
        for j in (1..used).rev() {
            let ((start, from), (end, to)) = (self.samples[j - 1], self.samples[j]);
            let (start_moves, end_moves) = (motion.samples[j - 1], motion.samples[j]);
            let (lag, lag_moves) = (now - start, motion.now.time - start_moves.time);
            let earlier = kernel.value(lag, lag_moves)?;
            let width = end - start;
            let slope = if width > 0.0 {
                Self::secant_motion((earlier, later), (width, end_moves.time - start_moves.time))
            } else {
                kernel.slope(lag, lag_moves)?
            };
            moved += slope.moved * (to - from) + slope.value * (end_moves.value - start_moves.value);
            later = earlier;
        }
        let weight = match (h > 0.0, jump) {
            (false, _) => KernelValue::default(),
            (true, false) => Self::secant_motion((newest, KernelValue::default()), (h, h_moves)),
            (true, true) => kernel.slope(h, h_moves)?,
        };
        Ok(moved + weight.moved * (x - last.1) + weight.value * (motion.now.value - last_moves.value))
    }

    /// The secant of the kernel from `later` to `earlier`, `width.0` apart, and its derivative, that width moving by `width.1`.
    fn secant_motion((earlier, later): (KernelValue, KernelValue), width: (f64, f64)) -> KernelValue {
        let value = (earlier.value - later.value) / width.0;
        KernelValue { value, moved: (earlier.moved - later.moved - value * width.1) / width.0 }
    }

    /// `K'(lag)` by a central difference of relative width `JUMP_DIFFERENCE`: the slope of `K` over the
    /// piece of a jump, whose two samples share the lag `lag > 0`.
    fn derivative(kernel: &mut impl FnMut(f64) -> Result<f64, AnalogError>, lag: f64) -> Result<f64, AnalogError> {
        let delta = Self::JUMP_DIFFERENCE * lag;
        Ok((kernel(lag + delta)? - kernel(lag - delta)?) / (2.0 * delta))
    }
}

/// The stamps of one `CONVOLUTION` term: its value scaled into the convolution's linearization.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ConvolutionStamp<'a> {
    /// The term whose rows are stamped.
    pub term: &'a TermPlan,
    /// The term at the iterate, its present value.
    pub linear: Linear<'a>,
}

impl ConvolutionStamp<'_> {
    /// The stamps of a transient solve: `past + weight·x`, the partials times `weight`.
    pub fn transient(&self, step: ConvolutionStep, x: &[f64], out: &mut StampList<AnalogReference, f64>) {
        let at = self.linear.scaled(step.past + step.weight * self.linear.value, step.weight);
        FlowStamp::new(self.term, at).norton(x, out);
    }

    /// The stamps of an equilibrium solve: `gain·x`, the partials times `gain`.
    pub fn equilibrium(&self, gain: f64, x: &[f64], out: &mut StampList<AnalogReference, f64>) {
        let at = self.linear.scaled(gain * self.linear.value, gain);
        FlowStamp::new(self.term, at).norton(x, out);
    }
}

#[cfg(test)]
mod tests {
    use super::{AnalogError, CompactionTolerances, Convolved, KernelMotion, KernelRead, KernelValue};

    /// A second integral written by hand, which no param moves.
    struct Written<F>(F);

    impl<F: Fn(f64) -> f64> KernelRead for Written<F> {
        fn value(&self, lag: f64) -> Result<f64, AnalogError> {
            Ok((self.0)(lag))
        }

        fn moved(&mut self, lag: f64) -> Result<KernelValue, AnalogError> {
            Ok(KernelValue { value: (self.0)(lag), moved: 0.0 })
        }

        fn refusal(&self, detail: &str) -> AnalogError {
            AnalogError::without_gradient(detail)
        }
    }

    impl<F: Fn(f64) -> f64> Written<F> {
        /// How the slope over the piece of a jump at `lag` moves with that lag.
        fn curvature(self, lag: f64) -> Result<f64, AnalogError> {
            KernelMotion { kernel: self }.slope(lag, 1.0).map(|slope| slope.moved)
        }

        /// `K(lag)` with the lag moving by `motion`.
        fn along(self, lag: f64, motion: f64) -> Result<f64, AnalogError> {
            KernelMotion { kernel: self }.value(lag, motion).map(|value| value.moved)
        }
    }

    /// An impulse at a delay of 1, integrated twice.
    const IMPULSE: fn(f64) -> f64 = |lag| (lag - 1.0).max(0.0);

    /// The history the jump tests start from.
    struct Tested;

    impl Tested {
        /// Tolerances under which only a sample on the line is dropped.
        const EXACT: CompactionTolerances = CompactionTolerances { relative: 0.0, absolute: 0.0 };

        /// A history that moves in a line of slope 2 from 0 to its newest sample `(3, 6)`.
        fn ramp() -> Convolved {
            let mut history = Convolved::default();
            for t in 0..4 {
                history.accept(f64::from(t), 2.0 * f64::from(t), t == 0, false, Self::EXACT);
            }
            history
        }
    }

    #[test]
    fn a_value_that_goes_on_as_it_moved_does_not_jump() {
        // over half a second the line gives 1: up to 10 is the motion, whatever else of the design jumped
        for change in [0.0, 1.0, -1.0, 10.0] {
            let mut history = Tested::ramp();
            assert!(!history.find_jump(3.5, 6.0 + change, Tested::EXACT), "a change of {change}");
            assert!(!history.jumps_at(3.5, true));
        }
    }

    #[test]
    fn a_value_that_leaves_its_line_jumps_once_and_the_history_steps() {
        let mut history = Tested::ramp();
        assert!(history.find_jump(3.5, 16.5, Tested::EXACT), "10.5 is more than ten times 1");
        assert!(!history.find_jump(3.5, 16.5, Tested::EXACT), "known: the solve is not made again");
        assert!(history.jumps_at(3.5, true) && !history.jumps_at(3.5, false) && !history.jumps_at(4.0, true));
        history.accept(3.5, 16.5, false, history.jumps_at(3.5, true), Tested::EXACT);
        let end = history.samples()[history.samples().len() - 3..].to_vec();
        assert_eq!(end, [(3.0, 6.0), (3.0, 16.5), (3.5, 16.5)]);
        // the slope after it is that of the last piece with a width, which is 0: a change within the tolerance is none
        let loose = CompactionTolerances { relative: 0.0, absolute: 0.1 };
        assert!(!history.find_jump(4.0, 16.55, loose), "0.05 of the allowed 0.1");
        assert!(history.find_jump(4.0, 16.7, loose));
    }

    #[test]
    fn an_impulse_beside_the_lag_of_a_jump_is_refused_wherever_it_lies() {
        // the difference reads 1e-4 of the lag to either side
        for part in [-0.95, -0.9, -0.77, -0.5, -0.2, 0.0, 0.2, 0.5, 0.76, 0.9, 0.95] {
            let refused = Written(IMPULSE).curvature(1.0 + 1e-4 * part).expect_err("an impulse inside the width").to_string();
            assert!(refused.contains("P0010"), "{refused}");
        }
        assert_eq!(Written(IMPULSE).curvature(1.5).expect("past the impulse"), 0.0);
    }

    #[test]
    fn a_smooth_kernel_has_its_curvature_at_any_lag() {
        // exp(-lag) integrates twice to lag - 1 + exp(-lag)
        for lag in [1e-3_f64, 0.1, 1.0, 5.0, 30.0] {
            let found = Written(|lag: f64| lag + (-lag).exp_m1()).curvature(lag).expect("a smooth kernel");
            // off by the square of the width, 1e-4 of the lag, and by the rounding of the four values over that square
            let rounding = 4.0 * f64::EPSILON * lag / (1e-4 * lag).powi(2);
            assert!((found - (-lag).exp()).abs() <= 1e-8 * (1.0 + lag * lag) * (-lag).exp() + rounding, "{found:e} at {lag:e}");
        }
    }

    #[test]
    fn a_value_moves_with_its_lag_but_not_at_a_corner() {
        assert!((Written(IMPULSE).along(1.5, 2.0).expect("past the impulse") - 2.0).abs() <= 1e-8);
        let refused = Written(IMPULSE).along(1.0, 2.0).expect_err("at the impulse").to_string();
        assert!(refused.contains("P0010"), "{refused}");
        assert_eq!(Written(IMPULSE).along(1.0, 0.0).expect("a lag that stands still"), 0.0);
    }
}
