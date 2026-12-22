//! Create, start and stop: the params `create` refuses, the start of each analysis (a transient starts the
//! firmware from `setup`, any other analysis holds the initial outputs), a cost under one tick, and two instances.

use std::fmt::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

use piperine_digital_solver::error::DigitalError;
use piperine_mcu::device::PanicStrategy;
use piperine_mcu::firmware::Firmware;
use piperine_mcu::mcu::Mcu;
use piperine_mcu::reaction::McuFault;
use piperine_mcu::serial::Serial;

use crate::bench::{Bench, Core};

/// Prints `setup`, then `pass n` and a delay of 1 µs at each pass.
struct Greeter {
    /// The serial line.
    serial: Serial,
    /// The passes so far.
    passes: u32,
}

impl Firmware for Greeter {
    fn setup(mcu: &mut Mcu) -> Greeter {
        let mut serial = mcu.serial();
        writeln!(serial, "setup").expect("a serial line is written");
        Greeter { serial, passes: 0 }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        writeln!(self.serial, "pass {}", self.passes).expect("a serial line is written");
        self.passes += 1;
        mcu.delay_us(1);
    }
}

/// Drives pad 0 high, pulls pad 1 up, writes 100 to DAC 0 and prints a line in `setup`; then waits.
struct Driver;

impl Firmware for Driver {
    fn setup(mcu: &mut Mcu) -> Driver {
        use piperine_mcu::analog::AnalogOutput;
        use piperine_mcu::embedded_hal::digital::OutputPin;
        mcu.output(0).set_high().expect("a pad drives");
        let _input = mcu.input(1, piperine_mcu::digital::Pull::Up);
        mcu.dac(0).write(100).expect("100 is a DAC code");
        writeln!(mcu.serial(), "driven").expect("a serial line is written");
        Driver
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        mcu.delay_us(1);
    }
}

/// Prints its thread in `setup`, then `n = k` at each pass, `k` counted in its own state.
struct Counter {
    /// The serial line.
    serial: Serial,
    /// The passes so far.
    count: u32,
}

impl Firmware for Counter {
    fn setup(mcu: &mut Mcu) -> Counter {
        let mut serial = mcu.serial();
        writeln!(serial, "{:?}", std::thread::current().id()).expect("a serial line is written");
        Counter { serial, count: 0 }
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        writeln!(self.serial, "n = {}", self.count).expect("a serial line is written");
        self.count += 1;
        mcu.delay_us(1);
    }
}

/// The `Parked` firmware values dropped so far: a stop unwinds the firmware thread, which drops its state.
static PARKED_DROPS: AtomicUsize = AtomicUsize::new(0);

/// Waits 1 µs a pass and counts its own drop in `PARKED_DROPS`.
struct Parked;

impl Firmware for Parked {
    fn setup(_mcu: &mut Mcu) -> Parked {
        Parked
    }

    fn loop_once(&mut self, mcu: &mut Mcu) {
        mcu.delay_us(1);
    }
}

impl Drop for Parked {
    fn drop(&mut self) {
        PARKED_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

/// Reads of a bench the tests compare.
struct Seen;

impl Seen {
    /// The lines of `path` due at or before `end`.
    fn lines_until(bench: &Bench, path: &str, end: u64) -> Vec<(u64, String)> {
        bench.lines(path).into_iter().filter(|(due, _)| *due <= end).collect()
    }

    /// The message and instance of the fault an analysis ended with.
    fn fault(result: Result<(), DigitalError>) -> (u32, String, String) {
        match result {
            Err(DigitalError::Fault { code, message, instance, .. }) => (code, message, instance),
            other => panic!("expected a device fault, got {other:?}"),
        }
    }
}

#[test]
fn cost_under_one_tick_faults_naming_param_and_resolution() {
    for param in ["call_cost", "loop_cost"] {
        let core = Core::of::<Greeter>("top.mcu", &[(param, 0.5e-9)]).expect("half a nanosecond is positive: create takes it");
        let mut bench = Bench::with(vec![core]);
        let (code, message, instance) = Seen::fault(bench.start(true));
        assert_eq!((code, instance.as_str()), (McuFault::TIMING, "top.mcu"), "{param}: the fault of the core, at the start");
        assert!(message.contains(&format!("`{param}`")) && message.contains("5e-10 s") && message.contains("resolution 1e-9 s"), "{param}: {message}");
        assert!(bench.lines("top.mcu").is_empty(), "{param}: the firmware never ran");
    }
}

#[test]
fn a_resolution_with_no_exact_ratio_faults_naming_the_unit() {
    // At 1e-23 s per tick a millisecond is 10^20 ticks: no exact ratio in 64 bits, so the run is refused.
    let core = Core::of::<Greeter>("top.mcu", &[]).expect("the defaults create");
    let mut bench = Bench::at(1e-23, vec![core]);
    let (code, message, instance) = Seen::fault(bench.start(true));
    assert_eq!((code, instance.as_str()), (McuFault::TIMING, "top.mcu"), "the fault of the core, at the start");
    assert!(message.contains("resolution 1e-23 s") && message.contains("ticks per ms"), "{message}");
    assert!(bench.lines("top.mcu").is_empty(), "the firmware never ran");
}

#[test]
fn each_transient_restarts_from_setup() {
    let mut bench = Bench::of::<Greeter>();
    bench.start(true).expect("the first transient starts");
    bench.run_until(3_000).expect("the first transient runs");
    let first = Seen::lines_until(&bench, "top.mcu", 3_000);
    // `setup` at 0 returns at 10; the loop starts 3 later, and each pass is a line (10) and 1 µs (1000) then 3.
    let expected: Vec<(u64, String)> =
        [(0, "setup"), (13, "pass 0"), (1_026, "pass 1"), (2_039, "pass 2")].iter().map(|(at, text)| (*at, text.to_string())).collect();
    assert_eq!(first, expected);
    bench.start(true).expect("the second transient starts");
    bench.run_until(3_000).expect("the second transient runs");
    assert_eq!(Seen::lines_until(&bench, "top.mcu", 3_000), expected, "setup again at 0, with a new state counting from 0");
}

#[test]
fn a_new_analysis_or_the_end_of_the_session_stops_and_joins_the_earlier_thread() {
    let drops = || PARKED_DROPS.load(Ordering::SeqCst);
    let mut bench = Bench::of::<Parked>();
    bench.start(true).expect("the first transient starts");
    bench.run_until(3_000).expect("the first transient runs");
    assert_eq!(drops(), 0, "the end of a transient leaves its firmware parked at its last wait");
    // the start of the next analysis returns only once the earlier thread has unwound, dropping its state, and joined
    bench.start(false).expect("an operating point starts");
    assert_eq!(drops(), 1, "a new analysis stops and joins the thread of the transient before it");
    bench.run_until(3_000).expect("the operating point runs");
    bench.start(true).expect("the second transient starts");
    assert_eq!(drops(), 1, "an operating point runs no firmware: nothing more to stop");
    bench.run_until(3_000).expect("the second transient runs");
    drop(bench);
    assert_eq!(drops(), 2, "the end of the session stops and joins the thread of the last transient");
}

#[test]
fn non_transient_analysis_holds_initial_outputs() {
    let mut bench = Bench::of::<Driver>();
    let holds_initial = |bench: &Bench, what: &str| {
        for pin in 0..16 {
            assert_eq!(bench.element("top.mcu.drive", pin), [2], "{what}: pad {pin} released");
            assert_eq!(bench.element("top.mcu.pull", pin), [0], "{what}: pad {pin} with no pull");
        }
        for channel in 0..2 {
            assert_eq!(bench.element("top.mcu.dac_code", channel), [0, 0, 0, 0], "{what}: DAC {channel} at 0");
        }
        assert!(bench.commits("top.mcu").is_empty(), "{what}: the core commits nothing");
        assert!(bench.lines("top.mcu").is_empty(), "{what}: and prints nothing");
    };
    bench.start(false).expect("an operating point starts");
    bench.run_until(5_000).expect("and runs");
    holds_initial(&bench, "before any transient");
    bench.start(true).expect("a transient starts");
    bench.run_until(5_000).expect("and runs");
    assert_eq!(bench.element("top.mcu.drive", 0), [1], "the transient runs the firmware: pad 0 high");
    assert_eq!(bench.element("top.mcu.pull", 1), [1], "pad 1 pulled up");
    assert_eq!(bench.element("top.mcu.dac_code", 0), 100u32.to_le_bytes(), "DAC 0 at 100");
    bench.start(false).expect("an operating point after the transient starts");
    bench.run_until(5_000).expect("and runs");
    holds_initial(&bench, "after a transient");
}

#[test]
fn abort_build_check_faults_at_create() {
    assert_eq!(PanicStrategy::of_this_build(), PanicStrategy::Unwind, "the tests unwind");
    assert!(PanicStrategy::Unwind.check().is_ok());
    let refused = PanicStrategy::Abort.check().expect_err("an abort build is refused");
    assert_eq!(refused.code, McuFault::BUILD);
    assert!(
        refused.message.contains("panic = \"abort\"") && refused.message.contains("would abort the simulator") && refused.message.contains("panic = \"unwind\""),
        "{}",
        refused.message
    );
    assert!(Core::of::<Greeter>("top.mcu", &[]).is_ok(), "this build creates");
}

#[test]
fn non_finite_or_non_positive_param_faults_naming_it() {
    for param in ["call_cost", "loop_cost", "lookahead", "watchdog"] {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1e-6] {
            let Err(refused) = Core::of::<Greeter>("top.mcu", &[(param, value)]) else { panic!("{param} = {value}: create refuses it") };
            assert_eq!(refused.code, McuFault::TIMING, "{param} = {value}");
            assert!(refused.message.contains(&format!("`{param}` must be finite and positive")), "{param} = {value}: {}", refused.message);
        }
    }
}

#[test]
fn two_instances_run_their_own_threads() {
    let cores = vec![Core::of::<Counter>("a.mcu", &[]).expect("a creates"), Core::of::<Counter>("b.mcu", &[]).expect("b creates")];
    let mut bench = Bench::with(cores);
    bench.start(true).expect("the transient starts");
    bench.run_until(3_000).expect("the transient runs");
    let (a, b) = (Seen::lines_until(&bench, "a.mcu", 3_000), Seen::lines_until(&bench, "b.mcu", 3_000));
    assert_ne!(a[0].1, b[0].1, "each core runs its firmware on its own thread");
    let counts = |lines: &[(u64, String)]| lines[1..].to_vec();
    let expected: Vec<(u64, String)> = [(13, "n = 0"), (1_026, "n = 1"), (2_039, "n = 2")].iter().map(|(at, text)| (*at, text.to_string())).collect();
    assert_eq!(counts(&a), expected, "a counts in its own state");
    assert_eq!(counts(&b), expected, "and b in its own");
}
