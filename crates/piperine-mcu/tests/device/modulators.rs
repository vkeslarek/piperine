//! The edges of the PWM and of the power PWM, the break, and the timers.
//!
//! The bench runs at 1 ns a tick; its chip counts its timers at 100 MHz, 10 ticks a count, and a call costs 10 ticks. A
//! firmware makes its first call at tick 0, so the timer it makes there starts its periods at 0. A level is given with the
//! tick it starts at: 0 low, 1 high.

use piperine_embedded::chip::ProvidesPwm;
use piperine_embedded::configuration::{Hertz, PwmConfig};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::pwm::SetDutyCycle;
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
