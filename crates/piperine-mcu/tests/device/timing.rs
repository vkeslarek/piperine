//! The instants of the reaction `run`: when a call, a delay, a read, an output and a wake land, in ticks.

use std::fmt::Write;

use piperine_embedded::chip::{Chip, ProvidesPwm};
use piperine_embedded::configuration::{Hertz, PwmConfig};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_mcu::drivers::pwm::SimulatedPwm;
use piperine_mcu::peripheral::{DriveCode, PadIndex, PadMask};
use piperine_mcu::serial::Console;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::sketch::Sketch;
use piperine_mcu::tick::CallKind;

use crate::bench::{Bench, CHIP};

/// Everything the kernel does, at each pass: a PWM beside it, a pulse, a level read in this microstep, a conversion, a line
/// and a delay.
struct Busy {
    /// The PWM on pad 5.
    _pwm: SimulatedPwm,
    /// The console.
    console: Console,
}

impl Sketch for Busy {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> Busy {
        let mut pwm = chip.pwm(CHIP.timer(0), CHIP.output_pin(5), &PwmConfig::default().with_frequency(Hertz::mega(3))).expect("pad 5 is a PWM of 3 MHz");
        pwm.set_duty_cycle_percent(30).expect("30 is a duty");
        Busy { _pwm: pwm, console: chip.console() }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        let clock = chip.clock().clone();
        clock.on_bus(|bus| bus.drive(PadIndex::of(PinId(0)), DriveCode::High, bus.now()));
        clock.call(CallKind::PinWrite);
        let number = clock.on_bus(|bus| bus.convert(1, bus.now()));
        let mut met = false;
        clock.block_until(Some(clock.now()), PadMask::NONE, &mut |_| std::mem::replace(&mut met, true));
        clock.call(CallKind::Register);
        let (level, code) = clock.on_bus(|bus| (bus.level(PadIndex::of(PinId(3))), bus.converted(1, number)));
        writeln!(self.console, "{level:?} {code:?} {}", chip.uptime_us()).expect("a line cannot fail");
        clock.on_bus(|bus| bus.drive(PadIndex::of(PinId(0)), DriveCode::Low, bus.now()));
        chip.delay_ns(77);
    }
}

#[test]
fn device_runs_are_identical() {
    let run = |bench: &mut Bench| {
        bench.start(true).expect("the transient starts");
        for (k, at) in [37u64, 150, 151, 400, 777].iter().enumerate() {
            bench.set_level("top.mcu", 3, (k % 2) as u8, *at);
        }
        bench.run_until(3_000).expect("the transient runs");
        bench.observed().to_vec()
    };
    let mut bench = Bench::of::<Busy>();
    let first = run(&mut bench);
    assert!(first.len() > 200, "a busy run");
    assert_eq!(run(&mut Bench::of::<Busy>()), first, "another bench gives the same run");
    assert_eq!(run(&mut bench), first, "the same bench, restarted, gives the same run");
}
