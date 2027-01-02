//! Scope: chapter 41 of the Book, "Measure and act": the converter's firmware and its run, the arithmetic and the
//! loop of the firmware as they compile, and the break input, built from the listings and run against a
//! comparator on the board.

use crate::support;

use support::chapter::Chapter;
use support::firmware::{BoardRun, Boards, CodeOnly, FirmwareCrate, FirmwareWorkspace, Repository, Shown, FirmwareTarget};

/// The firmware of the break input, around the listings of the modulator and of the break.
struct Trip;

impl Trip {
    /// What separates the listing's set-up from the lines of the loop.
    const IN_THE_LOOP: &'static str = "// ... later, in the loop:";

    /// The imports and the wiring the two listings name.
    const PREAMBLE: &'static str = "use core::fmt::Write;\n\
        use piperine_embedded::hal::delay::DelayNs;\n\
        use piperine_embedded::hal::pwm::SetDutyCycle;\n\
        use piperine_embedded::power_pwm::{Alignment, BreakConfig, BreakInput, DeadTime, LegPins, PowerPwm, PowerPwmConfig, UpdatePoint};\n\
        struct Wiring {\n    timer: TimerId,\n    gate: LegPins,\n    overcurrent: PinId,\n}";

    /// The statements of the firmware: the wiring, `mcu-measure#6`, the set-up of `mcu-measure#9`, half a period of
    /// duty, and every 10 us the lines `mcu-measure#9` runs in its loop.
    fn body(modulator: &str, listing: &str) -> String {
        let (set_up, in_the_loop) = listing.split_once(Self::IN_THE_LOOP).expect("the listing says what runs in the loop");
        format!(
            "let wiring = Wiring {{\n    timer: Self::DESCRIPTION.power_timer(0),\n    gate: LegPins {{ high: Self::DESCRIPTION.output_pin(18), low: Self::DESCRIPTION.output_pin(19) }},\n    overcurrent: Self::DESCRIPTION.input_pin(4),\n}};\n\
             {modulator}\n{set_up}\
             let half = pwm.period_counts() / 2;\nlet _ = pwm.leg(0).set_duty_cycle(half as u16);\npwm.enable_outputs();\n\
             let mut port = chip.console();\nlet mut delay = chip.delay();\nloop {{\n    delay.delay_us(10);\n{in_the_loop}\n}}"
        )
    }
}

#[test]
fn the_firmware_reads_the_divider() {
    // Book claims held here: mcu-measure~9f6c22a0, mcu-measure~558fdd64, mcu-measure~4e91d852, mcu-measure~6c91be6c, mcu-measure~9d258303, mcu-measure~eba2b9c5, mcu-measure~cd3c8a86
    // mcu-measure#1 (held: built), mcu-measure#2 (run: the divider), mcu-measure#4 (held: the output of mcu-measure#3)
    let chapter = Chapter::read();
    let wrapper = FirmwareTarget::source("", "        let console = chip.console();\n        book_meter_firmware::Meter::run(chip, ChipDescription::GENERIC.adc_pin(2), console)");
    FirmwareWorkspace::build(&[
        FirmwareCrate::library("book-meter-firmware", &chapter.text("mcu-measure#1")),
        FirmwareCrate::simulated("book-meter-sim", &wrapper).over("book-meter-firmware"),
    ]);
    let divider = chapter.text("mcu-measure#2");
    let top = format!(
        "module Board() {{\n    signal chip: GenericPins;\n    signal v3: Electrical;\n    signal vout: Electrical;\n    let logic = Supply(v3, gnd) {{ volts: 3.3 }};\n    let mcu = GenericPackage(chip, v3, gnd) {{ firmware: Firmware }};\n{divider}\n}}\n"
    );
    let msl = format!("{}{}{top}", Boards::parts(), Boards::firmware("book-meter-sim"));
    let printed = BoardRun::with(&[("adc.msl", &msl)]).run(&chapter.text("mcu-measure#3"));
    Shown::holds("mcu-measure#4", &chapter.text("mcu-measure#4"), &printed.output());
}

#[test]
fn the_arithmetic_of_the_loop_is_the_examples_and_the_loop_compiles() {
    // mcu-measure#7 and mcu-measure#8 (held: built)
    let chapter = Chapter::read();
    let control = Repository::text("examples/bench_supply/firmware/src/control.rs");
    let arithmetic = chapter.text("mcu-measure#7");
    let (example, listing) = (CodeOnly::of(&control), CodeOnly::of(&arithmetic));
    assert_eq!(example, listing, "mcu-measure#7: the arithmetic of the example");
    let waiting = chapter.text("mcu-measure#8");
    let (items, body) = waiting.split_once("// ... inside the firmware").expect("the listing says where its lines go");
    let body = body.split_once('\n').expect("a line after the comment").1;
    let source = format!(
        "#![no_std]\nuse core::sync::atomic::{{AtomicBool, Ordering}};\nuse piperine_embedded::adc::OneShot;\nuse piperine_embedded::hal::delay::DelayNs;\nuse piperine_embedded::hal::pwm::SetDutyCycle;\n\
         use piperine_embedded::interrupt::{{InterruptSource, InterruptTable}};\nuse piperine_embedded::power_pwm::{{PowerPwm, PwmEvent}};\nuse piperine_embedded::{{Chip, ProvidesInterrupts}};\n{arithmetic}\n{items}\n\
         /// The loop.\npub struct Supply;\nimpl Supply {{\n    fn at_centre(_source: InterruptSource) {{\n        CENTRE.store(true, Ordering::Release);\n    }}\n\
         /// The listing.\npub fn run<C: ProvidesInterrupts, P: PowerPwm>(mut chip: C, mut pwm: P, mut sense: impl OneShot, mut control: VoltageLoop) -> ! {{\nlet mut delay = chip.delay();\n{body}\n    }}\n}}\n"
    );
    FirmwareWorkspace::build(&[FirmwareCrate::library("book-loop-firmware", &source)]);
}

#[test]
fn the_break_input_stops_the_stage() {
    // Book claims held here: mcu-measure~b1536e66, mcu-measure~e8b1f2d2
    // mcu-measure#6 and mcu-measure#9 (held: built and run), mcu-measure#11 (held: the output of mcu-measure#10)
    let chapter = Chapter::read();
    let body = Trip::body(&chapter.text("mcu-measure#6"), &chapter.text("mcu-measure#9"));
    FirmwareWorkspace::build(&[FirmwareCrate::simulated("book-trip-sim", &FirmwareTarget::source(Trip::PREAMBLE, &body))]);
    let top = Boards::top(
        "    let comparator = Button(v3, chip.gpio4);\n    let pull_down = Resistor(chip.gpio4, gnd) { r: 10k };\n    let high_gate = Resistor(chip.gpio18, gnd) { r: 10k };\n    let low_gate = Resistor(chip.gpio19, gnd) { r: 10k };",
    );
    let msl = format!("{}{}{}{top}", Boards::parts(), Boards::button("30u", "60u"), Boards::firmware("book-trip-sim"));
    let printed = BoardRun::with(&[("break.msl", &msl)]).run(&chapter.text("mcu-measure#10"));
    Shown::holds("mcu-measure#11", &chapter.text("mcu-measure#11"), &printed.output());
    let (high, low) = (printed.column("Board.chip.gpio18"), printed.column("Board.chip.gpio19"));
    let tripped = |time: f64| time > 31e-6 && time < 60e-6;
    assert!(high.iter().chain(&low).filter(|(time, _)| tripped(*time)).all(|(_, volts)| *volts < 0.1), "both gates rest while the break pin is high: {high:?} {low:?}");
    for (name, gate) in [("high", &high), ("low", &low)] {
        assert!(gate.iter().any(|(time, volts)| *time < 30e-6 && *volts > 3.0), "the {name} gate switches before the trip: {gate:?}");
    }
}
