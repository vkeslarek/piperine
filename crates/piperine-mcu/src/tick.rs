//! Firmware time: integer ticks of the session's resolution, and the firmware's timing params turned
//! into ticks once, at the transient's start.
//!
//! Every commit of the device lands on a tick (ABI §8.6), so the firmware counts in the same unit and its time
//! is exact. A cost or a delay is rounded **up**: a call never takes less than it was given.

use std::fmt;
use std::time::Duration;

/// A firmware instant, or a span of firmware time: a count of ticks of the session's resolution.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tick(pub u64);

impl Tick {
    /// The start of the transient.
    pub const ZERO: Tick = Tick(0);

    /// The instant `span` after this one. Firmware time past `u64::MAX` ticks is a panic of the firmware, so a
    /// run fault naming it (a delay of centuries at the default resolution).
    pub fn after(self, span: Tick) -> Tick {
        match self.0.checked_add(span.0) {
            Some(count) => Tick(count),
            None => panic!("firmware time passes {} ticks: tick {} plus {} overflows", u64::MAX, self.0, span.0),
        }
    }

    /// The span from `earlier` to this instant; zero when `earlier` is not earlier.
    pub fn since(self, earlier: Tick) -> Tick {
        Tick(self.0.saturating_sub(earlier.0))
    }
}

/// Why a timing param of the firmware cannot run.
#[derive(Clone, Debug, PartialEq)]
pub enum TimingError {
    /// The value is NaN, infinite, zero or negative.
    NotPositive {
        /// The param's name.
        param: &'static str,
        /// The value given, in seconds.
        value: f64,
    },
    /// A cost shorter than one tick: the firmware would act twice at one instant.
    UnderOneTick {
        /// The param's name.
        param: &'static str,
        /// The value given, in seconds.
        value: f64,
        /// The session's resolution, in seconds per tick.
        resolution: f64,
    },
    /// A span longer than `u64::MAX` ticks.
    OutOfRange {
        /// The param's name.
        param: &'static str,
        /// The value given, in seconds.
        value: f64,
        /// The session's resolution, in seconds per tick.
        resolution: f64,
    },
}

impl fmt::Display for TimingError {
    /// Names the param, its value and, for a span, the resolution.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimingError::NotPositive { param, value } => write!(formatter, "`{param}` must be finite and positive, got {value:e} s"),
            TimingError::UnderOneTick { param, value, resolution } => {
                write!(formatter, "`{param}` = {value:e} s is under one tick of the resolution {resolution:e} s")
            }
            TimingError::OutOfRange { param, value, resolution } => {
                write!(formatter, "`{param}` = {value:e} s is more than {} ticks of the resolution {resolution:e} s", u64::MAX)
            }
        }
    }
}

/// The session's tick length (`RESOLUTION`, ABI §8.6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TickLength {
    /// Seconds per tick: finite and positive.
    seconds_per_tick: f64,
}

impl TickLength {
    /// The resolution of `seconds_per_tick`; a value not finite or not positive is `TimingError::NotPositive`.
    pub fn new(seconds_per_tick: f64) -> Result<TickLength, TimingError> {
        TimingError::positive("resolution", seconds_per_tick)?;
        Ok(TickLength { seconds_per_tick })
    }

    /// Seconds per tick.
    pub fn seconds_per_tick(&self) -> f64 {
        self.seconds_per_tick
    }

    /// The instant `tick` in seconds.
    pub fn seconds_of(&self, tick: Tick) -> f64 {
        tick.0 as f64 * self.seconds_per_tick
    }

    /// The whole units of `unit` seconds in the instant `tick`, rounded down. When the unit is a whole number of
    /// ticks (1 ms at 1 fs or at 1 ns per tick) the count is an integer division, exact at any time. Otherwise the
    /// quotient of the seconds is taken, and a count within four units in the last place of a whole one is that
    /// one (1 ms at 0.3 ns per tick).
    pub fn whole_units(&self, tick: Tick, unit: f64) -> u64 {
        let ticks_per_unit = self.quotient(unit);
        if ticks_per_unit >= 1.0 && ticks_per_unit.fract() == 0.0 && ticks_per_unit < u64::MAX as f64 {
            return tick.0 / ticks_per_unit as u64;
        }
        let quotient = self.seconds_of(tick) / unit;
        let nearest = quotient.round();
        let snapped = if (quotient - nearest).abs() <= nearest * 4.0 * f64::EPSILON { nearest } else { quotient.floor() };
        snapped as u64
    }

    /// The ticks of `seconds` (finite, not negative), rounded up; `None` past `u64::MAX` ticks.
    pub fn ticks_up(&self, seconds: f64) -> Option<Tick> {
        TickLength::whole_ticks(self.quotient(seconds).ceil())
    }

    /// `seconds` over the tick length. A quotient within four units in the last place of a whole count is that
    /// count: the division itself rounds, and 3 ns at 1 ns per tick (a quotient of 3.0000000000000004) is 3
    /// ticks, not 4.
    fn quotient(&self, seconds: f64) -> f64 {
        let quotient = seconds / self.seconds_per_tick;
        let nearest = quotient.round();
        if (quotient - nearest).abs() <= nearest * 4.0 * f64::EPSILON { nearest } else { quotient }
    }

    /// The whole count `count` as ticks; `None` when it is negative, not finite or past `u64::MAX`.
    fn whole_ticks(count: f64) -> Option<Tick> {
        // `u64::MAX as f64` is 2^64, itself out of range.
        if !count.is_finite() || count < 0.0 || count >= u64::MAX as f64 {
            return None;
        }
        Some(Tick(count as u64))
    }

    /// A cost param in ticks, rounded up: `TimingError::NotPositive` when it is not finite or not positive,
    /// `TimingError::UnderOneTick` when it is shorter than one tick.
    pub fn cost(&self, param: &'static str, seconds: f64) -> Result<Tick, TimingError> {
        let ticks = self.span(param, seconds)?;
        if self.quotient(seconds) < 1.0 {
            return Err(TimingError::UnderOneTick { param, value: seconds, resolution: self.seconds_per_tick });
        }
        Ok(ticks)
    }

    /// A span param in ticks, rounded up: `TimingError::NotPositive` when it is not finite or not positive.
    pub fn span(&self, param: &'static str, seconds: f64) -> Result<Tick, TimingError> {
        TimingError::positive(param, seconds)?;
        self.ticks_up(seconds).ok_or(TimingError::OutOfRange { param, value: seconds, resolution: self.seconds_per_tick })
    }
}

impl TimingError {
    /// `Ok` when `value` is finite and positive, else `TimingError::NotPositive` naming `param`.
    fn positive(param: &'static str, value: f64) -> Result<(), TimingError> {
        if value.is_finite() && value > 0.0 {
            return Ok(());
        }
        Err(TimingError::NotPositive { param, value })
    }
}

/// The four timing params of a firmware, in seconds, as the instance binds them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimingParams {
    /// The time each HAL call takes (`call_cost`).
    pub call_cost: f64,
    /// The time between two passes of the loop (`loop_cost`).
    pub loop_cost: f64,
    /// How far the firmware may run ahead of the solver while it reads nothing (`lookahead`).
    pub lookahead: f64,
    /// Wall seconds a reaction waits for the firmware before it faults (`watchdog`).
    pub watchdog: f64,
}

impl TimingParams {
    /// `Ok` when each of the four params is finite and positive, else `TimingError::NotPositive` naming the first
    /// that is not, in the order `call_cost`, `loop_cost`, `lookahead`, `watchdog`. The check of a cost against the
    /// resolution waits for the transient's start, where the resolution is known (`FirmwareTiming::of`).
    pub fn check(&self) -> Result<(), TimingError> {
        TimingError::positive("call_cost", self.call_cost)?;
        TimingError::positive("loop_cost", self.loop_cost)?;
        TimingError::positive("lookahead", self.lookahead)?;
        TimingError::positive("watchdog", self.watchdog)
    }
}

/// The timing params checked and converted: the three firmware spans in ticks, the watchdog in wall time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirmwareTiming {
    /// The session's resolution.
    pub resolution: TickLength,
    /// `call_cost` in ticks, at least one.
    pub call_cost: Tick,
    /// `loop_cost` in ticks, at least one.
    pub loop_cost: Tick,
    /// `lookahead` in ticks, at least one.
    pub lookahead: Tick,
    /// `watchdog` as wall time.
    pub watchdog: Duration,
}

impl FirmwareTiming {
    /// Checks `params` against `resolution` and converts them: the first param that is not finite or not
    /// positive, or a cost under one tick, is the error, in the order `call_cost`, `loop_cost`, `lookahead`,
    /// `watchdog`.
    pub fn of(resolution: TickLength, params: TimingParams) -> Result<FirmwareTiming, TimingError> {
        let call_cost = resolution.cost("call_cost", params.call_cost)?;
        let loop_cost = resolution.cost("loop_cost", params.loop_cost)?;
        let lookahead = resolution.span("lookahead", params.lookahead)?;
        TimingError::positive("watchdog", params.watchdog)?;
        let watchdog = Duration::try_from_secs_f64(params.watchdog).map_err(|_| TimingError::NotPositive { param: "watchdog", value: params.watchdog })?;
        Ok(FirmwareTiming { resolution, call_cost, loop_cost, lookahead, watchdog })
    }
}

#[cfg(test)]
mod tests {
    use super::{FirmwareTiming, TickLength, Tick, TimingError, TimingParams};
    use std::time::Duration;

    /// The params of the spec's defaults (D5): 1 µs, 1 µs, 1 ms and 10 s.
    const DEFAULTS: TimingParams = TimingParams { call_cost: 1e-6, loop_cost: 1e-6, lookahead: 1e-3, watchdog: 10.0 };

    /// The resolutions the tests use.
    struct TickLengths;

    impl TickLengths {
        /// One nanosecond per tick.
        fn nanosecond() -> TickLength {
            TickLength::new(1e-9).expect("1 ns is a resolution")
        }
    }

    #[test]
    fn defaults_convert_to_whole_ticks() {
        let timing = FirmwareTiming::of(TickLengths::nanosecond(), DEFAULTS).expect("the defaults run");
        assert_eq!(timing.call_cost, Tick(1_000));
        assert_eq!(timing.loop_cost, Tick(1_000));
        assert_eq!(timing.lookahead, Tick(1_000_000));
        assert_eq!(timing.watchdog, Duration::from_secs(10));
        let femtosecond = TickLength::new(1e-15).expect("1 fs is a resolution");
        let fine = FirmwareTiming::of(femtosecond, DEFAULTS).expect("the defaults run at the default resolution");
        assert_eq!(fine.call_cost, Tick(1_000_000_000));
        assert_eq!(fine.lookahead, Tick(1_000_000_000_000));
    }

    #[test]
    fn costs_round_up_to_whole_ticks() {
        let resolution = TickLengths::nanosecond();
        assert_eq!(resolution.cost("call_cost", 1.5e-9), Ok(Tick(2)));
        assert_eq!(resolution.cost("call_cost", 2.000001e-9), Ok(Tick(3)));
        assert_eq!(resolution.cost("loop_cost", 1e-9), Ok(Tick(1)));
        // A quotient the division leaves a few ulps above a whole count is that count.
        assert_eq!(resolution.cost("call_cost", 3e-9), Ok(Tick(3)));
        assert_eq!(resolution.cost("call_cost", 1e-6), Ok(Tick(1_000)));
        assert_eq!(resolution.span("lookahead", 0.3e-9), Ok(Tick(1)));
        assert_eq!(resolution.ticks_up(0.0), Some(Tick::ZERO));
        assert_eq!(resolution.ticks_up(7e-9), Some(Tick(7)));
        assert_eq!(resolution.ticks_up(7.2e-9), Some(Tick(8)));
    }

    #[test]
    fn a_cost_under_one_tick_names_the_param_and_the_resolution() {
        let resolution = TickLengths::nanosecond();
        let error = resolution.cost("call_cost", 0.5e-9).expect_err("half a tick is under one");
        assert_eq!(error, TimingError::UnderOneTick { param: "call_cost", value: 0.5e-9, resolution: 1e-9 });
        assert_eq!(error.to_string(), "`call_cost` = 5e-10 s is under one tick of the resolution 1e-9 s");
        let params = TimingParams { loop_cost: 0.9e-9, ..DEFAULTS };
        assert_eq!(FirmwareTiming::of(resolution, params), Err(TimingError::UnderOneTick { param: "loop_cost", value: 0.9e-9, resolution: 1e-9 }));
    }

    #[test]
    fn zero_negative_nan_and_infinity_are_refused_naming_the_param() {
        let resolution = TickLengths::nanosecond();
        for value in [0.0, -1e-6, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for (param, params) in [
                ("call_cost", TimingParams { call_cost: value, ..DEFAULTS }),
                ("loop_cost", TimingParams { loop_cost: value, ..DEFAULTS }),
                ("lookahead", TimingParams { lookahead: value, ..DEFAULTS }),
                ("watchdog", TimingParams { watchdog: value, ..DEFAULTS }),
            ] {
                let error = FirmwareTiming::of(resolution, params).expect_err("the value is refused");
                assert!(matches!(error, TimingError::NotPositive { param: named, .. } if named == param), "{param} = {value}: {error:?}");
                assert!(error.to_string().starts_with(&format!("`{param}` must be finite and positive")), "{error}");
            }
        }
        for value in [0.0, -1e-9, f64::NAN, f64::INFINITY] {
            assert!(matches!(TickLength::new(value), Err(TimingError::NotPositive { param: "resolution", .. })), "{value}");
        }
    }

    #[test]
    fn a_span_past_the_tick_range_is_refused() {
        let femtosecond = TickLength::new(1e-15).expect("1 fs is a resolution");
        let error = femtosecond.span("lookahead", 1e6).expect_err("10^21 ticks do not fit");
        assert!(matches!(error, TimingError::OutOfRange { param: "lookahead", .. }), "{error:?}");
        assert_eq!(femtosecond.ticks_up(1e6), None);
    }

    #[test]
    fn whole_units_count_exactly_at_a_femtosecond_resolution() {
        // At 1 fs a millisecond is 10^12 ticks: the count is an integer division, never one ahead a few ticks before
        // a boundary (the quotient of the seconds was, from 1024 ms on).
        let femtosecond = TickLength::new(1e-15).expect("1 fs is a resolution");
        let ticks_per_millisecond = 1_000_000_000_000u64;
        for millisecond in 1..=20_000u64 {
            let boundary = Tick(millisecond * ticks_per_millisecond);
            for before in [1, 3, 900] {
                assert_eq!(femtosecond.whole_units(Tick(boundary.0 - before), 1e-3), millisecond - 1, "{before} fs before {millisecond} ms");
            }
            assert_eq!(femtosecond.whole_units(boundary, 1e-3), millisecond, "at {millisecond} ms");
            assert_eq!(femtosecond.whole_units(Tick(boundary.0 - 1), 1e-6), millisecond * 1_000 - 1, "1 fs before {millisecond} ms, in µs");
        }
        // A unit that is no whole number of ticks still counts by the quotient.
        let odd = TickLength::new(0.3e-9).expect("0.3 ns is a resolution");
        assert_eq!(odd.whole_units(Tick(10_000_000), 1e-3), 3, "3 ms at 0.3 ns per tick");
        assert_eq!(odd.whole_units(Tick(3_333_333), 1e-3), 0, "a tick short of 1 ms");
        assert_eq!(odd.whole_units(Tick(3_333_334), 1e-3), 1, "just past 1 ms");
    }

    #[test]
    fn instants_add_spans_and_measure_from_earlier_ones() {
        assert_eq!(Tick(5).after(Tick(3)), Tick(8));
        assert_eq!(Tick(8).since(Tick(5)), Tick(3));
        assert_eq!(Tick(5).since(Tick(8)), Tick::ZERO);
    }

    #[test]
    #[should_panic(expected = "firmware time passes")]
    fn firmware_time_past_the_tick_range_panics() {
        let _ = Tick(u64::MAX - 1).after(Tick(2));
    }
}
