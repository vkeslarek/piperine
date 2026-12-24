//! I2C, SPI and CAN through `Session`, on their two sides.

use piperine_api::{Project, Record, RecordField, RequestOverrides, RunSink, Session, Table, TableCell};
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;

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

    /// A transient to `stop` printing `print`, run to its table and the lines its firmwares printed.
    fn run(&self, stop: f64, print: &[String]) -> (BusTable, PrintedLines) {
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
        let mut lines = PrintedLines::default();
        let table = session.run(&mut lines).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
        (BusTable(table), lines)
    }
}

/// The lines the firmwares of a run printed, each with the path of its core.
#[derive(Default)]
struct PrintedLines(Vec<(f64, String, String)>);

impl RunSink for PrintedLines {
    fn record(&mut self, record: &Record) {
        if record.stream == "serial"
            && let [(_, RecordField::Text(text))] = record.fields.as_slice()
        {
            self.0.push((record.time.unwrap_or_default(), record.instance.clone(), text.clone()));
        }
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
            "{}{}{}{}    let miso = Resistor(mcu_pad[2], gnd) {{ r: 10k }};\n    let up_data = Resistor(vdd, mcu_pad[5]) {{ r: 4.7k }};\n    \
             let up_clock = Resistor(vdd, mcu_pad[6]) {{ r: 4.7k }};\n",
            BusDesign::chip("mcu"),
            BusDesign::strap("mcu", 7, many),
            BusDesign::strap("mcu", 8, wrapped),
            BusDesign::strap("mcu", 9, false)
        );
        let design = BusDesign::of(McuFixtureLibrary::SHARED_BUS, "", &circuit);
        let columns: Vec<String> = SHARED_PADS.iter().map(|pad| format!("Top.mcu.io.drive[{pad}]")).collect();
        let (table, _) = design.run(500e-6, &columns);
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

#[test]
fn a_sensor_that_is_a_firmware_answers_over_both_buses() {
    // Two chips of the same library, pad 7 telling the sensor from the reader, wired pad to pad; the sensor holds 5A C3.
    let mut circuit = format!("{}{}{}{}", BusDesign::chip("sensor"), BusDesign::chip("reader"), BusDesign::strap("sensor", 7, true), BusDesign::strap("reader", 7, false));
    for pad in [0, 1, 2, 3, 5, 6] {
        circuit.push_str(&format!("    let wire{pad} = Short(sensor_pad[{pad}], reader_pad[{pad}]);\n"));
    }
    circuit.push_str("    let miso = Resistor(reader_pad[2], gnd) { r: 10k };\n    let select = Resistor(vdd, reader_pad[3]) { r: 10k };\n");
    circuit.push_str("    let up_data = Resistor(vdd, reader_pad[5]) { r: 4.7k };\n    let up_clock = Resistor(vdd, reader_pad[6]) { r: 4.7k };\n");
    let design = BusDesign::of(McuFixtureLibrary::SENSOR, "", &circuit);
    let (_, lines) = design.run(800e-6, &[]);
    let read: Vec<(&str, &str)> = lines.0.iter().map(|(_, core, text)| (core.as_str(), text.as_str())).collect();
    assert_eq!(read, [("Top.reader.core", "i2c Ok(()) [5a, c3]"), ("Top.reader.core", "spi Ok(()) [5a, c3]")]);
}

/// The digital lines of a transceiver as nets of two pads.
const TRANSCEIVER_PARTS: &str = "\
module Level(in high: Bit, line: Electrical) {}
analog for Level { i(line, gnd) +> (v(line) - if high { 3.3 } else { 0.0 }) / 50.0; }
";

#[test]
fn the_lower_identifier_wins_and_the_other_retries() {
    // Two nodes start a frame at the same instant on one terminated pair: 100 against 200. The node of 200 loses the
    // arbitration, receives the frame of 100, acknowledges it and sends its own after it. TXD is pulled up, as a
    // transceiver does, so the bus is recessive before the firmware drives it.
    let mut circuit = format!(
        "{}{}{}{}{}{}    signal high: Electrical;\n    signal low: Electrical;\n    let termination = Resistor(high, low) {{ r: 120.0 }};\n",
        BusDesign::chip("first"),
        BusDesign::chip("second"),
        BusDesign::strap("first", 9, true),
        BusDesign::strap("second", 9, true),
        BusDesign::strap("first", 7, false),
        BusDesign::strap("second", 7, true)
    );
    for node in ["first", "second"] {
        circuit.push_str(&format!(
            "    signal {node}_txd: Bit;\n    signal {node}_rxd: Bit;\n    let {node}_pull = Resistor(vdd, {node}_pad[10]) {{ r: 10k }};\n    \
             let {node}_sense = LineReceiver({node}_pad[10], vdd, gnd, {node}_txd);\n    \
             let {node}_port = CanTransceiver({node}_txd, {node}_rxd, high, low, vdd, gnd);\n    \
             let {node}_level = Level({node}_rxd, {node}_pad[11]);\n"
        ));
    }
    let imports = format!("use std::bus::{{CanTransceiver, LineReceiver}};\n{TRANSCEIVER_PARTS}");
    let design = BusDesign::of(McuFixtureLibrary::SHARED_BUS, &imports, &circuit);
    let (_, lines) = design.run(600e-6, &[]);
    let of = |core: &str| lines.0.iter().filter(|(_, instance, _)| instance == core).map(|(_, _, text)| text.as_str()).collect::<Vec<_>>();
    assert_eq!(of("Top.first.core"), ["sent Ok(())", "got Ok(200)"]);
    assert_eq!(of("Top.second.core"), ["sent Ok(())", "got Ok(100)"]);
    let sent = |core: &str| lines.0.iter().find(|(_, instance, text)| instance == core && text.starts_with("sent")).map(|(time, _, _)| *time);
    assert!(sent("Top.first.core") < sent("Top.second.core"), "the lower identifier is through first: {:?}", lines.0);
}
