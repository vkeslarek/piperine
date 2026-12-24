//! The kernel as the digital engine runs it: levels, watched pads, the horizon, the order of two causes of one tick, a restart.

use std::fmt::Write;
use std::rc::Rc;

use piperine_embedded::chip::{Chip, ProvidesPwm};
use piperine_embedded::configuration::{Hertz, PwmConfig};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_mcu::clock::FirmwareClock;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::peripheral::{Attention, DriveCode, PadIndex, PadLevel, PadMask, Peripheral, PeripheralBus};
use piperine_mcu::shape::McuShape;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::tick::{CallKind, Tick};

use crate::bench::{Bench, CHIP, Core};

/// The calls of a firmware with no driver, on the clock alone: what the kernel does is seen with no driver between.
struct KernelCalls;

impl KernelCalls {
    /// Pad `pin`.
    fn pad(pin: u8) -> PadIndex {
        PadIndex::of(PinId(pin))
    }

    /// The level of pad `pin` in the microstep the core last ran in.
    fn level(clock: &FirmwareClock, pin: u8) -> PadLevel {
        clock.on_bus(|bus| bus.level(KernelCalls::pad(pin)))
    }

    /// Drives pad `pin` with `code` `after` ticks from now, at no cost.
    fn drive(clock: &FirmwareClock, pin: u8, code: DriveCode, after: u64) {
        clock.on_bus(|bus| bus.drive(KernelCalls::pad(pin), code, bus.now().after(Tick(after))));
    }

    /// A read of pad `pin`: the level of this instant, then the cost of a read.
    fn read(clock: &FirmwareClock, pin: u8) -> PadLevel {
        let mut met = false;
        clock.block_until(Some(clock.now()), PadMask::NONE, &mut |_| std::mem::replace(&mut met, true));
        let level = KernelCalls::level(clock, pin);
        clock.call(CallKind::PinRead);
        level
    }
}

/// Reads pad 3, prints its level and waits 50 ns, for ever.
struct LevelPrinter;

impl SimulatedFirmware for LevelPrinter {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        loop {
            let level = KernelCalls::read(chip.clock(), 3);
            writeln!(chip.console(), "{level:?}").expect("a line cannot fail");
            chip.delay_ns(50);
        }
    }
}

/// A square wave on a pad: a peripheral of the test, whose first edge is at `first` and whose edges are `half` apart.
struct SquareWave {
    /// The pad.
    pad: PadIndex,
    /// The next edge not committed yet.
    next: Tick,
    /// From an edge to the next.
    half: Tick,
    /// The level of the next edge.
    code: DriveCode,
}

impl SquareWave {
    /// The wave of pad `pin`, high first.
    fn on(pin: u8, first: u64, half: u64) -> SquareWave {
        SquareWave { pad: KernelCalls::pad(pin), next: Tick(first), half: Tick(half), code: DriveCode::High }
    }

    /// The edges up to `end`: tick and drive code.
    fn edges(first: u64, half: u64, end: u64) -> Vec<(u64, u8)> {
        (0..).map(|edge| (first + half * edge, u8::from(edge % 2 == 0))).take_while(|(at, _)| *at <= end).collect()
    }
}

impl Peripheral for SquareWave {
    /// Commits the edges up to the window and asks to run again at its end.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        while self.next <= bus.window() {
            bus.drive(self.pad, self.code, self.next.max(bus.now()));
            self.code = if self.code == DriveCode::High { DriveCode::Low } else { DriveCode::High };
            self.next = self.next.after(self.half);
        }
        Attention::at(if bus.window() > bus.now() { bus.window() } else { self.next })
    }
}

/// Runs a square wave of its own on pad 5 and waits for ever.
struct WaveAlone;

impl SimulatedFirmware for WaveAlone {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        chip.native().attach(SquareWave::on(5, 7, 20));
        loop {
            chip.delay_ms(1);
        }
    }
}

/// Runs a square wave of its own on pad 5 beside a PWM of the chip on pad 6, and waits for ever.
struct WaveBesidePwm;

impl SimulatedFirmware for WaveBesidePwm {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut pwm = chip.pwm(CHIP.timer(0), CHIP.output_pin(6), &PwmConfig::default().with_frequency(Hertz::mega(5))).expect("pad 6 is a PWM of 5 MHz");
        chip.native().attach(SquareWave::on(5, 107, 20));
        pwm.set_duty_cycle_percent(50).expect("half is a duty");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// Drives pad 0 low 50 ticks ahead and, from that very instant, watches pad 1, which is tied to it.
struct LateWatcher;

impl SimulatedFirmware for LateWatcher {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let clock = Rc::clone(chip.clock());
        KernelCalls::drive(&clock, 0, DriveCode::Low, 50);
        chip.delay_ns(50);
        clock.block_until(None, PadMask::of(KernelCalls::pad(1)), &mut |_| KernelCalls::level(&clock, 1) == PadLevel::Low);
        writeln!(chip.console(), "low").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// Toggles pad 0 at each call, for ever.
struct Toggler;

impl SimulatedFirmware for Toggler {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(chip: Simulated) -> ! {
        let clock = Rc::clone(chip.clock());
        loop {
            for code in [DriveCode::High, DriveCode::Low] {
                KernelCalls::drive(&clock, 0, code, 0);
                clock.call(CallKind::PinWrite);
            }
        }
    }
}

/// Waits past the span an `f64` of seconds holds to the tick, and prints.
struct LongSleeper;

impl SimulatedFirmware for LongSleeper {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        chip.delay_ms(2_000_000);
        chip.delay_ns(1);
        writeln!(chip.console(), "awake").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// Runs of the kernel's firmwares.
struct KernelRun;

impl KernelRun {
    /// A transient of `F` up to `end`.
    fn of<F: SimulatedFirmware>(end: u64) -> Bench {
        let mut bench = Bench::of::<F>();
        bench.start(true).expect("the transient starts");
        bench.run_until(end).expect("the transient runs");
        bench
    }

    /// The changes of pad `pin` after the start, up to `end`.
    fn drive(bench: &Bench, pin: u64, end: u64) -> Vec<(u64, u8)> {
        bench.drive("top.mcu", pin).into_iter().filter(|(at, code)| *at <= end && !(*at == 0 && *code == 2)).collect()
    }

    /// The lines `(tick, text)`, owned.
    fn lines(lines: &[(u64, &str)]) -> Vec<(u64, String)> {
        lines.iter().map(|(at, text)| (*at, text.to_string())).collect()
    }
}

#[test]
fn a_level_is_that_of_the_microstep_of_the_wake() {
    let mut bench = Bench::of::<LevelPrinter>();
    bench.start(true).expect("the transient starts");
    // A pass is a read (10), a line (10) and 50: reads at 0, 70 and 140. Pad 3 goes high at 70, the very instant of the
    // second read, and low at 100: each line, 10 after its read, has the level of the read's instant.
    bench.set_level("top.mcu", 3, 1, 70);
    bench.set_level("top.mcu", 3, 0, 100);
    bench.run_until(200).expect("the transient runs");
    assert_eq!(bench.lines("top.mcu"), KernelRun::lines(&[(10, "Low"), (80, "High"), (150, "Low")]));
}

#[test]
fn a_known_wave_is_committed_ahead_and_wakes_for_nothing() {
    let bench = KernelRun::of::<WaveAlone>(1_000);
    // Edges at 7 + 20·k: fifty of them up to 1000, and each at its own tick.
    let edges = SquareWave::edges(7, 20, 1_000);
    assert_eq!(edges.len(), 50);
    assert_eq!(KernelRun::drive(&bench, 5, 1_000), edges);
    // The core wakes at the end of each window of 100 ticks and at no edge.
    let mut expected = vec![(0, 0)];
    expected.extend((0..=10).map(|window| (100 * window, 100 * (window + 1))));
    assert_eq!(bench.wakes("top.mcu"), expected);
    let ahead = bench.commits_through("top.mcu", McuShape::get().pins.sites.drive.position());
    assert!(ahead.iter().all(|(made, due)| made % 100 == 0 && due - made <= 100), "each window commits its edges whole: {ahead:?}");
}

#[test]
fn a_peripheral_of_the_test_runs_beside_the_stock_ones() {
    let bench = KernelRun::of::<WaveBesidePwm>(5_000);
    assert_eq!(KernelRun::drive(&bench, 5, 5_000), SquareWave::edges(107, 20, 5_000), "the wave of the test, each edge at its tick");
    // 5 MHz at 1 ns a tick is 200 ticks a period and half of it is 100, wherever the first period starts.
    let edges: Vec<(u64, u8)> = KernelRun::drive(&bench, 6, 5_000).into_iter().filter(|(at, _)| *at > 1_000).collect();
    assert!(edges.len() >= 38, "twenty periods from 1000 to 5000, less the cut ones: {edges:?}");
    for pair in edges.windows(2) {
        assert_eq!((pair[1].0 - pair[0].0, pair[0].1 + pair[1].1), (100, 1), "the PWM of the chip: {pair:?}");
    }
}

#[test]
fn a_crossing_in_the_microstep_a_pad_is_first_watched_in_is_not_lost() {
    let mut bench = Bench::with(vec![Core::of::<LateWatcher>("top.mcu", &[]).expect("the core creates").tied(1, 1)]);
    bench.start(true).expect("the transient starts");
    bench.run_until(5_000).expect("the transient runs");
    // At 50 the drive of pad 0 lands with the wake of the firmware, which reads pad 1 still high and asks for its
    // crossings; the wire falls one microstep later, when the watch is only just landing, and counts nothing.
    assert_eq!(bench.element("top.mcu.edge", 1), 0_u32.to_le_bytes(), "the crossing was not counted");
    assert_eq!(bench.lines("top.mcu").first(), Some(&(50, "low".to_string())), "and the firmware saw it");
}

#[test]
fn run_ahead_is_bounded_by_lookahead() {
    let bench = KernelRun::of::<Toggler>(2_000);
    let drive = bench.commits_through("top.mcu", McuShape::get().pins.sites.drive.position());
    assert!(drive.len() > 100, "the firmware ran through the window");
    assert_eq!(drive.iter().map(|(made, due)| due - made).max(), Some(100), "no output is over the lookahead ahead: {drive:?}");
    // A wake is at the instant the firmware passed its horizon: one call past it.
    assert!(bench.wakes("top.mcu").iter().all(|(made, due)| due - made <= 110), "{:?}", bench.wakes("top.mcu"));
    let edges: Vec<(u64, u8)> = (0..=200).map(|call| (10 * call, u8::from(call % 2 == 0))).collect();
    assert_eq!(KernelRun::drive(&bench, 0, 2_000), edges, "the firmware ran to the end, one write each 10 ticks");
}

#[test]
fn a_wait_longer_than_seconds_resolve_ends_at_its_tick() {
    // 2000 s are 2·10^15 ticks, over 2^50: the wait is two wakes, and the one tick after it is not lost.
    let bench = KernelRun::of::<LongSleeper>(2_000_000_000_010);
    assert!(bench.lines("top.mcu").is_empty());
    let bench = KernelRun::of::<LongSleeper>(2_000_000_000_000_010);
    assert_eq!(bench.lines("top.mcu"), KernelRun::lines(&[(2_000_000_000_000_001, "awake")]));
    assert_eq!(bench.wakes("top.mcu")[1], (0, 1 << 50), "the first part of the wait");
}
