//! `CountClock`: the instants of a counter in ticks, exact at any count.

use piperine_abi::seconds::Seconds;
use crate::tick::{Tick, TickLength};

/// A clock as the reduced ratio of its counts to the ticks of the session. Each instant is rounded on its own, half up, to
/// the nearest tick, so no error adds up however long the counter runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CountClock {
    /// The ticks of `counts` counts.
    ticks: u128,
    /// The counts that make `ticks` ticks.
    counts: u128,
}

impl CountClock {
    /// The bound of `counts`: with it `2 · tick · counts` fits 128 bits at any tick.
    const MOST_COUNTS: u128 = 1 << 62;

    /// The clock that counts once every `divider` periods of a source of `rate` hertz. A resolution whose ratio to that
    /// clock does not fit is a panic of the firmware naming both: no instant would be exact.
    pub(crate) fn at(rate: u64, divider: u64, resolution: TickLength) -> CountClock {
        match CountClock::exact(rate, divider, resolution) {
            Some(clock) => clock,
            None => panic!("the resolution {} gives no exact instants of a clock of {rate} Hz divided by {divider}", Seconds(resolution.seconds_per_tick())),
        }
    }

    /// The clock whose count lasts `ticks` ticks.
    pub(crate) fn of_ticks(ticks: Tick) -> CountClock {
        assert!(ticks.0 > 0, "a period of no tick never ends");
        CountClock { ticks: u128::from(ticks.0), counts: 1 }
    }

    /// The reduced ratio, when it is one: a count lasts `divider / rate` seconds, and a tick the decimal the resolution is
    /// read as, `digits · 10^power` seconds.
    fn exact(rate: u64, divider: u64, resolution: TickLength) -> Option<CountClock> {
        let text = format!("{:e}", resolution.seconds_per_tick());
        let (mantissa, power) = text.split_once('e')?;
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let digits: u128 = format!("{whole}{fraction}").parse().ok()?;
        let power = power.parse::<i32>().ok()? - i32::try_from(fraction.len()).ok()?;
        let scale = 10u128.checked_pow(power.unsigned_abs())?;
        let (mut ticks, mut counts) = (u128::from(divider), u128::from(rate).checked_mul(digits)?);
        if power < 0 {
            ticks = ticks.checked_mul(scale)?;
        } else {
            counts = counts.checked_mul(scale)?;
        }
        if ticks == 0 || counts == 0 {
            return None;
        }
        let common = CountClock::greatest_common_divisor(ticks, counts);
        let clock = CountClock { ticks: ticks / common, counts: counts / common };
        (clock.counts <= CountClock::MOST_COUNTS && clock.ticks <= u128::MAX / 4).then_some(clock)
    }

    /// The greatest common divisor (Euclid).
    fn greatest_common_divisor(mut left: u128, mut right: u128) -> u128 {
        while right != 0 {
            (left, right) = (right, left % right);
        }
        left
    }

    /// The ticks from count 0 to `count`, to the nearest; `None` past the range of ticks.
    pub(crate) fn instant(&self, count: u128) -> Option<Tick> {
        let doubled = count.checked_mul(self.ticks)?.checked_mul(2)?.checked_add(self.counts)?;
        u64::try_from(doubled / (2 * self.counts)).ok().map(Tick)
    }

    /// The last count whose instant is `span` ticks from count 0 or earlier: the inverse of `instant`.
    pub(crate) fn count_at(&self, span: Tick) -> u128 {
        // round(c · t / n) <= s, half up, is c · t / n < s + 1/2, so c < (2 s + 1) · n / (2 t).
        ((2 * u128::from(span.0) + 1) * self.counts - 1) / (2 * self.ticks)
    }

    /// The least count that lasts at least `ticks` ticks.
    pub(crate) fn counts_over(&self, ticks: u64) -> u128 {
        (u128::from(ticks) * self.counts).div_ceil(self.ticks)
    }
}

#[cfg(test)]
mod tests {
    use super::CountClock;
    use crate::tick::{Tick, TickLength};

    #[test]
    fn an_instant_is_rounded_on_its_own_and_its_inverse_agrees() {
        let nanosecond = TickLength::new(1e-9).expect("1 ns is a resolution");
        // 3 MHz is 333.33 ticks a count: 333, 667, 1000; ten million counts are 3 333 333 333.33 ticks, with no drift.
        let clock = CountClock::at(3_000_000, 1, nanosecond);
        assert_eq!([1, 2, 3, 10_000_000].map(|count| clock.instant(count)), [333, 667, 1_000, 3_333_333_333].map(|at| Some(Tick(at))));
        // The count changes at the very tick of its instant: 332 is still count 0, 333 is count 1, 666 too, 667 is count 2.
        assert_eq!([0, 332, 333, 666, 667].map(|at| clock.count_at(Tick(at))), [0, 0, 1, 1, 2]);
        // 80 MHz is 12.5 ticks a count: a half goes up.
        let clock = CountClock::at(80_000_000, 1, nanosecond);
        assert_eq!([1, 2, 3].map(|count| clock.instant(count)), [13, 25, 38].map(|at| Some(Tick(at))));
        assert_eq!([12, 13, 24, 25].map(|at| clock.count_at(Tick(at))), [0, 1, 1, 2]);
        // At 1127 fs, 1 MHz divided by 2 is 2 µs a count: 2e9 / 1127 = 1 774 622.89 ticks.
        let odd = CountClock::at(1_000_000, 2, TickLength::new(1.127e-12).expect("1127 fs is a resolution"));
        assert_eq!(odd.instant(1), Some(Tick(1_774_623)));
    }

    #[test]
    fn a_count_past_the_range_of_ticks_has_no_instant() {
        let clock = CountClock::of_ticks(Tick(1 << 40));
        assert_eq!(clock.instant((1 << 24) - 1), Some(Tick(((1 << 24) - 1) << 40)));
        assert_eq!(clock.instant(1 << 24), None, "2^64 is over the last tick");
        assert_eq!(clock.count_at(Tick(u64::MAX)), (1 << 24) - 1);
    }
}
