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

    /// The whole units of `unit` seconds in the instant `tick`, rounded down. The ticks per unit are read as a
    /// fraction (`UnitRatio`: 10^12/1 for 1 ms at 1 fs, 10^12/3 at 3 fs, 10^7/3 at 0.3 ns) and the count is the
    /// integer division `tick · denominator / numerator`, exact at any time. A unit whose ticks fit no fraction of a
    /// denominator up to 2^32 is counted from the quotient of the seconds, checked against the boundary of the count
    /// and of the next one.
    pub fn whole_units(&self, tick: Tick, unit: f64) -> u64 {
        if let Some(ratio) = UnitRatio::of(self.quotient(unit)) {
            return ratio.whole_units(tick);
        }
        let candidate = (self.seconds_of(tick) / unit).round() as u64;
        if candidate > 0 && !self.reaches(tick, candidate, unit) {
            return candidate - 1;
        }
        if self.reaches(tick, candidate + 1, unit) {
            return candidate + 1;
        }
        candidate
    }

    /// Whether `count` units of `unit` seconds have passed at `tick`: the boundary of the count, rounded up to a
    /// tick, is at or before it (a boundary past the tick range never is).
    fn reaches(&self, tick: Tick, count: u64, unit: f64) -> bool {
        self.ticks_up(count as f64 * unit).is_some_and(|boundary| boundary <= tick)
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

/// The ticks of one unit as the fraction `numerator / denominator` in lowest terms, so a count of whole units is an
/// integer division at any time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitRatio {
    /// The ticks of `denominator` units.
    numerator: u128,
    /// The units that make `numerator` ticks.
    denominator: u128,
}

impl UnitRatio {
    /// The largest denominator a ratio is searched up to.
    const LARGEST_DENOMINATOR: u128 = 1 << 32;

    /// The fraction `ticks_per_unit` is (positive, below 2^64), found among the convergents of its continued
    /// fraction: the first within four units in the last place of it, with a denominator up to 2^32; `None` when
    /// none is.
    pub fn of(ticks_per_unit: f64) -> Option<UnitRatio> {
        if !ticks_per_unit.is_finite() || ticks_per_unit <= 0.0 || ticks_per_unit >= u64::MAX as f64 {
            return None;
        }
        let tolerance = ticks_per_unit * 4.0 * f64::EPSILON;
        let (mut previous, mut current) = ((1u128, 0u128), (ticks_per_unit.floor() as u128, 1u128));
        let mut remainder = ticks_per_unit.fract();
        loop {
            let ratio = UnitRatio { numerator: current.0, denominator: current.1 };
            if (ratio.value() - ticks_per_unit).abs() <= tolerance {
                return Some(ratio);
            }
            if remainder == 0.0 {
                return None;
            }
            let inverse = 1.0 / remainder;
            let term = inverse.floor() as u128;
            remainder = inverse.fract();
            let next = (term.checked_mul(current.0)?.checked_add(previous.0)?, term.checked_mul(current.1)?.checked_add(previous.1)?);
            if next.1 > UnitRatio::LARGEST_DENOMINATOR {
                return None;
            }
            (previous, current) = (current, next);
        }
    }

    /// The fraction as a float.
    fn value(self) -> f64 {
        self.numerator as f64 / self.denominator as f64
    }

    /// The whole units in `tick` ticks: `tick · denominator / numerator`, rounded down.
    pub fn whole_units(self, tick: Tick) -> u64 {
        let units = u128::from(tick.0) * self.denominator / self.numerator;
        // Past `u64::MAX` units only for a unit far shorter than a tick: the count saturates.
        u64::try_from(units).unwrap_or(u64::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::{UnitRatio, FirmwareTiming, TickLength, Tick, TimingError, TimingParams};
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
        // A unit that is no whole number of ticks still counts by the quotient, checked against its boundary.
        let odd = TickLength::new(0.3e-9).expect("0.3 ns is a resolution");
        assert_eq!(odd.whole_units(Tick(10_000_000), 1e-3), 3, "3 ms at 0.3 ns per tick");
        assert_eq!(odd.whole_units(Tick(3_333_333), 1e-3), 0, "a tick short of 1 ms");
        assert_eq!(odd.whole_units(Tick(3_333_334), 1e-3), 1, "just past 1 ms");
    }

    #[test]
    fn unit_ratios_are_the_fractions_of_the_ticks_per_unit() {
        let fraction = |numerator: u128, denominator: u128| Some(UnitRatio { numerator, denominator });
        let ticks_per_millisecond = |femtoseconds: f64| TickLength::new(femtoseconds * 1e-15).expect("a resolution").quotient(1e-3);
        assert_eq!(UnitRatio::of(ticks_per_millisecond(1.0)), fraction(1_000_000_000_000, 1));
        assert_eq!(UnitRatio::of(ticks_per_millisecond(3.0)), fraction(1_000_000_000_000, 3));
        assert_eq!(UnitRatio::of(ticks_per_millisecond(7.0)), fraction(1_000_000_000_000, 7));
        assert_eq!(UnitRatio::of(TickLength::new(0.3e-9).expect("a resolution").quotient(1e-3)), fraction(10_000_000, 3));
        assert_eq!(UnitRatio::of(2.5), fraction(5, 2));
        let irrational = UnitRatio::of(std::f64::consts::PI * 1e6).expect("a fraction within four units in the last place");
        assert!((irrational.value() - std::f64::consts::PI * 1e6).abs() <= std::f64::consts::PI * 1e6 * 4.0 * f64::EPSILON, "{irrational:?}");
        assert_eq!(UnitRatio::of(1e-12), None, "a unit of a trillionth of a tick needs a denominator past 2^32");
        assert_eq!(UnitRatio::of(f64::INFINITY), None);
    }

    #[test]
    fn units_shorter_than_a_tick_count_from_the_quotient_checked_at_the_boundary() {
        // 1 zs at 1 ns per tick: 10^12 units per tick, no fraction of a denominator up to 2^32.
        let nanosecond = TickLength::new(1e-9).expect("1 ns is a resolution");
        assert_eq!(nanosecond.whole_units(Tick(5), 1e-21), 5_000_000_000_000);
        assert_eq!(nanosecond.whole_units(Tick(0), 1e-21), 0);
    }

    #[test]
    fn whole_units_count_exactly_when_a_unit_is_no_whole_number_of_ticks() {
        // At 3 fs and 7 fs per tick a millisecond is 10^12/3 and 10^12/7 ticks. The exact count at tick t is
        // floor(t · femtoseconds / 10^12), in integers; it is checked at each boundary's tick (rounded up) and 1, 2 and
        // 5 ticks before it, up to 20 000 ms.
        for femtoseconds in [3u128, 7] {
            let resolution = TickLength::new(femtoseconds as f64 * 1e-15).expect("a few femtoseconds is a resolution");
            let exact = |tick: u128, units_per_second: u128| tick * femtoseconds * units_per_second / 1_000_000_000_000_000;
            for millisecond in 1..=20_000u128 {
                let boundary = (millisecond * 1_000_000_000_000).div_ceil(femtoseconds);
                for before in [0, 1, 2, 5] {
                    let tick = boundary - before;
                    let counted = resolution.whole_units(Tick(tick as u64), 1e-3);
                    assert_eq!(u128::from(counted), exact(tick, 1_000), "{before} ticks before {millisecond} ms at {femtoseconds} fs");
                    let microseconds = resolution.whole_units(Tick(tick as u64), 1e-6);
                    assert_eq!(u128::from(microseconds), exact(tick, 1_000_000), "{before} ticks before {millisecond} ms, in µs, at {femtoseconds} fs");
                }
            }
        }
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
