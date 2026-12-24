//! The instants of the reaction `run`: when a call, a delay, a read, an output and a wake land, in ticks.

use std::fmt::Write;

use piperine_digital_solver::error::DigitalError;
use piperine_embedded::chip::{Chip, ProvidesPwm};
use piperine_embedded::configuration::{Hertz, PwmConfig};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_mcu::drivers::pwm::SimulatedPwm;
use piperine_mcu::peripheral::{DriveCode, PadIndex, PadMask};
use piperine_mcu::reaction::McuFault;
use piperine_mcu::serial::Console;
use piperine_mcu::shape::McuShape;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::sketch::Sketch;
use piperine_mcu::tick::CallKind;

use crate::bench::{Bench, CHIP, Core};
use crate::kernel::KernelCalls;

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

/// Prints `setup`, then `pass n` and waits 1 µs at each pass.
struct Passes {
    /// The console.
    console: Console,
    /// The passes so far.
    passes: u32,
}

impl Sketch for Passes {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> Passes {
        let mut console = chip.console();
        writeln!(console, "setup").expect("a line cannot fail");
        Passes { console, passes: 0 }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        writeln!(self.console, "pass {}", self.passes).expect("a line cannot fail");
        self.passes += 1;
        chip.delay_us(1);
    }
}

/// Reads its time at 0, waits 5 µs, reads it again and prints both, in µs.
struct Clocked;

impl Sketch for Clocked {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> Clocked {
        let start = chip.uptime_us();
        chip.delay_us(5);
        let end = chip.uptime_us();
        writeln!(chip.console(), "{start} {end}").expect("a line cannot fail");
        Clocked
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        chip.delay_ms(1);
    }
}

/// Writes pad 0 low, high, low and high in `setup`, one call after the other.
struct Calls;

impl Sketch for Calls {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> Calls {
        for code in [DriveCode::Low, DriveCode::High, DriveCode::Low, DriveCode::High] {
            PadWrite::now(chip, code);
        }
        Calls
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        chip.delay_ms(1);
    }
}

/// Writes pad 0 low, waits 9 ns, writes it high, waits 1 µs, writes it low.
struct Delays;

impl Sketch for Delays {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> Delays {
        PadWrite::now(chip, DriveCode::Low);
        chip.delay_ns(9);
        PadWrite::now(chip, DriveCode::High);
        chip.delay_us(1);
        PadWrite::now(chip, DriveCode::Low);
        Delays
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        chip.delay_ms(1);
    }
}

/// Pulses pad 0 at each pass: high, then low, no delay.
struct Pulses;

impl Sketch for Pulses {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> Pulses {
        PadWrite::now(chip, DriveCode::Low);
        Pulses
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        PadWrite::now(chip, DriveCode::High);
        PadWrite::now(chip, DriveCode::Low);
    }
}

/// Makes no call in `setup`; each pass writes pad 0 low, then high, and waits.
struct Idle;

impl Sketch for Idle {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(_chip: &mut Simulated) -> Idle {
        Idle
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        PadWrite::now(chip, DriveCode::Low);
        PadWrite::now(chip, DriveCode::High);
        chip.delay_ms(1);
    }
}

/// Waits 5 µs in `setup`, then panics.
struct Overload;

impl Sketch for Overload {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> Overload {
        chip.delay_us(5);
        panic!("overload on the output");
    }

    fn loop_once(&mut self, _chip: &mut Simulated) {}
}

/// The write of pad 0 the firmwares of these tests make: a commit at the firmware time, then the cost of a write.
struct PadWrite;

impl PadWrite {
    /// Drives pad 0 with `code` now.
    fn now(chip: &Simulated, code: DriveCode) {
        KernelCalls::drive(chip.clock(), 0, code, 0);
        chip.clock().call(CallKind::PinWrite);
    }
}

/// The expectations the tests build.
struct Expect;

impl Expect {
    /// The lines of `top.mcu` due at or before `end`.
    fn lines_until(bench: &Bench, end: u64) -> Vec<(u64, String)> {
        bench.lines("top.mcu").into_iter().filter(|(due, _)| *due <= end).collect()
    }

    /// The drive changes of pad 0 of `top.mcu` at or before `end`, without the initial `released` at 0.
    fn drive_until(bench: &Bench, end: u64) -> Vec<(u64, u8)> {
        bench.drive("top.mcu", 0).into_iter().filter(|(at, code)| *at <= end && (*at, *code) != (0, 2)).collect()
    }

    /// A bench of `F` run as a transient up to `end`.
    fn run<F: Sketch>(end: u64) -> Bench {
        let mut bench = Bench::of::<F>();
        bench.start(true).expect("the transient starts");
        bench.run_until(end).expect("the transient runs");
        bench
    }
}

#[test]
fn setup_once_then_loop_until_the_end() {
    let bench = Expect::run::<Passes>(10_000);
    // A pass is a line (10), 1 µs (1000) and the loop's cost (3): passes at 13 + 1013·k up to the end.
    let mut expected = vec![(0, "setup".to_string())];
    expected.extend((0..10).map(|pass| (13 + 1_013 * pass, format!("pass {pass}"))));
    assert_eq!(Expect::lines_until(&bench, 10_000), expected);
}

#[test]
fn firmware_time_starts_at_zero_in_resolution_ticks() {
    let bench = Expect::run::<Clocked>(10_000);
    // The question at 0 reads 0 and returns at 10; 5 µs later (5010) the second reads 5; the line is written at 5020.
    assert_eq!(Expect::lines_until(&bench, 10_000), [(5_020, "0 5".to_string())]);
}

#[test]
fn a_call_acts_at_t_and_returns_at_t_plus_call_cost() {
    let bench = Expect::run::<Calls>(1_000);
    assert_eq!(Expect::drive_until(&bench, 1_000), [(0, 0), (10, 1), (20, 0), (30, 1)]);
}

#[test]
fn delay_returns_at_t_plus_d_rounded_up() {
    let bench = Expect::run::<Delays>(2_000);
    // At 1 ns per tick: low at 0, high at 10 + 9, low 10 after it plus 1 µs.
    assert_eq!(Expect::drive_until(&bench, 2_000), [(0, 0), (19, 1), (1_029, 0)]);
    // At 4 ns per tick a write is 3 ticks (10 ns rounded up) and 9 ns is 3 ticks (2.25 rounded up): high at 3 + 3, low at
    // 6 + 3 + 250.
    let mut coarse = Bench::at(4e-9, vec![Core::of::<Delays>("top.mcu", &[]).expect("the core creates")]);
    coarse.start(true).expect("the transient starts");
    coarse.run_until(1_000).expect("the transient runs");
    assert_eq!(Expect::drive_until(&coarse, 1_000), [(0, 0), (6, 1), (259, 0)]);
}

#[test]
fn next_loop_starts_at_loop_cost_after_return() {
    let bench = Expect::run::<Pulses>(200);
    // Low at 0, returns at 10; each pass is high at t, low at t + 10, returns at t + 20, the next at t + 23.
    let mut expected = vec![(0, 0)];
    for pass in 0..9 {
        let start = 13 + 23 * pass;
        expected.extend([(start, 1), (start + 10, 0)]);
    }
    expected.retain(|(at, _)| *at <= 200);
    assert_eq!(Expect::drive_until(&bench, 200), expected);
}

#[test]
fn an_output_lands_at_its_firmware_time_ahead_of_the_solver() {
    let bench = Expect::run::<Pulses>(200);
    let commits = bench.commits_through("top.mcu", McuShape::get().pins.sites.drive.position());
    // The first reaction, at 0, runs the firmware up to its horizon: the high of the second pass (36) is committed at 0 and
    // lands at 36.
    assert!(commits.contains(&(0, 36)), "{commits:?}");
    assert!(Expect::drive_until(&bench, 200).contains(&(36, 1)));
    assert!(commits.iter().any(|(made, due)| due > made), "outputs are committed ahead of the solver");
}

#[test]
fn setup_without_hal_call_starts_loop_at_loop_cost() {
    let bench = Expect::run::<Idle>(1_000);
    assert_eq!(Expect::drive_until(&bench, 1_000), [(3, 0), (13, 1)]);
}

#[test]
fn a_firmware_panic_faults_naming_the_instance_and_the_time_in_seconds() {
    let mut bench = Bench::of::<Overload>();
    bench.start(true).expect("the transient starts");
    match bench.run_until(10_000) {
        Err(DigitalError::Fault { code, message, tick, instance }) => {
            assert_eq!((code, tick, instance.as_str()), (McuFault::FIRMWARE, 5_000, "top.mcu"));
            assert_eq!(message, "the firmware panicked at t = 5e-6 s: overload on the output");
        }
        other => panic!("expected the firmware's fault, got {other:?}"),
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
