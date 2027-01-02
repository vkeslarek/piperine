//! A self-heating variant whose self-heating its params leave off (`std::spice`): the thermal ports are the circuit's, and a
//! port nothing else drives stays at no rise in the operating point, the AC and the noise analyses, instead of having no
//! equation (E0503). The VDMOS without `rthjc` is also `Vdmos`, value for value.
#![cfg(unix)]

use piperine_api::{CompiledDesign, Project, RequestOverrides, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// One device with a thermal port: how it is placed between the driven `gate`, the loaded node `o` and the reference.
struct Device {
    /// The path of its module under `std::spice`.
    path: &'static str,
    /// The module's name.
    module: &'static str,
    /// The params of the instance.
    params: &'static str,
    /// The electrical terminals in the module's order.
    terminals: &'static str,
    /// The thermal ports in the module's order.
    thermal: &'static [&'static str],
}

impl Device {
    /// The design: `gate` and the supply driven, `o` behind a noisy resistor, `placed` between them and the thermal nodes.
    fn source(&self, path: &str, module: &str, thermal: &[&str], held: Option<f64>) -> String {
        let declared: String = thermal.iter().map(|node| format!("signal {node}: Thermal; ")).collect();
        let connected: Vec<&str> = std::iter::once(self.terminals).chain(thermal.iter().copied()).collect();
        let holds: String = held.map(|rise| thermal.iter().map(|node| format!("let h{node} = Held {{ rise: {rise:?} }}({node}); ")).collect()).unwrap_or_default();
        format!(
            "use std::spice::{path}::{module};\nuse std::spice::source::VoltageSource;\n\
             module Load(p: Electrical, n: Electrical) {{}}\nanalog for Load {{ i(p, n) +> v(p, n) / 1k + noise(1.6e-23, \"thermal\"); }}\n\
             module Held(p: Thermal) {{ rise: f64 = 0.0; }}\nanalog for Held {{ potential(p) +> rise; }}\n\
             module Top() {{ signal supply: Electrical; signal gate: Electrical; signal o: Electrical; {declared}\
             let vs = VoltageSource {{ dc: Some(1.0) }}(supply, gnd); let vg = VoltageSource {{ dc: Some(0.7), acmag: Some(1.0) }}(gate, gnd); \
             let load = Load(supply, o); let x = {module} {{ {params} }}({connected}); {holds}}}\n",
            params = self.params,
            connected = connected.join(", "),
        )
    }

    /// The reals of a table, row by row.
    fn reals(table: &Table) -> Vec<f64> {
        table
            .rows
            .iter()
            .flatten()
            .filter_map(|cell| match cell {
                TableCell::Real(value) => Some(*value),
                _ => None,
            })
            .collect()
    }

    /// Asserts that the three analyses solve with the thermal ports left open and that the operating point gives no rise,
    /// then that a port the circuit holds keeps the circuit's rise.
    fn assert_solves(&self) {
        let mut printed = self.thermal.to_vec();
        printed.push("o");
        let open = Loaded::of(&self.source(self.path, self.module, self.thermal, None), &printed);
        self.assert_rise(&open, 0.0, "the rise of an open port");
        assert!(!open.run("ac").0.rows.is_empty(), "{}: no AC row", self.module);
        let (_, noise) = open.run("noise");
        assert!(!noise.is_empty() && noise.iter().all(|density| density.is_finite() && *density > 0.0), "{}: {noise:?}", self.module);
        let held = Loaded::of(&self.source(self.path, self.module, self.thermal, Some(5.0)), &printed);
        self.assert_rise(&held, 5.0, "the rise of a held port");
    }

    /// Holds the operating point of `loaded` to `rise` at every thermal port, the rows before that of `o`.
    fn assert_rise(&self, loaded: &Loaded, rise: f64, quantity: &str) {
        let values = Device::reals(&loaded.run("op").0);
        assert_eq!(values.len(), self.thermal.len() + 1, "{}: {quantity}", self.module);
        for value in &values[..self.thermal.len()] {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(self.module, quantity, Coordinate::OperatingPoint), rise, *value);
        }
    }
}

/// A design of the test, elaborated once for every analysis run of it.
struct Loaded {
    /// The source, for a failure's text.
    source: String,
    /// The directory of its file.
    _directory: tempfile::TempDir,
    /// Its project.
    project: Project,
    /// The signals every run of it prints, which a design fixes when it is built.
    printed: Vec<String>,
    /// The design of an operating point that prints them.
    design: CompiledDesign,
}

impl Loaded {
    /// The design of `source` printing `printed`.
    fn of(source: &str, printed: &[&str]) -> Loaded {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("thermal.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}\n{source}"));
        let printed: Vec<String> = printed.iter().map(|name| name.to_string()).collect();
        let spec = project.request(None, &Loaded::overrides("op", &printed)).unwrap_or_else(|failure| panic!("{failure}\n{source}"));
        let design = CompiledDesign::build(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}\n{source}"));
        Loaded { source: source.to_string(), _directory: directory, project, printed, design }
    }

    /// The request of `analysis` printing `printed`.
    fn overrides(analysis: &str, printed: &[String]) -> RequestOverrides {
        let mut overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), print: if analysis == "noise" { Vec::new() } else { printed.to_vec() }, ..RequestOverrides::default() };
        if analysis != "op" {
            overrides.from = Some(1e1);
            overrides.to = Some(1e3);
            overrides.per_decade = Some(1);
        }
        if analysis == "noise" {
            overrides.output = Some("o".into());
        }
        overrides
    }

    /// The table of `analysis`, and the output noise densities of a noise run.
    fn run(&self, analysis: &str) -> (Table, Vec<f64>) {
        let source = &self.source;
        let spec = self.project.request(None, &Loaded::overrides(analysis, &self.printed)).unwrap_or_else(|failure| panic!("{failure}\n{source}"));
        // a noise run prints other signals than the operating point, which the build fixes
        let design = self.design.variant(&spec).unwrap_or_else(|failure| panic!("{failure}\n{source}"));
        let mut session = design.session(&spec).unwrap_or_else(|failure| panic!("{failure}\n{source}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{analysis}: {failure}\n{source}"));
        let noise = session.outcome().noise.as_ref().map(|report| report.output.clone()).unwrap_or_default();
        (table, noise)
    }
}

/// The VDMOS self-heating variant with `rthjc` left out.
const VDMOS: Device = Device { path: "mosfet", module: "VdmosSelfHeating", params: "vto: Some(0.4), kp: Some(1e-2), rd: 2.0, rs: 1.0, kf: 1e-24, af: 1.3", terminals: "o, gate, gnd", thermal: &["tj", "tcase"] };

#[test]
fn a_power_transistor_without_thermal_resistance_solves_as_the_plain_one() {
    VDMOS.assert_solves();
    let with_ports = Loaded::of(&VDMOS.source("mosfet", "VdmosSelfHeating", VDMOS.thermal, None), &["o"]);
    let without = Loaded::of(&VDMOS.source("mosfet", "Vdmos", &[], None), &["o"]);
    for (analysis, contract) in [("op", &ToleranceContract::DC_VOLTAGE), ("ac", &ToleranceContract::AC_MAGNITUDE)] {
        let (heated, plain) = (Device::reals(&with_ports.run(analysis).0), Device::reals(&without.run(analysis).0));
        assert_eq!(heated.len(), plain.len(), "{analysis}");
        for (index, (heated, plain)) in heated.iter().zip(&plain).enumerate() {
            contract.assert(&Point::new(VDMOS.module, analysis, Coordinate::Sweep(index as f64)), *plain, *heated);
        }
    }
    let (_, heated) = with_ports.run("noise");
    let (_, plain) = without.run("noise");
    assert_eq!(heated.len(), plain.len());
    for (index, (heated, plain)) in heated.iter().zip(&plain).enumerate() {
        ToleranceContract::NOISE.assert(&Point::new(VDMOS.module, "output density", Coordinate::Sweep(index as f64)), *plain, *heated);
    }
}

#[test]
fn the_bipolar_variants_solve_without_self_heating() {
    for module in ["VbicSelfHeating", "Hicum2SelfHeating"] {
        Device { path: "bipolar", module, params: "", terminals: "o, gate, gnd, gnd", thermal: &["tj"] }.assert_solves();
    }
}

#[test]
fn the_soi_variants_solve_without_self_heating() {
    for module in ["Bsim3SoiPdSelfHeating", "Bsim3SoiFdSelfHeating", "Bsim3SoiDdSelfHeating", "Bsim4SoiSelfHeating"] {
        Device { path: "soi", module, params: "", terminals: "o, gate, gnd, gnd", thermal: &["t"] }.assert_solves();
    }
}

#[test]
fn the_hisim_hv_variants_solve_without_self_heating() {
    for module in ["HisimHv1SelfHeating", "HisimHv2SelfHeating"] {
        for params in ["", "coselfheat: 1, rth0: 0.0"] {
            Device { path: "hisim", module, params, terminals: "o, gate, gnd, gnd", thermal: &["t"] }.assert_solves();
        }
    }
}
