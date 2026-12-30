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
    /// A potential no higher than any of the last fast step, and one no lower: they hold more points than those until the
    /// next look back, and spare one while the node is near all of them.
    window_range: (f64, f64),
    /// The time its last pulse was counted: it counts one a fast step at most.
    counted: f64,
}

/// What a look back over the points of the last fast step finds.
struct LookBack {
    /// The time of the farthest point of a pulse that ends now.
    pulse: Option<f64>,
    /// The lowest and the highest potential of the points looked at, the present one included.
    extremes: (f64, f64),
}

impl NodeWatch {
    /// The share of the range a node has covered that it must leave a value by, and come back by.
    const SHARE_OF_THE_RANGE: f64 = 0.05;

    /// The watch of a node that starts at `value`.
    fn starting_at(value: f64) -> NodeWatch {
        NodeWatch { lowest: value, highest: value, window_range: (value, value), counted: f64::NEG_INFINITY }
    }

    /// Whether the node is farther than `threshold` from a point of the last fast step, without which no pulse ends at `now`.
    fn has_moved(&self, now: f64, threshold: f64) -> bool {
        now - self.window_range.0 > threshold || self.window_range.1 - now > threshold
    }

    /// A pulse that ends at `now`: a point of `earlier` (newest first) from which
    /// the node went by more than `threshold` to another, and came back from that by more than `threshold`.
    fn look_back(now: f64, earlier: impl Iterator<Item = (f64, f64)>, threshold: f64) -> LookBack {
        let (mut high, mut low, mut pulse) = ((now, None), (now, None), None);
        for (time, value) in earlier {
            pulse = match (high, low) {
                ((peak, at), _) if peak - value > threshold && peak - now > threshold => at,
                (_, (trough, at)) if value - trough > threshold && now - trough > threshold => at,
                _ => None,
            };
            if pulse.is_some() {
                break;
            }
            if value > high.0 {
                high = (value, Some(time));
            }
            if value < low.0 {
                low = (value, Some(time));
            }
        }
        LookBack { pulse, extremes: (low.0, high.0) }
    }
}

impl PulseWatch {
    /// The watch of the nodes at `places` of a run fast at `window` seconds, from its start at `time` with `solution`.
    pub(super) fn new(places: Arc<[usize]>, window: f64, time: f64, solution: &[f64]) -> PulseWatch {
        let values: Arc<[f64]> = places.iter().map(|&place| solution[place]).collect();
        let watched = values.iter().copied().map(NodeWatch::starting_at).collect();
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
            watch.window_range = (watch.window_range.0.min(now), watch.window_range.1.max(now));
            if !short || time - watch.counted < self.window {
                continue;
            }
            let told_apart = tolerances.reltol * watch.lowest.abs().max(watch.highest.abs()) + tolerances.vntol;
            let threshold = ((watch.highest - watch.lowest) * NodeWatch::SHARE_OF_THE_RANGE).max(told_apart);
            if !watch.has_moved(now, threshold) {
                continue;
            }
            let earlier = self.points.iter().rev().map(|point| (point.time, point.values[node]));
            let looked = NodeWatch::look_back(now, earlier, threshold);
            if let Some(at) = looked.pulse {
                watch.counted = time;
                counts.pulses += 1;
                if counts.first_pulse.is_none() {
                    counts.first_pulse = Some((at, self.places[node]));
                }
            } else {
                watch.window_range = looked.extremes;
            }
        }
        self.points.push_back(NodePoint { time, values });
    }
}
