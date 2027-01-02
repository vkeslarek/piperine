//! Unmodified drivers of crates.io against models of their parts.
//!
//! Each bench places the generic chip in its package, a firmware library that runs the driver, and a model in MSL of the
//! part on the pins the firmware uses. What is asserted is what the driver decoded, as the firmware prints it.

use piperine_api::{JsonRecord, Project, Record, RequestOverrides, RunSink, Session};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use serde_json::Value;

/// The records of a run of a bench, each as the object of its JSON line.
#[derive(Default)]
struct DriverRecords(Vec<Value>);

impl RunSink for DriverRecords {
    /// Keeps the record.
    fn record(&mut self, record: &Record) {
        let mut line = Vec::new();
        JsonRecord::write(record, &mut line).expect("a vector takes writes");
        self.0.push(serde_json::from_slice(&line).expect("a record is one JSON object"));
    }
}

impl DriverRecords {
    /// What the firmware printed, a line each.
    fn printed(&self) -> Vec<String> {
        let lines = self.0.iter().filter(|record| record["stream"] == "serial" && record["analysis"] == "transient");
        lines.map(|record| record["fields"]["text"].as_str().expect("a line is text").to_string()).collect()
    }

    /// The time between two rises of the line of the probe `probe`, for each rise it saw after another.
    fn periods(&self, probe: &str) -> Vec<f64> {
        let instance = format!("Top.{probe}");
        let periods = self.0.iter().filter(|record| record["instance"] == instance.as_str() && record["stream"] == "period");
        periods.map(|record| record["fields"]["seconds"].as_f64().expect("a time is a number")).collect()
    }

    /// The `seconds` of each rise a probe measured.
    fn rises(&self) -> Vec<f64> {
        let rises = self.0.iter().filter(|record| record["stream"] == "rise" && record["analysis"] == "transient");
        rises.map(|record| record["fields"]["seconds"].as_f64().expect("a time is a number")).collect()
    }
}

/// A firmware on the generic chip and the circuit of its part.
struct DriverBench {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

impl DriverBench {
    /// The supply and the passives of every bench.
    const PARTS: &'static str = "\
module Resistor(p: Electrical, n: Electrical) { r: f64; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Capacitor(p: Electrical, n: Electrical) { c: f64; }
analog for Capacitor { i(p, n) +> c * ddt(p, n); }
module Supply(p: Electrical) { volts: f64; }
analog for Supply { v(p) +> volts; }
";

    /// The time from 30 % to 70 % of the supply of a released line, and the time from one rise past 70 % to the next.
    const PROBE: &'static str = "\
module RiseProbe(line: Electrical, vdd: Electrical, vss: Electrical) {
    signal low: Tracked;
    signal high: Tracked;
    signal start: Bit<f64> = 0.0;
    signal armed: Bit = false;
    signal last: Bit<f64> = 0.0;
}
analog for RiseProbe {
    potential(low) +> v(line, vss) - 0.3 * v(vdd, vss);
    potential(high) +> v(line, vss) - 0.7 * v(vdd, vss);
}
digital for RiseProbe {
    on above(low) { start <- now(); armed <- true; }
    on above(high) {
        if armed {
            emit(\"rise\", seconds: now() - start);
            if last > 0.0 { emit(\"period\", seconds: now() - last); }
            last <- now();
            armed <- false;
        }
    }
}
";

    /// An SHT4x at 0x44: 8.3 ms after the command 0xFD it answers 0x6666 and 0x8000, each with its CRC.
    const SHT4X: &'static str = "\
module Sht4xModel(sda: Electrical, scl: Electrical, vdd: Electrical, vss: Electrical) {
    signal ready: Bit = true;
    signal reply: [Bit<u8>; 6] = [0x66, 0x66, 0x93, 0x80, 0x00, 0xA2];
    signal received: Bit<u8>;
    signal written: Bit<u32>;
    let wire = I2cTarget(sda, scl, vdd, vss, ready, reply, received, written) { address: 0x44 };
}
digital for Sht4xModel {
    on written.changed() && written != 0 {
        if received == 0xFD {
            ready <- false;
            ready <- true after 8.3m;
        }
    }
}
";

    /// An INA219 at 0x40: register 1 holds a shunt voltage of 4000 (40 mV), register 2 a bus voltage of 3000 (12 V) with
    /// the conversion-ready bit.
    const INA219: &'static str = "\
module Ina219Model(sda: Electrical, scl: Electrical, vdd: Electrical, vss: Electrical) {
    signal ready: Bit = true;
    signal reply: [Bit<u8>; 2] = [0x00, 0x00];
    signal received: Bit<u8>;
    signal written: Bit<u32>;
    let wire = I2cTarget(sda, scl, vdd, vss, ready, reply, received, written) { address: 0x40 };
}
digital for Ina219Model {
    on written.changed() && written != 0 {
        if received == 1 {
            reply <- [0x0F, 0xA0];
        } else {
            reply <- [0x5D, 0xC2];
        }
    }
}
";

    /// A W25Q32: 0x4B answers the unique id after four dummy bytes, 0x03 the memory from its address, whose byte `a` holds
    /// `(7 a + 3) mod 256`.
    const W25Q32: &'static str = "\
module W25q32Model(sck: Electrical, mosi: Electrical, miso: Electrical, select: Electrical, vdd: Electrical, vss: Electrical) {
    signal reply: Bit<u8> = 0;
    signal received: Bit<u8>;
    signal count: Bit<u32>;
    signal released: Bit;
    signal base: Bit<u32> = 0;
    signal command: Bit<u8> = 0;
    signal address: Bit<u32> = 0;
    signal identity: [Bit<u8>; 8] = [0xD1, 0x66, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66];
    let wire = SpiTarget(sck, mosi, miso, select, vdd, vss, reply, received, count);
    let choice = LineReceiver(select, vdd, vss, released);
}
digital for W25q32Model {
    on released.changed() {
        if !released {
            base <- count;
            command <- 0;
            address <- 0;
        }
    }
    // after the k-th byte of a selection, the reply is that of the byte of index k
    on count.changed() && count != 0 {
        let k: u32 = count - base;
        if k == 1 {
            command <- received;
        } else if command == 0x4B {
            if k >= 5 && k < 13 {
                reply <- identity[k - 5];
            }
        } else if command == 0x03 {
            if k <= 4 {
                address <- (address << 8) | (received as u32);
            }
            if k == 4 {
                reply <- ((((address << 8) | (received as u32)) * 7 + 3) & 0xFF) as u8;
            } else if k > 4 {
                reply <- (((address + k - 4) * 7 + 3) & 0xFF) as u8;
            }
        }
    }
}
";

    /// A DS18B20 alone on its line, holding 25.0625 degrees: it answers a reset with a presence pulse, takes a ROM command
    /// and a function, and gives its scratchpad. A slot is sampled 30 us after its fall.
    const DS18B20: &'static str = "\
module Ds18b20Model(line: Electrical, vdd: Electrical, vss: Electrical) {
    signal high: Bit;
    signal pull: Bit = false;
    signal fell: Bit<f64> = 0.0;
    signal sample: Bit<u32> = 0;
    signal shift: Bit<u8> = 0;
    signal bits: Bit<u8> = 0;
    signal skipped: Bit<u8> = 0;
    signal index: Bit<u32> = 0;
    // 0 the ROM command, 1 the address of a match, 2 the function, 3 the scratchpad, 4 nothing
    signal phase: Bit<u8> = 4;
    signal scratchpad: [Bit<u8>; 9] = [0x91, 0x01, 0x4B, 0x46, 0x7F, 0xFF, 0x0C, 0x10, 0x70];
    let receiver = LineReceiver(line, vdd, vss, high);
    let driver = OpenDrain(pull, line, vss);
}
digital for Ds18b20Model {
    on high.changed() {
        if !high {
            fell <- now();
            if phase == 3 {
                if index < 72 && ((scratchpad[index >> 3] >> (index & 7)) & 1) == 0 {
                    pull <- true;
                    pull <- false after 30u;
                }
                index <- index + 1;
            } else if !pull {
                sample <- sample + 1 after 30u;
            }
        } else if now() - fell > 400u {
            pull <- true after 30u;
            pull <- false after 130u;
            phase <- 0;
            bits <- 0;
            index <- 0;
        }
    }
    on sample.changed() && sample != 0 {
        let value: u8 = (shift >> 1) | (if high { 0x80 } else { 0 });
        shift <- value;
        if bits == 7 {
            bits <- 0;
            if phase == 0 {
                skipped <- 0;
                phase <- if value == 0x55 { 1 } else if value == 0xCC { 2 } else { 4 };
            } else if phase == 1 {
                skipped <- skipped + 1;
                if skipped == 7 { phase <- 2; }
            } else if phase == 2 {
                phase <- if value == 0xBE { 3 } else { 4 };
            }
        } else {
            bits <- bits + 1;
        }
    }
}
";

    /// A PMSx003 in active mode: one frame of 32 bytes, a byte each 1.2 ms from 1.2 ms on. PM1.0 is 10, PM2.5 25, PM10 40.
    const PMSX003: &'static str = "\
module Pmsx003Model(from_chip: Electrical, to_chip: Electrical, vdd: Electrical, vss: Electrical) {
    signal frame: [Bit<u8>; 32] = [0x42, 0x4D, 0, 28, 0, 10, 0, 25, 0, 40, 0, 11, 0, 26, 0, 41, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x44];
    signal byte: Bit<u8> = 0;
    signal sent: Bit<u32> = 0;
    signal received: Bit<u8>;
    signal count: Bit<u32>;
    let end = UartEnd(from_chip, to_chip, vdd, vss, byte, sent, received, count) { baud: 9600.0 };
}
digital for Pmsx003Model {
    on every(1.2m, 1.2m) {
        if sent < 32 {
            byte <- frame[sent];
            sent <- sent + 1;
        }
    }
}
";

    /// The bench of the library `library`: `parts` and `circuit` around the package, which is on `pins` and `v3`.
    fn of(library: &str, uses: &str, models: &[&str], circuit: &str) -> DriverBench {
        let path = McuFixtureLibrary::path(library);
        let source = format!(
            "use std::mcu::{{GenericPackage, GenericPins, McuIo}};\nuse std::bus::{{{uses}}};\n{parts}{models}\
             #[link(\"{path}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{}}\n\
             module Top() {{\n    signal v3: Electrical;\n    signal pins: GenericPins;\n    \
             let rail = Supply(v3) {{ volts: 3.3 }};\n    \
             let mcu = GenericPackage(pins, v3, gnd) {{ firmware: Firmware }};\n{circuit}}}\n",
            parts = DriverBench::PARTS,
            models = models.concat(),
            path = path.display(),
        );
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        DriverBench { directory }
    }

    /// The I2C bus on the pins `sda` and `scl` with pull-ups of `pull_up` ohms, 100 pF a line, the part `model` and, on
    /// SCL, a probe named `clock`.
    fn bus(clock: &str, sda: usize, scl: usize, model: &str, pull_up: &str) -> String {
        format!(
            "    let {clock}_up_data = Resistor(v3, pins.gpio{sda}) {{ r: {pull_up} }};\n    \
             let {clock}_up_clock = Resistor(v3, pins.gpio{scl}) {{ r: {pull_up} }};\n    \
             let {clock}_data = Capacitor(pins.gpio{sda}, gnd) {{ c: 100p }};\n    \
             let {clock}_clock = Capacitor(pins.gpio{scl}, gnd) {{ c: 100p }};\n    \
             let {clock}_part = {model}(pins.gpio{sda}, pins.gpio{scl}, v3, gnd);\n    \
             let {clock} = RiseProbe(pins.gpio{scl}, v3, gnd);\n"
        )
    }

    /// The bench of a firmware with one I2C bus, on pins 0 and 1.
    fn i2c(library: &str, model: &str, name: &str, pull_up: &str) -> DriverBench {
        DriverBench::of(library, "I2cTarget", &[DriverBench::PROBE, model], &DriverBench::bus("scl", 0, 1, name, pull_up))
    }

    /// The bench of `mcu_sht4x`: a sensor on pins 0 and 1, read with the default timeout, and one on pins 8 and 9, read
    /// with 10 us.
    fn sensors(pull_up: &str) -> DriverBench {
        let circuit = [("patient", 0, 1), ("hasty", 8, 9)]
            .map(|(clock, sda, scl)| DriverBench::bus(clock, sda, scl, "Sht4xModel", pull_up))
            .concat();
        DriverBench::of(McuFixtureLibrary::SHT4X, "I2cTarget", &[DriverBench::PROBE, DriverBench::SHT4X], &circuit)
    }

    /// The records of a transient of the design to `stop`.
    fn run(&self, stop: f64) -> DriverRecords {
        let file = self.directory.path().join("top.msl");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(stop),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session =
            Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()));
        let mut records = DriverRecords::default();
        session.run(&mut records).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
        records
    }

    /// Whether each rise is `0.8473 R C`, the time from 30 % to 70 % of an RC of `resistance` and 100 pF, within 1 %.
    fn rises_as(rises: &[f64], resistance: f64) -> bool {
        let wanted = (7.0f64 / 3.0).ln() * resistance * 100e-12;
        !rises.is_empty() && rises.iter().all(|rise| (rise - wanted).abs() < 0.01 * wanted)
    }

    /// Whether the clock of `periods` is one of `wanted` seconds: at least 60 of them within 1 % and none shorter. The
    /// longer ones are the gaps between transactions.
    fn clocked_at(periods: &[f64], wanted: f64) -> bool {
        periods.iter().all(|period| *period > 0.99 * wanted)
            && periods.iter().filter(|period| (**period - wanted).abs() < 0.01 * wanted).count() >= 60
    }
}

#[test]
fn a_pull_up_too_large_is_the_drivers_error() {
    // `sht4x` 0.2.0 decodes -45 + 175 * 0x6666 / 0xFFFF and -6 + 125 * 0x8000 / 0xFFFF in 16.16 fixed point: the
    // quotients are 26214 / 65536 and 1 / 2, so 24.998 degrees and 56.5 %.
    //
    // At 400 kHz a bit is 1.25 us low and 1.25 us high, the high counted from the instant SCL reads high, at 70 % of the
    // supply: 1.204 R C after its release. With 2.2 kOhm and 100 pF that is 265 ns, a bit of 2.765 us; with 100 kOhm it
    // is 12.04 us, a bit of 14.54 us, 69 kHz for the 400 kHz asked for. The second sensor gives a held clock 10 us.
    let good = DriverBench::sensors("2.2k").run(25e-3);
    assert_eq!(good.printed(), ["t=24998 h=56500", "t=24998 h=56500"]);
    assert!(DriverBench::clocked_at(&good.periods("patient"), 2.765e-6), "{:?}", good.periods("patient"));
    assert!(DriverBench::clocked_at(&good.periods("hasty"), 2.765e-6), "{:?}", good.periods("hasty"));
    assert!(DriverBench::rises_as(&good.rises(), 2.2e3), "{:?}", good.rises());
}

#[test]
fn a_large_pull_up_is_a_bus_fault() {
    let slow = DriverBench::sensors("100k").run(25e-3);
    assert_eq!(slow.printed(), ["t=24998 h=56500", "bus fault Bus"]);
    assert!(DriverBench::clocked_at(&slow.periods("patient"), 14.54e-6), "{:?}", slow.periods("patient"));
    assert!(DriverBench::rises_as(&slow.rises(), 100e3), "{:?}", slow.rises());

}

#[test]
fn the_current_monitor_and_the_flash_drivers_read_their_models() {
    // `ina219` 0.2.1: the bus register is 4 mV a step above its three flag bits, the shunt register 10 uV a step
    let monitor = DriverBench::i2c(McuFixtureLibrary::INA219, DriverBench::INA219, "Ina219Model", "4.7k").run(2e-3);
    assert_eq!(monitor.printed(), ["bus=12000 shunt=40000"]);

    // `w25q32jv` 0.5.1: the id of the model, and the bytes at 0x10 to 0x13, (7 a + 3) mod 256
    let circuit = "    let part = W25q32Model(pins.gpio2, pins.gpio3, pins.gpio4, pins.gpio5, v3, gnd);\n";
    let flash = DriverBench::of(McuFixtureLibrary::W25Q32, "LineReceiver, SpiTarget", &[DriverBench::W25Q32], circuit).run(1e-3);
    assert_eq!(flash.printed(), ["id=[209, 102, 17, 34, 51, 68, 85, 102] data=[115, 122, 129, 136]"]);
}

#[test]
fn a_driver_of_the_old_line_runs_through_compat() {
    // `sht4x` 0.1.0 depends on `embedded-hal` 0.2.7 and on no 1.0 trait, so it runs only through the 0.2 views
    // `embedded-hal-compat` makes of the chip's bus and delay; it decodes what 0.2.0 does
    let legacy = DriverBench::i2c(McuFixtureLibrary::LEGACY, DriverBench::SHT4X, "Sht4xModel", "4.7k").run(12e-3);
    assert_eq!(legacy.printed(), ["t=24998 h=56500"]);

}

#[test]
fn the_one_wire_and_the_serial_drivers_read_their_models() {
    // `one-wire-bus` 1.0.0 and `ds18b20` 1.0.0 on pin 0: 0x0191 sixteenths is 25.0625, and the alarms are 0x4B and 0x46;
    // the conversion the driver waits for is 750 ms
    let circuit = "    let up = Resistor(v3, pins.gpio0) { r: 4.7k };\n    let part = Ds18b20Model(pins.gpio0, v3, gnd);\n";
    let thermometer =
        DriverBench::of(McuFixtureLibrary::DS18B20, "LineReceiver, OpenDrain", &[DriverBench::DS18B20], circuit).run(0.77);
    assert_eq!(thermometer.printed(), ["t=25.0625 alarms=75,70"]);

    // `pmsx003` 1.0.0 over `embedded-io` 0.6: the last of the 32 bytes starts at 38.4 ms
    let circuit = "    let up = Resistor(v3, pins.gpio1) { r: 4.7k };\n    let part = Pmsx003Model(pins.gpio0, pins.gpio1, v3, gnd);\n";
    let particles = DriverBench::of(McuFixtureLibrary::PMSX003, "UartEnd", &[DriverBench::PMSX003], circuit).run(42e-3);
    assert_eq!(particles.printed(), ["pm1_0=10 pm2_5=25 pm10=40"]);
}
