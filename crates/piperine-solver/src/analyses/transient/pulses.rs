//! The pulses a fast run's own points show to be shorter than its fast step (§17.2). A node that left
//! a value and came back within one fast step is one; an edge goes and stays, and is none. The count is one-sided: it
//! says that pulses were shorter than the step, and 0 does not say that a run is right, since what the points never saw
//! (an oscillation of a few steps a period, which the steps damp) is not counted.

use std::collections::VecDeque;
use std::sync::Arc;

use piperine_analog_solver::tolerances::Tolerances;

use crate::circuit::result::FastCounts;

/// What a fast run keeps to count its pulses: the points of its last fast step and what each node has covered.
#[derive(Clone)]
pub(super) struct PulseWatch {
    /// The place of each node's potential in a solution.
    places: Arc<[usize]>,
    /// The fast step, seconds: how far back a point is looked at.
    window: f64,
    /// The accepted points of the last fast step, oldest first.
    points: VecDeque<NodePoint>,
    /// What each node has covered, in the order of `places`.
    watched: Vec<NodeWatch>,
}

/// A point a fast run accepts, as its pulse watch reads it.
pub(super) struct AcceptedPoint<'x> {
    /// Its time, seconds.
    pub(super) time: f64,
    /// The solution there.
    pub(super) solution: &'x [f64],
    /// Its step was shorter than the fast step: only then can a node have left and come back within one.
    pub(super) short: bool,
    /// The session's tick, seconds.
    pub(super) tick: f64,
}

/// The potentials of the nodes at one accepted point.
#[derive(Clone)]
struct NodePoint {
    /// Its time, seconds.
    time: f64,
    /// One potential a node.
    values: Arc<[f64]>,
}

/// What one node has covered.
#[derive(Clone, Copy)]
struct NodeWatch {
    /// Its lowest potential so far.
    lowest: f64,
    /// Its highest potential so far.
    highest: f64,
    /// The time its last pulse was counted: it counts one a fast step at most.
    counted: f64,
}

impl NodeWatch {
    /// The share of the range a node has covered that it must leave a value by, and come back by.
    const SHARE_OF_THE_RANGE: f64 = 0.05;

    /// The time of the farthest point of a pulse that ends at `now`: a point of `earlier` (newest first) from which
    /// the node went by more than `threshold` to another, and came back from that by more than `threshold`.
    fn pulse_before(now: f64, earlier: impl Iterator<Item = (f64, f64)>, threshold: f64) -> Option<f64> {
        let (mut high, mut low) = ((now, None), (now, None));
        for (time, value) in earlier {
            match (high, low) {
                ((peak, Some(at)), _) if peak - value > threshold && peak - now > threshold => return Some(at),
                (_, (trough, Some(at))) if value - trough > threshold && now - trough > threshold => return Some(at),
                _ => {}
            }
            if value > high.0 {
                high = (value, Some(time));
            }
            if value < low.0 {
                low = (value, Some(time));
            }
        }
        None
    }
}

impl PulseWatch {
    /// The watch of the nodes at `places` of a run fast at `window` seconds, from its start at `time` with `solution`.
    pub(super) fn new(places: Arc<[usize]>, window: f64, time: f64, solution: &[f64]) -> PulseWatch {
        let values: Arc<[f64]> = places.iter().map(|&place| solution[place]).collect();
        let watched = values.iter().map(|&value| NodeWatch { lowest: value, highest: value, counted: f64::NEG_INFINITY }).collect();
        PulseWatch { places, window, points: VecDeque::from([NodePoint { time, values }]), watched }
    }

    /// Takes `point`. When its step was short, counts into `counts` the nodes that left a value and came back within one
    /// fast step, by more than a twentieth of the range they have covered and by more than what `tolerances` tell apart.
    pub(super) fn take(&mut self, point: AcceptedPoint<'_>, tolerances: &Tolerances, counts: &mut FastCounts) {
        let AcceptedPoint { time, solution, short, tick } = point;
        let values: Arc<[f64]> = self.places.iter().map(|&place| solution[place]).collect();
        while self.points.front().is_some_and(|point| point.time + self.window + tick < time) {
            self.points.pop_front();
        }
        for (node, (watch, &now)) in self.watched.iter_mut().zip(values.iter()).enumerate() {
            (watch.lowest, watch.highest) = (watch.lowest.min(now), watch.highest.max(now));
            if !short || time - watch.counted < self.window {
                continue;
            }
            let told_apart = tolerances.reltol * watch.lowest.abs().max(watch.highest.abs()) + tolerances.vntol;
            let threshold = ((watch.highest - watch.lowest) * NodeWatch::SHARE_OF_THE_RANGE).max(told_apart);
            let earlier = self.points.iter().rev().map(|point| (point.time, point.values[node]));
            if let Some(at) = NodeWatch::pulse_before(now, earlier, threshold) {
                watch.counted = time;
                counts.pulses += 1;
                if counts.first_pulse.is_none() {
                    counts.first_pulse = Some((at, self.places[node]));
                }
            }
        }
        self.points.push_back(NodePoint { time, values });
    }
}
