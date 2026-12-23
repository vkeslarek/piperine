//! How the time a step ends at moves with each param (§23.3): the time of an event moves with the event, a time the host or
//! the step control chose does not, and a step that holds a backward-Euler stage carries the motion of its start, so that its
//! length does not move and the next TR-BDF2 step takes the change up at second order.

/// What chose the end of an accepted step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum MovedEnd<'a> {
    /// An event, whose time moves so by param; a number, or the position of the reason it has none.
    Event(&'a [Result<f64, u32>]),
    /// The stop, a print breakpoint or an action of the host: a fixed time.
    Fixed,
    /// The step control.
    Controlled {
        /// Whether the step holds a backward-Euler stage: it reads a jump, or it restarts the integration.
        backward_euler: bool,
    },
}

/// `d(time)/d(param)` of the last accepted point, by param.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EventMotion {
    /// By param: the derivative, or the position of the reason it has none.
    times: Vec<Result<f64, u32>>,
}

impl EventMotion {
    /// The start of a run, a fixed time for each of `params` params.
    pub(crate) fn still(params: usize) -> EventMotion {
        EventMotion { times: vec![Ok(0.0); params] }
    }

    /// The motion of the end of the step that starts here and ends at `end`.
    pub(crate) fn after(&self, end: MovedEnd<'_>) -> EventMotion {
        match end {
            MovedEnd::Event(times) => EventMotion { times: times.to_vec() },
            MovedEnd::Fixed | MovedEnd::Controlled { backward_euler: false } => EventMotion::still(self.times.len()),
            MovedEnd::Controlled { backward_euler: true } => self.clone(),
        }
    }

    /// `dt/dp` of the point, by param.
    pub(crate) fn times(&self) -> &[Result<f64, u32>] {
        &self.times
    }

    /// The derivative at the fixed time of the point of a value that moves by `moving` with param `param` along the motion
    /// of the point and by `rate` with time.
    pub(crate) fn at_fixed_time(&self, param: usize, moving: f64, rate: f64) -> Result<f64, u32> {
        self.times[param].map(|time| moving - rate * time)
    }
}
