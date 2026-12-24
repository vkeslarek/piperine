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
