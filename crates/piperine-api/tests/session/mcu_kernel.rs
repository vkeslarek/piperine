//! The kernel of the simulated chip through `Session`: restarts, the held supply, the stop, the isolated form, and runs that
//! are the same bit for bit.
//!
//! Every design is `KernelBench`: the generic chip at its full width with the wires of the firmware `mcu_all`, whose case the
//! straps on the pads 40 and 41 choose.

use piperine_api::{Failure, Project, Record, RecordField, RequestOverrides, Session, Table, TableCell};
use piperine_mcu_fixtures::bench_designs::BenchDesigns;
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_mcu_fixtures::runner_program::McuRunnerProgram;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// The case of `mcu_all` a design straps.
#[derive(Clone, Copy)]
enum KernelCase {
    /// Both straps low.
    EveryPeripheral,
    /// Pad 40 high.
    Boots,
    /// Pad 41 high.
    Transfer,
}

/// A design that places the generic chip over `mcu_all`, written to a directory of its own.
struct KernelBench {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

/// The table and the records of one run.
#[derive(Debug, PartialEq)]
struct KernelRun {
    /// The table of the printed probes, each cell as its text to the last bit.
    rows: Vec<Vec<String>>,
    /// The names of its columns.
    columns: Vec<String>,
    /// The records, in the order the run delivered them.
    records: Vec<Record>,
}

impl KernelBench {
    /// The parts of the board, and the wires of the case `EveryPeripheral`: `loops` ties one pad to another through 100 Ω.
    const BOARD: &'static str = "\
module Resistor(p: Electrical, n: Electrical) { r: f64; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Source(p: Electrical) { volts: f64; }
analog for Source { v(p) +> volts; }
module Dip(p: Electrical) { high: f64; low: f64; t1: f64; t2: f64; signal down: Bit = false; }
digital for Dip { on at(t1) { down <- true; } on at(t2) { down <- false; } }
analog for Dip { v(p) +> transition(if down { low } else { high }, 0.0, 1u, 1u); }
";

    /// The wires from one pad to another of the case `EveryPeripheral`.
    const LOOPS: [(u32, u32); 6] = [(20, 21), (22, 23), (25, 26), (30, 31), (32, 34), (33, 35)];

    /// The design of `case`, its core with the params `params` (`name: value` text), its supply at 3.3 V except from `dip.0`
    /// to `dip.1` seconds, where it is 1 V.
    fn of(case: KernelCase, params: &str, dip: (f64, f64)) -> KernelBench {
        let (first, second) = match case {
            KernelCase::EveryPeripheral => ("vss", "vss"),
            KernelCase::Boots => ("vdd", "vss"),
            KernelCase::Transfer => ("vss", "vdd"),
        };
        let mut wires = format!("    let first = Resistor({first}, pad[40]) {{ r: 1k }};\n    let second = Resistor({second}, pad[41]) {{ r: 1k }};\n    let level = Resistor(vss, pad[38]) {{ r: 1k }};\n");
        for (from, to) in KernelBench::LOOPS {
            wires += &format!("    let loop{from} = Resistor(pad[{from}], pad[{to}]) {{ r: 100.0 }};\n");
        }
        for line in [27, 28] {
            wires += &format!("    let up{line} = Resistor(vdd, pad[{line}]) {{ r: 4.7k }};\n");
        }
        for channel in 1..=5 {
            wires += &format!("    let input{channel} = Source(adc[{channel}]) {{ volts: {:?} }};\n", 0.5 * f64::from(channel));
        }
        let source = format!(
            "use std::mcu::{{Mcu, McuIo}};\n{board}#[link(\"{library}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{ watchdog: f64 = 60.0; isolated: bool = false; }}\n\
             module Top() {{\n    signal pad: [Electrical; 64];\n    signal adc: [Electrical; 16];\n    signal dac: [Electrical; 4];\n    signal vdd: Electrical;\n    \
             signal vss: Electrical;\n    let supply = Dip(vdd) {{ high: 3.3, low: 1.0, t1: {t1:?}, t2: {t2:?} }};\n    let ground = Source(vss) {{ volts: 0.0 }};\n    \
             let mcu = Mcu(pad, adc, dac, vdd, vdd, vss) {{ firmware: Firmware {{ {params} }} }};\n{wires}}}\n",
            board = KernelBench::BOARD,
            library = McuFixtureLibrary::path(McuFixtureLibrary::ALL).display(),
            t1 = dip.0,
            t2 = dip.1,
        );
        KernelBench::written(source)
    }

    /// The chip alone, of `pads` pads, `adc` ADC and `dac` DAC channels and the params `params` (`, name: value` text), over
    /// `mcu_all`, which is built for 64, 16 and 4.
    fn chip(pads: u32, adc: u32, dac: u32, params: &str) -> KernelBench {
        let source = format!(
            "use std::mcu::{{Mcu, McuIo}};\n{board}#[link(\"{library}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{ watchdog: f64 = 60.0; }}\n\
             module Top() {{\n    signal pad: [Electrical; {pads}];\n    signal adc: [Electrical; {adc}];\n    signal dac: [Electrical; {dac}];\n    signal vdd: Electrical;\n    \
             let supply = Source(vdd) {{ volts: 3.3 }};\n    let mcu = Mcu(pad, adc, dac, vdd, vdd, gnd) {{ firmware: Firmware{params} }};\n}}\n",
            board = KernelBench::BOARD,
            library = McuFixtureLibrary::path(McuFixtureLibrary::ALL).display(),
        );
        KernelBench::written(source)
    }

    /// The run of the design `source`, whose text names `{library}`, over a library of its own (`name` with `mark` after
    /// its last byte) whose loaded file is removed once the session has loaded it: the firmware cannot be copied at a
    /// start.
    #[cfg(target_os = "linux")]
    fn run_without_its_file(source: &str, name: &str, mark: &str, stop: f64) -> Result<KernelRun, Failure> {
        let directory = tempfile::tempdir().expect("a directory for the design and its library");
        let library = directory.path().join("removed_firmware.so");
        // Bytes no other design links, so the cache entry that is removed is this run's alone.
        let mark = format!("{mark} of process {}", std::process::id());
        let mut bytes = std::fs::read(McuFixtureLibrary::path(name)).expect("the library is a file");
        bytes.extend(mark.as_bytes());
        std::fs::write(&library, bytes).expect("the library is written");
        let file = directory.path().join("top.msl");
        std::fs::write(&file, source.replace("{library}", &library.display().to_string())).expect("the design is written");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(stop), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        let maps = std::fs::read_to_string("/proc/self/maps").expect("the mapped files");
        let loaded = maps.lines().filter_map(|line| line.find('/').map(|start| &line[start..])).find(|path| {
            path.contains("/external-") && std::fs::read(path).is_ok_and(|bytes| bytes.ends_with(mark.as_bytes()))
        });
        std::fs::remove_file(loaded.expect("the library is mapped")).expect("the loaded file is removed");
        let mut kept = Kept::default();
        let table = session.run(&mut kept)?;
        Ok(KernelRun::of(&table, kept.0))
    }

    /// The design `source`, written to a directory of its own.
    fn written(source: String) -> KernelBench {
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        KernelBench { directory }
    }

    /// The design of `case` with a steady supply and the core's defaults.
    fn steady(case: KernelCase) -> KernelBench {
        KernelBench::of(case, "", (1.0, 2.0))
    }

    /// A transient to `stop` printing `print`, with every record kept.
    fn run(&self, stop: f64, print: &[&str]) -> Result<KernelRun, Failure> {
        let project = Project::file(&self.directory.path().join("top.msl")).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(stop),
            print: print.iter().map(|probe| probe.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        let mut kept = Kept::default();
        let table = session.run(&mut kept)?;
        Ok(KernelRun::of(&table, kept.0))
    }
}

/// The processes of the isolated firmwares this test program started.
struct FirmwareProcesses;

impl FirmwareProcesses {
    /// How many processes that this one started, ended and not waited for included, run a library of the bytes of `library`.
    fn of(library: &str) -> usize {
        let wanted = std::fs::read(McuFixtureLibrary::path(library)).expect("the library is a file");
        let own = std::process::id().to_string();
        let processes = std::fs::read_dir("/proc").expect("the processes of the system");
        let numbered = processes.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.join("stat").is_file());
        numbered
            .filter(|process| {
                // `<id> (<name>) <state> <parent> …`: the name may hold a space or a parenthesis.
                let stat = std::fs::read_to_string(process.join("stat")).unwrap_or_default();
                stat.rsplit_once(") ").and_then(|(_, rest)| rest.split(' ').nth(1)) == Some(own.as_str())
            })
            .filter(|process| {
                // A process not waited for has no command line left: it is counted, whichever its library was.
                let line = std::fs::read_to_string(process.join("cmdline")).unwrap_or_default();
                let words: Vec<&str> = line.split('\0').collect();
                line.is_empty() || (words.get(1) == Some(&"runner") && words.get(2).and_then(|file| std::fs::read(file).ok()).as_ref() == Some(&wanted))
            })
            .count()
    }
}

impl KernelRun {
    /// The run that gave `table` and `records`. An `f64` prints as the shortest text that reads back to its bits.
    fn of(table: &Table, records: Vec<Record>) -> KernelRun {
        let rows = table.rows.iter().map(|row| row.iter().map(|cell| format!("{cell:?}")).collect()).collect();
        KernelRun { rows, columns: table.columns.clone(), records }
    }

    /// The fields of the records of the core's stream `stream`: the tick of each, in femtoseconds, and its texts.
    fn texts(&self, stream: &str) -> Vec<(i64, Vec<String>)> {
        self.records
            .iter()
            .filter(|record| record.instance == "Top.mcu.core" && record.stream == stream)
            .map(|record| {
                let texts = record.fields.iter().map(|(name, field)| match field {
                    RecordField::Text(text) => text.clone(),
                    other => panic!("`{name}` is a text, not {other:?}"),
                });
                ((record.time.expect("a record of a transient has a time") * 1e15).round() as i64, texts.collect())
            })
            .collect()
    }

    /// The value of a discrete column `name` at its first row and at each change, with the tick of the change.
    fn changes(&self, name: &str) -> Vec<(i64, String)> {
        let column = self.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column {name} in {:?}", self.columns));
        let mut found: Vec<(i64, String)> = Vec::new();
        for row in &self.rows {
            if found.last().is_none_or(|(_, last)| *last != row[column]) {
                found.push(((KernelRun::time(row) * 1e15).round() as i64, row[column].clone()));
            }
        }
        found
    }

    /// The time of `row`, in seconds.
    fn time(row: &[String]) -> f64 {
        row[0].trim_start_matches("Real(").trim_end_matches(')').parse().expect("the first column is the time")
    }

    /// The text `changes` gives of the byte `value`.
    fn byte(value: i128) -> String {
        format!("{:?}", TableCell::Integer(value))
    }
}

#[test]
fn two_runs_with_every_peripheral_are_bit_identical() {
    let bench = KernelBench::steady(KernelCase::EveryPeripheral);
    let print = ["Top.mcu.io.drive[30]", "Top.mcu.io.dac_code[0]", "Top.pad[20]", "Top.pad[24]", "Top.pad[36]", "Top.dac[0]"];
    let run = || bench.run(1.1e-3, &print).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
    let first = run();
    let lines = first.texts("serial");
    // A pass takes longer than its conversions, its bytes and a tick of the timer (about 0.4 ms): two fit in 1.1 ms, and
    // each prints five lines, one with each peripheral's work in it.
    assert!(lines.len() >= 5, "a whole pass: {lines:?}");
    for word in ["adc", "spi", "i2c", "uart", "can", "capture", "encoder", "random", "ticks", "tripped false"] {
        assert!(lines.iter().any(|(_, text)| text[0].contains(word)), "{word}: {lines:?}");
    }
    assert_eq!(run(), first, "the same rows and records, to the last bit");
}

#[test]
fn a_brown_out_holds_the_firmware_and_its_return_starts_it_again() {
    // The supply leaves 3.3 V at 1.5 ms for 1 V, in 1 µs, and comes back at 2.5 ms. It passes the brown-out level, 2.4 V, a
    // fraction 0.9/2.3 of the way down, at 1.500391 ms; and 2.5 V, the level with its hysteresis, 1.5/2.3 of the way up, at
    // 2.500652 ms.
    let bench = KernelBench::of(KernelCase::Boots, "", (1.5e-3, 2.5e-3));
    let print = ["Top.mcu.io.drive[8]", "Top.mcu.io.drive[9]", "Top.pad[8]"];
    let run = bench.run(4e-3, &print).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
    let near = |tick: i64, wanted: f64| (tick as f64 * 1e-15 - wanted).abs() < 20e-9;
    let resets = run.texts("reset");
    assert_eq!(resets.len(), 1, "{resets:?}");
    assert_eq!(resets[0].1, ["brown-out", "cleared"]);
    assert!(near(resets[0].0, 2.5e-3 + 1.5 / 2.3 * 1e-6), "{resets:?}");
    // The firmware starts from its entry with a time of its own, and the count in its `static` value starts again.
    let lines: Vec<String> = run.texts("serial").into_iter().map(|(_, text)| text[0].clone()).collect();
    assert_eq!(lines, ["boot 1 at 0 us", "alive at 1002 us", "boot 1 at 0 us", "alive at 1002 us"]);
    // While it is held every pad is released, and no edge of the wave committed ahead lands.
    let (down, up) = (1.5e-3 + 0.9 / 2.3 * 1e-6, resets[0].0);
    let mut held = run.changes("Top.mcu.io.drive[8]");
    // A row of the start may still have the pad released.
    held.retain(|(tick, code)| *tick > 0 || *code != KernelRun::byte(2));
    assert_eq!(held.iter().map(|(_, code)| code.clone()).collect::<Vec<_>>(), [1, 2, 1].map(KernelRun::byte), "driven, released, driven: {held:?}");
    let released = held[1].0;
    assert!(near(released, down), "released at {released}");
    let wave = run.changes("Top.mcu.io.drive[9]");
    assert!(wave.iter().all(|(tick, _)| *tick <= released || *tick >= up), "no edge between {released} and {up}: {wave:?}");
    assert!(wave.iter().any(|(tick, code)| *tick == released && *code == KernelRun::byte(2)), "the wave's pad is released with it: {wave:?}");
}

#[test]
fn each_chip_and_each_run_has_the_static_values_of_its_own_firmware() {
    // Two chips on a board have two memories, whatever their firmware: the starts each counts in a `static` value are its own
    // (Part III §8.5.18), and a reset initialises them. Both start at 0 and once more after the dip of their supply, and each
    // start counts 1; and so again in a second session of the same process, and in two sessions that run at the same time.
    let core = "    let mcu = Mcu(pad, adc, dac, vdd, vdd, gnd) { firmware: Firmware };\n    let high = Resistor(vdd, pad[40]) { r: 1k };\n    let low = Resistor(gnd, pad[41]) { r: 1k };\n";
    let nets = "    signal pad: [Electrical; 64];\n    signal adc: [Electrical; 16];\n    signal dac: [Electrical; 4];\n";
    let source = format!(
        "use std::mcu::{{Mcu, McuIo}};\n{board}#[link(\"{library}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{ watchdog: f64 = 60.0; }}\n\
         module Board(vdd: Electrical) {{\n{nets}{core}}}\n\
         module Top() {{\n    signal vdd: Electrical;\n    let supply = Dip(vdd) {{ high: 3.3, low: 1.0, t1: 0.3e-3, t2: 0.4e-3 }};\n    \
         let first = Board(vdd);\n    let second = Board(vdd);\n}}\n",
        board = KernelBench::BOARD,
        library = McuFixtureLibrary::path(McuFixtureLibrary::ALL).display(),
    );
    let bench = KernelBench::written(source);
    let counts = || {
        let run = bench.run(0.6e-3, &["Top.vdd"]).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
        ["Top.first.mcu.core", "Top.second.mcu.core"].map(|chip| {
            let lines = run.records.iter().filter(|record| record.instance == chip && record.stream == "serial");
            lines.map(|record| format!("{:?}", record.fields[0].1)).collect::<Vec<_>>()
        })
    };
    let wanted = ["boot 1 at 0 us"; 2].map(|line| format!("{:?}", RecordField::Text(line.into())));
    let own = |seen: [Vec<String>; 2]| seen.iter().for_each(|lines| assert_eq!(lines[..], wanted, "each chip counts its own starts"));
    own(counts());
    own(counts());
    std::thread::scope(|scope| {
        let running = [scope.spawn(counts), scope.spawn(counts)];
        running.into_iter().for_each(|run| own(run.join().expect("the run ends")));
    });
}

#[test]
fn a_chip_that_differs_from_the_description_is_refused_by_name() {
    let cases = [
        (KernelBench::chip(63, 16, 4, ""), "`pads` is 63 in the design and 64 in"),
        (KernelBench::chip(64, 15, 4, ""), "`adc_channels` is 15 in the design and 16 in"),
        (KernelBench::chip(64, 16, 3, ""), "`dac_channels` is 3 in the design and 4 in"),
        (KernelBench::chip(64, 16, 4, ", adc_bits: 10"), "`adc_bits` is 10 in the design and 12 in"),
        (KernelBench::chip(64, 16, 4, ", dac_bits: 12"), "`dac_bits` is 12 in the design and 8 in"),
    ];
    for (bench, message) in cases {
        let report = bench.run(1e-3, &["Top.vdd"]).expect_err(message).report();
        assert!(report.contains("`Top.mcu.core`"), "the instance: {report}");
        assert!(report.contains(message) && report.contains("the description of `generic`"), "{message}: {report}");
        assert!(!report.contains("panicked"), "before the firmware runs: {report}");
    }
}

#[test]
fn a_transaction_in_flight_at_the_stop_leaves_no_record_after_it() {
    // The firmware is at most 1 ms ahead of the circuit, so at 0 it has printed all its lines, 10 µs apart, and the end of a
    // transfer it holds for 150 µs. The stop at 105 µs is between the line of 100 µs and the next.
    let run = KernelBench::steady(KernelCase::Transfer).run(105e-6, &["Top.vdd"]).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
    let expected: Vec<(i64, Vec<String>)> = (0..=10).map(|line| (line * 10_000_000_000, vec![format!("line {line}")])).collect();
    assert_eq!(run.texts("serial"), expected);
    // The generic chip limits no memory, so nothing else comes from another stream.
    assert!(run.records.iter().all(|record| record.stream == "serial"), "a record of another stream: {:?}", run.records);
}

/// Boards whose firmware library is removed after it is loaded, so no start can copy it (Part III §8.5.18).
#[cfg(target_os = "linux")]
struct GoneLibraryBench;

#[cfg(target_os = "linux")]
impl GoneLibraryBench {
    /// `chips` chips of the generic part over one library, each with its pad 40 high (the case that counts its starts in
    /// a `static` value), on a supply that leaves 3.3 V from 1.5 ms to 2.5 ms.
    fn source(chips: usize) -> String {
        let placed: String = (0..chips)
            .map(|chip| {
                format!(
                    "    signal pad{chip}: [Electrical; 64];\n    signal adc{chip}: [Electrical; 16];\n    signal dac{chip}: [Electrical; 4];\n    \
                     let strap{chip} = Resistor(vdd, pad{chip}[40]) {{ r: 1k }};\n    let level{chip} = Resistor(gnd, pad{chip}[38]) {{ r: 1k }};\n    \
                     let mcu{chip} = Mcu(pad{chip}, adc{chip}, dac{chip}, vdd, vdd, gnd) {{ firmware: Firmware }};\n"
                )
            })
            .collect();
        format!(
            "use std::mcu::{{Mcu, McuIo}};\n{board}#[link(\"{{library}}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{ watchdog: f64 = 60.0; }}\n\
             module Top() {{\n    signal vdd: Electrical;\n    let supply = Dip(vdd) {{ high: 3.3, low: 1.0, t1: 1.5e-3, t2: 2.5e-3 }};\n{placed}}}\n",
            board = KernelBench::BOARD
        )
    }
}

#[test]
#[cfg(target_os = "linux")]
fn a_firmware_whose_library_is_gone_keeps_its_static_values_and_runs_once() {
    // One chip: it runs where it is, so the start after the brown-out finds the count of the first, and says so.
    let run = KernelBench::run_without_its_file(&GoneLibraryBench::source(1), McuFixtureLibrary::ALL, "one chip", 4e-3)
        .unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
    let resets: Vec<Vec<String>> = run.records.iter().filter(|record| record.stream == "reset").map(|record| record.fields.iter().map(|(_, field)| format!("{field:?}")).collect()).collect();
    assert_eq!(resets, [["Text(\"brown-out\")", "Text(\"kept\")"]]);
    let lines: Vec<&Record> = run.records.iter().filter(|record| record.stream == "serial").collect();
    assert!(format!("{:?}", lines[2].fields).contains("boot 2 at 0 us"), "the `static` count went on: {lines:?}");
    // Two chips would share those values: the second is refused by name.
    let refused = KernelBench::run_without_its_file(&GoneLibraryBench::source(2), McuFixtureLibrary::ALL, "two chips", 1e-3).expect_err("a second chip").report();
    assert!(refused.contains("would share its `static` values") && refused.contains("the firmware's library is no longer there: "), "{refused}");
}

#[test]
fn an_isolated_firmware_runs_in_a_child_process() {
    // Each start of the firmware is a new process, whose count of the starts is 1, where a thread's would go on; and the
    // record of the reset says the `static` values are cleared.
    McuRunnerProgram::placed();
    let run = KernelBench::of(KernelCase::Boots, "isolated: true", (1.5e-3, 2.5e-3)).run(4e-3, &["Top.pad[8]"]).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
    let lines: Vec<String> = run.texts("serial").into_iter().map(|(_, text)| text[0].clone()).collect();
    assert_eq!(lines, ["boot 1 at 0 us", "alive at 1002 us", "boot 1 at 0 us", "alive at 1002 us"]);
    let resets: Vec<Vec<String>> = run.texts("reset").into_iter().map(|(_, texts)| texts).collect();
    assert_eq!(resets, [["brown-out", "cleared"]]);
}

#[test]
fn an_isolated_spinner_is_killed_and_leaves_no_process() {
    // `Spinner` makes no call after its first pass begins, at 1 µs. A thread would live on; the process is killed. The
    // watchdog is 5 s because a loaded machine may take longer than a short one to start the process.
    McuRunnerProgram::placed();
    let source = format!(
        "{}#[link(\"{}\")]\nextern \"cosim\" module Core(io: McuIo) {{ watchdog: f64 = 5.0; isolated: bool = true; }}\nmodule Top() {{ signal io: McuIo; let core = Core(io); }}\n",
        BenchDesigns::INTERFACE,
        McuFixtureLibrary::path(McuFixtureLibrary::SPIN).display()
    );
    let started = std::time::Instant::now();
    let report = KernelBench::written(source).run(3e-3, &[]).expect_err("the firmware spins").report();
    let took = started.elapsed();
    assert!(report.contains("`Top.core`"), "the instance: {report}");
    let fault = "the firmware made no HAL call for 5 s of real time after t = 1 us (a loop with no HAL call?); its process was killed";
    assert!(report.contains(fault), "the watchdog, the last firmware time and the end: {report}");
    assert!(took < std::time::Duration::from_secs(60), "the run ends at the watchdog: {took:?}");
    // The processes of the other tests of this program may be ending: a dead one of theirs is waited for within moments.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while FirmwareProcesses::of(McuFixtureLibrary::SPIN) > 0 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(FirmwareProcesses::of(McuFixtureLibrary::SPIN), 0, "no process of the firmware is left, running or dead");
}

/// One design run with the firmware in a thread and in a child process.
struct BothPlaces;

impl BothPlaces {
    /// Holds the two runs of `case` to `stop` seconds to the same rows and records.
    fn agree(case: KernelCase, stop: f64, print: &[&str]) {
        McuRunnerProgram::placed();
        let run = |params: &str| KernelBench::of(case, params, (1.0, 2.0)).run(stop, print).unwrap_or_else(|f| panic!("`{params}`: {}", f.report()));
        let thread = run("isolated: false");
        assert!(thread.records.len() > 10, "a run with something to compare: {:?}", thread.records);
        assert_eq!(run("isolated: true"), thread, "the same rows and records, to the last bit");
    }
}

#[test]
fn isolation_changes_no_bit() {
    BothPlaces::agree(KernelCase::Transfer, 300e-6, &["Top.vdd"]);
}

#[test]
fn isolation_changes_no_bit_of_any_peripheral() {
    let print = ["Top.mcu.io.drive[30]", "Top.mcu.io.dac_code[0]", "Top.pad[20]", "Top.pad[36]", "Top.dac[0]"];
    BothPlaces::agree(KernelCase::EveryPeripheral, 0.75e-3, &print);
}

/// A test that needs a process of its own: this test program, started again for that one test.
struct OwnProcess;

impl OwnProcess {
    /// The variable that says this process is one.
    const VARIABLE: &'static str = "PIPERINE_TEST_OWN_PROCESS";

    /// Runs `body` in a process of its own, as the test `name` of this module, and gives what it wrote on the standard error;
    /// in that process, runs it and gives nothing.
    fn run(name: &str, body: impl FnOnce()) -> Option<String> {
        if std::env::var_os(OwnProcess::VARIABLE).is_some() {
            body();
            return None;
        }
        let program = std::env::current_exe().expect("this program");
        let output = std::process::Command::new(program)
            .args(["--exact", &format!("mcu_kernel::{name}"), "--nocapture"])
            .env(OwnProcess::VARIABLE, "1")
            .output()
            .expect("this program starts");
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        let printed = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && printed.contains("1 passed"), "{}: {printed}{said}", output.status);
        Some(said)
    }

    /// The mappings of copies of firmware libraries in this process.
    fn copies_mapped() -> usize {
        let maps = std::fs::read_to_string("/proc/self/maps").expect("the mappings of this process");
        maps.lines().filter(|line| line.contains("/piperine-firmware-")).count()
    }

    /// The directories of copies this process has now.
    fn copies_on_disk() -> usize {
        let own = format!("piperine-firmware-{}-", std::process::id());
        let entries = std::fs::read_dir(std::env::temp_dir()).expect("the temporary directory");
        entries.filter_map(Result::ok).filter(|entry| entry.file_name().to_string_lossy().starts_with(&own)).count()
    }
}

/// The firmware `mcu_idle`, asleep beside a square wave of the bench, with what its straps add.
struct IdleBuses;

impl IdleBuses {
    /// The steps accepted from 10 ms to `stop` seconds, with the straps `first` and `second` at these levels. The bench moves
    /// pad 8 each 10 ms, so the steps of each period start from its edge, and the first period, where the firmware takes its
    /// peripherals, is left out. The straps and the pull-ups of the I2C bus are there in every run: the circuit is the same.
    fn steps(stop: f64, [first, second]: [bool; 2]) -> usize {
        let strap = |on: bool| if on { "vdd" } else { "gnd" };
        let source = format!(
            "use std::mcu::{{Mcu, McuIo}};\n{board}module Square(p: Electrical) {{ signal up: Bit = false; }}\n\
             digital for Square {{ on every(10m, 10m) {{ up <- !up; }} }}\nanalog for Square {{ v(p) +> transition(if up {{ 3.3 }} else {{ 0.0 }}, 0.0, 10n, 10n); }}\n\
             #[link(\"{library}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{ watchdog: f64 = 60.0; }}\n\
             module Top() {{\n    signal pad: [Electrical; 64];\n    signal adc: [Electrical; 16];\n    signal dac: [Electrical; 4];\n    signal vdd: Electrical;\n    \
             let supply = Source(vdd) {{ volts: 3.3 }};\n    let square = Square(pad[8]);\n    \
             let mcu = Mcu(pad, adc, dac, vdd, vdd, gnd) {{ firmware: Firmware }};\n    \
             let first = Resistor({first}, pad[40]) {{ r: 1k }};\n    let second = Resistor({second}, pad[41]) {{ r: 1k }};\n    \
             let data = Resistor(vdd, pad[27]) {{ r: 4.7k }};\n    let clock = Resistor(vdd, pad[28]) {{ r: 4.7k }};\n}}\n",
            board = KernelBench::BOARD,
            library = McuFixtureLibrary::path(McuFixtureLibrary::IDLE).display(),
            first = strap(first),
            second = strap(second),
        );
        let run = KernelBench::written(source).run(stop, &["Top.pad[8]"]).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
        run.rows.iter().filter(|row| KernelRun::time(row) >= 10e-3).count()
    }
}

/// The smallest firmware, started again at each of many dips of its supply.
struct ManyStarts;

impl ManyStarts {
    /// The starts of a run, the first and one after each dip of 5 µs in 10 µs, with the straps `thread` and `current` high for
    /// a firmware that starts a thread, or that asks for the thread it is on: the starts counted, or the failure.
    fn run(dips: u32, [thread, current]: [bool; 2]) -> Result<KernelRun, Failure> {
        let strap = |on: bool| if on { "vdd" } else { "gnd" };
        let source = format!(
            "use std::mcu::{{Mcu, McuIo}};\n{board}module Pulses(p: Electrical) {{ signal down: Bit = false; }}\n\
             digital for Pulses {{ on every(5u, 5u) {{ down <- !down; }} }}\nanalog for Pulses {{ v(p) +> transition(if down {{ 1.0 }} else {{ 3.3 }}, 0.0, 0.1u, 0.1u); }}\n\
             #[link(\"{library}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{ watchdog: f64 = 60.0; }}\n\
             module Top() {{\n    signal pad: [Electrical; 64];\n    signal adc: [Electrical; 16];\n    signal dac: [Electrical; 4];\n    signal vdd: Electrical;\n    \
             let supply = Pulses(vdd);\n    let mcu = Mcu(pad, adc, dac, vdd, vdd, gnd) {{ firmware: Firmware }};\n    \
             let first = Resistor({thread}, pad[40]) {{ r: 1k }};\n    let second = Resistor({current}, pad[41]) {{ r: 1k }};\n}}\n",
            board = KernelBench::BOARD,
            library = McuFixtureLibrary::path(McuFixtureLibrary::STARTS).display(),
            thread = strap(thread),
            current = strap(current),
        );
        KernelBench::written(source).run(f64::from(dips) * 10e-6 + 2e-6, &["Top.vdd"])
    }

    /// Holds `run` to `dips` restarts, each with the `static` values cleared, so that every start counts 1.
    fn assert_fresh(run: &KernelRun, dips: usize) {
        let resets: Vec<Vec<String>> = run.texts("reset").into_iter().map(|(_, text)| text).collect();
        assert_eq!(resets.len(), dips, "a restart after each dip");
        assert!(resets.iter().all(|reset| reset[..] == ["brown-out", "cleared"]), "each start clears the `static` values: {resets:?}");
        let lines: Vec<String> = run.texts("serial").into_iter().map(|(_, text)| text[0].clone()).collect();
        assert_eq!(lines, vec!["start 1".to_string(); dips + 1], "each start counts from new `static` values");
    }
}

#[test]
fn a_process_starts_a_firmware_more_often_than_it_has_keys() {
    // The process has 1024 thread-local keys. A copy that started its thread itself took one for good, and `std` ended the
    // process when they were gone. Each start is in a copy of its own, and none is left, in memory or in the temporary directory
    OwnProcess::run("a_process_starts_a_firmware_more_often_than_it_has_keys", || {
        let run = ManyStarts::run(1_100, [false, false]).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
        ManyStarts::assert_fresh(&run, 1_100);
        // Firmwares that run at once do not take each other's thread for one of their own
        std::thread::scope(|scope| {
            let running = [(); 4].map(|()| scope.spawn(|| ManyStarts::run(30, [false, false]).map(|run| ManyStarts::assert_fresh(&run, 30)).is_ok()));
            assert!(running.into_iter().all(|run| run.join().expect("the run ends")));
        });
        assert_eq!([OwnProcess::copies_mapped(), OwnProcess::copies_on_disk()], [0, 0], "every copy is closed and removed");
    });
}

#[test]
fn a_firmware_that_takes_a_key_at_each_start_is_refused_before_they_run_out() {
    // `std::thread::current` takes a key that no close gives back. The run fails by name with some keys left to the process
    OwnProcess::run("a_firmware_that_takes_a_key_at_each_start_is_refused_before_they_run_out", || {
        let refused = ManyStarts::run(1_100, [false, true]).err().expect("the keys run out").report();
        assert!(refused.contains("too few thread-local keys left, after ") && refused.contains("`isolated: true`"), "{refused}");
        let after: u64 = refused.split("left, after ").nth(1).and_then(|rest| rest.split(' ').next()).and_then(|count| count.parse().ok()).expect("a count");
        assert!((900..1_024).contains(&after), "a key at each start: {after}");
        assert_eq!([OwnProcess::copies_mapped(), OwnProcess::copies_on_disk()], [0, 0], "every copy is closed and removed");
    });
}

#[test]
fn a_copy_with_a_thread_of_the_firmware_left_stays_open() {
    // Each start leaves a thread that writes a `static` value 0.2 s later: closed under it, the copy would end the process
    let name = "a_copy_with_a_thread_of_the_firmware_left_stays_open";
    let said = OwnProcess::run(name, || {
        let run = ManyStarts::run(20, [true, false]).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
        ManyStarts::assert_fresh(&run, 20);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(OwnProcess::copies_mapped() > 0, "the copies stay in memory");
        assert_eq!(OwnProcess::copies_on_disk(), 0, "their files do not stay");
    });
    if let Some(said) = said {
        assert_eq!(said.matches("ended with a thread it had started still running").count(), 1, "said once in the run: {said}");
    }
}

#[test]
fn two_firmware_libraries_in_one_design_each_have_their_copies() {
    // Each library counts its own copies, so the first of each has the same number
    let board = |name: &str| {
        format!(
            "    signal {name}_pad: [Electrical; 64];\n    signal {name}_adc: [Electrical; 16];\n    signal {name}_dac: [Electrical; 4];\n    \
             let {name} = Mcu({name}_pad, {name}_adc, {name}_dac, vdd, vdd, gnd) {{ firmware: Firmware_{name} }};\n    \
             let {name}_high = Resistor(vdd, {name}_pad[40]) {{ r: 1k }};\n    let {name}_low = Resistor(gnd, {name}_pad[41]) {{ r: 1k }};\n"
        )
    };
    let library = |name: &str, file: &str| {
        let file = McuFixtureLibrary::path(file);
        format!("#[link(\"{}\")]\nextern \"cosim\" module Firmware_{name}(io: McuIo) {{ watchdog: f64 = 60.0; }}\n", file.display())
    };
    // The strap on pad 40 would start a thread in `mcu_starts`: its board has none high
    let second = board("second").replace("Resistor(vdd, second_pad", "Resistor(gnd, second_pad");
    let source = format!(
        "use std::mcu::{{Mcu, McuIo}};\n{}{}{}module Top() {{\n    signal vdd: Electrical;\n    let supply = Source(vdd) {{ volts: 3.3 }};\n{}{second}}}\n",
        KernelBench::BOARD,
        library("first", McuFixtureLibrary::ALL),
        library("second", McuFixtureLibrary::STARTS),
        board("first"),
    );
    let run = KernelBench::written(source).run(20e-6, &["Top.vdd"]).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
    let lines = ["Top.first.core", "Top.second.core"].map(|chip| {
        let of_chip = run.records.iter().filter(|record| record.instance == chip && record.stream == "serial");
        of_chip.map(|record| record.fields[0].1.clone()).collect::<Vec<_>>()
    });
    assert_eq!(lines, ["boot 1 at 0 us", "start 1"].map(|line| vec![RecordField::Text(line.into())]));
}

#[test]
fn three_idle_buses_add_no_accepted_step() {
    let alone = IdleBuses::steps(1.01, [false, false]);
    let taken = IdleBuses::steps(1.01, [true, false]);
    // The bench has an edge each 10 ms, so the count is not of an empty run.
    assert!(alone > 100, "the edges of the bench take steps: {alone}");
    assert!(taken <= alone, "a UART, an I2C and an SPI bus, taken and idle for 1 s, take {taken} steps where the chip alone takes {alone}");
    // The count tells buses that wait from ones that make the chip meet the simulator: 1,000 short delays in 10 ms, each a
    // meeting while the UART watches its line.
    let short = IdleBuses::steps(20e-3, [true, true]);
    assert!(short >= 1_000, "each meeting is a step: {short}");
}
