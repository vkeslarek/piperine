//! `gnd`, the reference node (§6 rule 1), in a run: a probe with `gnd` first reads the negated potential, and a node with
//! no path to `gnd` fails the operating point with `E0503` (§17.1).

use piperine_api::{Project, Failure, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The modules the sources below place.
const DEVICES: &str = "pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
                       pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1n; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n\
                       pub module Resistor(p: Electrical, n: Electrical) { r: f64 = 1k; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n";

/// A source run as an operating point of `Top`.
struct GroundRun;

impl GroundRun {
    /// The operating point of `Top` over `DEVICES` and `top`, printing `print`.
    fn operating_point(top: &str, print: &[&str]) -> Result<Table, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("ground.msl");
        std::fs::write(&file, format!("{DEVICES}\n{top}")).expect("write");
        let overrides = RequestOverrides {
            analysis: Some("op".into()),
            top: Some("Top".into()),
            print: print.iter().map(|name| name.to_string()).collect(),
            ..RequestOverrides::default()
        };
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings())?;
        session.run(&mut Ignore)
    }
}

#[test]
fn name05_ac5_analog_design_has_node_no_path_gnd() {
    // `a` meets only a capacitor to `b`, and `b` only that capacitor: neither has a path to `gnd`, so the system is singular
    let top = "module Top() { signal a: Electrical; signal b: Electrical; let c = Capacitor(a, b) { c: 1n }; }\n";
    match GroundRun::operating_point(top, &[]) {
        Err(failure) => assert!(format!("{failure}").contains("E0503"), "{failure}"),
        Ok(table) => panic!("a node with no path to `gnd` solved: {table:?}"),
    }
}

#[test]
fn every_node_with_no_path_to_gnd_is_named() {
    // `a` and `b` each meet `gnd` through a capacitor of their own, which is open in an operating point; `c` has a resistor
    let top = "module Top() { signal a: Electrical; signal b: Electrical; signal c: Electrical;\n\
               let ca = Capacitor(a, gnd); let cb = Capacitor(b, gnd); let v1 = Vsource(c, gnd); let rc = Resistor(c, gnd); }\n";
    match GroundRun::operating_point(top, &[]) {
        Err(failure) => {
            let text = format!("{failure}");
            assert!(text.contains("E0503") && text.contains("Top.ca.p (node Top.a)") && text.contains("Top.cb.p (node Top.b)"), "{text}");
            assert!(!text.contains("Top.rc") && !text.contains("Top.v1"), "`c` has a path: {text}");
        }
        Ok(table) => panic!("two nodes with no path to `gnd` solved: {table:?}"),
    }
}

#[test]
fn a_probe_with_gnd_first_reads_the_negated_potential_in_a_run() {
    // `v(gnd, a)` of a node held at 2 V is -2 V and `v(gnd)` is 0 V: the model drives `o` and `z` with them
    let top = "module Reader(a: Electrical, o: Electrical, z: Electrical) { }\n\
               analog for Reader { v(o, gnd) +> v(gnd, a); v(z, gnd) +> v(gnd); }\n\
               module Top() { signal a: Electrical; signal o: Electrical; signal z: Electrical;\n\
               let v1 = Vsource(a, gnd) { dc: 2.0 }; let r1 = Resistor(a, gnd) { r: 1k }; let rd = Reader(a, o, z); let ro = Resistor(o, gnd) { r: 1k }; let rz = Resistor(z, gnd) { r: 1k }; }\n";
    let table = GroundRun::operating_point(top, &["o", "z"]).unwrap_or_else(|f| panic!("{f}"));
    let real = |signal: &str| match &table.rows.iter().find(|row| row[0] == TableCell::Text(signal.into())).unwrap_or_else(|| panic!("no row {signal}: {table:?}"))[1] {
        TableCell::Real(value) => *value,
        other => panic!("a real, found {other:?}"),
    };
    assert!((real("Top.o") + 2.0).abs() <= 1e-9, "v(gnd, a) = -2: {table:?}");
    assert!(real("Top.z").abs() <= 1e-9, "v(gnd) = 0: {table:?}");
}

#[test]
fn a_thermal_node_with_no_reference_is_told_so() {
    // heat goes into `tj` and no resistance leads from it to the ambient
    let top = "module Heat(t: Thermal) {}\nanalog for Heat { pwr(t) +> -1.0; }\nmodule Top() { signal tj: Thermal; let h = Heat(tj); }\n";
    let failure = GroundRun::operating_point(top, &[]).expect_err("no temperature for `tj`");
    let text = failure.to_string();
    assert!(text.contains("the thermal net has no reference") && text.contains("thermal resistance") && text.contains("(node Top.tj)"), "{text}");
    let report = failure.report();
    assert!(!report.contains("loop of voltage sources"), "the help of an electrical fault is not given here:\n{report}");
}
