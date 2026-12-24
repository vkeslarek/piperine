//! The described chips, the limits and the conformance suite through `Session`.

use piperine_api::{Project, Record, RecordField, RequestOverrides, Session, Table, TableCell};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// One run of a board.
struct BoardRun {
    /// The table of the printed probes.
    table: Table,
    /// The records, in the order the run delivered them.
    records: Vec<Record>,
}

impl BoardRun {
    /// A transient to `stop` seconds of the run `name` of `project` printing `print`; the error is the report.
    fn of(project: &Project, name: Option<&str>, top: Option<&str>, stop: f64, print: &[&str]) -> Result<BoardRun, String> {
        let overrides = RequestOverrides {
            top: top.map(str::to_string),
            analysis: Some("transient".into()),
            stop: Some(stop),
            print: print.iter().map(|probe| probe.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(name, &overrides).map_err(|failure| failure.report())?;
        let mut session = Session::open(project, &spec, &CompileCache::shared().settings()).map_err(|failure| failure.report())?;
        let mut kept = Kept::default();
        let table = session.run(&mut kept).map_err(|failure| failure.report())?;
        Ok(BoardRun { table, records: kept.0 })
    }

    /// The times at which the real column `name` crosses `level`, interpolated between the rows, and its value halfway
    /// between the first crossing and the second.
    fn crossings(&self, name: &str, level: f64) -> (Vec<f64>, f64) {
        let column = self.table.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column {name}"));
        let points: Vec<(f64, f64)> = self
            .table
            .rows
            .iter()
            .map(|row| match (&row[0], &row[column]) {
                (TableCell::Real(time), TableCell::Real(value)) => (*time, *value),
                other => panic!("a time and a voltage, not {other:?}"),
            })
            .collect();
        let crossings: Vec<f64> = points
            .windows(2)
            .filter(|pair| (pair[0].1 < level) != (pair[1].1 < level))
            .map(|pair| pair[0].0 + (pair[1].0 - pair[0].0) * (level - pair[0].1) / (pair[1].1 - pair[0].1))
            .collect();
        let middle = (crossings[0] + crossings[1]) / 2.0;
        let value = points.iter().take_while(|point| point.0 <= middle).last().expect("a row before the middle").1;
        (crossings, value)
    }
}

/// A board with the firmware library `mcu_conformance` on the ESP32's package or on the generic chip.
struct ConformanceBoard {
    /// Whether GPIO39 is strapped high.
    strap_39: bool,
    /// Whether GPIO36 is strapped high.
    strap_36: bool,
    /// Whether the chip is the module's package, or the generic chip with the same pads and channels.
    package: bool,
    /// The params of the core, as the extern module declares them.
    params: &'static str,
    /// The rest of the board, in the names of the package: `chip.gpio18`.
    wires: String,
}

impl ConformanceBoard {
    /// The package with nothing but its straps low and a load of 1 kΩ on GPIO0.
    fn new() -> ConformanceBoard {
        ConformanceBoard { strap_39: false, strap_36: false, package: true, params: "", wires: String::new() }
    }

    /// The source of the board; its top is `Top`.
    fn source(&self) -> String {
        let pin = |number: u8| if self.package { format!("chip.gpio{number}") } else { format!("pad[{number}]") };
        let rail = |high: bool| if high { "v3" } else { "gnd" };
        let chip = if self.package {
            "signal chip: Esp32Wroom32EPins;\n    let mcu = Esp32Wroom32E(chip, v3, gnd) { firmware: Conformance };"
        } else {
            "signal pad: [Electrical; 40];\n    let mcu = Mcu(pad, [pad[36], pad[37], pad[38], pad[39], pad[32], pad[33], pad[34], pad[35]], \
             [pad[25], pad[26]], v3, v3, gnd) { firmware: Conformance };"
        };
        format!(
            "use std::mcu::{{Mcu, McuIo}};\n\
             use std::mcu::esp32::{{Esp32Wroom32E, Esp32Wroom32EPins}};\n\
             use std::bus::{{I2cTarget, UartEnd}};\n\
             module Resistor(p: Electrical, n: Electrical) {{ r: f64; }}\n\
             analog for Resistor {{ i(p, n) +> v(p, n) / r; }}\n\
             module Supply(p: Electrical) {{ volts: f64; }}\n\
             analog for Supply {{ v(p) +> volts; }}\n\
             #[link(\"{library}\")]\nextern \"cosim\" module Conformance(io: McuIo) {{ {params} }}\n\
             module Top() {{\n    signal v3: Electrical;\n    signal led: Electrical;\n    let rail = Supply(v3) {{ volts: 3.3 }};\n    \
             {chip}\n    \
             let strap_first = Resistor({first}, {first_rail}) {{ r: 10k }};\n    \
             let strap_second = Resistor({second}, {second_rail}) {{ r: 10k }};\n    \
             let led_wire = Short({led}, led);\n    let load = Resistor(led, gnd) {{ r: 1k }};\n{wires}}}\n",
            library = McuFixtureLibrary::path(McuFixtureLibrary::CONFORMANCE).display(),
            params = self.params,
            first = pin(39),
            first_rail = rail(self.strap_39),
            second = pin(36),
            second_rail = rail(self.strap_36),
            led = pin(0),
            wires = self.wires,
        )
    }

    /// A transient of the board to `stop` seconds.
    fn run(&self, stop: f64, print: &[&str]) -> Result<BoardRun, String> {
        let directory = tempfile::tempdir().expect("a directory for the design");
        let file = directory.path().join("top.msl");
        std::fs::write(&file, self.source()).expect("the design is written");
        let project = Project::file(&file).map_err(|failure| failure.report())?;
        BoardRun::of(&project, None, Some("Top"), stop, print)
    }
}

#[test]
fn both_packages_run_the_same_blink() {
    let mut runs = Vec::new();
    for package in [true, false] {
        let board = ConformanceBoard { strap_39: true, package, ..ConformanceBoard::new() };
        let run = board.run(8e-3, &["Top.led"]).unwrap_or_else(|report| panic!("{report}"));
        runs.push(run.crossings("Top.led", 1.6));
    }
    let [(module, module_high), (generic, generic_high)] = [runs[0].clone(), runs[1].clone()];
    // One firmware on the same costs: the edges fall together. A toggle is a pause of 1 ms and the write's microsecond.
    assert!(module.len() >= 7, "about eight edges in 8 ms: {module:?}");
    assert_eq!(module.len(), generic.len(), "{module:?} against {generic:?}");
    for (first, second) in module.iter().zip(&generic) {
        assert!((first - second).abs() < 100e-9, "{first} against {second}");
    }
    for pair in module.windows(2) {
        assert!((1.0e-3..1.01e-3).contains(&(pair[1] - pair[0])), "{pair:?}");
    }
    // The level differs, by the resistance of each package's pad against the load of 1 kΩ. The module's is 33 Ω, and its
    // leak of 66 MΩ is beside the load: 1 kΩ with 66 MΩ is 999.985 Ω, so 3.3 · 999.985 / 1032.985 = 3.194578 V. The
    // generic chip's is 25 Ω with a leak of 1 TΩ: 3.3 · 1000 / 1025 = 3.219512 V.
    assert!((module_high - 3.194578).abs() < 1e-4, "{module_high}");
    assert!((generic_high - 3.219512).abs() < 1e-4, "{generic_high}");
}

/// The example `bench_supply`: its board, its firmware library and the same firmware against a second chip.
struct BenchSupply;

impl BenchSupply {
    /// The root of the workspace.
    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The library of the firmware, built in a target directory of its own.
    fn library() -> std::path::PathBuf {
        let target = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("bench-supply");
        let built = std::process::Command::new(env!("CARGO"))
            .args(["build", "-p", "bench-supply-sim", "--offline", "--target-dir"])
            .arg(&target)
            .current_dir(BenchSupply::root())
            .status()
            .expect("cargo runs");
        assert!(built.success(), "the library of the firmware builds");
        target.join("debug/libbench_supply_sim.so")
    }

    /// A copy of the board's package in `directory`, its bench linked to `library`.
    fn board(directory: &std::path::Path, library: &std::path::Path) {
        let board = BenchSupply::root().join("examples/bench_supply/board");
        for file in ["Piperine.toml", "src/lib.msl", "src/power.msl", "src/sensors.msl", "benches/board.msl"] {
            let target = directory.join(file);
            std::fs::create_dir_all(target.parent().expect("a directory")).expect("the directory is made");
            let text = std::fs::read_to_string(board.join(file)).expect("a file of the board");
            let linked = text.replace("../../../../target/debug/libbench_supply_sim.so", &library.display().to_string());
            std::fs::write(target, linked).expect("the file is written");
        }
    }
}

impl BoardRun {
    /// What the records of the stream `rx` of the UART end `instance` spell.
    fn received(&self, instance: &str) -> String {
        let bytes: Vec<u8> = self
            .records
            .iter()
            .filter(|record| record.instance == instance && record.stream == "rx")
            .map(|record| match record.fields.first() {
                Some((_, RecordField::Integer(byte))) => *byte as u8,
                other => panic!("a byte, not {other:?}"),
            })
            .collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

#[test]
fn the_bench_supply_regulates_and_reports() {
    let directory = tempfile::tempdir().expect("a directory for the board");
    BenchSupply::board(directory.path(), &BenchSupply::library());
    let project = Project::at(directory.path()).unwrap_or_else(|failure| panic!("{}", failure.report()));
    // The first report follows 2000 periods of 5 µs, 10 ms, and the sensor's measurement of some 10 ms more.
    let run = BoardRun::of(&project, Some("board"), None, 25e-3, &["Board.vout"]).unwrap_or_else(|report| panic!("{report}"));
    let text = run.received("Board.terminal");
    let line = text.lines().next().unwrap_or_else(|| panic!("a line of telemetry: {text:?}"));
    let (code, temperature) = line.strip_prefix("vout=").and_then(|rest| rest.split_once(" t=")).unwrap_or_else(|| panic!("{line:?}"));
    // The loop holds the code 2482; 25 codes are 1 %.
    let code: i32 = code.parse().unwrap_or_else(|_| panic!("a code: {line:?}"));
    assert!((code - 2482).abs() <= 25, "{line}");
    // The sensor at 41.5 °C answers raw = round((41.5 + 45) / 175 · 65535) = 32393. `sht4x` computes it in fixed point of
    // 16 bits: -45 + 175 · 32393/65536 (the quotient by 65535, truncated to 16 bits, is 32393/65536) = 41.49864 °C,
    // truncated to 14 bits and then to milli: 41498.
    assert_eq!(temperature, "41498", "{line}");
    // The output at the code held: 2482/4095 · 3.3 V at the pin, times (22k + 10k)/10k = 6.400 V.
    let column = run.table.columns.iter().position(|column| column == "Board.vout").expect("the output");
    let at_report = run.table.rows.iter().take_while(|row| matches!(row[0], TableCell::Real(time) if time <= 9.9e-3)).last();
    let Some(TableCell::Real(volts)) = at_report.map(|row| &row[column]) else { panic!("a voltage") };
    assert!((volts - 6.4).abs() < 0.1, "{volts}");
}

#[test]
fn the_bench_supply_builds_for_a_second_chip() {
    let root = std::fs::canonicalize(BenchSupply::root()).expect("the workspace");
    let directory = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("second-chip");
    std::fs::create_dir_all(directory.join("src")).expect("the directory of the small crate");
    let manifest = format!(
        "[package]\nname = \"bench-supply-second-chip\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[dependencies]\n\
         bench-supply-firmware = {{ path = \"{root}/examples/bench_supply/firmware\" }}\n\
         piperine-embedded = {{ path = \"{root}/crates/piperine-embedded\" }}\n\n[workspace]\n",
        root = root.display()
    );
    std::fs::write(directory.join("Cargo.toml"), manifest).expect("the manifest is written");
    // The chip of the contract test of `piperine-embedded`: not the simulator's, and with no simulator in its graph.
    let chip = root.join("crates/piperine-embedded/tests/contract/second_chip.rs");
    std::fs::copy(chip, directory.join("src/second_chip.rs")).expect("the chip is copied");
    let library = "mod second_chip;\n\n/// The bench supply on the second chip.\npub fn supply() -> ! {\n    \
                   bench_supply_firmware::Supply::run(second_chip::SecondChip::default(), &bench_supply_firmware::boards::Wiring::BENCH_SUPPLY)\n}\n";
    std::fs::write(directory.join("src/lib.rs"), library).expect("the source is written");
    std::fs::copy(root.join("Cargo.lock"), directory.join("Cargo.lock")).expect("the lock is copied");
    let checked = std::process::Command::new(env!("CARGO"))
        .args(["check", "--offline", "--quiet", "--target-dir"])
        .arg(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("second-chip-target"))
        .current_dir(&directory)
        .output()
        .expect("cargo runs");
    assert!(checked.status.success(), "{}", String::from_utf8_lossy(&checked.stderr));
}

impl ConformanceBoard {
    /// The jumpers of `Esp32Jig::WIRED` on the board, without those of `removed`.
    fn jig(removed: &str) -> ConformanceBoard {
        let jumpers = [
            ("gpio_loop", "let gpio_loop = Short(chip.gpio18, chip.gpio35);"),
            ("adc_loop", "let adc_loop = Short(chip.gpio23, chip.gpio34);"),
            ("pwm_high", "let pwm_high = Short(chip.gpio16, chip.gpio32);"),
            ("pwm_low", "let pwm_low = Short(chip.gpio17, chip.gpio33);"),
            ("uart_loop", "let uart_loop = Short(chip.gpio13, chip.gpio14);"),
        ];
        let bus = "let pull_sda = Resistor(v3, chip.gpio21) { r: 4.7k };\n    \
                   let pull_scl = Resistor(v3, chip.gpio22) { r: 4.7k };\n    \
                   signal ready: Bit = true;\n    signal reply: [Bit<u8>; 1] = [0];\n    \
                   signal received: Bit<u8>;\n    signal written: Bit<u32>;\n    \
                   let target = I2cTarget(chip.gpio21, chip.gpio22, v3, gnd, ready, reply, received, written) { address: 0x44 };\n    \
                   signal host_tx: Bit<u8> = 0;\n    signal host_count: Bit<u32> = 0;\n    \
                   signal echoed: Bit<u8>;\n    signal echoes: Bit<u32>;\n    \
                   let pull_rx = Resistor(v3, chip.gpio3) { r: 10k };\n    \
                   let terminal = UartEnd(chip.gpio1, chip.gpio3, v3, gnd, host_tx, host_count, echoed, echoes) { baud: 115200.0 };";
        let mut wires = format!("    {bus}\n");
        for (name, wire) in jumpers {
            if name != removed {
                wires += &format!("    {wire}\n");
            }
        }
        ConformanceBoard { wires, ..ConformanceBoard::new() }
    }
}

#[test]
fn the_suite_passes_and_a_missing_jumper_is_named() {
    // Ten lines of some 40 bytes at 115200 baud are about 35 ms; the PWM is polled for 10 ms.
    let lines = |removed: &str| -> Vec<String> {
        let run = ConformanceBoard::jig(removed).run(80e-3, &[]).unwrap_or_else(|report| panic!("{report}"));
        run.received("Top.terminal").lines().map(str::to_string).collect()
    };
    let checks = [
        "gpio.output_reads_back",
        "gpio.pulls",
        "gpio.open_drain",
        "adc.follows_a_pin",
        "power_pwm.frequency",
        "power_pwm.duty",
        "power_pwm.dead_time",
        "uart.loopback",
        "i2c.absent_address_is_not_acknowledged",
        "i2c.target_acknowledges",
    ];
    let passes: Vec<String> = checks.iter().map(|check| format!("PASS {check}")).collect();
    assert_eq!(lines(""), passes);
    let without = lines("gpio_loop");
    assert_eq!(without.len(), checks.len(), "{without:#?}");
    assert!(without[0].starts_with("FAIL gpio.output_reads_back: "), "{}", without[0]);
    assert!(without[0].ends_with("(jumper `gpio_loop`)"), "{}", without[0]);
    assert_eq!(without[1..], passes[1..], "the suite goes on");
}

impl BoardRun {
    /// The last record of the stream `limits` of the memory `resource`: `(host, estimated, limit, state)`.
    fn limit(&self, resource: &str) -> (i128, i128, i128, String) {
        let text = |record: &Record, name: &str| match record.fields.iter().find(|field| field.0 == name) {
            Some((_, RecordField::Text(text))) => text.clone(),
            other => panic!("the text `{name}`, not {other:?}"),
        };
        let number = |record: &Record, name: &str| match record.fields.iter().find(|field| field.0 == name) {
            Some((_, RecordField::Integer(number))) => *number,
            other => panic!("the number `{name}`, not {other:?}"),
        };
        let record = self
            .records
            .iter()
            .filter(|record| record.stream == "limits" && text(record, "resource") == resource)
            .next_back()
            .unwrap_or_else(|| panic!("a record of the {resource}"));
        (number(record, "host"), number(record, "estimated"), number(record, "limit"), text(record, "state"))
    }

    /// The table `piperine-mcu limits` prints for the records of this run.
    fn table_of_limits(&self) -> String {
        let directory = tempfile::tempdir().expect("a directory for the records");
        let file = directory.path().join("records.jsonl");
        let mut lines = Vec::new();
        for record in &self.records {
            piperine_api::JsonRecord::write(record, &mut lines).expect("a line of JSON");
        }
        std::fs::write(&file, lines).expect("the records are written");
        let printed = std::process::Command::new(env!("CARGO"))
            .args(["run", "--quiet", "--offline", "-p", "piperine-mcu", "--features", "runner", "--bin", "piperine-mcu", "--target-dir"])
            .arg(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("piperine-mcu"))
            .args(["--", "limits"])
            .arg(&file)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("cargo runs");
        assert!(printed.status.success(), "{}", String::from_utf8_lossy(&printed.stderr));
        String::from_utf8_lossy(&printed.stdout).into_owned()
    }
}

#[test]
fn the_table_of_limits_marks_each_estimate() {
    let run = ConformanceBoard { strap_39: true, ..ConformanceBoard::new() }.run(3e-3, &[]).unwrap_or_else(|report| panic!("{report}"));
    // The module's limits: 4 MiB of flash and 520 KiB of RAM; no stack of its own. No factor is fitted for Xtensa.
    for (resource, limit) in [("flash", 4_194_304), ("static ram", 532_480), ("stack", 0), ("heap", 532_480)] {
        let (_, estimated, of, state) = run.limit(resource);
        assert_eq!((estimated, of), (0, limit), "{resource}");
        assert!(state.starts_with("not calibrated ("), "{resource}: {state}");
    }
    assert!(run.limit("flash").0 > 0 && run.limit("stack").0 > 0, "the host's numbers are there");
    let table = run.table_of_limits();
    assert!(table.starts_with("Estimates from the host's build"), "{table}");
    for resource in ["flash", "static ram", "stack", "heap"] {
        let row = table.lines().find(|line| line.contains(&format!(" {resource} "))).unwrap_or_else(|| panic!("a row of {resource}: {table}"));
        assert!(row.contains("not calibrated ("), "{row}");
    }
}

#[test]
fn a_constant_of_one_mebibyte_is_in_the_flash_estimate() {
    let run = ConformanceBoard { strap_39: true, ..ConformanceBoard::new() }.run(1e-3, &[]).unwrap_or_else(|report| panic!("{report}"));
    // The library's constant table is 1 MiB = 1048576 bytes; its code is far under 3 MiB.
    let flash = run.limit("flash").0;
    assert!((1_048_576..4_194_304).contains(&flash), "{flash}");
}

#[test]
fn over_the_limit_warns_or_fails_as_asked() {
    // The firmware holds 1 MiB of heap, over the module's 532480 bytes of RAM.
    let held = ConformanceBoard { strap_39: true, strap_36: true, ..ConformanceBoard::new() };
    let run = held.run(3e-3, &[]).unwrap_or_else(|report| panic!("over a limit is a warning: {report}"));
    let (host, _, limit, _) = run.limit("heap");
    assert!(host >= 1_048_576 && host > limit, "{host} of {limit}");
    let enforced = ConformanceBoard { params: "enforce_limits: bool = true;", ..held };
    let report = match enforced.run(3e-3, &[]) {
        Ok(_) => panic!("an enforced limit fails the run"),
        Err(report) => report,
    };
    assert!(report.contains("heap: ") && report.contains("over the chip's 532480"), "{report}");
}

#[test]
fn a_count_or_a_rate_the_chip_lacks_is_refused() {
    let asked = ConformanceBoard { strap_36: true, ..ConformanceBoard::new() };
    let run = asked.run(2e-3, &[]).unwrap_or_else(|report| panic!("{report}"));
    let said: Vec<String> = run
        .records
        .iter()
        .filter(|record| record.stream == "serial")
        .map(|record| match record.fields.first() {
            Some((_, RecordField::Text(text))) => text.clone(),
            other => panic!("a text, not {other:?}"),
        })
        .collect();
    // The module has two I2C buses and a 12-bit ADC of 2 MS/s; the default sample time of 1 µs and the conversion of 0.5 µs
    // make a round of 1.5 µs, so at most 666 666 conversions a second.
    assert_eq!(
        said,
        [
            "the chip has no I2C bus 3",
            "resolution (bits) 16 is out of range, the limit is 12",
            "sample rate (conversions/s) 3000000 is out of range, the limit is 666666",
        ]
    );
}
