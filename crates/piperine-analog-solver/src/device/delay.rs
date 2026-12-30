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
use crate::math::linear::StampList;
use crate::netlist::AnalogReference;

use super::flow::{FlowStamp, Linear};
use super::history_period::{HistoryRead, PeriodRepeat};
use super::history_tangent::SampleTangent;
use super::plan::TermPlan;

/// The accepted `(t, v)` of one `DELAY` term, in time order.
#[derive(Debug, Default, PartialEq)]
pub struct Delayed {
    /// The accepted points, oldest first.
    points: Vec<(f64, f64)>,
    /// What the last read of [`moves`](Self::moves) found at rest, while it stands: a read that found motion, or an accepted
    /// value outside it, drops it.
    still: Option<Still>,
    /// How far the value went from the one the analysis began with.
    travel: Travel,
}

/// How far an accepted value went from its first one: the scale its motion is told by, which leaves out the level it rides on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Travel {
    /// The first value, the one of the operating point; `None` before it.
    start: Option<f64>,
    /// The largest distance from it.
    farthest: f64,
}

impl Travel {
    /// Takes the accepted value `v`.
    fn take(&mut self, v: f64) {
        self.farthest = self.farthest.max((v - *self.start.get_or_insert(v)).abs());
    }
}

/// How far the values of a delay may differ over the delay and be at rest (docs/spec §14.6.6).
#[derive(Clone, Copy, Debug)]
pub(super) struct RestBound {
    /// The share of how far the value went since the analysis began, or of its largest magnitude over the delay where that is
    /// less: `trtol` x `reltol`.
    pub(super) of_travel: f64,
    /// The share of the largest magnitude: `reltol` x `reltol`.
    pub(super) of_magnitude: f64,
    /// `reltol` times the absolute tolerance.
    pub(super) absolute: f64,
}

/// A span of accepted values found at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Still {
    /// The time it was read from.
    from: f64,
    /// The smallest value.
    low: f64,
    /// The largest value.
    high: f64,
}

impl Clone for Delayed {
    fn clone(&self) -> Self {
        let Self { points, still, travel } = self;
        Self { points: points.clone(), still: *still, travel: *travel }
    }

    /// Copies into the buffer it has: a checkpoint is taken at every step.
    fn clone_from(&mut self, source: &Self) {
        let Self { points, still, travel } = source;
        self.points.clone_from(points);
        self.still = *still;
        self.travel = *travel;
    }
}

/// What recording one accepted value does to the points of a `Delayed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DelayAdmission {
    /// It takes the place of the newest point, which is at its time.
    pub(super) replaces: bool,
    /// How many of the oldest points go after it.
    pub(super) dropped: usize,
}

/// One read of a `Delayed`, as [`Delayed::at`] takes it.
#[derive(Clone, Copy, Debug)]
pub(super) struct DelayRead {
    /// The time read.
    pub(super) at: f64,
    /// The time of the solve.
    pub(super) now: f64,
    /// How the history is read between accepted points.
    pub(super) interpolation: DelayInterpolation,
    /// The present value.
    pub(super) current: f64,
}

/// How what a read of a `Delayed` stands on moves.
#[derive(Clone, Copy, Debug)]
pub(super) struct DelayMotion<'a> {
    /// Of the time read.
    pub(super) read: f64,
    /// Of the time of the solve and of the present value.
    pub(super) now: SampleTangent,
    /// Of each accepted point, oldest first.
    pub(super) samples: &'a [SampleTangent],
}

/// One node of an interpolant and how it moves.
#[derive(Clone, Copy, Debug)]
struct HistoryNode {
    /// Its time.
    time: f64,
    /// Its value.
    value: f64,
    /// The motion of both.
    tangent: SampleTangent,
}

impl HistoryNode {
    /// The motion at `s`, itself moving by `read`, of the polynomial through `nodes`: two or three, in time order.
    fn interpolant_motion(nodes: &[HistoryNode], s: f64, read: f64) -> f64 {
        let carried = nodes.iter().enumerate().map(|(k, node)| {
            Self::weight(nodes, k, s) * (node.tangent.value - Self::slope(nodes, node.time) * node.tangent.time)
        });
        Self::slope(nodes, s) * read + carried.sum::<f64>()
    }

    /// The weight of node `k` in the value at `s` (Lagrange's form).
    fn weight(nodes: &[HistoryNode], k: usize, s: f64) -> f64 {
        let others = nodes.iter().enumerate().filter(|(other, _)| *other != k);
        others.map(|(_, other)| (s - other.time) / (nodes[k].time - other.time)).product()
    }

    /// The slope at `s` of the polynomial through `nodes` (Newton's form).
    fn slope(nodes: &[HistoryNode], s: f64) -> f64 {
        let secant = |a: &HistoryNode, b: &HistoryNode| (b.value - a.value) / (b.time - a.time);
        match nodes {
            [a, b, c] => secant(a, b) + (secant(b, c) - secant(a, b)) / (c.time - a.time) * (2.0 * s - a.time - b.time),
            [a, b] => secant(a, b),
            _ => 0.0,
        }
    }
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

    /// Whether [`at`](Self::at) reads the quadratic at `s`, and not the line.
    fn reads_quadratic(&self, s: f64, interpolation: DelayInterpolation, current: f64) -> bool {
        let Some(before) = self.before else { return false };
        match interpolation {
            DelayInterpolation::Linear => false,
            DelayInterpolation::Quadratic => true,
            DelayInterpolation::Mixed => {
                let (history, weight) = self.quadratic(before, s);
                self.holds(before, history + weight * current, current)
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
        let admission = self.admission(t, max);
        self.still = self.still.filter(|still| (still.low..=still.high).contains(&v));
        if admission.replaces && self.points.len() == 1 {
            // solved again at the first time: the analysis begins with this value
            self.travel = Travel::default();
        }
        self.travel.take(v);
        match self.points.last_mut() {
            Some(last) if admission.replaces => last.1 = v,
            _ => self.points.push((t, v)),
        }
        self.points.drain(..admission.dropped);
    }

    /// What recording a value accepted at `t` does to the points, under the bound `max`: [`push`](Self::push) does it to the
    /// values, and a tangent of the history to its own samples.
    pub(super) fn admission(&self, t: f64, max: f64) -> DelayAdmission {
        let replaces = self.points.last().is_some_and(|last| last.0 == t);
        let horizon = t - max;
        let times = self.points.iter().map(|(s, _)| *s).chain((!replaces).then_some(t));
        let before = times.take_while(|s| *s < horizon).count();
        DelayAdmission { replaces, dropped: before.saturating_sub(2) }
    }

    /// Whether this history, the one a period starts with, repeats over the `max` a delay reaches, `ends` being the ones
    /// the period and the second period end with (§16.3 rule 4).
    pub(super) fn repeats(&self, ends: [&Delayed; 2], max: f64, interpolation: DelayInterpolation, repeat: &PeriodRepeat) -> bool {
        let read = |history| HistoryRead { history, interpolation };
        repeat.repeats([read(self), read(ends[0]), read(ends[1])], repeat.start - max)
    }

    /// The history of the accepted points `points`, oldest first.
    pub(super) fn of(points: &[(f64, f64)]) -> Delayed {
        Delayed { points: points.to_vec(), still: None, travel: Travel::default() }
    }

    /// The accepted points, oldest first.
    pub(super) fn points(&self) -> &[(f64, f64)] {
        &self.points
    }

    /// The derivative of the value [`at`](Self::at) gives, `h + w * current`, along `motion`. The interpolant is a polynomial
    /// `P` through its nodes; a node that moves along `P` itself leaves `P` as it is, so
    /// `dP(s) = P'(s) * ds + sum of l_i(s) * (dv_i - P'(t_i) * dt_i)`, with `l_i` the weights of the nodes. `None` where a read
    /// of the present value is moved into a past no step leads to: a delay of 0 that moves, in a solve of no width.
    pub(super) fn motion(&self, read: DelayRead, motion: &DelayMotion<'_>) -> Option<f64> {
        let DelayRead { at: s, now, interpolation, current } = read;
        let Some(&(tl, _)) = self.points.last() else { return Some(motion.now.value) };
        if s >= now && motion.read == motion.now.time {
            return Some(motion.now.value);
        }
        let node = |k: usize| HistoryNode { time: self.points[k].0, value: self.points[k].1, tangent: motion.samples[k] };
        let (before, earlier, newer, newer_value) = if s >= tl {
            if now <= tl {
                return if s >= now { None } else { motion.samples.last().map(|sample| sample.value) };
            }
            let last = self.points.len() - 1;
            (last.checked_sub(1).map(node), node(last), HistoryNode { time: now, value: current, tangent: motion.now }, None)
        } else if s <= self.points[0].0 {
            return Some(motion.samples[0].value);
        } else {
            let i = self.points.partition_point(|(t, _)| *t <= s);
            (i.checked_sub(2).map(node), node(i - 1), node(i), Some(self.points[i].1))
        };
        let place = |node: &HistoryNode| (node.time, node.value);
        let bracket = Bracket { before: before.as_ref().map(place), earlier: place(&earlier), newer: (newer.time, newer_value) };
        let nodes: Vec<HistoryNode> = before.filter(|_| bracket.reads_quadratic(s, interpolation, current)).into_iter().chain([earlier, newer]).collect();
        Some(HistoryNode::interpolant_motion(&nodes, s, motion.read))
    }

    /// Whether the accepted values since `from`, the one the line between its neighbours gives at `from` among them, span
    /// more than `bound`. A value that went far and is near zero again is told by its magnitude, not by its way there. The
    /// newest is read first: the span only grows against that bound, so a moving value is told at once. A span found at rest is
    /// kept, and answers without a read while every value accepted after it lies inside it, so a long history at rest is not
    /// read again at every step.
    pub(super) fn moves(&mut self, from: f64, bound: RestBound) -> bool {
        if self.still.is_some_and(|still| still.from <= from) {
            return false;
        }
        let after = self.points.partition_point(|(t, _)| *t <= from);
        let start = match (after.checked_sub(1).map(|k| self.points[k]), self.points.get(after)) {
            (Some((t0, v0)), Some(&(t1, v1))) => v0 + (v1 - v0) * (from - t0) / (t1 - t0),
            (Some((_, v)), None) | (None, Some(&(_, v))) => v,
            (None, None) => return false,
        };
        let (mut low, mut high) = (start, start);
        let moved = self.points[after..].iter().rev().any(|&(_, v)| {
            (low, high) = (low.min(v), high.max(v));
            let magnitude = low.abs().max(high.abs());
            high - low > bound.of_travel * self.travel.farthest.min(magnitude) + bound.of_magnitude * magnitude + bound.absolute
        });
        self.still = (!moved).then_some(Still { from, low, high });
        moved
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
    pub fn stamp(&self, x: &[f64], out: &mut StampList<AnalogReference, f64>) -> Result<(), AnalogError> {
        FlowStamp::new(self.term, self.delayed()?).norton(x, out);
        Ok(())
    }

    /// The term's value delayed: what the history gives, and the current value with the weight it has there. A delay beyond the bound is
    /// an error naming the term.
    pub fn delayed(&self) -> Result<Linear<'_>, AnalogError> {
        if self.delay > self.max {
            return Err(AnalogError::device(format!(
                "instance `{}`: term `{}` ({}): delay {} exceeds its max {}",
                self.path, self.term.name, self.term.origin, self.delay, self.max
            )));
        }
        let (h, w) = self.history.at(self.now - self.delay, self.now, self.interpolation, self.linear.value);
        Ok(self.linear.scaled(h + w * self.linear.value, w))
    }
}
