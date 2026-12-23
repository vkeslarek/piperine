//! One instance of `M` copies against `M` instances of one (Part III §8.5.6): the node potentials, the flow at the
//! port and the output noise of the two designs agree, in every analysis, for a resistor, a capacitor, a diode-like nonlinear
//! branch and a potential branch.
#![cfg(unix)]

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// The number of copies.
const COPIES: usize = 3;

/// One kind of device: its name, the signals it declares and the `analog` block of one copy, over the branch `(p, n)`.
struct DeviceKind {
    /// The name of its module.
    name: &'static str,
    /// The signals of one copy.
    signals: &'static str,
    /// The code of one copy.
    code: &'static str,
}

impl DeviceKind {
    /// The kinds the criterion lists. The potential branch reads its own flow, so it is a resistor of 200 Ohm written the other way round.
    const EVERY: [DeviceKind; 4] = [
        DeviceKind { name: "Resistive", signals: "", code: "i(p, n) +> v(p, n) / 3k + noise(5e-24, \"thermal\");" },
        DeviceKind { name: "Capacitive", signals: "signal q: Charge; ", code: "charge(q) +> 50n * v(p, n); i(p, n) +> ddt(q) + v(p, n) / 1M;" },
        DeviceKind { name: "Junction", signals: "", code: "let passing = 1u * ((v(p, n) / 0.1).exp() - 1.0); i(p, n) +> passing + noise(3.2e-19 * passing.abs(), \"shot\");" },
        DeviceKind { name: "Held", signals: "", code: "v(p, n) +> 200.0 * i(p, n) + noise(3e-18, \"series\");" },
    ];

    /// The design: a source of 1 V with a small signal and a ramp, 1 kOhm to `a`, and the devices from `a` to ground, one of
    /// `COPIES` copies in `Joined` and `COPIES` of one in `Written`.
    fn source(&self) -> String {
        let written: String = (0..COPIES).map(|copy| format!("let d{copy} = {}(a, gnd); ", self.name)).collect();
        let drive = "signal s: Electrical; signal a: Electrical; let v1 = Drive(s); let rs = Series(s, a);";
        format!(
            "module Drive(p: Electrical) {{}}\nanalog for Drive {{ v(p, gnd) +> 1.0 + 1.0e3 * now() + ac_stim(1.0); }}\n\
             module Series(p: Electrical, n: Electrical) {{}}\nanalog for Series {{ i(p, n) +> v(p, n) / 1k; }}\n\
             module {name}(p: Electrical, n: Electrical) {{ {signals}m: f64 = 1.0; }}\nimpl InstanceMultiplicity for {name} {{ fn count(self) -> f64 {{ self.m }} }}\n\
             analog for {name} {{ {code} }}\n\
             module Joined() {{ {drive} let d0 = {name}(a, gnd) {{ m: {COPIES}.0 }}; }}\n\
             module Written() {{ {drive} {written}}}\n",
            name = self.name,
            signals = self.signals,
            code = self.code
        )
    }

    /// The table and the output noise densities (empty for another analysis) of `top` run with `overrides`.
    fn run(&self, top: &str, overrides: RequestOverrides) -> (Table, Vec<f64>) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("copies.msl");
        std::fs::write(&file, self.source()).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|failure| panic!("{}: {failure}", self.name));
        let spec = project.request(None, &RequestOverrides { top: Some(top.into()), ..overrides }).unwrap_or_else(|failure| panic!("{top} of {}: {failure}", self.name));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|failure| panic!("{top} of {}: {failure}", self.name));
        let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|failure| panic!("{top} of {}: {failure}", self.name));
        let noise = session.noise_report().map(|report| report.output.clone()).unwrap_or_default();
        (table, noise)
    }

    /// Asserts that every cell of the two designs agrees under `contract`, run with `overrides` and printing the node and the flow of the
    /// source, which is the total of the devices. An operating point has a column of names, which are those of the two tops.
    fn assert_tables_agree(&self, overrides: &RequestOverrides, contract: &ToleranceContract) {
        let printed = RequestOverrides { print: vec!["a".into(), "i(v1)".into()], ..overrides.clone() };
        let (joined, _) = self.run("Joined", printed.clone());
        let (written, _) = self.run("Written", printed);
        assert!(!written.rows.is_empty(), "{}: a table with no row", self.name);
        assert_eq!(joined.rows.len(), written.rows.len(), "{}", self.name);
        for (row, (one, many)) in joined.rows.iter().zip(&written.rows).enumerate() {
            assert_eq!(one.len(), many.len(), "{} row {row}", self.name);
            for (column, pair) in one.iter().zip(many).enumerate() {
                match pair {
                    (TableCell::Real(one), TableCell::Real(many)) => contract.assert(&Point::new(self.name, &written.columns[column], Coordinate::Sweep(row as f64)), *many, *one),
                    (TableCell::Text(_), TableCell::Text(_)) => {}
                    other => panic!("{} row {row}: {other:?}", self.name),
                }
            }
        }
    }

    /// Asserts that the flow of the one device is the sum of the flows of the many at the operating point.
    fn assert_port_flows_agree(&self) {
        let operating_point = |names: Vec<String>| RequestOverrides { analysis: Some("op".into()), print: names, ..RequestOverrides::default() };
        let flow = |table: &Table| -> f64 { table.rows.iter().map(|row| match row[1] { TableCell::Real(value) => value, ref other => panic!("a real, found {other:?}") }).sum() };
        let (joined, _) = self.run("Joined", operating_point(vec!["i(d0)".into()]));
        let (written, _) = self.run("Written", operating_point((0..COPIES).map(|copy| format!("i(d{copy})")).collect()));
        ToleranceContract::DC_CURRENT.assert(&Point::new(self.name, "the flow at the port", Coordinate::OperatingPoint), flow(&written), flow(&joined));
    }
}

#[test]
fn inst01_ac4_count_m_against_m_instances_agree() {
    let operating_point = RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() };
    let small_signal = RequestOverrides { analysis: Some("ac".into()), from: Some(1e2), to: Some(1e5), per_decade: Some(2), ..RequestOverrides::default() };
    let transient = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-3), max_step: Some(1e-5), print_step: Some(1e-4), ..RequestOverrides::default() };
    let noise = RequestOverrides { analysis: Some("noise".into()), output: Some("a".into()), from: Some(1e3), to: Some(1e6), per_decade: Some(1), ..RequestOverrides::default() };
    for kind in DeviceKind::EVERY {
        kind.assert_tables_agree(&operating_point, &ToleranceContract::DC_VOLTAGE);
        kind.assert_port_flows_agree();
        kind.assert_tables_agree(&small_signal, &ToleranceContract::AC_MAGNITUDE);
        kind.assert_tables_agree(&transient, &ToleranceContract::TRAN_VOLTAGE);
        let (_, one) = kind.run("Joined", noise.clone());
        let (_, many) = kind.run("Written", noise.clone());
        assert_eq!((one.len(), many.len()), (4, 4), "{}", kind.name);
        for (index, (one, many)) in one.iter().zip(&many).enumerate() {
            ToleranceContract::NOISE.assert(&Point::new(kind.name, "output density", Coordinate::Frequency(1e3 * 10f64.powi(index as i32))), *many, *one);
        }
        assert!(kind.name == "Capacitive" || many.iter().all(|density| *density > 0.0), "{}: the design makes noise", kind.name);
    }
}
