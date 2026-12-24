//! How the time a step ends at moves with each param (§23.3): the time of an event moves with the event, and a time the host or
//! the step control chose does not.

use super::super::gradient::Motion;

/// What chose the end of an accepted step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum MovedEnd<'a> {
    /// An event, whose time moves so by param; a number, or the position of the reason it has none.
    Event(&'a [Motion]),
    /// The stop, a print breakpoint, an action of the host or the step control: a fixed time.
    Fixed,
}

/// `d(time)/d(param)` of the last accepted point, by param. Always numbers: an event whose motion is missing ends its step as a
/// fixed time does, and what is missing is said of the values it reaches, so the rest of the circuit goes on.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EventMotion {
    /// By param: the derivative.
    times: Vec<f64>,
}

impl EventMotion {
    /// A fixed time for each of `params` params, as the start of a run is.
    pub(crate) fn still(params: usize) -> EventMotion {
        EventMotion { times: vec![0.0; params] }
    }

    /// The motion of the end of a step that `end` chose.
    pub(crate) fn after(&self, end: MovedEnd<'_>) -> EventMotion {
        match end {
            MovedEnd::Event(times) => EventMotion { times: times.iter().map(|time| time.unwrap_or(0.0)).collect() },
            MovedEnd::Fixed => EventMotion::still(self.times.len()),
        }
    }

    /// `dt/dp` of the point, by param.
    pub(crate) fn times(&self) -> &[f64] {
        &self.times
    }

    /// The derivative at the fixed time of the point of a value that moves by `moving` with param `param` along the motion
    /// of the point and by `rate` with time.
    pub(crate) fn at_fixed_time(&self, param: usize, moving: f64, rate: f64) -> f64 {
        moving - rate * self.times[param]
    }
}

/// What an instant at the end of a step happens for, with how the time of each cause moves by param: the commits due there and the
/// crossings of the step. They are one instant for the run as it is; where their times move apart, any move of the param makes two of
/// it, in an order that depends on the sign of the move.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InstantCauses {
    /// By param; `None` while nothing happens there.
    times: Vec<Option<Motion>>,
}

impl InstantCauses {
    /// The relative difference of two motions that are one: that of two sums of the same numbers in another order, and far under what
    /// a difference of a run resolves.
    const SAME: f64 = 1e-6;

    /// An instant nothing happens at yet, for `params` params.
    pub(crate) fn new(params: usize) -> InstantCauses {
        InstantCauses { times: vec![None; params] }
    }

    /// The commits due there, which the discrete side already took as one.
    pub(crate) fn add_due(&mut self, due: Option<&[Motion]>) {
        for (time, due) in self.times.iter_mut().zip(due.unwrap_or_default()) {
            *time = Some(*due);
        }
    }

    /// One more cause, whose time moves by `motion` with `param`; `apart` is the reason of an instant whose causes move apart.
    pub(crate) fn add(&mut self, param: usize, motion: Motion, apart: impl FnOnce() -> u32) {
        self.times[param] = Some(match (self.times[param], motion) {
            (None, motion) => motion,
            (Some(Err(reason)), _) | (Some(Ok(_)), Err(reason)) => Err(reason),
            (Some(Ok(first)), Ok(second)) if (first - second).abs() <= Self::SAME * first.abs().max(second.abs()) => Ok(first),
            (Some(Ok(_)), Ok(_)) => Err(apart()),
        });
    }

    /// How the instant moves, by param: a time nothing happens at was chosen by the stop, the host or the step control, and stays.
    pub(crate) fn into_times(self) -> Vec<Motion> {
        self.times.into_iter().map(|time| time.unwrap_or(Ok(0.0))).collect()
    }
}
