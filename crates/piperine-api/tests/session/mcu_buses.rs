//! I2C, SPI and CAN through `Session`, on their two sides.

use piperine_api::{Project, RequestOverrides, Session, Table, TableCell};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A design around chips of 32 pads running a fixture firmware, written to a directory of its own.
struct BusDesign {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

impl BusDesign {
    /// The parts of every design: a resistor and a supply.
    const PARTS: &'static str = "\
module Resistor(p: Electrical, n: Electrical) { r: f64; }
analog for Resistor { i(p, n) +> v(p, n) / r; }
module Supply(p: Electrical) { volts: f64; }
analog for Supply { v(p) +> volts; }
";

    /// The design of the statements `circuit` of `Top`, over the extern module `Firmware` of the library `library` and the
    /// supply `vdd` of 3.3 V.
    fn of(library: &str, imports: &str, circuit: &str) -> BusDesign {
        let source = format!(
            "use std::mcu::{{Mcu, McuIo}};\n{imports}{parts}#[link(\"{path}\")]\nextern \"cosim\" module Firmware(io: McuIo) {{}}\n\
             module Top() {{\n    signal vdd: Electrical;\n    let supply = Supply(vdd) {{ volts: 3.3 }};\n{circuit}}}\n",
            parts = BusDesign::PARTS,
            path = McuFixtureLibrary::path(library).display()
        );
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        BusDesign { directory }
    }

    /// The statements that place the chip `name` on the pads `name_pad`.
    fn chip(name: &str) -> String {
        format!(
            "    signal {name}_pad: [Electrical; 32];\n    signal {name}_adc: [Electrical; 1];\n    signal {name}_dac: [Electrical; 1];\n    \
             let {name} = Mcu({name}_pad, {name}_adc, {name}_dac, vdd, vdd, gnd) {{ firmware: Firmware }};\n"
        )
    }

    /// The statement that ties pad `pin` of the chip `name` to the supply (`high`) or to ground.
    fn strap(name: &str, pin: u8, high: bool) -> String {
        let rail = if high { "vdd" } else { "gnd" };
        format!("    let {name}_strap{pin} = Resistor({name}_pad[{pin}], {rail}) {{ r: 1k }};\n")
    }

    /// A transient to `stop` printing `print`, run to its table.
    fn run(&self, stop: f64, print: &[String]) -> BusTable {
        let project = Project::file(&self.directory.path().join("top.msl")).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides {
            top: Some("Top".into()),
            analysis: Some("transient".into()),
            stop: Some(stop),
            print: print.to_vec(),
            ..RequestOverrides::default()
        };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{}", f.report()));
        BusTable(session.run(&mut Ignore).unwrap_or_else(|f| panic!("the transient runs: {}", f.report())))
    }
}

/// The table of a run, read by column name.
struct BusTable(Table);

impl BusTable {
    /// The value of a discrete column from its first row and at each change, with the time of the change in femtoseconds.
    fn changes(&self, name: &str) -> Vec<(i64, i128)> {
        let column = self.0.columns.iter().position(|column| column == name).unwrap_or_else(|| panic!("no column {name} in {:?}", self.0.columns));
        let mut found: Vec<(i64, i128)> = Vec::new();
        for row in &self.0.rows {
            let (TableCell::Real(time), TableCell::Integer(value)) = (&row[0], &row[column]) else { panic!("a time and an integer in {name}") };
            if found.last().is_none_or(|(_, last)| last != value) {
                found.push(((time * 1e15).round() as i64, *value));
            }
        }
        found
    }
}

/// The pads the firmware `mcu_shared_bus` drives: clock, MOSI, the two selects, data and clock of I2C.
const SHARED_PADS: [u8; 6] = [0, 1, 3, 4, 5, 6];

/// The changes of `SHARED_PADS` of the chip of `mcu_shared_bus` with the straps `many` and `wrapped`.
struct SharedRun;

impl SharedRun {
    /// Runs it for 500 µs.
    fn of(many: bool, wrapped: bool) -> Vec<Vec<(i64, i128)>> {
        let circuit = format!(
            "{}{}{}    let miso = Resistor(mcu_pad[2], gnd) {{ r: 10k }};\n    let up_data = Resistor(vdd, mcu_pad[5]) {{ r: 4.7k }};\n    \
             let up_clock = Resistor(vdd, mcu_pad[6]) {{ r: 4.7k }};\n",
            BusDesign::chip("mcu"),
            BusDesign::strap("mcu", 7, many),
            BusDesign::strap("mcu", 8, wrapped)
        );
        let design = BusDesign::of(McuFixtureLibrary::SHARED_BUS, "", &circuit);
        let columns: Vec<String> = SHARED_PADS.iter().map(|pad| format!("Top.mcu.io.drive[{pad}]")).collect();
        let table = design.run(500e-6, &columns);
        columns.iter().map(|column| table.changes(column)).collect()
    }
}

#[test]
fn the_wrappers_of_embedded_hal_bus_move_the_same_pads() {
    // One device: the kit's device against `ExclusiveDevice`; two: two of the kit's against two `RefCellDevice`, with the
    // I2C bus behind `i2c::RefCellDevice`. The same drives at the same instants.
    for many in [false, true] {
        let kit = SharedRun::of(many, false);
        let wrapped = SharedRun::of(many, true);
        for (pad, changes) in SHARED_PADS.iter().zip(&kit) {
            let selected = *pad != 4 || many;
            assert_eq!(changes.len() > 2, selected, "pad {pad} of the kit's handles moves when it is used: {changes:?}");
        }
        assert_eq!(wrapped, kit, "two devices: {many}");
    }
}
