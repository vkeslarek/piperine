//! Whether the history a term holds at the start of a period is the one it holds at its end (§16.3 rule 4): what a
//! periodic steady state asks of the past of a `delay` and of a `convolve`, which no unknown of its shooting holds.

use piperine_abi::shape::specification::DelayInterpolation;

use super::delay::Delayed;

/// One period of a run and how near its histories must come to repeat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeriodRepeat {
    /// The time the period starts at.
    pub start: f64,
    /// The time it ends at.
    pub end: f64,
    /// How far in time a value may lie from where the other history has it.
    pub slack: f64,
    /// The part of the allowed distance of two values proportional to their magnitude.
    pub relative: f64,
    /// The part of the allowed distance that does not depend on them.
    pub absolute: f64,
}

/// A history as its term reads it.
#[derive(Clone, Copy, Debug)]
pub(super) struct HistoryRead<'a> {
    /// The accepted points.
    pub(super) history: &'a Delayed,
    /// How they are read between.
    pub(super) interpolation: DelayInterpolation,
}

impl HistoryRead<'_> {
    /// The value at `s`: before the first point that point's, after the last that one's.
    fn value(&self, s: f64) -> f64 {
        match self.history.points().last() {
            Some(&(last, value)) if s >= last => value,
            Some(_) => self.history.at(s, f64::INFINITY, self.interpolation, 0.0).0,
            None => 0.0,
        }
    }

    /// The times of the points from `from` to `to`.
    fn times(&self, from: f64, to: f64) -> impl Iterator<Item = f64> + '_ {
        let points = self.history.points();
        points[points.partition_point(|point| point.0 < from)..].iter().map(|point| point.0).take_while(move |time| *time <= to)
    }
}

impl PeriodRepeat {
    /// Whether `value` is one `other` takes within the slack of `s`, or lies within the allowed distance of such a one.
    fn takes(&self, other: HistoryRead<'_>, s: f64, value: f64) -> bool {
        let (from, to) = (s - self.slack, s + self.slack);
        let reached = [from, s, to].into_iter().chain(other.times(from, to)).map(|time| other.value(time));
        let (low, high) = reached.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), seen| (low.min(seen), high.max(seen)));
        let allowed = self.absolute + self.relative * value.abs().max(low.abs()).max(high.abs());
        (low - allowed..=high + allowed).contains(&value)
    }

    /// Whether `first`, from `from` to the start of the period, is `second` moved by the period: each takes, at every point
    /// of either, the values of the other.
    pub(super) fn holds(&self, first: HistoryRead<'_>, second: HistoryRead<'_>, from: f64) -> bool {
        let period = self.end - self.start;
        let moved = second.times(from + period, self.end).map(|time| time - period);
        let mut times = [from, self.start].into_iter().chain(first.times(from, self.start)).chain(moved);
        times.all(|s| {
            self.takes(second, s + period, first.value(s)) && self.takes(first, s, second.value(s + period))
        })
    }
}
