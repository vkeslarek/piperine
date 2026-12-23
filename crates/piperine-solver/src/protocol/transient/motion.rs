//! How the time a step ends at moves with each param (§23.3): the time of an event moves with the event, and a time the host or
//! the step control chose does not.

/// What chose the end of an accepted step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum MovedEnd<'a> {
    /// An event, whose time moves so by param; a number, or the position of the reason it has none.
    Event(&'a [Result<f64, u32>]),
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
