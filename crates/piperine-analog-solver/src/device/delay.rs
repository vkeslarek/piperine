//! `DELAY` terms (ABI §6, design `DELAY`): each keeps the `(t, v)` of
//! its accepted solutions, pushed by `accept`, pruned to what a delay up to
//! its `max` can reach. A transient stage stamps the value at `t − td`,
//! interpolated from that history by the term's `interpolation` (ABI §6.1):
//! the line through the two neighbouring points, the quadratic through them
//! and the point before them, or that quadratic unless its value leaves the
//! range of the three, the line then (§14.6). A point inside the current
//! step (`t − td` after the last accepted time) takes the current value as its
//! newest point, whose partials then carry the weight of the current end. An
//! equilibrium solve stamps the value itself. A `td` beyond `max` fails naming
//! instance and term.

use piperine_abi::shape::specification::DelayInterpolation;

use crate::error::AnalogError;
use crate::math::linear::Stamp;
use crate::netlist::AnalogReference;

use super::flow::{FlowStamp, Linear};
use super::plan::TermPlan;

/// The accepted `(t, v)` of one `DELAY` term, in time order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Delayed {
    /// The accepted points, oldest first.
    points: Vec<(f64, f64)>,
}

/// The points one read of a `Delayed` stands between: the two neighbours of the time read and the point before them, the
/// newer neighbour possibly the current value, whose weight the read carries apart.
#[derive(Clone, Copy, Debug)]
struct Bracket {
    /// The point before the two neighbours, when the history holds one.
    before: Option<(f64, f64)>,
    /// The earlier neighbour.
    earlier: (f64, f64),
    /// The newer neighbour's time, and its value when it is accepted; `None` for the current value.
    newer: (f64, Option<f64>),
}

impl Bracket {
    /// The value at `s` as `(h, w)`, the newer neighbour's value `current` when it is the current one: the line through the
    /// two neighbours, or the quadratic through the three points, by `interpolation`.
    fn at(&self, s: f64, interpolation: DelayInterpolation, current: f64) -> (f64, f64) {
        let linear = self.linear(s);
        let Some(before) = self.before else { return linear };
        match interpolation {
            DelayInterpolation::Linear => linear,
            DelayInterpolation::Quadratic => self.quadratic(before, s),
            DelayInterpolation::Mixed => {
                let quadratic = self.quadratic(before, s);
                if self.holds(before, quadratic.0 + quadratic.1 * current, current) { quadratic } else { linear }
            }
        }
    }

    /// The line through the two neighbours at `s`, as `(h, w)`: the arithmetic the linear read has always had, so a delay
    /// that reads linearly gives the numbers it gave.
    fn linear(&self, s: f64) -> (f64, f64) {
        let ((ta, va), (tb, vb)) = (self.earlier, self.newer);
        match vb {
            Some(vb) => (va + (vb - va) * (s - ta) / (tb - ta), 0.0),
            None => {
                let w = (s - ta) / (tb - ta);
                ((1.0 - w) * va, w)
            }
        }
    }

    /// The quadratic through `before` and the two neighbours at `s` (Lagrange's form), as `(h, w)`.
    fn quadratic(&self, before: (f64, f64), s: f64) -> (f64, f64) {
        let ((t0, v0), (t1, v1), (t2, v2)) = (before, self.earlier, self.newer);
        let l0 = (s - t1) * (s - t2) / ((t0 - t1) * (t0 - t2));
        let l1 = (s - t0) * (s - t2) / ((t1 - t0) * (t1 - t2));
        let l2 = (s - t0) * (s - t1) / ((t2 - t0) * (t2 - t1));
        match v2 {
            Some(v2) => (l0 * v0 + l1 * v1 + l2 * v2, 0.0),
            None => (l0 * v0 + l1 * v1, l2),
        }
    }

    /// Whether `value` lies within the range of the three points' values, the newer neighbour's `current` when it is the
    /// current one.
    fn holds(&self, before: (f64, f64), value: f64, current: f64) -> bool {
        let values = [before.1, self.earlier.1, self.newer.1.unwrap_or(current)];
        let low = values.iter().copied().fold(f64::INFINITY, f64::min);
        let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        (low..=high).contains(&value)
    }
}

impl Delayed {
    /// Records the value at an accepted time and drops what no delay up to
    /// `max` can read any more (two points before `t − max` stay, for an
    /// interpolation through three points). A value at the time of the last one (a zero-width solve, which replaces
    /// the solution there) replaces it.
    pub fn push(&mut self, t: f64, v: f64, max: f64) {
        match self.points.last_mut() {
            Some(last) if last.0 == t => last.1 = v,
            _ => self.points.push((t, v)),
        }
        let horizon = t - max;
        let before = self.points.iter().take_while(|(s, _)| *s < horizon).count();
        if before > 2 {
            self.points.drain(..before - 2);
        }
    }

    /// The value at `s` as `(h, w)`: the history's part `h` and the weight
    /// `w` of the current value `current` at time `now` (0 when `s` lies in the
    /// accepted history), read by `interpolation` (ABI §6.1). `current` decides only whether a `Mixed` read inside the
    /// present step keeps the quadratic. With no point before the two neighbours the read is linear.
    pub fn at(&self, s: f64, now: f64, interpolation: DelayInterpolation, current: f64) -> (f64, f64) {
        let Some(&(tl, vl)) = self.points.last() else { return (0.0, 1.0) };
        if s >= now {
            return (0.0, 1.0);
        }
        if s >= tl {
            if now <= tl {
                return (vl, 0.0);
            }
            let before = self.points.len().checked_sub(2).map(|k| self.points[k]);
            return Bracket { before, earlier: (tl, vl), newer: (now, None) }.at(s, interpolation, current);
        }
        let (t0, v0) = self.points[0];
        if s <= t0 {
            return (v0, 0.0);
        }
        let i = self.points.partition_point(|(t, _)| *t <= s);
        let ((ta, va), (tb, vb)) = (self.points[i - 1], self.points[i]);
        let before = i.checked_sub(2).map(|k| self.points[k]);
        Bracket { before, earlier: (ta, va), newer: (tb, Some(vb)) }.at(s, interpolation, current)
    }
}

/// The stamps of one `DELAY` term in a transient stage: the part of the assembly it reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DelayStamp<'a> {
    /// The path of the instance, for the error.
    pub path: &'a str,
    /// The term whose rows are stamped.
    pub term: &'a TermPlan,
    /// The term at the iterate, its current value.
    pub linear: Linear<'a>,
    /// The accepted values of the term.
    pub history: &'a Delayed,
    /// How the history is read between accepted points.
    pub interpolation: DelayInterpolation,
    /// The time of the solve.
    pub now: f64,
    /// The delay.
    pub delay: f64,
    /// The bound of the delay.
    pub max: f64,
}

impl DelayStamp<'_> {
    /// The stamps of a `DELAY` term of current value `linear` at time `now` with
    /// delay `td` and bound `max`, in a transient stage.
    pub fn stamp(&self, x: &[f64], out: &mut Vec<Stamp<AnalogReference, f64>>) -> Result<(), AnalogError> {
        if self.delay > self.max {
            return Err(AnalogError::device(format!(
                "instance `{}`: term `{}` ({}): delay {} exceeds its max {}",
                self.path, self.term.name, self.term.origin, self.delay, self.max
            )));
        }
        let (h, w) = self.history.at(self.now - self.delay, self.now, self.interpolation, self.linear.value);
        let at = self.linear.scaled(h + w * self.linear.value, w);
        FlowStamp::new(self.term, at).norton(x, out);
        Ok(())
    }
}
