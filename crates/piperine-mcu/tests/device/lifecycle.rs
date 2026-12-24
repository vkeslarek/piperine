//! The lifecycle of a core: what `create` refuses, the start of each analysis (a transient starts the firmware from `setup`,
//! any other analysis holds the initial outputs), the stop, and two cores of one firmware.

use std::fmt::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

use piperine_digital_solver::error::DigitalError;
use piperine_embedded::configuration::Pull;
use piperine_embedded::description::ChipDescription;
use piperine_embedded::hal::delay::DelayNs;
use piperine_mcu::device::PanicStrategy;
use piperine_mcu::peripheral::DriveCode;
use piperine_mcu::reaction::McuFault;
use piperine_mcu::serial::Console;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::sketch::Sketch;
use piperine_mcu::tick::CallKind;

use crate::bench::{Bench, CHIP, Core};
use crate::kernel::KernelCalls;

/// Prints `setup`, then `pass n` and a delay of 1 µs at each pass.
struct Greeter {
    /// The console.
    console: Console,
    /// The passes so far.
    passes: u32,
}

impl Sketch for Greeter {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> Greeter {
        let mut console = chip.console();
        writeln!(console, "setup").expect("a line cannot fail");
        Greeter { console, passes: 0 }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        writeln!(self.console, "pass {}", self.passes).expect("a line cannot fail");
        self.passes += 1;
        chip.delay_us(1);
    }
}

/// Drives pad 0 high, pulls pad 1 up, puts 100 on the DAC channel 0 and prints a line in `setup`; then waits.
struct Driver;

impl Sketch for Driver {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> Driver {
        KernelCalls::drive(chip.clock(), 0, DriveCode::High, 0);
        chip.clock().on_bus(|bus| {
            bus.pull(KernelCalls::pad(1), Pull::Up, bus.now());
            bus.output(0, 100, bus.now());
        });
        writeln!(chip.console(), "driven").expect("a line cannot fail");
        Driver
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        chip.delay_us(1);
    }
}

/// Prints its thread in `setup`, then `n = k` at each pass, `k` counted in its own state.
struct Counter {
    /// The console.
    console: Console,
    /// The passes so far.
    count: u32,
}

impl Sketch for Counter {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> Counter {
        let mut console = chip.console();
        writeln!(console, "{:?}", std::thread::current().id()).expect("a line cannot fail");
        Counter { console, count: 0 }
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        writeln!(self.console, "n = {}", self.count).expect("a line cannot fail");
        self.count += 1;
        chip.delay_us(1);
    }
}

/// The `Parked` firmware values dropped so far: a stop unwinds the firmware thread, which drops its state.
static PARKED_DROPS: AtomicUsize = AtomicUsize::new(0);

/// Waits 1 µs a pass and counts its own drop in `PARKED_DROPS`.
struct Parked;

impl Sketch for Parked {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(_chip: &mut Simulated) -> Parked {
        Parked
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        chip.delay_us(1);
    }
}

impl Drop for Parked {
    fn drop(&mut self) {
        PARKED_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

/// Drives pad 0 low, high, low and high, a write after the other, then waits.
struct FourWrites;

impl Sketch for FourWrites {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn setup(chip: &mut Simulated) -> FourWrites {
        for code in [DriveCode::Low, DriveCode::High, DriveCode::Low, DriveCode::High] {
            KernelCalls::drive(chip.clock(), 0, code, 0);
            chip.clock().call(CallKind::PinWrite);
        }
        FourWrites
    }

    fn loop_once(&mut self, chip: &mut Simulated) {
        chip.delay_ms(1);
    }
}

/// Reads of a bench the tests compare.
struct Seen;

impl Seen {
    /// The lines of `path` due at or before `end`.
    fn lines_until(bench: &Bench, path: &str, end: u64) -> Vec<(u64, String)> {
        bench.lines(path).into_iter().filter(|(due, _)| *due <= end).collect()
    }

    /// The code, the message and the instance of the fault an analysis ended with.
    fn fault(result: Result<(), DigitalError>) -> (u32, String, String) {
        match result {
            Err(DigitalError::Fault { code, message, instance, .. }) => (code, message, instance),
            other => panic!("expected a device fault, got {other:?}"),
        }
    }
}

#[test]
fn a_call_takes_one_tick_at_a_resolution_coarser_than_its_cost() {
    // At 100 ns per tick a write (10 ns) and a pass (3 ns) are under a tick; each takes one, so no two calls share an instant.
    let mut bench = Bench::at(1e-7, vec![Core::of::<FourWrites>("top.mcu", &[]).expect("the core creates")]);
    bench.start(true).expect("the transient starts");
    bench.run_until(100).expect("the transient runs");
    let mut drive = bench.drive("top.mcu", 0);
    drive.retain(|(at, code)| (*at, *code) != (0, 2));
    assert_eq!(drive, [(0, 0), (1, 1), (2, 0), (3, 1)]);
}

#[test]
fn a_resolution_with_no_exact_ratio_faults_naming_the_unit() {
    // At 1e-23 s per tick a millisecond is 10^20 ticks: no exact ratio in 64 bits, so the run is refused.
    let mut bench = Bench::at(1e-23, vec![Core::of::<Greeter>("top.mcu", &[]).expect("the defaults create")]);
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
        for pin in 0..64 {
            for (port, initial) in [("drive", 2), ("pull", 0), ("sense", 1), ("watch", 0)] {
                assert_eq!(bench.element(&format!("top.mcu.{port}"), pin), [initial], "{what}: `{port}` of pad {pin}");
            }
        }
        for channel in 0..4 {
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
    for param in ["lookahead", "watchdog"] {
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
    let expected: Vec<(u64, String)> = [(13, "n = 0"), (1_026, "n = 1"), (2_039, "n = 2")].iter().map(|(at, text)| (*at, text.to_string())).collect();
    assert_eq!(a[1..], expected, "a counts in its own state");
    assert_eq!(b[1..], expected, "and b in its own");
}
