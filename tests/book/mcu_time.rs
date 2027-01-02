//! Scope: chapter 43 of the Book, "Time and faults": the three echoes and the watchdog's lines as they compile,
//! and the runs of the two tasks and of the watchdog that expires.

use crate::support;

use support::chapter::Chapter;
use support::firmware::{BoardRun, Boards, FirmwareCrate, FirmwareWorkspace, Repository, Shown, FirmwareTarget};

#[test]
fn the_echoes_and_the_watchdog_lines_compile() {
    // mcu-time#1, mcu-time#2, mcu-time#3 and mcu-time#7 (held: built, not run)
    let chapter = Chapter::read();
    let source = format!(
        "#![no_std]\nuse core::convert::Infallible;\nuse piperine_embedded::bus::{{UartConfig, UartPins}};\nuse piperine_embedded::hal::delay::DelayNs;\nuse piperine_embedded::hal_nb::{{nb, serial}};\n\
         use piperine_embedded::interrupt::{{InterruptSource, InterruptTable}};\nuse piperine_embedded::io::{{Read, Write}};\nuse piperine_embedded::watchdog::Watchdog;\n\
         use piperine_embedded::{{Chip, Duration, ProvidesInterrupts, ProvidesUart, ProvidesWatchdog}};\n\
         /// What the polled echo does meanwhile.\npub struct Step;\nimpl Step {{\n    /// One step.\n    pub fn step(&mut self) {{}}\n}}\n\
         /// The control loop the watchdog guards.\npub struct Control;\nimpl Control {{\n    /// One pass.\n    pub fn run_once(&mut self) {{}}\n}}\n\
         /// The listings.\npub struct Echo;\nimpl Echo {{\n\
         /// Blocking.\npub fn blocking<C: ProvidesUart>(mut chip: C, pins: UartPins) -> ! {{\n{}\n}}\n\
         /// Polled.\npub fn polled(mut receiver: impl serial::Read<u8>, mut sender: impl serial::Write<u8, Error = Infallible>, mut blink: Step) -> ! {{\n{}\n}}\n\
         /// By interrupt.\npub fn interrupt<C: ProvidesUart + ProvidesInterrupts>(mut chip: C, pins: UartPins) -> ! {{\nlet mut delay = chip.delay();\n{}\n}}\n\
         fn on_byte(_source: InterruptSource) {{}}\n\
         /// The watchdog.\npub fn guarded<C: ProvidesWatchdog>(mut chip: C, mut control: Control) -> ! {{\n{}\n}}\n}}\n",
        chapter.text("mcu-time#1"),
        chapter.text("mcu-time#2"),
        chapter.text("mcu-time#3"),
        chapter.text("mcu-time#7"),
    );
    FirmwareWorkspace::build(&[FirmwareCrate::library("book-echo-firmware", &source)]);
}

#[test]
fn the_two_tasks_share_the_firmware() {
    // mcu-time#4 (held: built and run), mcu-time#6 (held: the output of mcu-time#5)
    let chapter = Chapter::read();
    let preamble = "use piperine_embedded::bus::{UartConfig, UartPins};\nuse piperine_embedded::hal::digital::StatefulOutputPin;\nuse piperine_embedded::hal_async::delay::DelayNs;\nuse piperine_embedded::io_async;\nuse piperine_mcu::executor::TaskSet;";
    let body = format!(
        "let pins = UartPins {{ port: Self::DESCRIPTION.uart_port(0), tx: PinId(4), rx: PinId(5) }};\nlet mut uart = ProvidesUart::uart(&mut chip, pins, &UartConfig::default()).expect(\"the port is free\");\n\
         let mut led = ProvidesGpio::output(&mut chip, PinId(0), Level::Low).expect(\"an output\");\nlet mut delay = chip.delay();\n{}",
        chapter.text("mcu-time#4")
    );
    FirmwareWorkspace::build(&[FirmwareCrate::simulated("book-tasks-sim", &FirmwareTarget::source(preamble, &body))]);
    let top = Boards::top("    signal host_tx: [Bit<u8>; 8] = [72, 105, 0, 0, 0, 0, 0, 0];\n    let led = Resistor(chip.gpio0, gnd) { r: 1k };\n    let pull_rx = Resistor(v3, chip.gpio5) { r: 10k };");
    let msl = format!("{}{}{top}", Boards::parts(), Boards::firmware("book-tasks-sim"));
    let printed = BoardRun::with(&[("tasks.msl", &msl)]).run(&chapter.text("mcu-time#5"));
    Shown::holds("mcu-time#6", &chapter.text("mcu-time#6"), &printed.output());
}

#[test]
fn a_watchdog_that_is_not_fed_resets_the_chip() {
    // Book claims held here: mcu-time~06f09768, mcu-time~663415b3, mcu-time~0876e119, mcu-time~4d1c3149
    // mcu-time#9 (held: the output of mcu-time#8); the firmware is the one the chapter describes: pin 0 high, one
    // feed of a 50 ms watchdog at 10 ms, then sleep
    let chapter = Chapter::read();
    let preamble = "use piperine_embedded::hal::{delay::DelayNs, digital::OutputPin};\nuse piperine_embedded::watchdog::Watchdog;";
    let body = "let mut led = ProvidesGpio::output(&mut chip, PinId(0), Level::High).expect(\"an output\");\nlet _ = led.set_high();\nlet mut delay = chip.delay();\n\
        let mut watchdog = chip.watchdog(Duration::milliseconds(50)).expect(\"the chip has a watchdog\");\ndelay.delay_ms(10);\nwatchdog.feed();\nloop {\n    delay.delay_ms(1);\n}";
    FirmwareWorkspace::build(&[FirmwareCrate::simulated("book-watchdog-sim", &FirmwareTarget::source(preamble, body))]);
    let top = Boards::top("    let load = Resistor(chip.gpio0, gnd) { r: 1k };");
    let msl = format!("{}{}{top}", Boards::parts(), Boards::firmware("book-watchdog-sim"));
    let printed = BoardRun::with(&[("watchdog.msl", &msl)]).run(&chapter.text("mcu-time#8"));
    Shown::holds("mcu-time#9", &chapter.text("mcu-time#9"), &printed.output());
}

#[test]
fn the_isolated_declaration_checks() {
    // mcu-time#10 (fragment of mcu-targets#6: the firmware's declaration, with `isolated`); it is checked, not run
    let chapter = Chapter::read();
    FirmwareWorkspace::build(&[FirmwareCrate::simulated("book-isolated-sim", &FirmwareTarget::source("", "        let mut delay = chip.delay();\n        loop {\n            piperine_embedded::hal::delay::DelayNs::delay_ms(&mut delay, 1);\n        }"))]);
    let declaration = chapter.text("mcu-time#10");
    let link = "../../target/debug/libbench_supply_sim.so";
    assert!(declaration.contains(link), "the declaration names its library");
    let declaration = declaration.replace(link, &Repository::library("book-isolated-sim").display().to_string());
    let top = Boards::top("").replace("firmware: Firmware", "firmware: BenchSupply");
    let msl = format!("{}{declaration}\n{top}", Boards::parts());
    let (accepted, said) = BoardRun::with(&[("isolated.msl", &msl)]).check("isolated.msl");
    assert!(accepted, "{said}");
}
