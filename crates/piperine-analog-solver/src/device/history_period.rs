//! Whether the history a term holds at the start of a period is the one it holds at its end (§16.3 rule 4): what a
//! periodic steady state asks of the past of a `delay` and of a `convolve`, which no unknown of its shooting holds.

use piperine_abi::shape::specification::DelayInterpolation;

use super::delay::Delayed;

/// Two periods of a run, the second going on from the first, and how near their histories must come to repeat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeriodRepeat {
    /// The time the period starts at.
    pub start: f64,
    /// The time it ends at.
    pub end: f64,
    /// The time the second period ends at.
    pub second_end: f64,
    /// The length of a tick: how far two times that are one may lie apart.
    pub tick: f64,
    /// The part of the allowed distance under which a change from one period to the next is no change.
    pub unresolved: f64,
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

impl<'a> HistoryRead<'a> {
    /// The value at `s`: before the first point that point's, after the last that one's.
    fn value(&self, s: f64) -> f64 {
        match self.history.points().last() {
            Some(&(last, value)) if s >= last => value,
            Some(_) => self.history.at(s, f64::INFINITY, self.interpolation, 0.0).0,
            None => 0.0,
        }
    }

    /// The times of the points from `from` to `to`.
    fn times(self, from: f64, to: f64) -> impl Iterator<Item = f64> + 'a {
        let points = self.history.points();
        points[points.partition_point(|point| point.0 < from)..].iter().map(|point| point.0).take_while(move |time| *time <= to)
    }
}

impl PeriodRepeat {
    /// The values `other` takes within `slack` of `s`, the least and the greatest.
    fn reach(other: HistoryRead<'_>, s: f64, slack: f64) -> (f64, f64) {
        let (from, to) = (s - slack, s + slack);
        let reached = [from, s, to].into_iter().chain(other.times(from, to)).map(|time| other.value(time));
        reached.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), seen| (low.min(seen), high.max(seen)))
    }

    /// The distance two values of magnitude `size` may lie apart.
    fn allowed(&self, size: f64) -> f64 {
        self.absolute + self.relative * size
    }

    /// Whether `value` is one `other` takes within the slack of `s`, or lies within the allowed distance of such a one.
    fn takes(&self, other: HistoryRead<'_>, s: f64, value: f64) -> bool {
        let (low, high) = Self::reach(other, s, self.slack);
        let allowed = self.allowed(value.abs().max(low.abs()).max(high.abs()));
        (low - allowed..=high + allowed).contains(&value)
    }

    /// The times from `from` to `to` at which `first`, and `second` moved back by `period`, hold a point.
    fn points<'a>(first: HistoryRead<'a>, second: HistoryRead<'a>, from: f64, to: f64, period: f64) -> impl Iterator<Item = f64> + 'a {
        let moved = second.times(from + period, to + period).map(move |time| time - period);
        [from, to].into_iter().chain(first.times(from, to)).chain(moved)
    }

    /// The greatest change from `first`, from `from` to `to`, to `second` a `period` later.
    fn change(&self, first: HistoryRead<'_>, second: HistoryRead<'_>, (from, to): (f64, f64), period: f64) -> f64 {
        let changed = |s: f64| {
            let value = first.value(s);
            let (low, high) = Self::reach(second, s + period, self.tick);
            (low - value).max(value - high).max(0.0)
        };
        Self::points(first, second, from, to, period).map(changed).fold(0.0, f64::max)
    }

    /// Whether `first`, from `from` to the start of the period, is `second` moved by the period: each takes, at every point
    /// of either, the values of the other.
    fn holds(&self, first: HistoryRead<'_>, second: HistoryRead<'_>, from: f64) -> bool {
        let period = self.end - self.start;
        Self::points(first, second, from, self.start, period).all(|s| {
            self.takes(second, s + period, first.value(s)) && self.takes(first, s, second.value(s + period))
        })
    }

    /// Whether what is left of the change is within the allowed distance: a change that shrinks by a factor `r` from one
    /// period to the next has `change / (1 - r)` still to go, `first` to `second` being the one and `second` to `third`
    /// the next. Both are measured against the size of the history, so a linear circuit settles at the same period whatever
    /// the size of its signals. One rate is seen, over two periods: several that nearly cancel are not told apart.
    fn settled(&self, [first, second, third]: [HistoryRead<'_>; 3], from: f64) -> bool {
        let period = self.end - self.start;
        let change = self.change(first, second, (from, self.start), period);
        let size = second.history.points().iter().fold(0.0_f64, |size, point| size.max(point.1.abs()));
        let allowed = self.allowed(size);
        if change <= self.unresolved * allowed {
            return true;
        }
        let ratio = self.change(second, third, (from + period, self.end), self.second_end - self.end) / change;
        ratio < 1.0 && change / (1.0 - ratio) <= allowed
    }

    /// Whether the history at the start of the period, `histories[0]`, is the one at its end, `histories[1]`, moved by it,
    /// and has no change left that the one at the end of the second period, `histories[2]`, tells of (§16.3 rule 4).
    pub(super) fn repeats(&self, histories: [HistoryRead<'_>; 3], from: f64) -> bool {
        self.holds(histories[0], histories[1], from) && self.settled(histories, from)
    }
}
