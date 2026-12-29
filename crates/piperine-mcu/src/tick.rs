//! Firmware time: integer ticks of the session's resolution, and the firmware's timing params turned
//! into ticks once, at the transient's start.
//!
//! Every commit of the device lands on a tick (ABI §8.6), so the firmware counts in the same unit and its time
//! is exact. A cost or a delay is rounded **up**: a call never takes less than it was given.

use piperine_abi::seconds::Seconds;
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
    /// A resolution whose ticks per unit (s, ms, µs or ns), reduced, is no fraction of two 64-bit integers: no
    /// conversion of that unit could be exact, so the run is refused rather than approximated.
    Inexact {
        /// The unit's name.
        unit: &'static str,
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
            TimingError::NotPositive { param, value } => write!(formatter, "`{param}` must be finite and positive, got {value}", value = Seconds(*value)),
            TimingError::UnderOneTick { param, value, resolution } => {
                let [value, resolution] = Seconds::apart(*value, *resolution);
                write!(formatter, "`{param}` = {value} is under one tick of the resolution {resolution}")
            }
            TimingError::Inexact { unit, resolution } => write!(
                formatter,
                "the resolution {} gives no exact count of ticks per {unit}: the reduced ratio does not fit two 64-bit integers",
                Seconds(*resolution)
            ),
            TimingError::OutOfRange { param, value, resolution } => {
                write!(formatter, "`{param}` = {value} is more than {} ticks of the resolution {resolution}", u64::MAX, value = Seconds(*value), resolution = Seconds(*resolution))
            }
        }
    }
}

/// A unit of firmware time the HAL counts or waits in (`millis`, `micros`, `delay_*`): an exact decimal fraction of
/// a second. Only these units get a ratio, so a resolution is refused only for a unit the firmware can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeUnit {
    /// 10^-3 s.
    Millisecond,
    /// 10^-6 s.
    Microsecond,
    /// 10^-9 s.
    Nanosecond,
}

impl TimeUnit {
    /// Every unit, in the order of `TickLength`'s ratios.
    const ALL: [TimeUnit; 3] = [TimeUnit::Millisecond, TimeUnit::Microsecond, TimeUnit::Nanosecond];

    /// The unit's place in `ALL`.
    fn index(self) -> usize {
        self as usize
    }

    /// The unit in seconds, as an exact decimal.
    fn seconds(self) -> DecimalSeconds {
        DecimalSeconds { digits: 1, exponent: 3 * (self.index() as u32 + 1) }
    }

    /// The unit's name, for a message.
    fn name(self) -> &'static str {
        match self {
            TimeUnit::Millisecond => "ms",
            TimeUnit::Microsecond => "µs",
            TimeUnit::Nanosecond => "ns",
        }
    }
}

/// A number of seconds as the exact decimal `digits · 10^-exponent`: the decimal an `f64` is read as, its shortest
/// round-trip form (`1e-15`, `1.127e-12`), so every conversion of firmware time is exact integer arithmetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecimalSeconds {
    /// The decimal's digits.
    digits: u128,
    /// The power of ten the digits are divided by.
    exponent: u32,
}

impl DecimalSeconds {
    /// The decimal `value` (finite, not negative) stands for: the digits and exponent of its shortest round-trip
    /// form; `None` when they do not fit 128 bits (a value past about 10^38 s).
    pub fn of(value: f64) -> Option<DecimalSeconds> {
        let text = format!("{value:e}");
        let (mantissa, power) = text.split_once('e')?;
        let power: i32 = power.parse().ok()?;
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let digits: u128 = format!("{whole}{fraction}").parse().ok()?;
        let exponent = fraction.len() as i32 - power;
        if exponent >= 0 {
            return Some(DecimalSeconds { digits, exponent: exponent as u32 });
        }
        let digits = digits.checked_mul(10u128.checked_pow(exponent.unsigned_abs())?)?;
        Some(DecimalSeconds { digits, exponent: 0 })
    }

    /// This span over `per`, as the reduced fraction `(numerator, denominator)`; `None` when a term does not fit
    /// 128 bits.
    fn over(self, per: DecimalSeconds) -> Option<(u128, u128)> {
        // (a · 10^-m) / (b · 10^-k) = a · 10^(k-m) / b.
        let (numerator, denominator) = if per.exponent >= self.exponent {
            (self.digits.checked_mul(10u128.checked_pow(per.exponent - self.exponent)?)?, per.digits)
        } else {
            (self.digits, per.digits.checked_mul(10u128.checked_pow(self.exponent - per.exponent)?)?)
        };
        let common = DecimalSeconds::greatest_common_divisor(numerator, denominator);
        Some((numerator / common, denominator / common))
    }

    /// The greatest common divisor of `left` and `right` (Euclid); `right` when `left` is zero.
    fn greatest_common_divisor(mut left: u128, mut right: u128) -> u128 {
        while right != 0 {
            (left, right) = (right, left % right);
        }
        left
    }
}

/// The ticks of one unit as the reduced fraction `ticks / units`: `ticks` ticks make `units` units. Both fit 64
/// bits, so a count and a span are one `u64 × u64 → u128` multiplication and a division.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickRatio {
    /// The ticks of `units` units.
    ticks: u64,
    /// The units that make `ticks` ticks.
    units: u64,
}

impl TickRatio {
    /// The ratio of `unit` at `resolution`; `None` when the reduced fraction does not fit two `u64`.
    fn of(unit: TimeUnit, resolution: DecimalSeconds) -> Option<TickRatio> {
        let (ticks, units) = unit.seconds().over(resolution)?;
        Some(TickRatio { ticks: u64::try_from(ticks).ok()?, units: u64::try_from(units).ok()? })
    }

    /// The whole units in `tick` ticks, rounded down; `None` past `u64::MAX` units.
    fn units_in(self, tick: Tick) -> Option<u64> {
        u64::try_from(u128::from(tick.0) * u128::from(self.units) / u128::from(self.ticks)).ok()
    }

    /// The ticks of `count` units, rounded up; `None` past `u64::MAX` ticks.
    fn ticks_of(self, count: u64) -> Option<Tick> {
        let ticks = (u128::from(count) * u128::from(self.ticks)).div_ceil(u128::from(self.units));
        u64::try_from(ticks).ok().map(Tick)
    }
}

/// The session's tick length (`RESOLUTION`, ABI §8.6), read once as an exact decimal, with the reduced ratio of
/// ticks per unit for each `TimeUnit`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TickLength {
    /// Seconds per tick: finite and positive (for a time in seconds, never for a count).
    seconds_per_tick: f64,
    /// Seconds per tick as the decimal the `f64` is read as.
    decimal: DecimalSeconds,
    /// The ratio of each unit, in the order of `TimeUnit::ALL`.
    ratios: [TickRatio; 3],
}

impl TickLength {
    /// The resolution of `seconds_per_tick`: `TimingError::NotPositive` when it is not finite or not positive,
    /// `TimingError::Inexact` naming the first unit whose ratio of ticks does not fit two `u64`.
    pub fn new(seconds_per_tick: f64) -> Result<TickLength, TimingError> {
        TimingError::positive("resolution", seconds_per_tick)?;
        let inexact = |unit: TimeUnit| TimingError::Inexact { unit: unit.name(), resolution: seconds_per_tick };
        let decimal = DecimalSeconds::of(seconds_per_tick).ok_or_else(|| inexact(TimeUnit::Millisecond))?;
        let mut ratios = [TickRatio { ticks: 1, units: 1 }; 3];
        for unit in TimeUnit::ALL {
            ratios[unit.index()] = TickRatio::of(unit, decimal).ok_or_else(|| inexact(unit))?;
        }
        Ok(TickLength { seconds_per_tick, decimal, ratios })
    }

    /// Seconds per tick.
    pub fn seconds_per_tick(&self) -> f64 {
        self.seconds_per_tick
    }

    /// The powers of ten an `f64` holds exactly, `10^0` to `10^22`.
    const EXACT_POWERS_OF_TEN: [f64; 23] = [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22];

    /// The largest integer every smaller one of which an `f64` holds exactly, `2^53`.
    const EXACT_INTEGERS: u128 = 1 << 53;

    /// The instant `tick` in seconds: the `f64` nearest the exact `tick · resolution` (a product of two `f64`s would
    /// round twice, and print `1 µs` at a femtosecond as `1.0000000000000002e-6`). The exact value is the integer
    /// `tick · digits` over `10^exponent`; the digits of the resolution are at most 17 and a tick is under 2^64, so the
    /// integer fits a `u128`. When the integer and the power are both exact `f64`s (the instants of a run at the usual
    /// resolutions), one division rounds once and allocates nothing; any other value is read from its decimal text.
    pub fn seconds_of(&self, tick: Tick) -> f64 {
        let scaled = u128::from(tick.0) * self.decimal.digits;
        match TickLength::EXACT_POWERS_OF_TEN.get(self.decimal.exponent as usize) {
            Some(power) if scaled <= TickLength::EXACT_INTEGERS => scaled as f64 / power,
            _ => {
                let exact = format!("{scaled}e-{}", self.decimal.exponent);
                exact.parse().unwrap_or_else(|_| panic!("`{exact}` is a decimal f64 reads"))
            }
        }
    }

    /// The whole `unit`s in the instant `tick`, rounded down: `tick · units / ticks` of the unit's ratio, exact at
    /// any time. A count past `u64::MAX` (a unit far shorter than a tick, at the end of the tick range) is a panic of
    /// the firmware naming it.
    pub fn whole_units(&self, tick: Tick, unit: TimeUnit) -> u64 {
        match self.ratios[unit.index()].units_in(tick) {
            Some(count) => count,
            None => panic!("tick {} is more than {} {}", tick.0, u64::MAX, unit.name()),
        }
    }

    /// The ticks of `count` `unit`s, rounded up; `None` past `u64::MAX` ticks.
    pub fn units_up(&self, count: u64, unit: TimeUnit) -> Option<Tick> {
        self.ratios[unit.index()].ticks_of(count)
    }

    /// The ticks of `seconds` (finite and positive), as `(span rounded up, whether it is under one tick)`; `None`
    /// past `u64::MAX` ticks or when the exact quotient does not fit 128 bits.
    fn ticks_up(&self, seconds: f64) -> Option<(Tick, bool)> {
        let (numerator, denominator) = DecimalSeconds::of(seconds)?.over(self.decimal)?;
        let ticks = u64::try_from(numerator.div_ceil(denominator)).ok()?;
        Some((Tick(ticks), numerator < denominator))
    }

    /// A cost param in ticks, rounded up: `TimingError::NotPositive` when it is not finite or not positive,
    /// `TimingError::UnderOneTick` when it is shorter than one tick.
    pub fn cost(&self, param: &'static str, seconds: f64) -> Result<Tick, TimingError> {
        TimingError::positive(param, seconds)?;
        let (ticks, under_one) = self.ticks_up(seconds).ok_or(TimingError::OutOfRange { param, value: seconds, resolution: self.seconds_per_tick })?;
        if under_one {
            return Err(TimingError::UnderOneTick { param, value: seconds, resolution: self.seconds_per_tick });
        }
        Ok(ticks)
    }

    /// A span param in ticks, rounded up: `TimingError::NotPositive` when it is not finite or not positive.
    pub fn span(&self, param: &'static str, seconds: f64) -> Result<Tick, TimingError> {
        TimingError::positive(param, seconds)?;
        self.ticks_up(seconds).map(|(ticks, _)| ticks).ok_or(TimingError::OutOfRange { param, value: seconds, resolution: self.seconds_per_tick })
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
    use super::{DecimalSeconds, FirmwareTiming, TickLength, Tick, TimeUnit, TimingError, TimingParams};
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
    fn seconds_of_a_tick_is_the_nearest_f64_of_the_exact_instant() {
        // each value is the f64 nearest the exact decimal product (Python `Decimal`), through the division with no
        // allocation where both operands are exact, and through the decimal text past 2^53 or for a resolution of 17 digits
        let cases: [(f64, u64, f64); 10] = [
            // the product 1e9 · 1e-15 rounds twice to 1.0000000000000002e-6; the exact instant is 1 µs
            (1e-15, 1_000_000_000, 1e-6),
            (1e-15, 2_003_000_000_000, 2.003e-3),
            (1e-15, u64::MAX, 18446.744073709553),
            (3e-15, 333_333_333, 9.99999999e-7),
            (3e-15, u64::MAX, 55340.23222112865),
            (2.5e-12, 7, 1.75e-11),
            (0.1 + 0.2, 3, 0.9000000000000001),
            (1.127e-12, 123_456_789, 1.39135801203e-4),
            (10.0, 12_345, 123450.0),
            (1e-9, 0, 0.0),
        ];
        for (resolution, tick, seconds) in cases {
            let length = TickLength::new(resolution).expect("an exact resolution");
            assert_eq!(length.seconds_of(Tick(tick)), seconds, "tick {tick} at {resolution:e} s");
        }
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
        assert_eq!(resolution.span("lookahead", 7e-9), Ok(Tick(7)));
        assert_eq!(resolution.span("lookahead", 7.2e-9), Ok(Tick(8)));
        assert_eq!(resolution.units_up(0, TimeUnit::Millisecond), Some(Tick::ZERO));
    }

    #[test]
    fn a_cost_under_one_tick_names_the_param_and_the_resolution() {
        let resolution = TickLengths::nanosecond();
        let error = resolution.cost("call_cost", 0.5e-9).expect_err("half a tick is under one");
        assert_eq!(error, TimingError::UnderOneTick { param: "call_cost", value: 0.5e-9, resolution: 1e-9 });
        assert_eq!(error.to_string(), "`call_cost` = 500 ps is under one tick of the resolution 1 ns");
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
        assert_eq!(femtosecond.units_up(18_446_745, TimeUnit::Millisecond), None, "18 446 745 ms is past u64::MAX fs");
        assert_eq!(femtosecond.units_up(18_446_744, TimeUnit::Millisecond), Some(Tick(18_446_744_000_000_000_000)));
    }

    /// The exact references of the conversion tests: a resolution of a whole number of femtoseconds, and the
    /// counts and boundaries of a unit at it, in integers.
    struct Femtoseconds(u128);

    impl Femtoseconds {
        /// The resolutions the verifier found wrong under the float conversions, and the plain ones.
        const SWEPT: [u128; 21] = [1, 2, 3, 7, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 97, 1_127, 12_347, 99_991, 123_457, 1_000_003, 250_000];

        /// The tick length of this many femtoseconds, read from its decimal text as a design writes it (`3e-15`; the
        /// product `3.0 * 1e-15` is the float 3.0000000000000002e-15, another decimal).
        fn resolution(&self) -> TickLength {
            let seconds: f64 = format!("{}e-15", self.0).parse().expect("a decimal parses");
            TickLength::new(seconds).expect("a whole number of femtoseconds is a resolution")
        }

        /// Femtoseconds per `unit`.
        fn per(unit: TimeUnit) -> u128 {
            match unit {
                TimeUnit::Millisecond => 1_000_000_000_000,
                TimeUnit::Microsecond => 1_000_000_000,
                TimeUnit::Nanosecond => 1_000_000,
            }
        }

        /// The exact whole `unit`s at `tick`.
        fn count(&self, tick: u128, unit: TimeUnit) -> u128 {
            tick * self.0 / Femtoseconds::per(unit)
        }

        /// The first tick at or after `count` `unit`s.
        fn boundary(&self, count: u128, unit: TimeUnit) -> u128 {
            (count * Femtoseconds::per(unit)).div_ceil(self.0)
        }
    }

    #[test]
    fn decimals_are_the_shortest_round_trip_forms() {
        assert_eq!(DecimalSeconds::of(1e-15), Some(DecimalSeconds { digits: 1, exponent: 15 }));
        assert_eq!(DecimalSeconds::of(1.127e-12), Some(DecimalSeconds { digits: 1_127, exponent: 15 }));
        assert_eq!(DecimalSeconds::of(0.3e-9), Some(DecimalSeconds { digits: 3, exponent: 10 }));
        assert_eq!(DecimalSeconds::of(250.0), Some(DecimalSeconds { digits: 250, exponent: 0 }));
        assert_eq!(DecimalSeconds::of(2.000001e-9), Some(DecimalSeconds { digits: 2_000_001, exponent: 15 }));
    }

    #[test]
    fn whole_units_are_exact_at_each_resolution_in_ms_us_and_ns() {
        // At each resolution and unit, up to 20 000 units (or the end of the tick range): the count at the boundary's
        // tick, 1 tick past it and 1, 2 and 5 ticks before it is the exact integer count, and the span of n units
        // rounded up is the boundary, so `delay` then `millis()` reads n back.
        for femtoseconds in Femtoseconds::SWEPT.map(Femtoseconds) {
            let resolution = femtoseconds.resolution();
            for unit in TimeUnit::ALL {
                for count in 1..=20_000u128 {
                    let boundary = femtoseconds.boundary(count, unit);
                    if boundary + 1 > u128::from(u64::MAX) {
                        break;
                    }
                    assert_eq!(resolution.units_up(count as u64, unit), Some(Tick(boundary as u64)), "{count} {unit:?} at {} fs", femtoseconds.0);
                    for tick in [boundary + 1, boundary, boundary - 1, boundary.saturating_sub(2), boundary.saturating_sub(5)] {
                        let counted = u128::from(resolution.whole_units(Tick(tick as u64), unit));
                        assert_eq!(counted, femtoseconds.count(tick, unit), "tick {tick} in {unit:?} at {} fs", femtoseconds.0);
                    }
                    assert_eq!(u128::from(resolution.whole_units(Tick(boundary as u64), unit)), count, "the round trip of {count} {unit:?} at {} fs", femtoseconds.0);
                }
            }
        }
    }

    #[test]
    fn long_delays_land_on_their_exact_tick() {
        // The verifier's N2: the float quotient put 4507 ms at 1 fs one tick early and 4 266 115 060 ms at 1 ns one
        // tick late.
        let femtosecond = TickLength::new(1e-15).expect("1 fs is a resolution");
        assert_eq!(femtosecond.units_up(4_507, TimeUnit::Millisecond), Some(Tick(4_507_000_000_000_000)));
        assert_eq!(femtosecond.whole_units(Tick(4_507_000_000_000_000), TimeUnit::Millisecond), 4_507);
        let nanosecond = TickLength::new(1e-9).expect("1 ns is a resolution");
        assert_eq!(nanosecond.units_up(4_266_115_060, TimeUnit::Millisecond), Some(Tick(4_266_115_060_000_000)));
        assert_eq!(nanosecond.whole_units(Tick(4_266_115_060_000_000), TimeUnit::Millisecond), 4_266_115_060);
        // At 1127 fs, 1127 ms is the tick 10^12 exactly.
        let odd = TickLength::new(1.127e-12).expect("1.127 ps is a resolution");
        assert_eq!(odd.units_up(1_127, TimeUnit::Millisecond), Some(Tick(1_000_000_000_000)));
        assert_eq!(odd.whole_units(Tick(1_000_000_000_000), TimeUnit::Millisecond), 1_127);
        assert_eq!(odd.whole_units(Tick(999_999_999_999), TimeUnit::Millisecond), 1_126);
    }

    #[test]
    fn a_resolution_with_no_exact_ratio_is_refused_naming_the_unit() {
        // 10 ys: 10^20 ticks per millisecond do not fit 64 bits.
        let error = TickLength::new(1e-23).expect_err("10^20 ticks per millisecond");
        assert_eq!(error, TimingError::Inexact { unit: "ms", resolution: 1e-23 });
        assert_eq!(error.to_string(), "the resolution 1e-23 s gives no exact count of ticks per ms: the reduced ratio does not fit two 64-bit integers");
        // Seconds feed no conversion: 1.0000001e-13 s per tick runs, though 10^20/10000001 ticks per second would not
        // fit; its ms, µs and ns ratios do.
        let fine = TickLength::new(1.0000001e-13).expect("every unit the firmware uses has an exact ratio");
        assert_eq!(fine.units_up(1, TimeUnit::Millisecond), Some(Tick(9_999_999_001)));
        assert_eq!(fine.whole_units(Tick(9_999_999_001), TimeUnit::Millisecond), 1);
        // 0.1 + 0.2 seconds per tick reads as 3.0000000000000004e-1: a long decimal whose ratios still fit.
        assert!(TickLength::new(0.1 + 0.2).is_ok());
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
