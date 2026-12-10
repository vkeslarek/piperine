//! `CONVOLUTION` terms (ABI §6.1.1, Annex D "A convolution in a transient step"): each keeps the
//! accepted `(t, x)` of its value since the operating point, pushed by `accept` and compacted under
//! the term's tolerances. A transient stage at `t` adds
//! `y = g·x₀ + Σⱼ sⱼ·(eⱼ − eⱼ₋₁) + s·(x − x_last)`, where `eⱼ = xⱼ − x₀`, `sⱼ` is the secant slope of
//! the kernel's second integral `K` over the piece of the history between samples `j − 1` and `j`
//! (the exact integral of the kernel against that linear piece, per unit of change), and `s = K(h)/h`
//! is the slope over the piece from the last accepted sample to the present one: the weight of the
//! present value and the factor on its partials. The history part is computed once per solve time.
//! An equilibrium solve adds `g·x`.

use super::flow::{FlowStamp, Linear};
use super::plan::TermPlan;
use crate::error::AnalogError;
use crate::math::linear::Stamp;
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
    /// Whether it was computed for a step that reads a jump.
    jump: bool,
    /// The part of `y` the history gives, with the present value's line through the last sample.
    pub past: f64,
    /// `K(h)/h`: the weight of the present value.
    pub weight: f64,
}

/// The accepted samples of one `CONVOLUTION` term, in time order, the first at the operating point.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Convolved {
    /// The kept `(t, x)` samples.
    samples: Vec<(f64, f64)>,
    /// The slopes from the sample before the newest one through which a line passes within the
    /// tolerance of every sample dropped since it: what decides whether the newest one can go too.
    corridor: (f64, f64),
    /// The history part of the last solve time, computed once per time.
    step: Option<ConvolutionStep>,
}

impl Default for Convolved {
    fn default() -> Self {
        Self { samples: Vec::new(), corridor: Self::OPEN, step: None }
    }
}

impl Convolved {
    /// The relative width of the central difference that gives `K'` at a jump: small enough that the
    /// truncation, `K'''·δ²/6`, is below rounding at the lags a step reaches, large enough that the
    /// rounding of `K`, about `ε·K/δ`, stays near `1e-12` of `K'`.
    const JUMP_DIFFERENCE: f64 = 1e-4;

    /// A corridor no dropped sample narrows.
    const OPEN: (f64, f64) = (f64::NEG_INFINITY, f64::INFINITY);

    /// The kept samples, oldest first.
    pub fn samples(&self) -> &[(f64, f64)] {
        &self.samples
    }

    /// Records the value `x` of an accepted solution at `t`. An equilibrium solution starts the history
    /// over with its value as the operating point's. A value at the time of the newest sample (a
    /// zero-width solve, which follows a jump) is a jump of the history: it joins the newest sample as
    /// a second one at the same time, or replaces the second of such a pair; the history keeps the
    /// value from before the jump (§15.2.5). Otherwise the newest sample is dropped when the line from
    /// the sample before it to the new one passes within `tolerances` of it and of every sample dropped
    /// since that one (the first is never dropped, nor a sample at a jump).
    /// A step that read a jump (`jump`) took the value as constant since the newest sample, from which
    /// it jumped: the history keeps that jump as a pair of samples at the newest one's time.
    pub fn accept(&mut self, t: f64, x: f64, equilibrium: bool, jump: bool, tolerances: CompactionTolerances) {
        self.step = None;
        if equilibrium || self.samples.is_empty() {
            self.samples = vec![(t, x)];
            self.corridor = Self::OPEN;
            return;
        }
        let count = self.samples.len();
        if self.samples[count - 1].0 >= t {
            if count > 1 && self.samples[count - 2].0 >= t {
                self.samples[count - 1].1 = x;
            } else {
                self.samples.push((self.samples[count - 1].0, x));
                self.corridor = Self::OPEN;
            }
            return;
        }
        if jump {
            self.samples.push((self.samples[count - 1].0, x));
            self.corridor = Self::OPEN;
        } else if count >= 2 {
            self.compact(t, x, tolerances);
        }
        self.samples.push((t, x));
    }

    /// Drops the newest sample when the line from the one before it to `(t, x)` stays within the
    /// corridor narrowed by the newest sample's own tolerance; else that sample becomes the anchor.
    fn compact(&mut self, t: f64, x: f64, tolerances: CompactionTolerances) {
        let count = self.samples.len();
        let ((anchor_time, anchor_value), (newest_time, newest_value)) = (self.samples[count - 2], self.samples[count - 1]);
        let allowed = tolerances.allowed(newest_value);
        let span = newest_time - anchor_time;
        if span <= 0.0 {
            self.corridor = Self::OPEN;
            return;
        }
        let low = self.corridor.0.max((newest_value - allowed - anchor_value) / span);
        let high = self.corridor.1.min((newest_value + allowed - anchor_value) / span);
        let slope = (x - anchor_value) / (t - anchor_time);
        if low <= slope && slope <= high {
            self.samples.pop();
            self.corridor = (low, high);
        } else {
            self.corridor = Self::OPEN;
        }
    }

    /// The step computed for a transient solve at `now`, if the last one was.
    pub fn step_at(&self, now: f64, jump: bool) -> Option<ConvolutionStep> {
        self.step.filter(|step| step.time == now && step.jump == jump)
    }

    /// The step of a transient solve at `now`: computed once per time from the steady gain `gain`
    /// and `kernel`, which gives `K` at a lag. The present value replaces a sample at `now` or later
    /// (a zero-width solve), unless that sample is the operating point's. The piece of a jump has no
    /// width: its slope is `K'` at its lag, the limit of the secant, by a central difference. A step that
    /// reads a jump (`jump`) takes the present value as constant since the newest sample, from which it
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
    pub fn transient(&self, step: ConvolutionStep, x: &[f64], out: &mut Vec<Stamp<AnalogReference, f64>>) {
        let at = self.linear.scaled(step.past + step.weight * self.linear.value, step.weight);
        FlowStamp::new(self.term, at).norton(x, out);
    }

    /// The stamps of an equilibrium solve: `gain·x`, the partials times `gain`.
    pub fn equilibrium(&self, gain: f64, x: &[f64], out: &mut Vec<Stamp<AnalogReference, f64>>) {
        let at = self.linear.scaled(gain * self.linear.value, gain);
        FlowStamp::new(self.term, at).norton(x, out);
    }
}
