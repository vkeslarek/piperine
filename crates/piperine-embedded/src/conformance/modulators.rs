//! The checks of the PWM: its frequency, duty and dead time, measured by two inputs of the jig that are polled for some
//! periods. The PWM is slow, 1 kHz with 50 µs of dead time, so that a poll of a few microseconds measures it.

use embedded_hal::digital::InputPin;
use embedded_hal::pwm::SetDutyCycle;

use crate::chip::{ProvidesGpio, ProvidesPowerPwm};
use crate::configuration::{Hertz, Pull};
use crate::conformance::report::Report;
use crate::conformance::{Jig, PwmJumpers};
use crate::power_pwm::{DeadTime, PowerPwm, PowerPwmConfig};

/// The frequency checked.
const FREQUENCY: Hertz = Hertz::kilo(1);

/// The duty of the high side, in percent.
const DUTY_PERCENT: u8 = 30;

/// The dead time, in nanoseconds.
const DEAD_NS: u32 = 50_000;

/// How long the two sides are polled, in microseconds: ten periods.
const WINDOW_US: u64 = 10_000;

/// The period of `FREQUENCY` with the tolerance of the check, 20 µs, in microseconds.
const PERIOD_US: core::ops::RangeInclusive<u64> = 980..=1_020;

/// The time the high side is active: the duty, 300 µs, or that less the dead time, 250 µs, with 20 µs of tolerance.
const HIGH_US: core::ops::RangeInclusive<u64> = 230..=320;

/// The time neither side is active at an edge: 50 µs with 20 µs of tolerance.
const GAP_US: core::ops::RangeInclusive<u64> = 30..=70;

/// What the polls saw.
#[derive(Default)]
struct LegObservation {
    /// The levels of the two sides at the last poll, `(high side, low side)`.
    last: Option<(bool, bool)>,
    /// The first rising edge of the high side.
    first_rise: Option<u64>,
    /// Its last one.
    last_rise: u64,
    /// The periods between them.
    periods: u64,
    /// The time the high side was active in the whole periods.
    active: u64,
    /// That of the period under way.
    pending: u64,
    /// The last falling edge of either side, if no side has risen since.
    fall: Option<u64>,
    /// The shortest and the longest gap between a side falling and the other rising.
    gaps: Option<(u64, u64)>,
    /// Whether both were ever active.
    overlap: bool,
}

impl LegObservation {
    /// Takes the levels read at `now`.
    fn poll(&mut self, now: u64, high: bool, low: bool) {
        self.overlap |= high && low;
        let Some((was_high, was_low)) = self.last.replace((high, low)) else { return };
        if (was_high && !high) || (was_low && !low) {
            self.fall = Some(now);
        }
        if was_high && !high {
            if self.first_rise.is_some() {
                self.pending += now - self.last_rise;
            }
        }
        if (!was_high && high) || (!was_low && low) {
            if let Some(fall) = self.fall.take() {
                let gap = now - fall;
                self.gaps = Some(self.gaps.map_or((gap, gap), |(least, most)| (least.min(gap), most.max(gap))));
            }
        }
        if !was_high && high {
            if self.first_rise.is_some() {
                self.periods += 1;
                self.active += core::mem::take(&mut self.pending);
            } else {
                self.first_rise = Some(now);
            }
            self.last_rise = now;
        }
    }

    /// The mean period and the mean active time of the high side, when a whole period was seen.
    fn means(&self) -> Option<(u64, u64)> {
        let first = self.first_rise?;
        (self.periods > 0).then(|| ((self.last_rise - first) / self.periods, self.active / self.periods))
    }
}

/// The checks of the PWM.
pub struct ModulatorChecks;

impl ModulatorChecks {
    /// The three of them.
    const NAMES: [&'static str; 3] = ["power_pwm.frequency", "power_pwm.duty", "power_pwm.dead_time"];

    /// Runs them on one PWM.
    pub fn run<C: ProvidesPowerPwm + ProvidesGpio, W: embedded_io::Write>(chip: &mut C, jig: &Jig, report: &mut Report<W>) {
        let Some(jumpers) = jig.pwm else { return report.without(&ModulatorChecks::NAMES, "pwm") };
        match ModulatorChecks::measured(chip, jumpers) {
            Ok(waveform) => ModulatorChecks::judge(&waveform, report),
            Err(error) => {
                for name in ModulatorChecks::NAMES {
                    report.fail(name, format_args!("{error}"));
                }
            }
        }
    }

    /// Starts the PWM of `jumpers` and polls its two sides.
    fn measured<C: ProvidesPowerPwm + ProvidesGpio>(chip: &mut C, jumpers: PwmJumpers) -> Result<LegObservation, crate::configuration_error::ConfigError> {
        let config = PowerPwmConfig::default().with_frequency(FREQUENCY).with_dead_time(DeadTime::symmetric_ns(DEAD_NS));
        let mut pwm = chip.power_pwm(jumpers.timer, jumpers.legs, &config)?;
        let mut high = chip.input(jumpers.sense_high, Pull::None)?;
        let mut low = chip.input(jumpers.sense_low, Pull::None)?;
        // A duty the driver refuses shows as a waveform that fails the checks.
        pwm.leg(0).set_duty_cycle_percent(DUTY_PERCENT).ok();
        pwm.enable_outputs();
        let mut waveform = LegObservation::default();
        let start = chip.uptime_us();
        loop {
            let now = chip.uptime_us();
            if now - start >= WINDOW_US {
                break;
            }
            // A read that fails counts as inactive, and the checks fail on what is left.
            waveform.poll(now, high.is_high().unwrap_or(false), low.is_high().unwrap_or(false));
        }
        pwm.disable_outputs();
        Ok(waveform)
    }

    /// Holds what was seen to the three checks.
    fn judge<W: embedded_io::Write>(waveform: &LegObservation, report: &mut Report<W>) {
        let [frequency, duty, dead_time] = ModulatorChecks::NAMES;
        match waveform.means() {
            Some((period, active)) => {
                report.judge(frequency, "pwm", PERIOD_US.contains(&period), format_args!("a period of {period} us, not 1000"));
                report.judge(duty, "pwm", HIGH_US.contains(&active), format_args!("the high side active {active} us of {period}"));
            }
            None => {
                report.fail(frequency, format_args!("no whole period on the high side in {WINDOW_US} us (jumper `pwm`)"));
                report.fail(duty, format_args!("no whole period on the high side in {WINDOW_US} us (jumper `pwm`)"));
            }
        }
        let apart = waveform.gaps.is_some_and(|(least, most)| GAP_US.contains(&least) && GAP_US.contains(&most));
        report.judge(
            dead_time,
            "pwm",
            apart && !waveform.overlap,
            format_args!("gaps (least, most) {:?} us, both active: {}", waveform.gaps, waveform.overlap),
        );
    }
}
