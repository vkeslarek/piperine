//! The edges of the PWM and of the power PWM, the break, and the timers.
//!
//! The bench runs at 1 ns a tick; its chip counts its timers at 100 MHz, 10 ticks a count, and a call costs 10 ticks. A
//! firmware makes its first call at tick 0, so the timer it makes there starts its periods at 0. A level is given with the
//! tick it starts at: 0 low, 1 high.

use piperine_embedded::chip::{ProvidesPowerPwm, ProvidesPwm};
use piperine_embedded::configuration::{Hertz, PwmConfig};
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::{ChipDescription, ClockRates, PeripheralKind, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::power_pwm::{Alignment, DeadTime, LegPins, PowerPwm, PowerPwmConfig};
use piperine_mcu::drivers::pwm::DutyOutOfRange;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::peripheral::PadMask;
use piperine_mcu::shape::McuShape;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::tick::Tick;

use crate::bench::{Bench, CHIP};

/// The instants of a firmware of these tests.
struct Moment;

impl Moment {
    /// Waits until the firmware time is `at`.
    fn reach(chip: &Simulated, at: u64) {
        assert!(chip.clock().now() <= Tick(at), "the firmware is past tick {at}");
        chip.clock().block_until(Some(Tick(at)), PadMask::NONE, &mut |now| now >= Tick(at));
    }

    /// Does nothing until the end of the run.
    fn idle(mut chip: Simulated) -> ! {
        loop {
            chip.delay_ms(1);
        }
    }
}

/// The pads of a run.
struct PadTrace(Bench);

impl PadTrace {
    /// The run of the firmware `F` to tick `end`.
    fn of<F: SimulatedFirmware>(end: u64) -> PadTrace {
        PadTrace::on(Bench::of::<F>(), end)
    }

    /// The run of `bench` to tick `end`.
    fn on(mut bench: Bench, end: u64) -> PadTrace {
        bench.start(true).expect("the transient starts");
        bench.run_until(end).expect("the firmware runs");
        PadTrace(bench)
    }

    /// The levels driven on pad `pin`: the last of each tick, at the ticks it is another than before.
    fn levels(&self, pin: u64) -> Vec<(u64, u8)> {
        let mut levels: Vec<(u64, u8)> = Vec::new();
        for (tick, level) in self.0.drive("top.mcu", pin) {
            if levels.last().is_some_and(|(last, _)| *last == tick) {
                levels.pop();
            }
            if levels.last().is_none_or(|(_, last)| *last != level) {
                levels.push((tick, level));
            }
        }
        levels
    }
}

/// A full duty written at 1500 and a duty of 0 at 4500, at 1 MHz on pad 0.
struct ZeroAndFull;

impl SimulatedFirmware for ZeroAndFull {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let config = PwmConfig::default().with_frequency(Hertz::mega(1));
        let mut pwm = chip.pwm(CHIP.timer(0), PinId(0), &config).expect("pad 0 is a PWM");
        Moment::reach(&chip, 1_500);
        pwm.set_duty_cycle_fully_on().expect("the full duty is one");
        Moment::reach(&chip, 4_500);
        pwm.set_duty_cycle_fully_off().expect("a duty of 0 is one");
        Moment::idle(chip)
    }
}

#[test]
fn a_duty_of_zero_or_full_schedules_no_edge() {
    // 1 MHz is a period of 1000. Low at 0; the full duty of 1500 is in force at 2000, high from there; the duty 0 of 4500 at
    // 5000, low from there. In 20 periods the pad is driven those three times.
    let trace = PadTrace::of::<ZeroAndFull>(20_000);
    assert_eq!(trace.levels(0), [(0, 0), (2_000, 1), (5_000, 0)]);
    let dues: Vec<u64> = trace.0.commits_through("top.mcu", McuShape::get().pins.sites.drive.position()).into_iter().map(|(_, due)| due).collect();
    assert_eq!(dues, [0, 2_000, 5_000], "no edge is scheduled while the level holds");
}

/// The duties of the phase test at 1 MHz on pad 0, each at its instant: 25 % at 10, 50 % one tick before a boundary, 75 %
/// on one and 10 % one tick after one.
struct DutySteps;

impl SimulatedFirmware for DutySteps {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let config = PwmConfig::default().with_frequency(Hertz::mega(1));
        let mut pwm = chip.pwm(CHIP.timer(0), PinId(0), &config).expect("pad 0 is a PWM");
        assert_eq!(pwm.max_duty_cycle(), 100, "100 MHz over 1 MHz");
        for (at, duty) in [(10, 25), (1_999, 50), (3_000, 75), (5_001, 10)] {
            Moment::reach(&chip, at);
            pwm.set_duty_cycle(duty).expect("the duty is in range");
        }
        Moment::idle(chip)
    }
}

/// A quarter duty at `HERTZ` on pad 0, written at 10.
struct QuarterDuty<const HERTZ: u32>;

impl<const HERTZ: u32> SimulatedFirmware for QuarterDuty<HERTZ> {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let config = PwmConfig::default().with_frequency(Hertz(HERTZ));
        let mut pwm = chip.pwm(CHIP.timer(0), PinId(0), &config).expect("pad 0 is a PWM");
        pwm.set_duty_cycle_fraction(1, 4).expect("a quarter is a duty");
        Moment::idle(chip)
    }
}

/// The bench's chip with its timers at 90 MHz: 100/9 ticks a count.
const NINETY_MEGAHERTZ: ChipDescription = ChipDescription { clocks: ClockRates { timer: Hertz::mega(90), ..CHIP.clocks }, ..CHIP };

/// A quarter duty at 7.5 MHz, whose period is no whole number of ticks.
struct ThirdOfATick;

impl SimulatedFirmware for ThirdOfATick {
    const DESCRIPTION: &'static ChipDescription = &NINETY_MEGAHERTZ;

    fn run(mut chip: Simulated) -> ! {
        let config = PwmConfig::default().with_frequency(Hertz(7_500_000));
        let mut pwm = chip.pwm(NINETY_MEGAHERTZ.timer(0), PinId(0), &config).expect("pad 0 is a PWM");
        pwm.set_duty_cycle(3).expect("3 of 12 counts are a duty");
        Moment::idle(chip)
    }
}

#[test]
fn a_duty_lands_at_the_boundary_and_the_phase_stays() {
    // 1 MHz: the boundaries at 1000 k. 25 % written at 10 is in force at 1000; 50 % of 1999 at 2000; 75 % of 3000, a boundary,
    // at the next, 4000; 10 % of 5001 at 6000. Every rise stays at 1000 k; the falls are at 250, 500, 500, 750, 750, 100.
    let expected = [
        (0, 0),
        (1_000, 1),
        (1_250, 0),
        (2_000, 1),
        (2_500, 0),
        (3_000, 1),
        (3_500, 0),
        (4_000, 1),
        (4_750, 0),
        (5_000, 1),
        (5_750, 0),
        (6_000, 1),
        (6_100, 0),
        (7_000, 1),
        (7_100, 0),
    ];
    assert_eq!(PadTrace::of::<DutySteps>(7_500).levels(0), expected);
    // 200 kHz is a period of 5000, a quarter of it 1250.
    let expected = [(0, 0), (5_000, 1), (6_250, 0), (10_000, 1), (11_250, 0)];
    assert_eq!(PadTrace::of::<QuarterDuty<200_000>>(12_000).levels(0), expected);
    // 1 kHz is a period of 1 000 000, a quarter of it 250 000.
    let expected = [(0, 0), (1_000_000, 1), (1_250_000, 0), (2_000_000, 1), (2_250_000, 0)];
    assert_eq!(PadTrace::of::<QuarterDuty<1_000>>(2_500_000).levels(0), expected);
    // 90 MHz over 7.5 MHz is 12 counts, a period of 133.33, and 3 counts are 33.33: the rises at 133.33 k = 133, 267, 400,
    // 533, 667, the falls 33.33 later at 166.67, 300, 433.33, 566.67, 700. No error adds up.
    let expected = [(0, 0), (133, 1), (167, 0), (267, 1), (300, 0), (400, 1), (433, 0), (533, 1), (567, 0), (667, 1), (700, 0)];
    assert_eq!(PadTrace::of::<ThirdOfATick>(750).levels(0), expected);
}

/// Two channels of timer 0, on pads 0 and 1, the second made at 250; and what the driver refuses.
struct TwoChannels;

impl SimulatedFirmware for TwoChannels {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let config = PwmConfig::default().with_frequency(Hertz::mega(1));
        let mut first = chip.pwm(CHIP.timer(0), PinId(0), &config).expect("pad 0 is a PWM");
        first.set_duty_cycle(25).expect("the duty is in range");
        assert_eq!(first.set_duty_cycle(101), Err(DutyOutOfRange { duty: 101, max_duty: 100 }));
        // The channels of a timer have one frequency.
        let other = chip.pwm(CHIP.timer(0), PinId(2), &config.with_frequency(Hertz::mega(2))).err();
        assert_eq!(other, Some(ConfigError::AlreadyTaken { kind: PeripheralKind::Timer, index: 0 }));
        // A period has two counts at least: 100 MHz over 2.
        let fast = chip.pwm(CHIP.timer(1), PinId(2), &config.with_frequency(Hertz::mega(60))).err();
        assert_eq!(fast, Some(ConfigError::OutOfRange { what: ConfigQuantity::Frequency, asked: 60_000_000, limit: 50_000_000 }));
        let still = chip.pwm(CHIP.timer(1), PinId(2), &config.with_frequency(Hertz(0))).err();
        assert_eq!(still, Some(ConfigError::OutOfRange { what: ConfigQuantity::Frequency, asked: 0, limit: 1 }));
        Moment::reach(&chip, 250);
        let mut second = chip.pwm(CHIP.timer(0), PinId(1), &config).expect("pad 1 is a PWM");
        second.set_duty_cycle(60).expect("the duty is in range");
        Moment::idle(chip)
    }
}

#[test]
fn two_channels_of_a_timer_are_in_phase() {
    // Both rise at the boundaries of 0: 1000 and 2000; the falls are 250 and 600 later. A refused call drives no pad.
    let trace = PadTrace::of::<TwoChannels>(2_700);
    assert_eq!(trace.levels(0), [(0, 0), (1_000, 1), (1_250, 0), (2_000, 1), (2_250, 0)]);
    assert_eq!(trace.levels(1), [(250, 0), (1_000, 1), (1_600, 0), (2_000, 1), (2_600, 0)]);
    assert_eq!(trace.levels(2), []);
}

/// Three legs at 1 MHz with a dead time of 50 ns before the high side and 30 ns after it, centred when `CENTRED`: 40 % on
/// pads 0 and 1, the full duty on 2 and 3, 4 % on 4 and 5. The outputs are enabled at 500.
struct Legs<const CENTRED: bool>;

impl<const CENTRED: bool> SimulatedFirmware for Legs<CENTRED> {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let config = PowerPwmConfig::default()
            .with_frequency(Hertz::mega(1))
            .with_alignment(if CENTRED { Alignment::Centre } else { Alignment::Edge })
            .with_dead_time(DeadTime { rising_ns: 50, falling_ns: 30 });
        let mut pwm = chip.power_pwm(CHIP.power_timer(0), LegPins { high: PinId(0), low: PinId(1) }, &config).expect("pads 0 and 1 are a leg");
        pwm.add_leg(&mut chip, LegPins { high: PinId(2), low: PinId(3) }).expect("pads 2 and 3 are a leg");
        pwm.add_leg(&mut chip, LegPins { high: PinId(4), low: PinId(5) }).expect("pads 4 and 5 are a leg");
        for (leg, duty) in [(0, 40), (1, 100), (2, 4)] {
            pwm.leg(leg).set_duty_cycle(duty).expect("the duty is in range");
        }
        Moment::reach(&chip, 500);
        pwm.enable_outputs();
        Moment::idle(chip)
    }
}

#[test]
fn a_complementary_output_has_its_dead_time_on_each_edge() {
    // Both sides are low, idle, until 500. There the duty is still 0, so the low side is due, 30 after. From the boundary 1000
    // on the high side is due for 400 of each 1000: the low side ends at the boundary, the high side starts 50 later and ends
    // at 400, and the low side starts 30 after that.
    let trace = PadTrace::of::<Legs<false>>(3_000);
    assert_eq!(trace.levels(0), [(0, 0), (1_050, 1), (1_400, 0), (2_050, 1), (2_400, 0)]);
    assert_eq!(trace.levels(1), [(0, 0), (530, 1), (1_000, 0), (1_430, 1), (2_000, 0), (2_430, 1), (3_000, 0)]);
}
