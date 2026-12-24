//! The edges of the PWM and of the power PWM, the break, and the timers.
//!
//! The bench runs at 1 ns a tick; its chip counts its timers at 100 MHz, 10 ticks a count, and a call costs 10 ticks. A
//! firmware makes its first call at tick 0, so the timer it makes there starts its periods at 0. A level is given with the
//! tick it starts at: 0 low, 1 high.

use std::fmt::Write;

use piperine_embedded::capture::{CaptureConfig, EdgeCapture};
use piperine_embedded::chip::{ProvidesBreakInput, ProvidesCapture, ProvidesEncoder, ProvidesGpio, ProvidesPowerPwm, ProvidesPwm, ProvidesTimer};
use piperine_embedded::configuration::{Duration, Edge, Hertz, Level, PwmConfig};
use piperine_embedded::configuration_error::{ConfigError, ConfigQuantity};
use piperine_embedded::description::{ChipDescription, ClockRates, PeripheralKind, PinId};
use piperine_embedded::encoder::{EncoderConfig, EncoderPins, QuadratureEncoder};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::OutputPin;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_embedded::power_pwm::{Alignment, BreakConfig, BreakInput, DeadTime, LegPins, PowerPwm, PowerPwmConfig, UpdatePoint};
use piperine_embedded::timer::PeriodicTimer;
use piperine_mcu::drivers::encoder::SimulatedEncoder;
use piperine_mcu::drivers::gpio::SimulatedOutput;
use piperine_mcu::drivers::power_pwm::SimulatedPowerPwm;
use piperine_mcu::drivers::pwm::{DutyOutOfRange, SimulatedPwm};
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::peripheral::PadMask;
use piperine_mcu::shape::McuShape;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::tick::Tick;

use crate::bench::{Bench, CHIP, Core};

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

    /// The run to tick `end` of the firmware `F`, each pad from 0 to 7 on one wire with the pad 8 above it. A wire is low
    /// while one of its two pads drives low, and high otherwise.
    fn tied<F: SimulatedFirmware>(end: u64) -> PadTrace {
        PadTrace::on(Bench::with(vec![Core::of::<F>("top.mcu", &[]).expect("the core creates").tied(8, 8)]), end)
    }

    /// The levels of pad `pin` that start after tick `from`.
    fn levels_after(&self, pin: u64, from: u64) -> Vec<(u64, u8)> {
        self.levels(pin).into_iter().filter(|(tick, _)| *tick > from).collect()
    }

    /// The lines the firmware printed.
    fn lines(&self) -> Vec<String> {
        self.0.lines("top.mcu").into_iter().map(|(_, text)| text).collect()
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
    assert!(trace.levels(2).is_empty());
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

#[test]
fn a_leg_is_a_pair_with_its_dead_time_in_both_alignments() {
    // Edge-aligned. The full duty has the high side on from 1000 + 50 for good. 4 % is 40 of 1000, under the 50 of the dead
    // time: its high side never turns on, and its low side is off from 1000 to 1040 + 30.
    let trace = PadTrace::of::<Legs<false>>(2_900);
    assert_eq!(trace.levels(2), [(10, 0), (1_050, 1)]);
    assert_eq!(trace.levels(3), [(10, 0), (530, 1), (1_000, 0)]);
    assert_eq!(trace.levels(4), [(20, 0)]);
    assert_eq!(trace.levels(5), [(20, 0), (530, 1), (1_000, 0), (1_070, 1), (2_000, 0), (2_070, 1)]);
    // Centred. 40 % is due from 300 to 700 of each 1000: the low side ends at 300, the high side is on from 350 to 700, the
    // low side again from 730. The full duty has no edge: as above. 4 % is due from 480 to 520, too short for the high side:
    // the low side is off from 480 to 550.
    let trace = PadTrace::of::<Legs<true>>(2_900);
    assert_eq!(trace.levels(0), [(0, 0), (1_350, 1), (1_700, 0), (2_350, 1), (2_700, 0)]);
    assert_eq!(trace.levels(1), [(0, 0), (530, 1), (1_300, 0), (1_730, 1), (2_300, 0), (2_730, 1)]);
    assert_eq!(trace.levels(2), [(10, 0), (1_050, 1)]);
    assert_eq!(trace.levels(3), [(10, 0), (530, 1), (1_000, 0)]);
    assert_eq!(trace.levels(4), [(20, 0)]);
    assert_eq!(trace.levels(5), [(20, 0), (530, 1), (1_480, 0), (1_550, 1), (2_480, 0), (2_550, 1)]);
}

/// The bench's chip with its power timers at 80 MHz: 12.5 ticks a count.
const EIGHTY_MEGAHERTZ: ChipDescription = ChipDescription { clocks: ClockRates { power_timer: Hertz::mega(80), ..CHIP.clocks }, ..CHIP };

/// One leg at 200 kHz from 80 MHz, with no dead time: a duty of one count, then of three from 7000 on.
struct CountedDuty;

impl SimulatedFirmware for CountedDuty {
    const DESCRIPTION: &'static ChipDescription = &EIGHTY_MEGAHERTZ;

    fn run(mut chip: Simulated) -> ! {
        let config = PowerPwmConfig::default().with_frequency(Hertz::kilo(200)).with_dead_time(DeadTime::symmetric_ns(0));
        let timer = EIGHTY_MEGAHERTZ.power_timer(0);
        let mut pwm = chip.power_pwm(timer, LegPins { high: PinId(0), low: PinId(1) }, &config).expect("pads 0 and 1 are a leg");
        assert_eq!((pwm.period_counts(), pwm.leg(0).max_duty_cycle()), (400, 400), "80 MHz over 200 kHz");
        assert_eq!(pwm.leg(0).set_duty_cycle(401), Err(DutyOutOfRange { duty: 401, max_duty: 400 }));
        pwm.leg(0).set_duty_cycle(1).expect("the duty is in range");
        pwm.enable_outputs();
        Moment::reach(&chip, 7_000);
        pwm.leg(0).set_duty_cycle(3).expect("the duty is in range");
        Moment::reach(&chip, 11_000);
        // 80 MHz over 300 kHz is 266.67: 266 whole counts.
        pwm.set_frequency(Hertz::kilo(300)).expect("300 kHz is a frequency of the timer");
        assert_eq!(pwm.period_counts(), 266);
        Moment::idle(chip)
    }
}

#[test]
fn the_duty_is_quantised_to_the_counts_of_the_period() {
    // A period of 400 counts is 5000. One count is 12.5, so the fall is at 5012.5, rounded up to 5013; three are 37.5, so
    // 10037.5, 10038. The outputs are enabled at 20, after the calls at 0 and 10, and the low side turns on there. From 15 000
    // on a period is 266 counts, 3325: the next rise is at 18 325, and three counts still end 37.5 after each: 15037.5 and
    // 18362.5.
    let trace = PadTrace::of::<CountedDuty>(19_000);
    assert_eq!(trace.levels(0), [(0, 0), (5_000, 1), (5_013, 0), (10_000, 1), (10_038, 0), (15_000, 1), (15_038, 0), (18_325, 1), (18_363, 0)]);
    assert_eq!(trace.levels(1)[..6], [(0, 0), (20, 1), (5_000, 0), (5_013, 1), (10_000, 0), (10_038, 1)]);
}

/// One centred leg at 1 MHz with no dead time, updated at the start of the period (0), its centre (1) or at once (2): 20 %
/// written at 10, 60 % at 1350.
struct UpdatedAt<const POINT: u8>;

impl<const POINT: u8> SimulatedFirmware for UpdatedAt<POINT> {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let update = match POINT {
            0 => UpdatePoint::PeriodStart,
            1 => UpdatePoint::PeriodCentre,
            _ => UpdatePoint::Immediate,
        };
        let config = PowerPwmConfig::default()
            .with_frequency(Hertz::mega(1))
            .with_alignment(Alignment::Centre)
            .with_dead_time(DeadTime::symmetric_ns(0))
            .with_update(update);
        let mut pwm = chip.power_pwm(CHIP.power_timer(0), LegPins { high: PinId(0), low: PinId(1) }, &config).expect("pads 0 and 1 are a leg");
        pwm.leg(0).set_duty_cycle(20).expect("the duty is in range");
        pwm.enable_outputs();
        Moment::reach(&chip, 1_350);
        pwm.leg(0).set_duty_cycle(60).expect("the duty is in range");
        Moment::idle(chip)
    }
}

#[test]
fn a_duty_waits_for_its_update_point() {
    // 20 % is due from 400 to 600 of each 1000, 60 % from 200 to 800.
    // At the start of the period: 20 % from 1000, 60 % from 2000.
    assert_eq!(PadTrace::of::<UpdatedAt<0>>(2_900).levels(0), [(0, 0), (1_400, 1), (1_600, 0), (2_200, 1), (2_800, 0)]);
    // At the centre: 20 % from 500, inside its own pulse, which ends at 600; 60 % from 1500, so the pulse that began at 1400
    // ends at 1800.
    assert_eq!(PadTrace::of::<UpdatedAt<1>>(2_900).levels(0), [(0, 0), (500, 1), (600, 0), (1_400, 1), (1_800, 0), (2_200, 1), (2_800, 0)]);
    // At once: 20 % from 10; 60 % from 1350, which is inside its pulse of 1200 to 1800.
    assert_eq!(PadTrace::of::<UpdatedAt<2>>(2_900).levels(0), [(0, 0), (400, 1), (600, 0), (1_350, 1), (1_800, 0), (2_200, 1), (2_800, 0)]);
}

/// Asks for power PWMs the chip cannot make, then for one it can.
struct ImpossiblePower;

impl SimulatedFirmware for ImpossiblePower {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let (timer, pins) = (CHIP.power_timer(0), LegPins { high: PinId(0), low: PinId(1) });
        let frequency = |asked: u64, limit: u64| Some(ConfigError::OutOfRange { what: ConfigQuantity::Frequency, asked, limit });
        let dead_time = |asked: u64, limit: u64| Some(ConfigError::OutOfRange { what: ConfigQuantity::DeadTime, asked, limit });
        let config = PowerPwmConfig::default().with_frequency(Hertz::mega(1));
        // Two counts of 100 MHz are 50 MHz; a long period divides the clock, so that only 0 is too low.
        assert_eq!(chip.power_pwm(timer, pins, &config.with_frequency(Hertz::mega(60))).err(), frequency(60_000_000, 50_000_000));
        assert_eq!(chip.power_pwm(timer, pins, &config.with_frequency(Hertz(0))).err(), frequency(0, 1));
        // Half a period of 1 MHz is 500 ns, for either edge.
        let long = chip.power_pwm(timer, pins, &config.with_dead_time(DeadTime { rising_ns: 10, falling_ns: 501 })).err();
        assert_eq!(long, dead_time(501, 500));
        assert_eq!(long.map(|refused| refused.to_string()).as_deref(), Some("dead time (ns) 501 is out of range, the limit is 500"));
        assert_eq!(chip.power_pwm(timer, pins, &config.with_dead_time(DeadTime { rising_ns: 501, falling_ns: 10 })).err(), dead_time(501, 500));
        // What was refused took nothing. A new frequency is refused by the same rule, and the old one stays.
        let mut pwm = chip.power_pwm(timer, pins, &config.with_dead_time(DeadTime::symmetric_ns(500))).expect("half a period is a dead time");
        assert_eq!(pwm.set_frequency(Hertz::mega(2)).err(), dead_time(500, 250));
        assert_eq!(pwm.period_counts(), 100);
        for leg in 1..3u8 {
            pwm.add_leg(&mut chip, LegPins { high: PinId(2 * leg), low: PinId(2 * leg + 1) }).expect("a power timer has three legs");
        }
        let fourth = pwm.add_leg(&mut chip, LegPins { high: PinId(6), low: PinId(7) }).err();
        assert_eq!(fourth, Some(ConfigError::NoSuchInstance { kind: PeripheralKind::PowerLeg, index: 3 }));
        Moment::idle(chip)
    }
}

#[test]
fn a_power_pwm_that_cannot_be_made_names_the_value() {
    // The firmware's assertions are the test: one that fails is a fault of the run. Nothing is enabled, so the one leg made
    // first is low from its first instant, and pad 6 is never driven.
    let trace = PadTrace::of::<ImpossiblePower>(1_000);
    assert_eq!(trace.levels(0), [(0, 0)]);
    assert!(trace.levels(6).is_empty());
}

/// What the tests of the break share: a leg on pads 0 and 1, 40 % at 1 MHz with 50 ns before the high side and 30 ns after it,
/// and a pulse on pad 2, which is on the wire of the break input, pad 10.
struct GuardedLeg;

impl GuardedLeg {
    /// The pulse: high from 10 000 for `counts` counts of 10 ticks, low before. Made at 0, it needs no call when it comes.
    fn pulse(chip: &mut Simulated, counts: u16) -> SimulatedPwm {
        let config = PwmConfig::default().with_frequency(Hertz::kilo(100));
        let mut pulse = chip.pwm(CHIP.timer(0), PinId(2), &config).expect("pad 2 is a PWM");
        pulse.set_duty_cycle(counts).expect("the duty is in range");
        pulse
    }

    /// The leg, its periods from the present instant on, enabled 20 later.
    fn leg(chip: &mut Simulated) -> SimulatedPowerPwm {
        let config = PowerPwmConfig::default().with_frequency(Hertz::mega(1)).with_dead_time(DeadTime { rising_ns: 50, falling_ns: 30 });
        let mut pwm = chip.power_pwm(CHIP.power_timer(0), LegPins { high: PinId(0), low: PinId(1) }, &config).expect("pads 0 and 1 are a leg");
        pwm.leg(0).set_duty_cycle(40).expect("the duty is in range");
        pwm.enable_outputs();
        pwm
    }
}

/// The leg started at `START`, stopped by the pulse at 10 000; cleared at 10 210, while the pulse is still high, and at 12 000.
struct BrokenLeg<const START: u64>;

impl<const START: u64> SimulatedFirmware for BrokenLeg<START> {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let _pulse = GuardedLeg::pulse(&mut chip, 50);
        Moment::reach(&chip, START);
        let mut pwm = GuardedLeg::leg(&mut chip);
        chip.break_input(&mut pwm, &BreakConfig::at(PinId(10))).expect("pad 10 is an input");
        assert!(!pwm.tripped(), "the wire is low");
        // The firmware sleeps from here to 10 200.
        Moment::reach(&chip, 10_200);
        assert!(pwm.tripped(), "the pulse of 10 000 tripped the break");
        pwm.clear();
        assert!(pwm.tripped(), "the pulse is high until 10 500");
        Moment::reach(&chip, 11_990);
        assert!(pwm.tripped(), "a break that ended stays until it is cleared");
        pwm.clear();
        assert!(!pwm.tripped(), "the wire is low again");
        Moment::idle(chip)
    }
}

/// The leg started at 800, with a break filter of 300 ns and a pulse of `COUNTS` counts.
struct FilteredBreak<const COUNTS: u16>;

impl<const COUNTS: u16> SimulatedFirmware for FilteredBreak<COUNTS> {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let _pulse = GuardedLeg::pulse(&mut chip, COUNTS);
        Moment::reach(&chip, 800);
        let mut pwm = GuardedLeg::leg(&mut chip);
        chip.break_input(&mut pwm, &BreakConfig::at(PinId(10)).with_filter_ns(300)).expect("pad 10 is an input");
        Moment::idle(chip)
    }
}

/// The leg started at 0, and at 500 a break input whose wire nobody drives low.
struct ActiveBreak;

impl SimulatedFirmware for ActiveBreak {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut pwm = GuardedLeg::leg(&mut chip);
        Moment::reach(&chip, 500);
        chip.break_input(&mut pwm, &BreakConfig::at(PinId(10))).expect("pad 10 is an input");
        assert!(pwm.tripped(), "the wire was high before the break was watched");
        Moment::idle(chip)
    }
}

#[test]
fn a_break_stops_every_leg_at_its_tick_until_cleared() {
    // The periods start at START + 1000 k. In each the low side ends at 0, the high side is on from 50 to 400, the low side
    // from 430. The break comes at 10 000, with the firmware asleep; it is cleared at 12 000 for good, and the side due there
    // turns on after its dead time.
    // In the on-time, 200 into the period of 9800: the high side ends at 10 000, not at 10 200. 12 000 is 200 into its period.
    let trace = PadTrace::tied::<BrokenLeg<800>>(12_100);
    assert_eq!(trace.levels_after(0, 9_000), [(9_200, 0), (9_850, 1), (10_000, 0), (12_050, 1)]);
    assert_eq!(trace.levels_after(1, 9_000), [(9_230, 1), (9_800, 0)]);
    // In the dead time, 20 into the period of 9980: the high side, due at 10 030, never turns on.
    let trace = PadTrace::tied::<BrokenLeg<980>>(12_100);
    assert_eq!(trace.levels_after(0, 9_000), [(9_030, 1), (9_380, 0), (12_050, 1)]);
    assert_eq!(trace.levels_after(1, 9_000), [(9_410, 1), (9_980, 0)]);
    // On the tick of an edge, 50 into the period of 9950: the high side is low after the tick 10 000 it was due at.
    let trace = PadTrace::tied::<BrokenLeg<950>>(12_100);
    assert_eq!(trace.levels_after(0, 9_000), [(9_350, 0), (12_050, 1)]);
    assert_eq!(trace.levels_after(1, 9_000), [(9_380, 1), (9_950, 0)]);
}

#[test]
fn a_break_counts_once_it_has_held_for_its_filter() {
    // The periods start at 800 + 1000 k. A pulse of 200 is under the filter of 300: the leg goes on, the high side to 10 200,
    // the low side from 10 230 to 10 800.
    let trace = PadTrace::tied::<FilteredBreak<20>>(10_840);
    assert_eq!(trace.levels_after(0, 9_800), [(9_850, 1), (10_200, 0)]);
    assert_eq!(trace.levels_after(1, 9_800), [(10_230, 1), (10_800, 0)]);
    // One of 500 trips the break at 10 300, where the low side ends.
    let trace = PadTrace::tied::<FilteredBreak<50>>(12_000);
    assert_eq!(trace.levels_after(0, 9_800), [(9_850, 1), (10_200, 0)]);
    assert_eq!(trace.levels_after(1, 9_800), [(10_230, 1), (10_300, 0)]);
}

#[test]
fn a_break_already_active_when_it_is_enabled_trips_at_once() {
    // Enabled at 20 with the duty still 0, the low side is on from 50. The break input is made at 500, on a wire that is high:
    // the low side ends there, and the duty of the boundary 1000 never shows.
    let trace = PadTrace::tied::<ActiveBreak>(5_000);
    assert_eq!(trace.levels(0), [(0, 0)]);
    assert_eq!(trace.levels(1), [(0, 0), (50, 1), (500, 0)]);
}

/// A periodic timer of 1000 ticks made at 0, and what it says at each instant.
struct PeriodicTicks;

impl SimulatedFirmware for PeriodicTicks {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let refused = chip.timer(CHIP.timer(1), Duration::nanoseconds(0)).err();
        assert_eq!(refused, Some(ConfigError::OutOfRange { what: ConfigQuantity::Period, asked: 0, limit: 1 }));
        let mut timer = chip.timer(CHIP.timer(0), Duration::nanoseconds(1_000)).expect("timer 0 is free");
        assert!(chip.timer(CHIP.timer(0), Duration::nanoseconds(1_000)).is_err(), "timer 0 is taken");
        timer.wait();
        let first = chip.clock().now().0;
        Moment::reach(&chip, 2_500);
        timer.wait();
        let second = chip.clock().now().0;
        let (at_once, _) = (timer.elapsed(), Moment::reach(&chip, 5_500));
        let (late, again) = (timer.elapsed(), timer.elapsed());
        writeln!(chip.console(), "{first} {second} {at_once} {late} {again}").expect("a line cannot fail");
        Moment::idle(chip)
    }
}

#[test]
fn a_periodic_timer_ends_each_period_at_its_tick() {
    // Started at 0, it ends at 1000 k. The first wait ends at 1000. At 2500 the end of 2000 has gone by: the wait is for the
    // one of 3000, which it takes. At 5500 those of 4000 and 5000 have gone by, said once.
    assert_eq!(PadTrace::of::<PeriodicTicks>(8_000).lines(), ["1000 3000 false true false"]);
}

/// The kit's PWM of 200 kHz at a quarter, on the wire of pads 2 and 10, captured from pad 10 with the clock divided by
/// `PRESCALE`, at the falling edges if `FALLING`.
struct CapturedPwm<const PRESCALE: u16, const FALLING: bool>;

impl<const PRESCALE: u16, const FALLING: bool> SimulatedFirmware for CapturedPwm<PRESCALE, FALLING> {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let config = PwmConfig::default().with_frequency(Hertz::kilo(200));
        let mut pwm = chip.pwm(CHIP.timer(0), PinId(2), &config).expect("pad 2 is a PWM");
        pwm.set_duty_cycle(125).expect("the duty is in range");
        let refused = chip.capture(CHIP.timer(1), PinId(10), &CaptureConfig::default().with_prescale(0)).err();
        assert_eq!(refused, Some(ConfigError::OutOfRange { what: ConfigQuantity::Prescale, asked: 0, limit: 1 }));
        let edge = if FALLING { Edge::Falling } else { Edge::Rising };
        let config = CaptureConfig::default().with_prescale(PRESCALE).with_edge(edge);
        let mut capture = chip.capture(CHIP.timer(1), PinId(10), &config).expect("pad 10 is an input");
        let mut edges = [None; 4];
        for (edge, at) in edges.iter_mut().zip([4_900, 5_100, 6_300, 10_100]) {
            Moment::reach(&chip, at);
            *edge = capture.edge();
        }
        let (period, high) = (capture.period_counts(), capture.high_counts());
        writeln!(chip.console(), "{edges:?} {period:?} {high:?}").expect("a line cannot fail");
        Moment::idle(chip)
    }
}

/// An encoder on pads 11 and 12, on the wires of the outputs of pads 3 and 4.
struct WiredEncoder {
    /// The encoder.
    encoder: SimulatedEncoder,
    /// The output on the wire of its input a.
    a: SimulatedOutput,
    /// The output on the wire of its input b.
    b: SimulatedOutput,
}

impl WiredEncoder {
    /// The encoder with a filter of `filter_ns`, both inputs low.
    fn of(chip: &mut Simulated, filter_ns: u32) -> WiredEncoder {
        let a = chip.output(PinId(3), Level::Low).expect("pad 3 is an output");
        let b = chip.output(PinId(4), Level::Low).expect("pad 4 is an output");
        let pins = EncoderPins { a: PinId(11), b: PinId(12) };
        let encoder = chip.encoder(CHIP.timer(1), pins, &EncoderConfig::default().with_filter_ns(filter_ns)).expect("pads 11 and 12 are inputs");
        WiredEncoder { encoder, a, b }
    }

    /// Puts the input a, or b, to `level` at `at`, and gives the count 50 ticks later.
    fn put(&mut self, chip: &Simulated, at: u64, is_a: bool, level: bool) -> i32 {
        Moment::reach(chip, at);
        let output = if is_a { &mut self.a } else { &mut self.b };
        output.set_state(level.into()).expect("a write cannot fail");
        Moment::reach(chip, at + 50);
        self.encoder.count()
    }
}

/// A cycle up, one down, a reset in the middle of one, with no filter.
struct EncoderTurns;

impl SimulatedFirmware for EncoderTurns {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut wired = WiredEncoder::of(&mut chip, 0);
        let up = [(true, true), (false, true), (true, false), (false, false)];
        let down = [(false, true), (true, true), (false, false), (true, false)];
        let mut counts = Vec::new();
        for (step, (is_a, level)) in (0u64..).zip(up.into_iter().chain(down).chain(down)) {
            counts.push(wired.put(&chip, 1_000 + 100 * step, is_a, level));
        }
        wired.encoder.reset();
        counts.push(wired.put(&chip, 3_000, true, true));
        writeln!(chip.console(), "{counts:?} {}", wired.encoder.illegal_jumps()).expect("a line cannot fail");
        Moment::idle(chip)
    }
}

/// The input a high for 60 ticks from 1000, then from 3000 on, with a filter of 100 ns.
struct FilteredEncoder;

impl SimulatedFirmware for FilteredEncoder {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut wired = WiredEncoder::of(&mut chip, 100);
        wired.put(&chip, 1_000, true, true);
        wired.put(&chip, 1_060, true, false);
        Moment::reach(&chip, 2_000);
        let glitch = wired.encoder.count();
        let early = wired.put(&chip, 3_000, true, true);
        Moment::reach(&chip, 3_099);
        let (before, after) = (wired.encoder.count(), wired.encoder.count());
        writeln!(chip.console(), "{glitch} {early} {before} {after}").expect("a line cannot fail");
        Moment::idle(chip)
    }
}

/// Both inputs of the encoder on two channels of one timer, which rise at 10 000 and fall at 15 000 together.
struct EncoderJumps;

impl SimulatedFirmware for EncoderJumps {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let config = PwmConfig::default().with_frequency(Hertz::kilo(100));
        let mut a = chip.pwm(CHIP.timer(0), PinId(3), &config).expect("pad 3 is a PWM");
        let mut b = chip.pwm(CHIP.timer(0), PinId(4), &config).expect("pad 4 is a PWM");
        a.set_duty_cycle(500).expect("the duty is in range");
        b.set_duty_cycle(500).expect("the duty is in range");
        let pins = EncoderPins { a: PinId(11), b: PinId(12) };
        let encoder = chip.encoder(CHIP.timer(1), pins, &EncoderConfig::default()).expect("pads 11 and 12 are inputs");
        Moment::reach(&chip, 16_000);
        writeln!(chip.console(), "{} {}", encoder.count(), encoder.illegal_jumps()).expect("a line cannot fail");
        Moment::idle(chip)
    }
}

#[test]
fn a_capture_latches_its_tick_and_an_encoder_follows_the_order() {
    // 100 MHz over 200 kHz is 500 counts of 10 ticks. The duty written at 10 is in force from 5000: the wire rises at 5000 and
    // 10 000, counts 500 and 1000, and falls at 6250, count 625. Each edge is given once.
    let captured = PadTrace::tied::<CapturedPwm<1, false>>(10_300).lines();
    assert_eq!(captured, ["[None, Some(500), None, Some(1000)] Some(500) Some(125)"]);
    let captured = PadTrace::tied::<CapturedPwm<1, true>>(10_300).lines();
    assert_eq!(captured, ["[None, None, Some(625), None] Some(500) Some(125)"]);
    // Divided by 4 a count is 40 ticks: 5000 is 125, 10 000 is 250, and 6250 is 156.25, so 156 and 31 counts high.
    let captured = PadTrace::tied::<CapturedPwm<4, false>>(10_300).lines();
    assert_eq!(captured, ["[None, Some(125), None, Some(250)] Some(125) Some(31)"]);
    // (a, b) from (0, 0): up it is (1, 0), (1, 1), (0, 1), (0, 0), and down (0, 1), (1, 1), (1, 0), (0, 0). A cycle up, two
    // down; then, reset to 0, a rises first: one up.
    let turned = PadTrace::tied::<EncoderTurns>(3_300).lines();
    assert_eq!(turned, ["[1, 2, 3, 4, 3, 2, 1, 0, -1, -2, -3, -4, 1] 0"]);
}

#[test]
fn an_encoder_filters_its_inputs_and_counts_no_jump() {
    // A level of 60 ticks is under the filter of 100. One from 3000 counts at 3100: not at 3050 nor at 3099, and the second
    // call is at 3109.
    assert_eq!(PadTrace::tied::<FilteredEncoder>(3_300).lines(), ["0 0 0 1"]);
    // Both inputs change at 10 000 and at 15 000: two jumps, and no count.
    assert_eq!(PadTrace::tied::<EncoderJumps>(16_300).lines(), ["0 2"]);
}
