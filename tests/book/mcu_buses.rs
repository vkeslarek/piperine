//! Scope: chapter 42 of the Book, "Talk to other parts": the thermometer over the community's driver, the sensor
//! model and the board's pull-ups, the runs with the good pull-up, the weak one and the short timeout, and the
//! fragment that reaches a memory over SPI.

use crate::support;

use support::chapter::Chapter;
use support::firmware::{BoardRun, Boards, FirmwareCrate, FirmwareWorkspace, Repository, Shown, FirmwareTarget};
use support::rust_listing::HeldText;

/// The thermometer of the chapter, on the boards of the chapter.
struct Bench;

impl Bench {
    /// The line of `mcu-buses#1` that makes the bus.
    const BUS: &'static str = "let bus = chip.i2c(bus, &I2cConfig::default().with_frequency(Hertz::kilo(400))).expect(\"the I2C bus\");";

    /// The dependency line of the driver.
    const DRIVER: &'static str = "sht4x = \"=0.2.0\"";

    /// Builds the library `name` around the thermometer `source`, on pins 21 and 22 of the generic chip.
    fn build(name: &str, source: &str) {
        let body = "        let console = chip.console();\n        let pins = bus::I2cPins { bus: Self::DESCRIPTION.i2c_bus(0), sda: Self::DESCRIPTION.open_drain_pin(21), scl: Self::DESCRIPTION.open_drain_pin(22) };\n        book_firmware::Thermometer::run(chip, pins, console)";
        let library = format!("book-{name}-firmware");
        let body = body.replace("book_firmware", &library.replace('-', "_"));
        FirmwareWorkspace::build(&[
            FirmwareCrate::library(&library, source).with(Self::DRIVER),
            FirmwareCrate::simulated(&format!("book-{name}-sim"), &FirmwareTarget::source("", &body)).over(&library),
        ]);
    }

    /// Builds the thermometer with the timeout of `mcu-buses#7`.
    fn build_short_timeout(chapter: &Chapter) {
        let source = chapter.text("mcu-buses#1");
        assert!(source.contains(Self::BUS), "the listing makes its bus");
        let configured = format!("{}\n        let bus = chip.i2c(bus, &config).expect(\"the I2C bus\");", chapter.text("mcu-buses#7"));
        Self::build("hasty", &source.replace(Self::BUS, &configured));
    }

    /// The board of the chapter with the library `library` and pull-ups of `pull`, as the lone file `file`, run
    /// by the command `mcu-buses#4` with that file.
    fn run(&self, chapter: &Chapter, library: &str, pull: &str, file: &str) -> support::firmware::Printed {
        let sensor = Repository::text("examples/bench_supply/board/src/sensors.msl");
        assert!(HeldText::line_in(&sensor, &chapter.text("mcu-buses#2")).is_some(), "mcu-buses#2: the sensor of the example");
        let parts = chapter.text("mcu-buses#3");
        assert!(parts.contains("r: 4.7k"), "the board has its pull-ups");
        let parts = parts.replace("r: 4.7k", &format!("r: {pull}"));
        let msl = format!("{}{}{}", Boards::with_parts(&format!("use std::bus::I2cMonitor;\n{sensor}")), Boards::firmware(library), Boards::top(&parts));
        let command = chapter.text("mcu-buses#4").replace("i2c_4_7k.msl", file);
        BoardRun::with(&[(file, &msl)]).run(&command)
    }
}

#[test]
fn the_sensor_is_read_with_both_pull_resistors() {
    // Book claims held here: mcu-buses~2d7d20d4, mcu-buses~e6b811f0, mcu-buses~f2c65c3f, mcu-buses~eeae46f9, mcu-buses~1d881dad, mcu-buses~f6315aae, mcu-buses~896a6364
    // mcu-buses#1 (held: built), mcu-buses#2 and mcu-buses#3 (run), mcu-buses#5 and mcu-buses#6 (held: the outputs)
    let chapter = Chapter::read();
    Bench::build("thermometer", &chapter.text("mcu-buses#1"));
    let good = Bench.run(&chapter, "book-thermometer-sim", "4.7k", "i2c_4_7k.msl");
    Shown::holds("mcu-buses#5", &chapter.text("mcu-buses#5"), &good.output());
    let weak = Bench.run(&chapter, "book-thermometer-sim", "100k", "i2c_100k.msl");
    Shown::holds("mcu-buses#6", &chapter.text("mcu-buses#6"), &weak.output());
}

#[test]
fn a_short_timeout_gives_up_on_the_weak_pull_up_only() {
    // Book claims held here: mcu-buses~a463a230, mcu-buses~2c219032, mcu-buses~7b9e779c, mcu-buses~f2c5c03d
    // mcu-buses#7 (held: built), mcu-buses#8 (held: the output with 100 kohm)
    let chapter = Chapter::read();
    Bench::build_short_timeout(&chapter);
    let weak = Bench.run(&chapter, "book-hasty-sim", "100k", "i2c_timeout_10us_100k.msl");
    Shown::holds("mcu-buses#8", &chapter.text("mcu-buses#8"), &weak.output());
    let good = Bench.run(&chapter, "book-hasty-sim", "4.7k", "i2c_timeout_10us_4_7k.msl").output();
    let shown = chapter.text("mcu-buses#5");
    Shown::holds("mcu-buses#5", &shown.replace("run i2c_4_7k:", "run i2c_timeout_10us_4_7k:"), &good);
}

#[test]
fn the_memory_is_reached_over_spi_through_a_foreign_crate() {
    // mcu-buses#9 (held: built)
    let chapter = Chapter::read();
    let source = format!(
        "#![no_std]\nuse embedded_hal_bus::spi::ExclusiveDevice;\nuse piperine_embedded::bus::{{SpiConfig, SpiPins}};\nuse piperine_embedded::hal::spi::MODE_0;\nuse piperine_embedded::{{Chip, Hertz, Level, PinId, ProvidesGpio, ProvidesSpi}};\n\
         /// Where the memory is.\npub struct Wiring {{\n    /// The bus.\n    pub flash: SpiPins,\n    /// The select pin.\n    pub flash_select: PinId,\n}}\n\
         /// The listing.\npub fn reach<C: ProvidesSpi + ProvidesGpio>(mut chip: C, wiring: Wiring) {{\n{}\nlet _ = device;\n}}\n",
        chapter.text("mcu-buses#9")
    );
    FirmwareWorkspace::build(&[FirmwareCrate::library("book-spi-firmware", &source).with("embedded-hal-bus = \"=0.3.0\"")]);
}
