//! The pins: levels, modes, and the edges a detector sees.

use std::fmt::Write;

use piperine_embedded::chip::ProvidesGpio;
use piperine_embedded::configuration::{Edge, Level, Pull};
use piperine_embedded::description::{ChipDescription, PinId};
use piperine_embedded::hal::delay::DelayNs;
use piperine_embedded::hal::digital::{InputPin, OutputPin, StatefulOutputPin};
use piperine_embedded::interrupt::InterruptSource;
use piperine_mcu::firmware::SimulatedFirmware;
use piperine_mcu::link::{ADC_CHANNELS, Cause, PAD_COUNT, Resume};
use piperine_mcu::peripheral::{BusOutputs, Peripheral, PeripheralBus};
use piperine_mcu::peripherals::edge_detector::EdgeDetector;
use piperine_mcu::simulated::Simulated;
use piperine_mcu::tick::Tick;

use crate::bench::{Bench, CHIP, Core};

/// A firmware that reads pin 5 as high and as low and prints both answers.
struct UndecidedReader;

impl SimulatedFirmware for UndecidedReader {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut input = chip.input(PinId(5), Pull::None).expect("pad 5 is an input");
        let high = input.is_high();
        let low = input.is_low();
        writeln!(chip.console(), "{high:?} {low:?}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn a_level_never_decided_is_the_error_unknown() {
    // the level of pad 5 is 2, a pad that never crossed a threshold: both reads answer `ErrorKind::Other`
    let mut bench = Bench::of::<UndecidedReader>();
    bench.set_level("top.mcu", 5, 2, 0);
    bench.start(true).expect("the transient starts");
    bench.run_until(1_000).expect("the core runs");
    let lines: Vec<String> = bench.lines("top.mcu").into_iter().map(|(_, text)| text).collect();
    assert_eq!(lines, ["Err(Other) Err(Other)"]);
}

/// A firmware that takes pin 7 as a flex pin through every mode, one call each 10 ticks.
struct ModeWalk;

impl SimulatedFirmware for ModeWalk {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let mut flex = chip.flex(PinId(7)).expect("pad 7 is a pin");
        flex.set_as_input(Pull::Down);
        flex.set_high().expect("a write cannot fail");
        assert_eq!(flex.is_set_high(), Ok(true), "an input keeps the level written");
        flex.set_as_output(Level::High);
        flex.set_low().expect("a write cannot fail");
        flex.set_as_open_drain(Pull::Up);
        flex.set_low().expect("a write cannot fail");
        flex.set_high().expect("a write cannot fail");
        flex.set_as_input(Pull::None);
        flex.set_as_output(Level::Low);
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn flex_pin_modes_map_to_drive_and_pull_codes() {
    // Each call costs 10 ticks. Taken at 0, released with no pull (the initial values); an input pulled down at 10; the
    // level set at 20 writes nothing; an output at high at 30; low at 40; open drain, pulled up, at 50 (released); low at
    // 60; high, which releases, at 70; an input with no pull at 80; an output at low at 90.
    // `drive`: 1 at 30, 0 at 40, 2 at 50, 0 at 60, 2 at 70, 0 at 90. `pull`: 2 (down) at 10, 1 (up) at 50, 0 at 80
    let mut bench = Bench::of::<ModeWalk>();
    bench.start(true).expect("the transient starts");
    bench.run_until(1_000).expect("the core runs");
    let after_start = |name: &str| -> Vec<(u64, u8)> {
        bench.changes(name).into_iter().filter(|(tick, _, _)| *tick > 0).map(|(tick, _, bytes)| (tick, bytes[0])).collect()
    };
    assert_eq!(after_start("top.mcu.drive[7]"), [(30, 1), (40, 0), (50, 2), (60, 0), (70, 2), (90, 0)]);
    assert_eq!(after_start("top.mcu.pull[7]"), [(10, 2), (50, 1), (80, 0)]);
}

/// The inputs of a resume in which pad 6 has been crossed `edges` times and reads `level`.
struct Crossed;

impl Crossed {
    /// Such a resume.
    fn resume(edges: u32, level: u8) -> Resume {
        let mut resume = Resume {
            now: Tick(0),
            cause: Cause::default(),
            levels: [0; PAD_COUNT],
            edges: [0; PAD_COUNT],
            done: [0; ADC_CHANNELS],
            codes: [0; ADC_CHANNELS],
            horizon: Tick(0),
        };
        resume.edges[6] = edges;
        resume.levels[6] = level;
        resume
    }

    /// Runs `detector` on those inputs and gives what it raised.
    fn advance(detector: &mut EdgeDetector, edges: u32, level: u8) -> Vec<InterruptSource> {
        let inputs = Crossed::resume(edges, level);
        let mut outputs = BusOutputs::default();
        detector.advance(&mut PeripheralBus::new(Tick(0), Tick(0), &inputs, &mut outputs));
        outputs.raised
    }
}

#[test]
fn an_edge_that_came_and_went_is_seen_by_its_count() {
    // From low, the count grows by 2 with the pad low again: it rose and fell. Watching the rising edges alone, a count
    // of 3 more with the pad high is rise, fall, rise: two rising edges, each raising the source of a rising edge
    let mut any = EdgeDetector::new(PinId(6));
    any.start(Edge::Any);
    assert_eq!(Crossed::advance(&mut any, 0, 0), []);
    Crossed::advance(&mut any, 2, 0);
    assert_eq!([any.take(), any.take(), any.take()], [Some(Edge::Rising), Some(Edge::Falling), None]);

    let mut rising = EdgeDetector::new(PinId(6));
    rising.start(Edge::Rising);
    Crossed::advance(&mut rising, 2, 0);
    let raised = Crossed::advance(&mut rising, 5, 1);
    assert_eq!(raised, [InterruptSource::Pin(PinId(6), Edge::Rising); 2]);
    assert_eq!([rising.take(), rising.take(), rising.take()], [Some(Edge::Rising), Some(Edge::Rising), None]);
    rising.stop();
    assert_eq!(Crossed::advance(&mut rising, 9, 0), [], "a stopped detector sees nothing");
}

#[test]
fn a_crossing_the_count_misses_is_seen_by_the_level() {
    // Armed with the pad low and a count of 0. The pad rises in the microstep in which the watch lands: the count is still
    // 0 and the level high, one rising edge. It then falls, counted: a count of 1 and the level low, one falling edge
    let mut any = EdgeDetector::new(PinId(6));
    any.start(Edge::Any);
    Crossed::advance(&mut any, 0, 0);
    assert_eq!(Crossed::advance(&mut any, 0, 1), [InterruptSource::Pin(PinId(6), Edge::Any)]);
    assert_eq!([any.take(), any.take()], [Some(Edge::Rising), None]);
    Crossed::advance(&mut any, 1, 0);
    assert_eq!([any.take(), any.take()], [Some(Edge::Falling), None]);
}

/// A firmware that pulls pad 0 low and releases it, and takes the two edges on pad 1, tied to it.
struct EdgeTaker;

impl SimulatedFirmware for EdgeTaker {
    const DESCRIPTION: &'static ChipDescription = &CHIP;

    fn run(mut chip: Simulated) -> ! {
        let input = chip.input(PinId(1), Pull::None).expect("pad 1 is an input");
        let mut wire = chip.open_drain(PinId(0), Pull::None).expect("pad 0 is an open-drain pin");
        input.handle().change(|detector| detector.start(Edge::Any));
        chip.delay_us(1);
        wire.set_low().expect("a write cannot fail");
        input.handle().wait(EdgeDetector::is_done);
        let first = input.handle().ask(EdgeDetector::take);
        wire.set_high().expect("a write cannot fail");
        input.handle().wait(EdgeDetector::is_done);
        let second = input.handle().ask(EdgeDetector::take);
        writeln!(chip.console(), "{first:?} {second:?}").expect("a line cannot fail");
        loop {
            chip.delay_ms(1);
        }
    }
}

#[test]
fn a_wait_for_an_edge_ends_at_the_crossing_of_the_pad() {
    // the wire of pads 0 and 1 is pulled up: it falls when pad 0 drives low and rises when pad 0 releases it
    let core = Core::of::<EdgeTaker>("top.mcu", &[]).expect("the core creates").tied(1, 1);
    let mut bench = Bench::with(vec![core]);
    bench.start(true).expect("the transient starts");
    bench.run_until(100_000).expect("the core runs");
    let lines: Vec<String> = bench.lines("top.mcu").into_iter().map(|(_, text)| text).collect();
    assert_eq!(lines, ["Some(Falling) Some(Rising)"]);
}
