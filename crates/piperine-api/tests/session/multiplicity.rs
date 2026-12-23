//! What a host reads of an instance that stands for several copies (Part III §8.5.6, INST-01 AC 3): the total at its ports, and
//! one copy in its named `let`s.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `Top`: two copies of a 1 V source over three copies of a 1 kOhm resistor, and a resistor of the same three copies under a block of
/// two.
const SOURCE: &str = "module V(p: Electrical) { m: f64 = 1.0; }\nimpl InstanceMultiplicity for V { fn count(self) -> f64 { self.m } }\n\
    analog for V { v(p, gnd) +> 1.0; let seen = i(p, gnd); }\n\
    module R(p: Electrical) { m: Option<f64>; }\nimpl InstanceMultiplicity for R { fn count(self) -> f64 { self.m.or(multiplicity()).unwrap_or(1.0) } }\n\
    analog for R { let one = v(p, gnd) / 1k; i(p, gnd) +> one; }\n\
    module Block(p: Electrical) { copies: f64 = 2.0; let r = R(p) { m: Some(3.0) }; }\nimpl InstanceMultiplicity for Block { fn count(self) -> f64 { self.copies } }\n\
    module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = V(a) { m: 2.0 };\n    let r1 = R(a) { m: Some(3.0) };\n    let v2 = V(b);\n    let x = Block(b);\n}\n";

/// A run of `SOURCE`.
struct MultipliedRun;

impl MultipliedRun {
    /// The values of `print` at the operating point.
    fn values(print: &[&str]) -> Vec<f64> {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("multiplied.msl");
        std::fs::write(&file, SOURCE).expect("write");
        let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: print.iter().map(|name| name.to_string()).collect(), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let listed: Vec<String> = session.metadata().params.iter().map(|param| param.path.clone()).collect();
        assert!(listed.iter().all(|path| !path.contains('$')), "a param an ancestor gives to count its copies is no param of the instance: {listed:?}");
        let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
        table.rows.iter().map(|row| match row[1] { TableCell::Real(value) => value, ref other => panic!("a real, found {other:?}") }).collect()
    }
}

#[test]
fn inst01_ac3_host_reads_flow_port_instance_total() {
    // three resistors of 1 mA are 3 mA, which the two sources give, 1.5 mA each; under the block, 2 * 3 resistors are 6 mA
    let found = MultipliedRun::values(&["i(r1)", "r1.one", "i(v1)", "v1.seen", "i(v2)", "x.r.one"]);
    let expected = [3e-3, 1e-3, -3e-3, -1.5e-3, -6e-3, 1e-3];
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for (value, wanted) in found.iter().zip(expected) {
        assert!((value - wanted).abs() < 1e-9, "{found:?}, expected {expected:?}");
    }
}
