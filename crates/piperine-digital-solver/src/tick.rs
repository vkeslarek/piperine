//! Integer time (ABI §8.6). Every scheduled time is a signed 64-bit count
//! of ticks; the tick length is a session option.

use crate::error::DigitalError;

/// A point in time: a count of ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DigitalTick(pub i64);

/// The session's tick length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TickResolution {
    /// The duration of one tick in seconds.
    pub seconds_per_tick: f64,
}

impl Default for TickResolution {
    /// One femtosecond.
    fn default() -> Self {
        TickResolution { seconds_per_tick: 1e-15 }
    }
}

/// When a commit with a given delay comes due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    /// At the next microstep of the same instant.
    NextMicrostep,
    /// At microstep 0 of this tick.
    At(DigitalTick),
    /// Never.
    Never,
}

impl TickResolution {
    /// The count up to which `seconds / seconds_per_tick` is well under half a tick from the true quotient (2^50, about
    /// 1.1 s at 1 fs). Past it the error of the length itself counts: the `f64` nearest 1e-15 is not 1e-15, and 8 s over it
    /// is 7 999 999 999 999 999.
    const QUOTIENT_LIMIT: f64 = (1_i64 << 50) as f64;

    /// `seconds` as a count of ticks, not rounded. A long time is counted by the whole number of ticks in a second when
    /// the tick is such a part of one.
    pub fn count(&self, seconds: f64) -> f64 {
        let quotient = seconds / self.seconds_per_tick;
        if quotient.abs() < TickResolution::QUOTIENT_LIMIT {
            return quotient;
        }
        let per_second = (1.0 / self.seconds_per_tick).round();
        if 1.0 / per_second == self.seconds_per_tick { seconds * per_second } else { quotient }
    }

    /// Whether the half between two ticks that `quotient`, the count of `seconds`, lies on was made by the rounding of
    /// that count, the true one lying under it: past [`Self::QUOTIENT_LIMIT`] numbers are half a tick apart, so the count of
    /// the number nearest a tick can round up to the half over that tick.
    fn is_a_half_from_under(&self, seconds: f64, quotient: f64) -> bool {
        let per_second = (1.0 / self.seconds_per_tick).round();
        quotient.abs() >= TickResolution::QUOTIENT_LIMIT
            && quotient - quotient.floor() == 0.5
            && 1.0 / per_second == self.seconds_per_tick
            && seconds.mul_add(per_second, -quotient) < 0.0
    }

    /// The time of the tick `ticks`, in seconds: the `f64` nearest it, which dividing by the whole number of ticks in a
    /// second gives when the tick is such a part of one (1e-15 is no `f64`, and a product by it is one off for half of all
    /// ticks); the product otherwise. Every tick told as a time goes through here.
    pub fn seconds_of(&self, ticks: i64) -> f64 {
        let per_second = (1.0 / self.seconds_per_tick).round();
        if 1.0 / per_second == self.seconds_per_tick { ticks as f64 / per_second } else { ticks as f64 * self.seconds_per_tick }
    }

    /// The tick nearest `seconds`, a half-tick tie toward the later tick (§15 T2); E0502 when it
    /// is not a representable count.
    pub fn tick_of(&self, seconds: f64) -> Result<DigitalTick, DigitalError> {
        let exact = self.count(seconds);
        let nearest = exact.round();
        // `round` goes away from zero, which under zero is the earlier tick
        let count = if exact - nearest == 0.5 { nearest + 1.0 } else { nearest };
        let count = if self.is_a_half_from_under(seconds, exact) { count - 1.0 } else { count };
        // `i64::MAX as f64` is 2^63, which is itself out of range.
        if !count.is_finite() || count >= i64::MAX as f64 || count < i64::MIN as f64 {
            return Err(DigitalError::TickRange { code: "E0502", seconds, instance: String::new(), statement: 0, tick: 0, arms: false });
        }
        Ok(DigitalTick(count as i64))
    }

    /// When a commit made at `now` with delay `after` (seconds) comes due.
    /// A NaN delay is E0435 with no site: the caller names the statement.
    pub fn due(&self, now: DigitalTick, after: f64) -> Result<Due, DigitalError> {
        if after.is_nan() {
            return Err(DigitalError::NanDelay { code: "E0435", instance: String::new(), statement: 0 });
        }
        if after == f64::INFINITY {
            return Ok(Due::Never);
        }
        if after <= 0.0 {
            return Ok(Due::NextMicrostep);
        }
        let DigitalTick(advance) = self.tick_of(after)?;
        if advance == 0 {
            return Ok(Due::NextMicrostep);
        }
        match now.0.checked_add(advance) {
            Some(at) => Ok(Due::At(DigitalTick(at))),
            None => Err(DigitalError::TickRange { code: "E0502", seconds: after, instance: String::new(), statement: 0, tick: now.0, arms: false }),
        }
    }
}
