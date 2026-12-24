//! Interrupts, critical sections, polled calls and futures: when a handler or a task runs, by the tick.
//!
//! The causes are peripherals of the tests (`TimedSources`, `TimedDrives`), so each instant is written in its test. The bench's
//! chip takes 10 ticks a call of the hardware, a poll too, and its lookahead is 100 ticks.

use std::cell::RefCell;
use std::fmt::Write;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use piperine_embedded::chip::ProvidesInterrupts;
use piperine_embedded::configuration::Edge;
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_mcu::clock::FirmwareClock;
use piperine_mcu::executor::TaskSet;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::peripheral::{Attention, DriveCode, PadIndex, Peripheral, PeripheralBus};
use piperine_mcu::serial::Console;
use piperine_mcu::shape::McuShape;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::tick::{CallKind, Tick};

use crate::bench::{Bench, CHIP, Core};

/// The first three causes of the tests: the ends of three timers.
const SOURCES: [InterruptSource; 3] = [InterruptSource::Timer(CHIP.timer(0)), InterruptSource::Timer(CHIP.timer(1)), InterruptSource::Timer(CHIP.timer(2))];

/// A peripheral that raises interrupts at instants of the test, given in increasing order.
struct TimedSources(Vec<(u64, InterruptSource)>);

impl TimedSources {
    /// Attaches the peripheral to `clock`, its first instant asked for.
    fn attach(clock: &FirmwareClock, causes: &[(u64, InterruptSource)]) {
        clock.attach(TimedSources(causes.to_vec()));
        clock.touch();
    }
}

impl Peripheral for TimedSources {
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        while let Some((at, source)) = self.0.first().copied() {
            if Tick(at) > bus.now() {
                return Attention::at(Tick(at));
            }
            bus.raise(source);
            self.0.remove(0);
        }
        Attention::IDLE
    }
}

/// A peripheral that drives pad 0 at instants of the test, each at its instant: what a circuit does to a pad tied to it.
struct TimedDrives(Vec<(u64, DriveCode)>);

impl TimedDrives {
    /// Attaches the peripheral to `clock`, its first instant asked for.
    fn attach(clock: &FirmwareClock, drives: &[(u64, DriveCode)]) {
        clock.attach(TimedDrives(drives.to_vec()));
        clock.touch();
    }
}

impl Peripheral for TimedDrives {
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        while let Some((at, code)) = self.0.first().copied() {
            if Tick(at) > bus.now() {
                return Attention::at(Tick(at));
            }
            bus.drive(PadIndex::of(PinId(0)), code, bus.now());
            self.0.remove(0);
        }
        Attention::IDLE
    }
}

/// What a firmware of a test did, each with its tick, printed at its end.
#[derive(Clone)]
struct Diary {
    /// The firmware's clock.
    clock: Rc<FirmwareClock>,
    /// The lines.
    lines: Rc<RefCell<Vec<String>>>,
}

impl Diary {
    /// An empty diary of the firmware on `chip`.
    fn of(chip: &Simulated) -> Diary {
        Diary { clock: Rc::clone(chip.clock()), lines: Rc::default() }
    }

    /// Notes `what` at the firmware time.
    fn note(&self, what: &str) {
        self.lines.borrow_mut().push(format!("{what} at {}", self.clock.now().0));
    }

    /// Makes each of `sources` note the name beside it, and enables it.
    fn enable(&self, chip: &mut Simulated, sources: &[(InterruptSource, &'static str)]) {
        for (source, name) in sources.iter().copied() {
            let diary = self.clone();
            chip.interrupts().on_closure(source, move |_| diary.note(name));
            chip.interrupts().enable(source);
        }
    }

    /// Prints the lines.
    fn print(&self, console: &mut Console) {
        for line in self.lines.take() {
            writeln!(console, "{line}").expect("a line cannot fail");
        }
    }

    /// Prints the lines, and idles.
    fn close(self, chip: &mut Simulated) -> ! {
        self.print(&mut chip.console());
        loop {
            chip.delay_ms(1);
        }
    }

    /// What the firmware `F` printed until tick 100 000, its pad 0 tied to its pad 1.
    fn printed<F: SimulatedFirmware>() -> Vec<String> {
        Diary::texts(&Diary::run::<F>())
    }

    /// The bench of the firmware `F` run to tick 100 000, its pad 0 tied to its pad 1.
    fn run<F: SimulatedFirmware>() -> Bench {
        let mut bench = Bench::with(vec![Core::of::<F>("top.mcu", &[]).expect("the core creates").tied(1, 1)]);
        bench.start(true).expect("the transient starts");
        bench.run_until(100_000).expect("the firmware runs");
        bench
    }

    /// The lines printed in `bench`.
    fn texts(bench: &Bench) -> Vec<String> {
        bench.lines("top.mcu").into_iter().map(|(_, text)| text).collect()
    }
}

/// Is served an interrupt during a call and one during a delay.
struct Served;

impl SimulatedFirmware for Served {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        diary.enable(&mut chip, &[(SOURCES[0], "first"), (SOURCES[1], "second")]);
        TimedSources::attach(chip.clock(), &[(15, SOURCES[0]), (50, SOURCES[1])]);
        chip.clock().call(CallKind::Register);
        diary.note("one call");
        chip.clock().call(CallKind::Register);
        diary.note("two calls");
        chip.delay_ns(100);
        diary.note("the delay");
        diary.close(&mut chip)
    }
}

#[test]
fn a_handler_runs_at_the_boundary_or_inside_the_wait() {
    // calls of 10 ticks from 0: the cause at 15 falls in the second one, whose boundary is 20; the cause at 50 falls in the
    // delay from 20 to 120, and is served at 50. The handlers call nothing, so the delay still ends at 120
    assert_eq!(Diary::printed::<Served>(), ["one call at 10", "first at 20", "two calls at 20", "second at 50", "the delay at 120"]);
}

/// Has causes that come twice, that come while a handler runs, and that are dropped before they are served.
struct Coalesced;

impl SimulatedFirmware for Coalesced {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        diary.enable(&mut chip, &[(SOURCES[1], "second"), (SOURCES[2], "third")]);
        let handler = diary.clone();
        chip.interrupts().on_closure(SOURCES[0], move |_| {
            handler.note("first starts");
            handler.clock.interrupts().borrow_mut().enable(SOURCES[2], false);
            handler.clock.call(CallKind::Register);
            handler.note("first ends");
        });
        chip.interrupts().enable(SOURCES[0]);
        let causes = [(12, SOURCES[0]), (13, SOURCES[2]), (14, SOURCES[0]), (25, SOURCES[1]), (26, SOURCES[0])];
        TimedSources::attach(chip.clock(), &causes);
        chip.delay_ns(10);
        chip.clock().call(CallKind::Register);
        chip.delay_ns(100);
        diary.close(&mut chip)
    }
}

#[test]
fn a_cause_is_served_once_and_a_disabled_one_never() {
    // the call from 10 to 20 holds the causes at 12, 13 and 14: one run of the first handler, at 20, which disables the
    // third, pending. The handler's own call goes to 30, so the causes at 25 and 26 wait for its end and are served at 30 in
    // their order; the first one's new run ends at 40
    let expected = ["first starts at 20", "first ends at 30", "second at 30", "first starts at 30", "first ends at 40"];
    assert_eq!(Diary::printed::<Coalesced>(), expected);
}

/// Enables a source and gives it no handler.
struct Unserved;

impl SimulatedFirmware for Unserved {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        chip.interrupts().enable(SOURCES[0]);
        TimedSources::attach(chip.clock(), &[(15, SOURCES[0])]);
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn an_enabled_interrupt_with_no_handler_fails_the_run() {
    let mut bench = Bench::of::<Unserved>();
    let ended = bench.start(true).and_then(|()| bench.run_until(1_000));
    let message = format!("{:?}", ended.expect_err("the interrupt has no handler"));
    assert!(message.contains("came at tick 15, and it has no handler"), "{message}");
}

/// Writes pad 2 five times with no edge enabled and five times with one, then sees the edges of pad 1.
struct Armed;

impl Armed {
    /// Writes pad 2 five times, high first, each a call.
    fn write(clock: &FirmwareClock) {
        for code in [DriveCode::High, DriveCode::Low, DriveCode::High, DriveCode::Low, DriveCode::High] {
            clock.on_bus(|bus| bus.drive(PadIndex::of(PinId(2)), code, bus.now()));
            clock.call(CallKind::PinWrite);
        }
    }
}

impl SimulatedFirmware for Armed {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        TimedDrives::attach(chip.clock(), &[(500, DriveCode::Low), (700, DriveCode::Released), (900, DriveCode::Low)]);
        Armed::write(chip.clock());
        let (falling, rising) = (InterruptSource::Pin(PinId(1), Edge::Falling), InterruptSource::Pin(PinId(1), Edge::Rising));
        diary.enable(&mut chip, &[(falling, "falling"), (rising, "rising")]);
        Armed::write(chip.clock());
        chip.delay_ns(700);
        chip.interrupts().disable(falling);
        chip.delay_ns(300);
        diary.close(&mut chip)
    }
}

#[test]
fn an_armed_edge_makes_every_call_a_meeting_point() {
    // calls of 10 ticks. The first five writes, at 0 to 40, are inside the lookahead of 100: all made at tick 0. An edge is
    // enabled at 50: the next five, at 50 to 90, are each made at the instant they are due. The delay goes from 100 to 800:
    // the falls at 500 and 900 and the rise at 700 are of the test's peripheral, and the fall is disabled at 800
    let bench = Diary::run::<Armed>();
    assert_eq!(Diary::texts(&bench), ["falling at 500", "rising at 700"]);
    let writes = bench.commits_through("top.mcu", McuShape::get().pins.sites.drive.position());
    let ahead = [(0, 0), (0, 10), (0, 20), (0, 30), (0, 40)];
    let met = [(50, 50), (60, 60), (70, 70), (80, 80), (90, 90), (500, 500), (700, 700), (900, 900)];
    assert_eq!(writes, [ahead.as_slice(), met.as_slice()].concat());
}

/// Holds two nested critical sections over three causes and a wait.
struct Sectioned;

impl SimulatedFirmware for Sectioned {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        diary.enable(&mut chip, &[(SOURCES[0], "first"), (SOURCES[1], "second"), (SOURCES[2], "third")]);
        TimedSources::attach(chip.clock(), &[(15, SOURCES[2]), (25, SOURCES[0]), (150, SOURCES[1])]);
        critical_section::with(|_| {
            critical_section::with(|_| chip.clock().call(CallKind::Register));
            diary.note("the inner end");
            chip.delay_ns(190);
            diary.note("the outer end");
        });
        diary.note("after");
        diary.close(&mut chip)
    }
}

#[test]
fn a_critical_section_holds_the_handlers_back_in_order() {
    // the inner section ends at 10 and serves nothing; the outer one ends at 200, after a wait in which the causes at 15,
    // 25 and 150 came: they are served there in the order of their causes, before the firmware goes on
    let expected = ["the inner end at 10", "the outer end at 200", "third at 200", "first at 200", "second at 200", "after at 200"];
    assert_eq!(Diary::printed::<Sectioned>(), expected);
}

/// Stays in a critical section over a wait of 200 ticks, again and again, and prints each end.
struct Holder;

impl SimulatedFirmware for Holder {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut console = chip.console();
        for _ in 0..3 {
            critical_section::with(|_| chip.delay_ns(200));
            writeln!(console, "held to {}", chip.clock().now().0).expect("a line cannot fail");
        }
        critical_section::with(|_| {
            loop {
                chip.delay_ms(1);
            }
        })
    }
}

#[test]
fn two_cores_of_one_library_are_inside_sections_of_their_own() {
    // both are parked inside a section most of the time, the second one enters while the first is: neither waits for the
    // other. A line costs 10 ticks, so the ends are at 200, 410 and 620. The stop finds both inside a section, and the lock is
    // free after it: this thread enters one
    let cores = ["top.one", "top.two"].map(|path| Core::of::<Holder>(path, &[("watchdog", 5.0)]).expect("the core creates"));
    let mut bench = Bench::with(cores.into());
    bench.start(true).expect("the transient starts");
    bench.run_until(100_000).expect("neither core waits for the other");
    for path in ["top.one", "top.two"] {
        let lines: Vec<String> = bench.lines(path).into_iter().map(|(_, text)| text).collect();
        assert_eq!(lines, ["held to 200", "held to 410", "held to 620"], "{path}");
    }
    drop(bench);
    assert_eq!(critical_section::with(|_| 7), 7, "the lock is free");
}

/// A count two threads step inside critical sections.
static STEPPED: critical_section::Mutex<RefCell<u32>> = critical_section::Mutex::new(RefCell::new(0));

#[test]
fn a_section_off_a_firmware_is_a_lock() {
    // each step reads, yields the processor and writes, inside two nested sections: a step lost would make the sum smaller
    let threads: Vec<_> = (0..4)
        .map(|_| {
            std::thread::spawn(|| {
                for _ in 0..500 {
                    critical_section::with(|_| {
                        critical_section::with(|section| {
                            let before = *STEPPED.borrow_ref(section);
                            std::thread::yield_now();
                            *STEPPED.borrow_ref_mut(section) = before + 1;
                        })
                    });
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("a step cannot fail");
    }
    assert_eq!(critical_section::with(|section| *STEPPED.borrow_ref(section)), 2_000);
}

/// A future that is pending until the source it waits for was raised, and notes each poll.
struct Raised {
    /// Where the polls are noted.
    diary: Diary,
    /// The name in the notes.
    name: &'static str,
    /// The source.
    source: InterruptSource,
    /// The instant from which the future is ready.
    from: u64,
}

impl Future for Raised {
    type Output = ();

    fn poll(self: Pin<&mut Raised>, context: &mut Context<'_>) -> Poll<()> {
        self.diary.note(self.name);
        if self.diary.clock.now() >= Tick(self.from) {
            return Poll::Ready(());
        }
        self.diary.clock.wake_on(self.source, context.waker().clone());
        Poll::Pending
    }
}

/// Awaits one source, asleep until it comes.
struct Asleep;

impl SimulatedFirmware for Asleep {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        TimedSources::attach(chip.clock(), &[(5_000, SOURCES[0]), (8_000, SOURCES[1]), (9_000, SOURCES[0])]);
        chip.block_on(Raised { diary: diary.clone(), name: "poll", source: SOURCES[0], from: 9_000 });
        diary.close(&mut chip)
    }
}

#[test]
fn an_idle_executor_is_in_the_one_wait() {
    // a poll costs 10 ticks and runs at its end: the first at 10, then one after each raise of the source, at 5000 and 9000.
    // Between them the core asks to be woken only for the instants of the test's peripheral, far past the lookahead of 100;
    // the source raised at 8000 wakes no task
    let bench = Diary::run::<Asleep>();
    assert_eq!(Diary::texts(&bench), ["poll at 10", "poll at 5010", "poll at 9010"]);
    let wakes: Vec<u64> = bench.commits_through("top.mcu", McuShape::get().pins.sites.wake.position()).into_iter().map(|(_, due)| due).filter(|due| (100..9_000).contains(due)).collect();
    assert_eq!(wakes, [5_000, 8_000], "no wake but those of the causes");
}

/// Runs two tasks, one of which ends and leaves its waker behind.
struct SideBySide;

impl SimulatedFirmware for SideBySide {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        TimedSources::attach(chip.clock(), &[(100, SOURCES[0]), (200, SOURCES[1]), (300, SOURCES[0]), (400, SOURCES[2])]);
        let wait = |name, source, from| Raised { diary: diary.clone(), name, source, from };
        let kept = RefCell::new(None);
        let mut console = chip.console();
        let ends = async {
            std::future::poll_fn(|context| {
                *kept.borrow_mut() = Some(context.waker().clone());
                Poll::Ready(())
            })
            .await;
            wait("left", SOURCES[0], 100).await;
            diary.note("left ends");
        };
        let goes_on = async {
            wait("right", SOURCES[1], 200).await;
            // the waker of the task that ended wakes nobody: no poll follows it
            kept.borrow().as_ref().expect("the other task ran first").wake_by_ref();
            wait("right again", SOURCES[2], 400).await;
            diary.print(&mut console);
        };
        chip.run_tasks(TaskSet::new().with(ends).with(goes_on))
    }
}

#[test]
fn two_tasks_run_side_by_side() {
    // polls of 10 ticks, the first task first: at 10 and 20. The source at 100 wakes the first, polled at 110, which ends;
    // the one at 200 wakes the second, polled at 210; the raise at 300 and the waker of the ended task wake nobody; the
    // second is polled last at 410
    let expected = ["left at 10", "right at 20", "left at 110", "left ends at 110", "right at 210", "right again at 210", "right again at 410"];
    assert_eq!(Diary::printed::<SideBySide>(), expected);
}

/// Wakes its own task from inside a poll, then from a handler that runs in the cost of the next one.
struct WokenInPoll;

impl SimulatedFirmware for WokenInPoll {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        let waker: Rc<RefCell<Option<Waker>>> = Rc::default();
        let handler = Rc::clone(&waker);
        chip.interrupts().on_closure(SOURCES[0], move |_| {
            if let Some(waker) = handler.borrow_mut().take() {
                waker.wake();
            }
        });
        chip.interrupts().enable(SOURCES[0]);
        TimedSources::attach(chip.clock(), &[(45, SOURCES[0])]);
        let mut polls = 0;
        let task = std::future::poll_fn(|context| {
            diary.note("poll");
            polls += 1;
            match polls {
                // woken inside its own poll, before it says it is pending
                1 => context.waker().wake_by_ref(),
                // the handler runs inside this poll, at the end of the call from 40 to 50
                2 => {
                    *waker.borrow_mut() = Some(context.waker().clone());
                    diary.clock.call(CallKind::Register);
                    diary.clock.call(CallKind::Register);
                    diary.clock.call(CallKind::Register);
                }
                _ => return Poll::Ready(()),
            }
            Poll::Pending
        });
        chip.block_on(task);
        diary.close(&mut chip)
    }
}

#[test]
fn a_wake_during_a_poll_is_not_lost() {
    // the polls run at 10 and 20; the second makes three calls, to 50, in the last of which the cause at 45 is served; so
    // the third poll runs at 60, with no wait between
    assert_eq!(Diary::printed::<WokenInPoll>(), ["poll at 10", "poll at 20", "poll at 60"]);
}
