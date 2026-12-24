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

use piperine_embedded::adc::{AdcConfig, AsyncOneShot};
use piperine_embedded::calendar::Calendar;
use piperine_embedded::bus::{I2cConfig, I2cPins, SpiConfig, SpiPins, UartConfig, UartPins};
use piperine_embedded::chip::{Chip, ProvidesAdc, ProvidesCalendar, ProvidesGpio, ProvidesI2c, ProvidesInterrupts, ProvidesRandom, ProvidesSpi, ProvidesUart};
use piperine_embedded::configuration::{Edge, Hertz, Level, Pull};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::spi::{Operation, SpiBus};
use piperine_embedded::hal_async::digital::Wait;
use piperine_embedded::interrupt::{InterruptSource, InterruptTable};
use piperine_embedded::hal_nb::spi::FullDuplex;
use piperine_embedded::random::RandomSource;
use piperine_embedded::{hal, hal_async, io, io_async, io_async_06, nb};
use piperine_mcu::clock::FirmwareClock;
use piperine_mcu::drivers::i2c::SimulatedI2c;
use piperine_mcu::drivers::spi::SimulatedSpi;
use piperine_mcu::drivers::spi_device::SimulatedSpiDevice;
use piperine_mcu::drivers::uart::SimulatedUart;
use piperine_mcu::executor::TaskSet;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::link::{ADC_CHANNELS, Cause, PAD_COUNT, Resume};
use piperine_mcu::peripheral::{Attention, BusOutputs, DriveCode, PadIndex, Peripheral, PeripheralBus};
use piperine_mcu::peripherals::watchdog::WatchdogTimer;
use piperine_mcu::reset::ResetCause;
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

/// Awaits edges and levels of pad 1, which pad 0 moves.
struct EdgesAwaited;

impl SimulatedFirmware for EdgesAwaited {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        let drives = [(500, DriveCode::Low), (700, DriveCode::Released), (900, DriveCode::Low), (1_100, DriveCode::Released)];
        TimedDrives::attach(chip.clock(), &drives);
        let mut input = ProvidesGpio::input(&mut chip, PinId(1), Pull::None).expect("pad 1 is an input");
        chip.block_on(async {
            input.wait_for_falling_edge().await.expect("the pad has a level");
            diary.note("falling");
            input.wait_for_high().await.expect("the pad has a level");
            diary.note("high");
            input.wait_for_any_edge().await.expect("the pad has a level");
            diary.note("any");
            input.wait_for_low().await.expect("the pad has a level");
            diary.note("low");
            input.wait_for_rising_edge().await.expect("the pad has a level");
            diary.note("rising");
        });
        diary.close(&mut chip)
    }
}

#[test]
fn an_awaited_edge_and_an_awaited_level_end_at_their_instants() {
    // a wake is followed by a poll of 10 ticks, and a level by its read of 10 more: the falls at 500 and 900 and the rises at
    // 700 and 1100. The pad is low when the low level is asked for, so that one takes its read alone
    assert_eq!(Diary::printed::<EdgesAwaited>(), ["falling at 510", "high at 720", "any at 910", "low at 920", "rising at 1110"]);
}

/// The drivers of the async tests, on the pads the bench ties: the UART and the data of the SPI bus come back, and no
/// target answers on the I2C bus.
struct LoopedDrivers;

impl LoopedDrivers {
    /// The core of the firmware `F` with its pads 0 to 3 tied to the pads 8 to 11, run to `end`.
    fn run<F: SimulatedFirmware>(end: u64) -> Bench {
        let mut bench = Bench::with(vec![Core::of::<F>("top.mcu", &[]).expect("the core creates").tied(4, 8)]);
        bench.start(true).expect("the transient starts");
        bench.run_until(end).expect("the firmware runs");
        bench
    }

    /// The port that sends on pad 0 and receives on pad 8, at 10 Mbaud.
    fn uart(chip: &mut Simulated) -> SimulatedUart {
        let pins = UartPins { port: CHIP.uart_port(0), tx: PinId(0), rx: PinId(8) };
        ProvidesUart::uart(chip, pins, &UartConfig::default().with_baud(10_000_000)).expect("the port is free")
    }

    /// The bus that sends on pad 1 and receives on pad 9, clocked on pad 16 at 10 MHz.
    fn spi(chip: &mut Simulated) -> SimulatedSpi {
        let pins = SpiPins { bus: CHIP.spi_bus(0), sck: PinId(16), mosi: Some(PinId(1)), miso: Some(PinId(9)) };
        ProvidesSpi::spi(chip, pins, &SpiConfig::default().with_frequency(Hertz::mega(10))).expect("the bus is free")
    }

    /// The controller on the pads 2 and 3, at 1 MHz.
    fn i2c(chip: &mut Simulated) -> SimulatedI2c {
        let pins = I2cPins { bus: CHIP.i2c_bus(0), sda: PinId(2), scl: PinId(3) };
        ProvidesI2c::i2c(chip, pins, &I2cConfig::default().with_frequency(Hertz::mega(1))).expect("the bus is free")
    }

    /// A device on `bus` selected by `pin`.
    fn device(chip: &mut Simulated, bus: &Rc<RefCell<SimulatedSpi>>, pin: u8) -> SimulatedSpiDevice {
        let select = ProvidesGpio::output(chip, PinId(pin), Level::High).expect("the select is an output");
        SimulatedSpiDevice::new(Rc::clone(bus), select, chip.delay())
    }
}

/// Uses every async trait once, on the handles the blocking traits are on.
struct EveryTrait;

impl EveryTrait {
    /// The bytes come back through the traits of `embedded-io-async` 0.7 and 0.6.
    async fn echoes(uart: &mut SimulatedUart) {
        let mut buffer = [0; 1];
        assert_eq!(io_async::Write::write(uart, &[0xA3, 0x5C]).await, Ok(2));
        assert_eq!(io_async::Write::flush(uart).await, Ok(()));
        assert_eq!(io_async::Read::read(uart, &mut buffer).await, Ok(1));
        assert_eq!(buffer, [0xA3]);
        assert_eq!(io_async::BufRead::fill_buf(uart).await, Ok([0x5C].as_slice()));
        io_async::BufRead::consume(uart, 1);
        assert_eq!(io_async_06::Write::write(uart, &[0x17, 0xE8]).await, Ok(2));
        assert_eq!(io_async_06::Write::flush(uart).await, Ok(()));
        assert_eq!(io_async_06::Read::read(uart, &mut buffer).await, Ok(1));
        assert_eq!(buffer, [0x17]);
        assert_eq!(io_async_06::BufRead::fill_buf(uart).await, Ok([0xE8].as_slice()));
        io_async_06::BufRead::consume(uart, 1);
        // and the blocking trait on the same handle
        assert_eq!(io::Write::write(uart, &[0x2B]), Ok(1));
        assert_eq!(io::Read::read(uart, &mut buffer), Ok(1));
        assert_eq!(buffer, [0x2B]);
    }

    /// The words come back through the trait of the bus.
    async fn words(spi: &mut SimulatedSpi) {
        let mut words = [0x35_u8, 0xCA];
        hal_async::spi::SpiBus::transfer_in_place(spi, &mut words).await.expect("the transfer ends");
        assert_eq!(words, [0x35, 0xCA]);
        let mut read = [0_u16; 1];
        hal_async::spi::SpiBus::transfer(spi, &mut read, &[0x1234, 0x5678]).await.expect("the transfer ends");
        assert_eq!(read, [0x1234]);
        hal_async::spi::SpiBus::write(spi, &[0xFF_u8]).await.expect("the write ends");
        hal_async::spi::SpiBus::read(spi, &mut words).await.expect("the read ends");
        assert_eq!(words, [0, 0], "zeros are sent for a read");
        hal_async::spi::SpiBus::<u8>::flush(spi).await.expect("the bus is idle");
    }

    /// The words come back through the trait of a device of the bus.
    async fn transfers(bus: &Rc<RefCell<SimulatedSpi>>, device: &mut SimulatedSpiDevice) {
        let mut read = [0_u8; 2];
        let mut operations = [Operation::Write(&[0x11_u8]), Operation::DelayNs(100), Operation::Transfer(&mut read, &[0x42, 0x99])];
        hal_async::spi::SpiDevice::transaction(device, &mut operations).await.expect("the transaction ends");
        assert_eq!(read, [0x42, 0x99]);
        assert!(bus.try_borrow().is_ok(), "the bus is let go");
    }
}

impl SimulatedFirmware for EveryTrait {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        let mut adc = ProvidesAdc::adc(&mut chip, CHIP.adc_pin(4), &AdcConfig::default().with_sample_time_ns(100)).expect("pad 4 is an ADC input");
        let mut uart = LoopedDrivers::uart(&mut chip);
        let mut i2c = LoopedDrivers::i2c(&mut chip);
        let mut spi = LoopedDrivers::spi(&mut chip);
        let mut delay = chip.delay();
        chip.block_on(async {
            let before = diary.clock.now().0;
            let code = u64::from(AsyncOneShot::read(&mut adc).await.expect("a conversion cannot fail"));
            // the bench's converter answers the tick it is asked at
            assert!((before..=diary.clock.now().0).contains(&code), "the code {code} of a conversion asked at {before}");
            EveryTrait::echoes(&mut uart).await;
            let refused = hal_async::i2c::I2c::write(&mut i2c, 0x40_u8, &[1]).await;
            assert_eq!(refused, Err(hal::i2c::ErrorKind::NoAcknowledge(hal::i2c::NoAcknowledgeSource::Address)));
            let before = diary.clock.now().0;
            hal_async::delay::DelayNs::delay_ns(&mut delay, 250).await;
            hal_async::delay::DelayNs::delay_us(&mut delay, 2).await;
            // each wake is followed by a poll of 10 ticks
            assert_eq!(diary.clock.now().0 - before, 250 + 10 + 2_000 + 10);
        });
        let mut words = [0x77_u8];
        SpiBus::transfer_in_place(&mut spi, &mut words).expect("the blocking transfer ends");
        assert_eq!(words, [0x77]);
        chip.block_on(async {
            let mut words = [0x0F_u8];
            hal_async::spi::SpiBus::transfer_in_place(&mut spi, &mut words).await.expect("the awaited transfer ends");
            assert_eq!(words, [0x0F]);
            EveryTrait::words(&mut spi).await;
        });
        let shared = Rc::new(RefCell::new(spi));
        let mut device = LoopedDrivers::device(&mut chip, &shared, 17);
        chip.block_on(EveryTrait::transfers(&shared, &mut device));
        diary.note("done");
        diary.close(&mut chip)
    }
}

#[test]
fn every_async_trait_runs_on_the_same_handles() {
    // each value is one the firmware sent itself: the pads 0 and 8 (the UART) and 1 and 9 (the data of SPI) are one wire each
    let bench = LoopedDrivers::run::<EveryTrait>(1_000_000);
    let lines = Diary::texts(&bench);
    assert!(matches!(lines.as_slice(), [line] if line.starts_with("done at ")), "{lines:?}");
    let select: Vec<u8> = bench.drive("top.mcu", 17).into_iter().map(|(_, code)| code).collect();
    assert_eq!(select, [1, 0, 1], "one selection");
}

/// Writes one byte to an I2C target that is not there, blocking.
struct BlockingWrite;

impl SimulatedFirmware for BlockingWrite {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut i2c = LoopedDrivers::i2c(&mut chip);
        hal::i2c::I2c::write(&mut i2c, 0x2A_u8, &[1]).expect_err("no target answers");
        Diary::of(&chip).close(&mut chip)
    }
}

/// The same, awaited.
struct AwaitedWrite;

impl SimulatedFirmware for AwaitedWrite {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut i2c = LoopedDrivers::i2c(&mut chip);
        chip.block_on(hal_async::i2c::I2c::write(&mut i2c, 0x2A_u8, &[1])).expect_err("no target answers");
        Diary::of(&chip).close(&mut chip)
    }
}

/// Drops an I2C transaction half way, and makes another.
struct DroppedWrite;

impl SimulatedFirmware for DroppedWrite {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        let mut i2c = LoopedDrivers::i2c(&mut chip);
        let mut delay = chip.delay();
        chip.block_on(async {
            let mut transaction = Box::pin(hal_async::i2c::I2c::write(&mut i2c, 0x00_u8, &[1]));
            std::future::poll_fn(|context| {
                assert!(transaction.as_mut().poll(context).is_pending(), "a transaction takes its time");
                Poll::Ready(())
            })
            .await;
            hal_async::delay::DelayNs::delay_ns(&mut delay, 3_300).await;
            drop(transaction);
            diary.note("dropped");
            hal_async::delay::DelayNs::delay_ns(&mut delay, 3_000).await;
            let refused = hal_async::i2c::I2c::write(&mut i2c, 0x2A_u8, &[1]).await;
            assert_eq!(refused, Err(hal::i2c::ErrorKind::NoAcknowledge(hal::i2c::NoAcknowledgeSource::Address)));
        });
        diary.close(&mut chip)
    }
}

#[test]
fn an_awaited_transaction_moves_the_pads_as_a_blocking_one() {
    // the only difference is the poll before the first edge: from there the drives of both lines are tick by tick the same
    let moves = |bench: &Bench, pad: u64| -> Vec<(u64, u8)> {
        let origin = bench.drive("top.mcu", 2).iter().find(|(_, code)| *code == 0).expect("the start condition").0;
        bench.drive("top.mcu", pad).into_iter().filter(|(at, _)| *at >= origin).map(|(at, code)| (at - origin, code)).collect()
    };
    let (blocking, awaited) = (LoopedDrivers::run::<BlockingWrite>(100_000), LoopedDrivers::run::<AwaitedWrite>(100_000));
    for pad in [2, 3] {
        let expected = moves(&blocking, pad);
        assert!(expected.len() > 4, "pad {pad} moves: {expected:?}");
        assert_eq!(moves(&awaited, pad), expected, "pad {pad}");
    }
}

#[test]
fn a_dropped_transaction_lets_the_bus_go() {
    // the address 0 holds SDA low over all its bits: 3.3 µs into it, the third bit of 1 µs, the future is dropped, and both
    // lines are released at that tick and stay so until the next start, 3 µs later
    let bench = LoopedDrivers::run::<DroppedWrite>(100_000);
    let lines = Diary::texts(&bench);
    let [line] = lines.as_slice() else { panic!("one line: {lines:?}") };
    let dropped: u64 = line.strip_prefix("dropped at ").and_then(|tick| tick.parse().ok()).expect("the tick of the drop");
    for pad in [2, 3] {
        let drives = bench.drive("top.mcu", pad);
        let held = drives.iter().rfind(|(at, _)| *at <= dropped).expect("the line moved before the drop");
        assert_eq!(held.1, 2, "pad {pad} is released at the drop: {drives:?}");
        assert!(drives.iter().all(|(at, _)| *at <= dropped || *at >= dropped + 3_000), "pad {pad} rests after it: {drives:?}");
    }
}

/// Two tasks, each with a device of its own on one bus, that make three transactions each at the same time.
struct SharedBusTasks;

impl SharedBusTasks {
    /// Three transactions of `device`, each word its own.
    async fn use_device(mut device: SimulatedSpiDevice, diary: &Diary, first: u8, name: &str) {
        for word in first..first + 3 {
            let mut words = [word, !word];
            hal_async::spi::SpiDevice::transfer_in_place(&mut device, &mut words).await.expect("the transaction ends");
            assert_eq!(words, [word, !word]);
        }
        diary.note(name);
    }
}

impl SimulatedFirmware for SharedBusTasks {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        let bus = Rc::new(RefCell::new(LoopedDrivers::spi(&mut chip)));
        let (left, right) = (LoopedDrivers::device(&mut chip, &bus, 17), LoopedDrivers::device(&mut chip, &bus, 18));
        let mut console = chip.console();
        let mut delay = chip.delay();
        let ends = async {
            hal_async::delay::DelayNs::delay_us(&mut delay, 50).await;
            diary.print(&mut console);
        };
        let tasks = TaskSet::new().with(SharedBusTasks::use_device(left, &diary, 0x10, "left")).with(SharedBusTasks::use_device(right, &diary, 0x90, "right"));
        chip.run_tasks(tasks.with(ends))
    }
}

#[test]
fn a_task_that_waits_for_a_bus_gets_its_turn() {
    // six transactions of 16 bits at 10 MHz are about 10 µs: both tasks end well before 50 µs, and no instant has both
    // devices selected
    let bench = LoopedDrivers::run::<SharedBusTasks>(100_000);
    let ended = Diary::texts(&bench);
    assert_eq!(ended.len(), 2, "both tasks end: {ended:?}");
    let mut changes: Vec<(u64, u64, u8)> = [17, 18].into_iter().flat_map(|pad| bench.drive("top.mcu", pad).into_iter().map(move |(at, code)| (at, pad, code))).collect();
    changes.sort_by_key(|(at, _, _)| *at);
    let mut selected = None;
    for (at, pad, code) in changes {
        match (code, selected) {
            (0, None) => selected = Some(pad),
            (0, Some(other)) => panic!("pad {pad} is selected at {at} while {other} is"),
            (_, Some(held)) if held == pad => selected = None,
            _ => {}
        }
    }
    assert_eq!(selected, None, "the last transaction ended");
}

/// Sends a word by polled calls and reads the one that comes back.
struct PolledWord;

impl SimulatedFirmware for PolledWord {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        let mut spi = LoopedDrivers::spi(&mut chip);
        assert_eq!(FullDuplex::<u8>::read(&mut spi), Err(nb::Error::Other(hal::spi::ErrorKind::Other)), "no word was written");
        let before = diary.clock.now().0;
        assert_eq!(FullDuplex::write(&mut spi, 0x96_u8), Ok(()));
        assert_eq!(diary.clock.now().0, before + 10, "a poll that starts a word");
        assert_eq!(FullDuplex::write(&mut spi, 0x01_u8), Err(nb::Error::WouldBlock));
        assert_eq!(diary.clock.now().0, before + 20, "a poll that would block");
        let mut polls = 0;
        let word: u8 = loop {
            polls += 1;
            match FullDuplex::read(&mut spi) {
                Ok(word) => break word,
                Err(nb::Error::WouldBlock) => {}
                Err(nb::Error::Other(error)) => panic!("the word comes back: {error:?}"),
            }
        };
        assert_eq!(word, 0x96);
        assert_eq!(diary.clock.now().0, before + 20 + 10 * polls, "each poll costs one call");
        // eight bits at 10 MHz are 800 ticks, and the bus is idle at most a period later
        assert!((78..=89).contains(&polls), "{polls} polls");
        assert_eq!(FullDuplex::<u8>::read(&mut spi), Err(nb::Error::Other(hal::spi::ErrorKind::Other)), "a word is given once");
        diary.note("done");
        diary.close(&mut chip)
    }
}

#[test]
fn a_polled_call_would_block_and_costs_a_poll() {
    // the assertions are the firmware's own: a false one fails the run with its message
    let lines = Diary::texts(&LoopedDrivers::run::<PolledWord>(100_000));
    assert!(matches!(lines.as_slice(), [line] if line.starts_with("done at ")), "{lines:?}");
}

/// A watchdog run by hand.
struct TimeoutProbe(WatchdogTimer);

impl TimeoutProbe {
    /// The instant the watchdog asks for at `now`, and the restart it asks for.
    fn at(&mut self, now: u64) -> (Option<Tick>, Option<ResetCause>) {
        let inputs = Resume {
            now: Tick(now),
            cause: Cause::default(),
            levels: [0; PAD_COUNT],
            edges: [0; PAD_COUNT],
            done: [0; ADC_CHANNELS],
            codes: [0; ADC_CHANNELS],
            horizon: Tick(now),
        };
        let mut outputs = BusOutputs::default();
        let attention = self.0.advance(&mut PeripheralBus::new(Tick(now), Tick(now), &inputs, &mut outputs));
        (attention.at, outputs.reset)
    }
}

#[test]
fn a_watchdog_fed_on_its_last_tick_does_not_reset() {
    // started at 100 with 1000 ticks, it ends at 1100; fed at 1099 it ends at 2099 and not a tick before
    let mut probe = TimeoutProbe(WatchdogTimer::new(Tick(100), Tick(1_000)));
    assert_eq!(probe.at(100), (Some(Tick(1_100)), None));
    probe.0.feed(Tick(1_099));
    assert_eq!(probe.at(1_099), (Some(Tick(2_099)), None));
    assert_eq!(probe.at(1_100), (Some(Tick(2_099)), None));
    assert_eq!(probe.at(2_099), (None, Some(ResetCause::Watchdog)));
}

/// Reads the calendar around its alarm, sets it, and draws random bytes.
struct CalendarReader;

impl SimulatedFirmware for CalendarReader {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let diary = Diary::of(&chip);
        let mut calendar = chip.calendar().expect("the chip has a calendar");
        diary.enable(&mut chip, &[(InterruptSource::Alarm, "alarm")]);
        assert_eq!(calendar.alarm(2), InterruptSource::Alarm);
        chip.delay_ms(1_999);
        assert_eq!(calendar.seconds(), 1);
        chip.delay_ms(1);
        assert_eq!(calendar.seconds(), 2);
        calendar.alarm(100);
        calendar.set_seconds(99);
        diary.note("set");
        chip.delay_ms(1_100);
        assert_eq!(calendar.seconds(), 100);
        let mut random = chip.random().expect("the chip has a random source");
        let mut bytes = [0; 11];
        random.fill(&mut bytes);
        diary.note(&format!("{bytes:02x?}"));
        diary.close(&mut chip)
    }
}

#[test]
fn a_calendar_counts_simulated_seconds_and_raises_its_alarm() {
    let run = || {
        let mut bench = Bench::with(vec![Core::of::<CalendarReader>("top.mcu", &[]).expect("the core creates")]);
        bench.start(true).expect("the transient starts");
        bench.run_until(3_200_000_000).expect("the firmware runs");
        Diary::texts(&bench)
    };
    let lines = run();
    // the call that sets the alarm costs 10 ticks, the delay of 1999 ms and the question 10 more: the second 2 comes in the
    // delay of 1 ms after them, which ends at 2 000 000 020; the question, the alarm and the set cost 30, and the second
    // 99 begins at the set, at 2 000 000 040, so the 100th is a second after it
    assert_eq!(lines[..3], ["alarm at 2000000000", "set at 2000000050", "alarm at 3000000040"]);
    assert_eq!(lines.len(), 4);
    assert_ne!(lines[3], format!("{:02x?}", [0; 11]), "random bytes");
    assert_eq!(run(), lines, "a second run draws the same bytes");
}
