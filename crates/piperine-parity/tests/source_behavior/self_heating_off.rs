//! A self-heating variant whose self-heating its params leave off (`std::spice`): the thermal ports are the circuit's, and a
//! port nothing else drives stays at no rise in the operating point, the AC and the noise analyses, instead of having no
//! equation (E0503). The VDMOS without `rthjc` is also `Vdmos`, value for value.
#![cfg(unix)]

use piperine_api::{Project, RequestOverrides, Session, Table, TableCell};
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

    /// The table of `analysis` on `source`, printing `print`, and the output noise densities of a noise run.
    fn run(source: &str, analysis: &str, print: &[&str]) -> (Table, Vec<f64>) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("thermal.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|failure| panic!("{failure}\n{source}"));
        let mut overrides = RequestOverrides { top: Some("Top".into()), analysis: Some(analysis.into()), ..RequestOverrides::default() };
        if analysis != "op" {
            overrides.from = Some(1e1);
            overrides.to = Some(1e3);
            overrides.per_decade = Some(1);
        }
        if analysis == "noise" {
            overrides.output = Some("o".into());
        } else {
            overrides.print = print.iter().map(|name| name.to_string()).collect();
        }
        let spec = project.request(None, &overrides).unwrap_or_else(|failure| panic!("{failure}\n{source}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{failure}\n{source}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{analysis}: {failure}\n{source}"));
        let noise = session.outcome().noise.as_ref().map(|report| report.output.clone()).unwrap_or_default();
        (table, noise)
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
        let open = self.source(self.path, self.module, self.thermal, None);
        let (rises, _) = Device::run(&open, "op", self.thermal);
        for rise in Device::reals(&rises) {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(self.module, "the rise of an open port", Coordinate::OperatingPoint), 0.0, rise);
        }
        let (response, _) = Device::run(&open, "ac", &["o"]);
        assert!(!response.rows.is_empty(), "{}: no AC row", self.module);
        let (_, noise) = Device::run(&open, "noise", &[]);
        assert!(!noise.is_empty() && noise.iter().all(|density| density.is_finite() && *density > 0.0), "{}: {noise:?}", self.module);
        let held = self.source(self.path, self.module, self.thermal, Some(5.0));
        let (rises, _) = Device::run(&held, "op", self.thermal);
        for rise in Device::reals(&rises) {
            ToleranceContract::DC_VOLTAGE.assert(&Point::new(self.module, "the rise of a held port", Coordinate::OperatingPoint), 5.0, rise);
        }
    }
}

/// The VDMOS self-heating variant with `rthjc` left out.
const VDMOS: Device = Device { path: "mosfet", module: "VdmosSelfHeating", params: "vto: Some(0.4), kp: Some(1e-2), rd: 2.0, rs: 1.0, kf: 1e-24, af: 1.3", terminals: "o, gate, gnd", thermal: &["tj", "tcase"] };

#[test]
fn a_power_transistor_without_thermal_resistance_solves_as_the_plain_one() {
    VDMOS.assert_solves();
    let with_ports = VDMOS.source("mosfet", "VdmosSelfHeating", VDMOS.thermal, None);
    let without = VDMOS.source("mosfet", "Vdmos", &[], None);
    for (analysis, contract) in [("op", &ToleranceContract::DC_VOLTAGE), ("ac", &ToleranceContract::AC_MAGNITUDE)] {
        let (heated, _) = Device::run(&with_ports, analysis, &["o"]);
        let (plain, _) = Device::run(&without, analysis, &["o"]);
        let (heated, plain) = (Device::reals(&heated), Device::reals(&plain));
        assert_eq!(heated.len(), plain.len(), "{analysis}");
        for (index, (heated, plain)) in heated.iter().zip(&plain).enumerate() {
            contract.assert(&Point::new(VDMOS.module, analysis, Coordinate::Sweep(index as f64)), *plain, *heated);
        }
    }
    let (_, heated) = Device::run(&with_ports, "noise", &[]);
    let (_, plain) = Device::run(&without, "noise", &[]);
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
