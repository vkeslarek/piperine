//! The kernel as the digital engine runs it: levels, watched pads, the horizon, the order of two causes of one tick, a restart.

use std::fmt::Write;
use std::rc::Rc;

use piperine_digital_solver::error::DigitalError;
use piperine_embedded::chip::{Chip, ProvidesPwm};
use piperine_embedded::configuration::{Hertz, PwmConfig};
use piperine_embedded::description::{ChipDescription, ChipLimits, CostTable, PinFunction, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::pwm::SetDutyCycle;
use piperine_mcu::piperine_abi::layout::TextLeaf;
use piperine_mcu::link::RecordStream;
use piperine_mcu::serial::SERIAL_RECORD_BYTES;
use piperine_mcu::clock::FirmwareClock;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::peripheral::{Attention, DriveCode, PadIndex, PadLevel, PadMask, Peripheral, PeripheralBus};
use piperine_mcu::shape::McuShape;
use piperine_mcu::reaction::McuFault;
use piperine_mcu::reset::ResetCause;
use piperine_mcu::simulated::{Claim, Simulated};
use piperine_mcu::tick::{CallKind, Tick};

use crate::bench::{Bench, CHIP, Core};

/// The calls of a firmware with no driver, on the clock alone: what the kernel does is seen with no driver between.
pub(crate) struct KernelCalls;

impl KernelCalls {
    /// Pad `pin`.
    pub(crate) fn pad(pin: u8) -> PadIndex {
        PadIndex::of(PinId(pin))
    }

    /// The level of pad `pin` in the microstep the core last ran in.
    pub(crate) fn level(clock: &FirmwareClock, pin: u8) -> PadLevel {
        clock.on_bus(|bus| bus.level(KernelCalls::pad(pin)))
    }

    /// Drives pad `pin` with `code` `after` ticks from now, at no cost.
    pub(crate) fn drive(clock: &FirmwareClock, pin: u8, code: DriveCode, after: u64) {
        clock.on_bus(|bus| bus.drive(KernelCalls::pad(pin), code, bus.now().after(Tick(after))));
    }

    /// A read of pad `pin`: the level of this instant, then the cost of a read.
    pub(crate) fn read(clock: &FirmwareClock, pin: u8) -> PadLevel {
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
        chip.delay_ms(2_000_000_000);
        chip.delay_ns(1);
        writeln!(chip.console(), "awake").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// Prints at each question of a wait that nothing ends.
struct Idler;

impl SimulatedFirmware for Idler {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(chip: Simulated) -> ! {
        let clock = Rc::clone(chip.clock());
        let line = TextLeaf::written("asked", SERIAL_RECORD_BYTES);
        loop {
            clock.block_until(None, PadMask::NONE, &mut |_| {
                clock.on_bus(|bus| bus.record(RecordStream::Serial, line.clone(), bus.now()));
                false
            });
        }
    }
}

/// Waits 1 µs at a time, for ever.
struct Dozer;

impl SimulatedFirmware for Dozer {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        loop {
            chip.delay_us(1);
        }
    }
}

/// Drives pad 0 low at 80, committed ahead, and waits twice on pad 1: until 80, then until 200. Prints the instant, the
/// level and the crossings at each question of the two waits.
struct EdgeAndDeadline;

impl SimulatedFirmware for EdgeAndDeadline {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let clock = Rc::clone(chip.clock());
        KernelCalls::drive(&clock, 0, DriveCode::Low, 80);
        let pad = KernelCalls::pad(1);
        let mut asked = Vec::new();
        for deadline in [80, 200] {
            clock.block_until(Some(Tick(deadline)), PadMask::of(pad), &mut |now| {
                let (level, edges) = clock.on_bus(|bus| (bus.level(pad), bus.edges(pad)));
                asked.push(format!("{} {level:?} {edges}", now.0));
                false
            });
        }
        writeln!(chip.console(), "{}", asked.join(", ")).expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// Gives pad 5 to a PWM and to an ADC input.
struct TwoUsers;

impl SimulatedFirmware for TwoUsers {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        chip.delay_ns(40);
        for (claim, user) in [(Claim::Pin(PinId(5), PinFunction::Output), "a PWM channel"), (Claim::AdcInput(CHIP.adc_pin(5)), "an ADC input")] {
            chip.claim(claim, user).expect("the chip has pin 5");
        }
        loop {
            chip.delay_ms(1);
        }
    }
}

/// The chip with no room for any firmware.
const CRAMPED: ChipDescription = ChipDescription { limits: ChipLimits { flash_bytes: Some(1), ..ChipDescription::GENERIC.limits }, ..CHIP };

/// Prints, and waits.
struct Oversized;

impl SimulatedFirmware for Oversized {
    const DESCRIPTION: &'static ChipDescription = &CRAMPED;

    fn run(mut chip: Simulated) -> ! {
        writeln!(chip.console(), "ran").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// The chip with a cost of its own for each kind of call.
const UNEVEN: ChipDescription = ChipDescription { costs: CostTable { pin_write: 7, pin_read: 11, register: 13, poll: 0, loop_pass: 17 }, ..ChipDescription::GENERIC };

/// Makes one call of each kind, printing the instant of each at the end.
struct EachKind;

impl SimulatedFirmware for EachKind {
    const DESCRIPTION: &'static ChipDescription = &UNEVEN;

    fn run(mut chip: Simulated) -> ! {
        let clock = Rc::clone(chip.clock());
        let kinds = [CallKind::PinWrite, CallKind::PinRead, CallKind::Register, CallKind::Poll, CallKind::LoopPass, CallKind::PinWrite];
        let instants = kinds.map(|kind| clock.call(kind).0);
        writeln!(chip.console(), "{instants:?}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

/// Spends 3 µs between two writes of pad 0.
struct Spender;

impl SimulatedFirmware for Spender {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let clock = Rc::clone(chip.clock());
        KernelCalls::drive(&clock, 0, DriveCode::High, 0);
        chip.spend_us(3);
        KernelCalls::drive(&clock, 0, DriveCode::Low, 0);
        loop {
            chip.delay_ms(1);
        }
    }
}

/// Restarts the firmware at an instant.
struct Restarter {
    /// The instant.
    at: Tick,
}

impl Peripheral for Restarter {
    /// Asks for the instant, and restarts the firmware there.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        if bus.now() < self.at {
            return Attention::at(self.at);
        }
        bus.reset(ResetCause::Watchdog);
        Attention::IDLE
    }
}

/// Prints, holds pad 0 high, drives a wave on pad 5 from 7 ticks after its start, asks for a conversion, and is restarted
/// 250 ticks after its start.
struct Rebooter;

impl SimulatedFirmware for Rebooter {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let clock = Rc::clone(chip.clock());
        let start = clock.now();
        KernelCalls::drive(&clock, 0, DriveCode::High, 0);
        clock.attach(SquareWave::on(5, start.0 + 7, 20));
        clock.attach(Restarter { at: start.after(Tick(250)) });
        clock.on_bus(|bus| bus.convert(2, bus.now()));
        writeln!(chip.console(), "start at {} us", chip.uptime_us()).expect("a line cannot fail");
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
    // 2·10^6 s are 2·10^15 ticks, over 2^50: the wait is two wakes, and the one tick after it is not lost.
    let bench = KernelRun::of::<LongSleeper>(2_000_000_000_010);
    assert!(bench.lines("top.mcu").is_empty());
    let bench = KernelRun::of::<LongSleeper>(2_000_000_000_000_010);
    assert_eq!(bench.lines("top.mcu"), KernelRun::lines(&[(2_000_000_000_000_001, "awake")]));
    assert_eq!(bench.wakes("top.mcu")[1], (0, 1 << 50), "the first part of the wait");
}

#[test]
fn an_idle_core_schedules_no_wake_of_its_own() {
    let mut bench = Bench::of::<Idler>();
    bench.start(true).expect("the transient starts");
    // The world goes on around the core: a level, and a crossing the core asked nobody to count.
    bench.set_level("top.mcu", 3, 1, 500);
    bench.set_edge("top.mcu", 9, 1, 700);
    bench.run_until(5_000).expect("the transient runs");
    // It runs at the start for the initial values of its two array inputs, which are a change of each of their elements,
    // one microstep later to start the firmware, and once for the crossing, which it leaves alone.
    let ran: Vec<(u64, Vec<String>)> = bench.firings("top.mcu").into_iter().map(|(at, _, events)| (at, events)).collect();
    let initial = vec!["converted".to_string(), "crossed".to_string()];
    assert_eq!(ran, [(0, initial), (0, vec!["wake".to_string()]), (700, vec!["crossed".to_string()])]);
    assert_eq!(bench.wakes("top.mcu"), [(0, 0)], "the wake of the start and no other");
    assert_eq!(bench.lines("top.mcu"), KernelRun::lines(&[(0, "asked")]), "the firmware was resumed once");
    // A firmware with a wait of its own is woken for it alone: at 0, 1000, 2000 and 3000, whatever the lookahead of 100; the
    // fifth run is that of the initial values.
    let bench = KernelRun::of::<Dozer>(3_500);
    assert_eq!(bench.wakes("top.mcu"), [(0, 0), (0, 1_000), (1_000, 2_000), (2_000, 3_000), (3_000, 4_000)]);
    assert_eq!(bench.firings("top.mcu").len(), 5, "{:?}", bench.firings("top.mcu"));
}

#[test]
fn an_edge_and_a_wake_of_one_tick_follow_the_microstep() {
    // Tied, the wire falls one microstep after the drive that lands with the wake of 80: the first wait ends on its instant
    // with the level still high, and the second is told of the crossing in the next microstep of the same tick.
    let run = || {
        let mut bench = Bench::with(vec![Core::of::<EdgeAndDeadline>("top.mcu", &[]).expect("the core creates").tied(1, 1)]);
        bench.start(true).expect("the transient starts");
        bench.run_until(5_000).expect("the transient runs");
        bench
    };
    let bench = run();
    assert_eq!(bench.lines("top.mcu"), KernelRun::lines(&[(200, "0 High 0, 80 High 0, 80 High 0, 80 Low 1, 200 Low 1")]));
    let at_80: Vec<Vec<String>> = bench.firings("top.mcu").into_iter().filter(|(at, ..)| *at == 80).map(|(_, _, events)| events).collect();
    assert_eq!(at_80, [vec!["wake".to_string()], vec!["crossed".to_string()]], "one after the other");
    assert_eq!(run().observed(), bench.observed(), "in the same order at every run");
    // Set by the circuit in the very microstep of the wake, the two are one firing, and the first wait sees both.
    let mut bench = Bench::of::<EdgeAndDeadline>();
    bench.hold_level("top.mcu", 1, 1);
    bench.start(true).expect("the transient starts");
    bench.set_level("top.mcu", 1, 0, 80);
    bench.set_edge("top.mcu", 1, 1, 80);
    bench.run_until(5_000).expect("the transient runs");
    assert_eq!(bench.lines("top.mcu"), KernelRun::lines(&[(200, "0 High 0, 80 Low 1, 80 Low 1, 200 Low 1")]));
    let at_80: Vec<Vec<String>> = bench.firings("top.mcu").into_iter().filter(|(at, ..)| *at == 80).map(|(_, _, events)| events).collect();
    assert_eq!(at_80, [vec!["crossed".to_string(), "wake".to_string()]], "one firing");
}

#[test]
fn a_pad_given_to_two_peripherals_names_the_pad_and_both() {
    let mut bench = Bench::of::<TwoUsers>();
    // The firmware is at 40 before it meets the solver, so its panic is the fault of the first instant.
    match bench.start(true) {
        Err(DigitalError::Fault { code, message, instance, .. }) => {
            assert_eq!((code, instance.as_str()), (McuFault::FIRMWARE, "top.mcu"));
            assert_eq!(message, "the firmware panicked at t = 40 ns: pin 5 (GPIO5) is given to two users: a PWM channel, then an ADC input");
        }
        other => panic!("the firmware's fault, not {other:?}"),
    }
}

#[test]
fn a_firmware_over_a_limit_runs_unless_the_limits_are_enforced() {
    // The flash is known at the start, before the firmware runs: its record is one of the first instant.
    let bench = KernelRun::of::<Oversized>(1_000);
    assert_eq!(bench.lines("top.mcu"), KernelRun::lines(&[(0, "ran")]), "a warning stops nothing");
    let records = bench.commits_through("top.mcu", McuShape::get().pins.sites.limits.position());
    assert_eq!(records.len(), 1, "the flash alone, the one memory this chip limits: {records:?}");
    assert!(records.iter().all(|(made, due)| made == due), "each is written at the meeting it is told at: {records:?}");
    let mut bench = Bench::with(vec![Core::of::<Oversized>("top.mcu", &[("enforce_limits", 1.0)]).expect("the core creates")]);
    match bench.start(true) {
        Err(DigitalError::Fault { code, message, .. }) => {
            assert_eq!(code, McuFault::LIMITS);
            assert!(message.starts_with("the firmware takes more memory than its chip has, at t = 0 s: flash: "), "{message}");
            assert!(message.ends_with(" over the chip's 1"), "{message}");
        }
        other => panic!("the fault of the limits, not {other:?}"),
    }
}

#[test]
fn a_call_costs_what_its_kind_costs() {
    // 7, 11, 13, a poll of 0 that takes one tick, and 17: the instants are the running sums, and the line is at 49 + 7.
    let bench = KernelRun::of::<EachKind>(1_000);
    assert_eq!(bench.lines("top.mcu"), KernelRun::lines(&[(56, "[0, 7, 18, 31, 32, 49]")]));
    // At 10 ns a tick every cost is rounded up to whole ticks: 1, 2, 2, 1 and 2.
    let mut coarse = Bench::at(10e-9, vec![Core::of::<EachKind>("top.mcu", &[]).expect("the core creates")]);
    coarse.start(true).expect("the transient starts");
    coarse.run_until(100).expect("the transient runs");
    assert_eq!(coarse.lines("top.mcu"), KernelRun::lines(&[(9, "[0, 1, 3, 5, 6, 8]")]));
}

#[test]
fn spend_us_advances_the_firmware_time_and_nothing_else() {
    let bench = KernelRun::of::<Spender>(10_000);
    assert_eq!(KernelRun::drive(&bench, 0, 10_000), [(0, 1), (3_000, 0)], "3 µs, and no cost of a call beside them");
    // The start, the end of the 3 µs, and the delays of 1 ms that follow: nothing else is asked of the solver.
    assert_eq!(bench.wakes("top.mcu"), [(0, 0), (0, 3_000), (3_000, 1_003_000)]);
    // The records of the memory the firmware takes are beside the point here.
    let limits = bench.commits_through("top.mcu", McuShape::get().pins.sites.limits.position()).len();
    assert_eq!(bench.commits("top.mcu").len() - limits, 5, "two writes and three wakes");
}

#[test]
fn a_restart_releases_every_pad_and_drops_what_was_to_come() {
    let bench = KernelRun::of::<Rebooter>(400);
    assert_eq!(bench.resets("top.mcu"), [(250, "watchdog".to_string(), "kept".to_string())]);
    // The question of the time takes 10; the second run asks it at 250.
    assert_eq!(bench.lines("top.mcu"), KernelRun::lines(&[(10, "start at 0 us"), (260, "start at 0 us")]));
    assert_eq!(KernelRun::drive(&bench, 0, 400), [(0, 1), (250, 2), (250, 1)], "released, and driven again by the new run");
    // The first wave has its edges at 7 + 20·k: those after 250, committed ahead, never land. The second starts at 257.
    let mut wave = SquareWave::edges(7, 20, 250);
    wave.push((250, 2));
    wave.extend(SquareWave::edges(257, 20, 400));
    assert_eq!(KernelRun::drive(&bench, 5, 400), wave);
    // The conversion of the second run is the second on the wire.
    assert_eq!(bench.element("top.mcu.adc_convert", 2), 2_u32.to_le_bytes());
}

#[test]
fn a_supply_under_its_level_holds_the_firmware_until_it_returns() {
    let mut bench = Bench::of::<Rebooter>();
    bench.start(true).expect("the transient starts");
    bench.set_supply_down("top.mcu", true, 130);
    bench.set_supply_down("top.mcu", false, 330);
    bench.run_until(500).expect("the transient runs");
    assert_eq!(bench.resets("top.mcu"), [(330, "brown-out".to_string(), "kept".to_string())]);
    assert_eq!(bench.lines("top.mcu"), KernelRun::lines(&[(10, "start at 0 us"), (340, "start at 0 us")]));
    assert_eq!(KernelRun::drive(&bench, 0, 500), [(0, 1), (130, 2), (330, 1)], "released while the supply is down");
    let mut wave = SquareWave::edges(7, 20, 130);
    wave.push((130, 2));
    wave.extend(SquareWave::edges(337, 20, 500));
    assert_eq!(KernelRun::drive(&bench, 5, 500), wave);
    // A supply that rises late at power-on starts the firmware once, and nothing was restarted.
    let mut late = Bench::of::<Rebooter>();
    late.hold_supply_down("top.mcu");
    late.start(true).expect("the transient starts");
    late.set_supply_down("top.mcu", false, 90);
    late.run_until(300).expect("the transient runs");
    assert_eq!((late.resets("top.mcu"), late.lines("top.mcu")), (Vec::new(), KernelRun::lines(&[(100, "start at 0 us")])));
}
