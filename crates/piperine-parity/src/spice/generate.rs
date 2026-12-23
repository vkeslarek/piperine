//! The twin generator (design §6.3): from one table (the module, its connections, a card of `name = value` pairs, the
//! analysis and its probes) it writes the `.cir` and the `.msl` of a twin, so the two files carry the same card. The card
//! is an `alias` in MSL and a `.model` in ngspice; each name is spelled the way its side spells it (design §3.2). It is test
//! support, and the seed of the netlist importer the specification leaves out.

use std::path::Path;

/// The closed rename table of design §3.2: the names ngspice and MSL spell differently, each for a device or for all, in the
/// model table, the instance table or both.
pub struct RenameTable;

impl RenameTable {
    /// `(device, table, ngspice name, MSL name)`; the device `*` is every device, the table `*` is both tables.
    const ROWS: [(&'static str, &'static str, &'static str, &'static str); 12] = [
        ("*", "*", "as", "as_"),
        ("*", "*", "pub", "pub_"),
        ("*", "*", "ic-vds", "icvds"),
        ("*", "*", "ic-vgs", "icvgs"),
        ("dio", "model", "m", "mj"),
        ("vdmos", "model", "m", "mj"),
        ("mesa", "model", "m", "m_knee"),
        ("mesa", "model", "d", "d_active"),
        ("hfet1", "model", "m", "m_knee"),
        ("hfet2", "model", "m", "m_knee"),
        ("mos6", "model", "ps", "ps_sat"),
        // ngspice's VBIC has an instance `dtemp` (`vbic.c` 25) and a model `dtemp` of another meaning (`vbic.c` 182)
        ("vbic", "model", "dtemp", "dtemp_model"),
    ];

    /// Whether `row` renames a name of `device` in `table` (`model` or `instance`).
    fn applies(row: &(&str, &str, &str, &str), device: &str, table: &str) -> bool {
        (row.0 == "*" || row.0 == device) && (row.1 == "*" || row.1 == table)
    }

    /// The MSL spelling of an ngspice name of `device` in `table`; the name itself when the table does not rename it.
    pub fn msl_name(device: &str, table: &str, ngspice_name: &str) -> String {
        Self::ROWS.iter().find(|row| Self::applies(row, device, table) && row.2 == ngspice_name).map(|row| row.3).unwrap_or(ngspice_name).to_string()
    }

    /// The ngspice spelling of an MSL name of `device` in `table`; the name itself when the table does not rename it.
    pub fn ngspice_name(device: &str, table: &str, msl_name: &str) -> String {
        Self::ROWS.iter().find(|row| Self::applies(row, device, table) && row.3 == msl_name).map(|row| row.2).unwrap_or(msl_name).to_string()
    }
}

/// A `name = value` pair of a card, the name in its ngspice spelling.
#[derive(Clone, Debug)]
pub struct CardEntry {
    /// The ngspice name of the parameter.
    pub name: String,
    /// The value, as text both sides read (`1e-14`).
    pub value: String,
}

impl CardEntry {
    /// An entry from a name and a value.
    pub fn new(name: &str, value: &str) -> CardEntry {
        CardEntry { name: name.to_string(), value: value.to_string() }
    }
}

/// A DC source of the twin: a node held at `volts` against ground.
#[derive(Clone, Debug)]
pub struct DriveSource {
    /// The node the source drives.
    pub node: String,
    /// The value of the source.
    pub volts: String,
}

/// A fixed resistor of the twin, between two nodes.
#[derive(Clone, Debug)]
pub struct FixedResistor {
    /// The first node.
    pub from: String,
    /// The second node, `0` for ground.
    pub to: String,
    /// The resistance, in ohms.
    pub resistance: String,
}

/// Where the MSL file gets the module it places.
#[derive(Clone, Debug)]
pub enum ModuleOrigin {
    /// A path in `std::spice` (`std::spice::diode::Diode`): the file has a `use` of it.
    Library(String),
    /// The text of a module of the test's own, written into the file.
    Source(String),
}

/// The table one twin is generated from.
#[derive(Clone, Debug)]
pub struct TwinTable {
    /// The name of the twin: the files are `<name>.cir` and `<name>.msl`.
    pub name: String,
    /// The ngspice device the module is (`dio`), which scopes the rename table.
    pub device: String,
    /// The module the MSL file places.
    pub module: String,
    /// Where the module comes from.
    pub origin: ModuleOrigin,
    /// The ngspice model type of the card (`D`, `R`), and the instance letter of the device.
    pub model_type: String,
    /// The instance letter of the device in the netlist (`D`, `R`).
    pub letter: char,
    /// The nodes of the device, in the order of its ports.
    pub nodes: Vec<String>,
    /// The parameters of the instance itself (`w`, `l`), as ngspice names them.
    pub instance: Vec<CardEntry>,
    /// The card: one `.model` in ngspice, one `alias` in MSL.
    pub card: Vec<CardEntry>,
    /// The sources that bias it.
    pub sources: Vec<DriveSource>,
    /// The resistors of the circuit around it.
    pub resistors: Vec<FixedResistor>,
    /// The nodes whose operating-point voltage is compared.
    pub probes: Vec<String>,
}

/// The generator.
pub struct TwinGenerator;

impl TwinGenerator {
    /// The line that marks a file as generated, so nobody edits it by hand.
    const MARK: &'static str = "generated by piperine-parity from one card; do not edit";

    /// The environment variable that makes the freshness check write the files instead of comparing with them.
    pub const WRITE: &'static str = "PIPERINE_WRITE_SPICE_TWINS";

    /// The ngspice netlist: sources, resistors, the device on its model, the model card and an operating point.
    pub fn netlist(table: &TwinTable) -> String {
        let mut text = format!("* {}: {}\n", table.name, Self::MARK);
        for (index, source) in table.sources.iter().enumerate() {
            text.push_str(&format!("V{} {} 0 DC {}\n", index + 1, source.node, source.volts));
        }
        for (index, resistor) in table.resistors.iter().enumerate() {
            text.push_str(&format!("R{} {} {} {}\n", index + 1, resistor.from, resistor.to, resistor.resistance));
        }
        let instance: Vec<String> = table.instance.iter().map(|entry| format!("{}={}", entry.name, entry.value)).collect();
        text.push_str(&format!("{}dut {} card {}\n", table.letter, table.nodes.join(" "), instance.join(" ")).replace(" \n", "\n"));
        let card: Vec<String> = table.card.iter().map(|entry| format!("{}={}", entry.name, entry.value)).collect();
        text.push_str(&format!(".model card {}({})\n.control\nop\n", table.model_type, card.join(" ")));
        for probe in &table.probes {
            text.push_str(&format!("print v({probe})\n"));
        }
        text.push_str(".endc\n.end\n");
        text
    }

    /// The MSL twin: a source and a resistor of its own, the module, the card as an `alias`, and a bench placing them.
    pub fn model(table: &TwinTable) -> String {
        let mut text = format!("//! {}: {}\n", table.name, Self::MARK);
        if let ModuleOrigin::Library(path) = &table.origin {
            text.push_str(&format!("use {path};\n"));
        }
        text.push_str("\n/// An ideal DC source.\nmodule Source(p: Electrical, n: Electrical) { dc: f64; }\nanalog for Source { v(p, n) +> dc; }\n\n");
        text.push_str("/// An ideal resistor.\nmodule Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\n");
        if let ModuleOrigin::Source(source) = &table.origin {
            text.push_str(source);
            text.push('\n');
        }
        let card: Vec<String> = table.card.iter().map(|entry| format!("{}: {}", RenameTable::msl_name(&table.device, "model", &entry.name), entry.value)).collect();
        text.push_str(&format!("/// The card of the twin.\nalias Card = {} {{ {} }};\n\n/// The twin.\nmodule Bench() {{\n", table.module, card.join(", ")));
        for node in Self::nodes(table) {
            text.push_str(&format!("    signal {node}: Electrical;\n"));
        }
        for (index, source) in table.sources.iter().enumerate() {
            text.push_str(&format!("    let v{} = Source {{ dc: {} }}({}, gnd);\n", index + 1, source.volts, source.node));
        }
        for (index, resistor) in table.resistors.iter().enumerate() {
            text.push_str(&format!("    let r{} = Resistor {{ r: {} }}({}, {});\n", index + 1, resistor.resistance, Self::terminal(&resistor.from), Self::terminal(&resistor.to)));
        }
        let instance: Vec<String> = table.instance.iter().map(|entry| format!("{}: {}", RenameTable::msl_name(&table.device, "instance", &entry.name), entry.value)).collect();
        let nodes: Vec<String> = table.nodes.iter().map(|node| Self::terminal(node)).collect();
        text.push_str(&format!("    let d1 = Card {{ {} }}({});\n}}\n", instance.join(", "), nodes.join(", ")));
        text.replace("{  }", "{ }")
    }

    /// The signals of the bench: every node of the netlist but ground, once, in the order they appear.
    fn nodes(table: &TwinTable) -> Vec<String> {
        let mut nodes: Vec<String> = Vec::new();
        let mentioned = table.sources.iter().map(|source| source.node.clone()).chain(table.resistors.iter().flat_map(|resistor| [resistor.from.clone(), resistor.to.clone()])).chain(table.nodes.iter().cloned());
        for node in mentioned.filter(|node| node != "0") {
            if !nodes.contains(&node) {
                nodes.push(node);
            }
        }
        nodes
    }

    /// The MSL name of a netlist node: `gnd` for ground.
    fn terminal(node: &str) -> String {
        if node == "0" { "gnd".to_string() } else { node.to_string() }
    }

    /// Writes `<name>.cir` and `<name>.msl` into `directory`.
    pub fn write(table: &TwinTable, directory: &Path) -> Result<(), String> {
        for (extension, text) in [("cir", Self::netlist(table)), ("msl", Self::model(table))] {
            let path = directory.join(format!("{}.{extension}", table.name));
            std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
        }
        Ok(())
    }

    /// The files of `directory` that differ from what the table generates, each a sentence; none when regenerating changes nothing.
    pub fn stale(table: &TwinTable, directory: &Path) -> Vec<String> {
        let mut found = Vec::new();
        for (extension, text) in [("cir", Self::netlist(table)), ("msl", Self::model(table))] {
            let path = directory.join(format!("{}.{extension}", table.name));
            match std::fs::read_to_string(&path) {
                Ok(committed) if committed == text => {}
                Ok(_) => found.push(format!("{} differs from what its table generates; run the test with {}=1", path.display(), Self::WRITE)),
                Err(error) => found.push(format!("{}: {error}", path.display())),
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::bench::Bench;
    use crate::contract::{Coordinate, Point, ToleranceContract};
    use crate::ngspice::{Ngspice, NgspiceReference};
    use piperine_solver::prelude::AnalysisContext;

    /// The twin of the tests' own: a sheet resistor, `rsh * l / w`, in a divider with a fixed resistor.
    struct SheetTwin;

    impl SheetTwin {
        /// Where the generated files are committed.
        fn directory() -> PathBuf {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/spice/scaffold/generated")
        }

        /// The table.
        fn table() -> TwinTable {
            TwinTable {
                name: "sheet".into(),
                device: "res".into(),
                module: "SheetResistor".into(),
                origin: ModuleOrigin::Source("/// A resistor of a sheet resistance, over its width and length.\nmodule SheetResistor(p: Electrical, n: Electrical) {\n    rsh: f64 where rsh > 0.0;\n    w: f64 where w > 0.0;\n    l: f64 where l > 0.0;\n}\nanalog for SheetResistor { i(p, n) +> v(p, n) * w / (rsh * l); }\n".into()),
                model_type: "R".into(),
                letter: 'R',
                nodes: vec!["vin".into(), "mid".into()],
                instance: vec![CardEntry::new("w", "1e-6"), CardEntry::new("l", "2e-6")],
                card: vec![CardEntry::new("rsh", "500.0")],
                sources: vec![DriveSource { node: "vin".into(), volts: "1.0".into() }],
                resistors: vec![FixedResistor { from: "mid".into(), to: "0".into(), resistance: "1000.0".into() }],
                probes: vec!["mid".into()],
            }
        }
    }

    #[test]
    fn the_generated_twin_is_committed_and_a_fresh_generation_is_identical() {
        let table = SheetTwin::table();
        if std::env::var_os(TwinGenerator::WRITE).is_some() {
            std::fs::create_dir_all(SheetTwin::directory()).expect("the directory");
            TwinGenerator::write(&table, &SheetTwin::directory()).expect("written");
        }
        let stale = TwinGenerator::stale(&table, &SheetTwin::directory());
        assert!(stale.is_empty(), "{stale:?}");
    }

    #[test]
    fn a_generated_pair_for_a_module_of_the_tests_own_runs_in_ngspice_and_compiled_and_agrees() {
        let table = SheetTwin::table();
        let directory = tempfile::tempdir().expect("a scratch directory");
        TwinGenerator::write(&table, directory.path()).expect("written");
        let reference = Ngspice::from_environment().run_file("sheet", &directory.path().join("sheet.cir"));
        let mut bench = Bench::load_file("sheet", directory.path().join("sheet.msl"));
        let solved = bench.circuit().dc(AnalysisContext::default()).expect("dc").solve().expect("the operating point solves");
        let actual = solved.get_node(&bench.node("mid")).expect("the probe");
        assert!((actual - 0.5).abs() < 1e-9, "1 V over the sheet resistor of 1k and 1k: {actual}");
        if let NgspiceReference::Golden(golden) = &reference {
            let at = Point::new("sheet", "v(mid)", Coordinate::OperatingPoint).with_ngspice(golden.version());
            ToleranceContract::DC_VOLTAGE.assert(&at, golden.printed("v(mid)"), actual);
        }
    }

    #[test]
    fn a_renamed_param_is_spelled_each_way_on_each_side() {
        let mut table = SheetTwin::table();
        table.device = "dio".into();
        table.card = vec![CardEntry::new("is", "1e-14"), CardEntry::new("m", "0.5")];
        table.instance = vec![CardEntry::new("as", "2")];
        let netlist = TwinGenerator::netlist(&table);
        assert!(netlist.contains(".model card R(is=1e-14 m=0.5)") && netlist.contains("as=2"), "{netlist}");
        let model = TwinGenerator::model(&table);
        assert!(model.contains("alias Card = SheetResistor { is: 1e-14, mj: 0.5 };") && model.contains("as_: 2"), "{model}");
        assert_eq!(RenameTable::ngspice_name("dio", "model", "mj"), "m");
        assert_eq!(RenameTable::msl_name("mesa", "model", "m"), "m_knee");
        assert_eq!(RenameTable::msl_name("mesa", "model", "d"), "d_active");
        assert_eq!(RenameTable::msl_name("mesa", "instance", "m"), "m", "the instance `m` is the multiplier");
        assert_eq!(RenameTable::msl_name("res", "model", "m"), "m", "only the devices of the table rename `m`");
        assert_eq!(RenameTable::msl_name("res", "instance", "tc1"), "tc1");
        assert_eq!(RenameTable::msl_name("vbic", "model", "dtemp"), "dtemp_model");
        assert_eq!(RenameTable::msl_name("vbic", "instance", "dtemp"), "dtemp", "the instance `dtemp` keeps its name");
    }
}
