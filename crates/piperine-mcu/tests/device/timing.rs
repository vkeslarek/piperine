//! The timing of the reaction `run` (1 ns per tick; `call_cost` 10 ticks, `loop_cost` 3, `lookahead` 100): when a
//! call, a delay, the next pass of the loop, an output, a read and a PWM edge land, how far the firmware runs ahead,
//! and that two runs are the same, bit for bit.

use std::fmt::Write;

use piperine_mcu::analog::AnalogInput;
use piperine_mcu::channels::{AdcChannel, PwmPin};
use piperine_mcu::digital::{InputPin, OutputPin, Pull};
use piperine_mcu::embedded_hal::delay::DelayNs;
use piperine_mcu::embedded_hal::digital::{InputPin as _, OutputPin as _};
use piperine_mcu::embedded_hal::pwm::SetDutyCycle;
use piperine_mcu::firmware::Firmware;
use piperine_mcu::mcu::Mcu;
use piperine_mcu::serial::Serial;
use piperine_mcu::shape::McuShape;

use crate::bench::{Bench, Core};

/// The lookahead of the bench's cores, in ticks.
const LOOKAHEAD: u64 = 100;

/// Prints `setup`, then `pass n` and waits 1 µs at each pass.
struct Passes {
    /// The serial line.
    serial: Serial,
    /// The passes so far.
    passes: u32,
}

impl Firmware for Passes {
    fn setup(mcu: &mut Mcu) -> Passes {
        let mut serial = mcu.serial();
        writeln!(serial, "setup").expect("a serial line is written");
        Passes { serial, passes: 0 }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        writeln!(self.serial, "pass {}", self.passes).expect("a serial line is written");
        self.passes += 1;
        mcu.delay_us(1);
    }
}

/// Reads its time at 0, waits 5 µs, reads it again in µs and prints both.
struct Clocked;

impl Firmware for Clocked {
    fn setup(mcu: &mut Mcu) -> Clocked {
        let start = mcu.now_seconds();
        mcu.delay_us(5);
        let micros = mcu.micros();
        writeln!(mcu.serial(), "{start:e} {micros}").expect("a serial line is written");
        Clocked
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        mcu.delay_ms(1);
    }
}

/// Takes pad 0 and writes it high, low and high in `setup`, one call after the other.
struct Calls;

impl Firmware for Calls {
    fn setup(mcu: &mut Mcu) -> Calls {
        let mut pin = mcu.output(0);
        pin.set_high().expect("a write cannot fail");
        pin.set_low().expect("a write cannot fail");
        pin.set_high().expect("a write cannot fail");
        Calls
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        mcu.delay_ms(1);
    }
}

/// Takes pad 0, waits 9 ns, writes it high, waits 1 µs, writes it low.
struct Delays;

impl Firmware for Delays {
    fn setup(mcu: &mut Mcu) -> Delays {
        let mut pin = mcu.output(0);
        mcu.delay_ns(9);
        pin.set_high().expect("a write cannot fail");
        mcu.delay_us(1);
        pin.set_low().expect("a write cannot fail");
        Delays
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        mcu.delay_ms(1);
    }
}

/// Pulses pad 0 at each pass: high, then low, no delay.
struct Pulses {
    /// Pad 0.
    pin: OutputPin,
}

impl Firmware for Pulses {
    fn setup(mcu: &mut Mcu) -> Pulses {
        Pulses { pin: mcu.output(0) }
    }

    fn loop_once(&mut self, _mcu: &mut Mcu) {
        self.pin.set_high().expect("a write cannot fail");
        self.pin.set_low().expect("a write cannot fail");
    }
}

/// Reads pad 3 at each pass, prints the level, waits 50 ns.
struct Reader {
    /// Pad 3.
    input: InputPin,
    /// The serial line.
    serial: Serial,
}

impl Firmware for Reader {
    fn setup(mcu: &mut Mcu) -> Reader {
        Reader { input: mcu.input(3, Pull::Floating), serial: mcu.serial() }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        let high = self.input.is_high().expect("the level is known");
        writeln!(self.serial, "{}", u8::from(high)).expect("a serial line is written");
        mcu.delay_ns(50);
    }
}

/// Reads ADC 2 at each pass, prints the code, waits 100 ns.
struct Sampler {
    /// ADC channel 2.
    adc: AdcChannel,
    /// The serial line.
    serial: Serial,
}

impl Firmware for Sampler {
    fn setup(mcu: &mut Mcu) -> Sampler {
        Sampler { adc: mcu.adc(2), serial: mcu.serial() }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        let code = self.adc.read().expect("the code is in range");
        writeln!(self.serial, "{code}").expect("a serial line is written");
        mcu.delay_ns(100);
    }
}

/// A PWM of 10 MHz (100 ticks) on pad 5 at a quarter duty from 10, then a long wait.
struct Wave {
    /// The PWM pad.
    _pwm: PwmPin,
}

impl Firmware for Wave {
    fn setup(mcu: &mut Mcu) -> Wave {
        let mut pwm = mcu.pwm(5, 1e7);
        pwm.set_duty_cycle_fraction(1, 4).expect("a duty write cannot fail");
        Wave { _pwm: pwm }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        mcu.delay_ms(1);
    }
}

/// Makes no call in `setup`; its first pass takes pad 0 and writes it high.
struct Idle {
    /// Pad 0, once the loop took it.
    pin: Option<OutputPin>,
}

impl Firmware for Idle {
    fn setup(_mcu: &mut Mcu) -> Idle {
        Idle { pin: None }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        if self.pin.is_none() {
            let mut pin = mcu.output(0);
            pin.set_high().expect("a write cannot fail");
            self.pin = Some(pin);
        }
        mcu.delay_ms(1);
    }
}

/// Everything at once: a PWM, a pulse, a digital read, an ADC read and a line at each pass.
struct Busy {
    /// Pad 0.
    pin: OutputPin,
    /// Pad 3.
    input: InputPin,
    /// ADC channel 1.
    adc: AdcChannel,
    /// The PWM on pad 5.
    _pwm: PwmPin,
    /// The serial line.
    serial: Serial,
}

impl Firmware for Busy {
    fn setup(mcu: &mut Mcu) -> Busy {
        let mut pwm = mcu.pwm(5, 3e6);
        pwm.set_duty_cycle_percent(30).expect("a duty write cannot fail");
        Busy { pin: mcu.output(0), input: mcu.input(3, Pull::Down), adc: mcu.adc(1), _pwm: pwm, serial: mcu.serial() }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        self.pin.set_high().expect("a write cannot fail");
        let high = self.input.is_high().expect("the level is known");
        let code = self.adc.read().expect("the code is in range");
        writeln!(self.serial, "{} {code} {}", u8::from(high), mcu.micros()).expect("a serial line is written");
        self.pin.set_low().expect("a write cannot fail");
        mcu.delay_ns(77);
    }
}

/// The expectations the tests build.
struct Expect;

impl Expect {
    /// Lines from `(tick, text)` pairs.
    fn lines(lines: &[(u64, &str)]) -> Vec<(u64, String)> {
        lines.iter().map(|(at, text)| (*at, text.to_string())).collect()
    }

    /// The lines of `top.mcu` due at or before `end`.
    fn lines_until(bench: &Bench, end: u64) -> Vec<(u64, String)> {
        bench.lines("top.mcu").into_iter().filter(|(due, _)| *due <= end).collect()
    }

    /// The drive changes of pad `pin` of `top.mcu` at or before `end`, without the initial `released` at 0.
    fn drive_until(bench: &Bench, pin: u64, end: u64) -> Vec<(u64, u8)> {
        bench.drive("top.mcu", pin).into_iter().filter(|(at, code)| *at <= end && !(*at == 0 && *code == 2)).collect()
    }

    /// A bench of `F` run as a transient up to `end`.
    fn run<F: Firmware>(end: u64) -> Bench {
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
    // `now_seconds` at 0 reads 0; 5 µs later (5010) `micros` reads 5; the line is written at 5020.
    assert_eq!(Expect::lines_until(&bench, 10_000), Expect::lines(&[(5_020, "0e0 5")]));
}

#[test]
fn a_call_acts_at_t_and_returns_at_t_plus_call_cost() {
    let bench = Expect::run::<Calls>(1_000);
    assert_eq!(Expect::drive_until(&bench, 0, 1_000), vec![(0, 0), (10, 1), (20, 0), (30, 1)]);
}

#[test]
fn delay_returns_at_t_plus_d_rounded_up() {
    let bench = Expect::run::<Delays>(2_000);
    // At 1 ns per tick: taken at 0, high at 10 + 9, low 10 after it plus 1 µs.
    assert_eq!(Expect::drive_until(&bench, 0, 2_000), vec![(0, 0), (19, 1), (1_029, 0)]);
    // At 4 ns per tick (`loop_cost` 4 ns, one tick) a call is 3 ticks (10 ns rounded up) and 9 ns is 3 ticks (2.25
    // rounded up): high at 3 + 3, low at 6 + 3 + 250.
    let mut coarse = Bench::at(4e-9, vec![Core::of::<Delays>("top.mcu", &[("loop_cost", 4e-9)]).expect("the core creates")]);
    coarse.start(true).expect("the transient starts");
    coarse.run_until(1_000).expect("the transient runs");
    assert_eq!(Expect::drive_until(&coarse, 0, 1_000), vec![(0, 0), (6, 1), (259, 0)]);
}

#[test]
fn next_loop_starts_at_loop_cost_after_return() {
    let bench = Expect::run::<Pulses>(200);
    // Taken at 0, returns at 10; each pass is high at t, low at t + 10, returns at t + 20, the next at t + 23.
    let mut expected = vec![(0, 0)];
    for pass in 0..9 {
        let start = 13 + 23 * pass;
        expected.extend([(start, 1), (start + 10, 0)]);
    }
    expected.retain(|(at, _)| *at <= 200);
    assert_eq!(Expect::drive_until(&bench, 0, 200), expected);
}

#[test]
fn an_output_lands_at_its_firmware_time_ahead_of_the_solver() {
    let bench = Expect::run::<Pulses>(200);
    let drive = McuShape::get().pins.sites.drive.position();
    let commits = bench.commits_through("top.mcu", drive);
    // The first reaction, at 0, runs the firmware up to its horizon: the high of the second pass (36) is
    // committed at 0 and lands at 36.
    assert!(commits.contains(&(0, 36)), "{commits:?}");
    assert!(Expect::drive_until(&bench, 0, 200).contains(&(36, 1)));
    assert!(commits.iter().any(|(made, due)| due > made), "outputs are committed ahead of the solver");
}

#[test]
fn digital_read_sees_the_level_of_its_microstep() {
    let mut bench = Bench::of::<Reader>();
    bench.start(true).expect("the transient starts");
    // Reads at 13 + 73·k: pad 3 goes high at 86, the instant of the second read, and low at 100.
    bench.set_level("top.mcu", 3, 1, 86);
    bench.set_level("top.mcu", 3, 0, 100);
    bench.run_until(200).expect("the transient runs");
    assert_eq!(Expect::lines_until(&bench, 200), Expect::lines(&[(23, "0"), (96, "1"), (169, "0")]));
}

#[test]
fn adc_reply_answers_the_pending_read() {
    let bench = Expect::run::<Sampler>(500);
    // The echo answers with the tick of the read: reads at 13 + 123·k, each line 10 later.
    assert_eq!(Expect::lines_until(&bench, 500), Expect::lines(&[(23, "13"), (146, "136"), (269, "259"), (392, "382")]));
    let requests = bench.element("top.mcu.adc_request", 2);
    assert_eq!(requests, 4u32.to_le_bytes(), "one request per read, sent at its instant: the fifth read, at 505, is after the end");
}

#[test]
fn run_ahead_is_bounded_by_lookahead() {
    let bench = Expect::run::<Pulses>(2_000);
    let sites = McuShape::get().pins.sites;
    let drive = bench.commits_through("top.mcu", sites.drive.position());
    assert!(drive.len() > 100, "the firmware ran through the window");
    let furthest = drive.iter().map(|(made, due)| due - made).max().unwrap_or(0);
    assert!(furthest <= LOOKAHEAD, "an output committed {furthest} ticks ahead of the solver");
    // A wake is at the instant the firmware passed its horizon: at most one call past it.
    let wakes = bench.commits_through("top.mcu", sites.wake.position());
    assert!(wakes.iter().all(|(made, due)| due - made <= LOOKAHEAD + 10), "{wakes:?}");
    assert!(Expect::drive_until(&bench, 0, 2_000).last().is_some_and(|(at, _)| *at > 1_900), "the firmware kept running to the end");
}

#[test]
fn pwm_edges_are_committed_up_to_the_next_wake() {
    let bench = Expect::run::<Wave>(1_000);
    // Taken at 0 (duty 0: low), the quarter duty from 10: high at 10 + 100·k, low at 35 + 100·k.
    let mut expected = vec![(0, 0)];
    for period in 0..10 {
        expected.extend([(10 + 100 * period, 1), (35 + 100 * period, 0)]);
    }
    assert_eq!(Expect::drive_until(&bench, 5, 1_000), expected);
    let drive = bench.commits_through("top.mcu", McuShape::get().pins.sites.drive.position());
    assert!(drive.iter().all(|(made, due)| due - made <= LOOKAHEAD), "edges are committed in windows: {drive:?}");
}

#[test]
fn setup_without_hal_call_starts_loop_at_loop_cost() {
    let bench = Expect::run::<Idle>(1_000);
    assert_eq!(Expect::drive_until(&bench, 0, 1_000), vec![(3, 0), (13, 1)]);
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

/// Waits 5 µs in `setup`, then panics.
struct Overload;

impl Firmware for Overload {
    fn setup(mcu: &mut Mcu) -> Overload {
        mcu.delay_us(5);
        panic!("overload on the output");
    }

    fn loop_once(&mut self, _mcu: &mut Mcu) {}
}

#[test]
fn a_firmware_panic_faults_naming_the_instance_and_the_time_in_seconds() {
    let mut bench = Bench::of::<Overload>();
    bench.start(true).expect("the transient starts");
    match bench.run_until(10_000) {
        Err(piperine_digital_solver::error::DigitalError::Fault { code, message, tick, instance }) => {
            assert_eq!((code, tick, instance.as_str()), (piperine_mcu::reaction::McuFault::FIRMWARE, 5_000, "top.mcu"));
            assert_eq!(message, "the firmware panicked at t = 5e-6 s: overload on the output");
        }
        other => panic!("expected the firmware's fault, got {other:?}"),
    }
}
