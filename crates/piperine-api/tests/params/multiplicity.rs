//! A param the `count` of an `InstanceMultiplicity` reads (Part III §8.5.6) stays settable: the next analysis uses
//! the new count, for the instance and for what stands under it.


use piperine_api::{At, HostValue, Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// `Top`: 6 mA into `m` copies of a 1 kOhm resistor at `a`, and into the resistor of `copies` copies of a block at `b`.
const SOURCE: &str = "module Drive(p: Electrical) {}\nanalog for Drive { i(p, gnd) +> -6m; }\n\
    module R(p: Electrical) { m: f64 = 1.0; }\nimpl InstanceMultiplicity for R { fn count(self) -> f64 { self.m } }\nanalog for R { i(p, gnd) +> v(p, gnd) / 1k; }\n\
    module Block(p: Electrical) { copies: f64 = 1.0; let r = R(p); }\nimpl InstanceMultiplicity for Block { fn count(self) -> f64 { self.copies } }\n\
    module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let d1 = Drive(a);\n    let r1 = R(a);\n    let d2 = Drive(b);\n    let x = Block(b);\n}\n";

/// A session of `SOURCE`.
struct CountedSession;

impl CountedSession {
    /// The potentials of `a` and `b` at the operating point of `session`.
    fn potentials(session: &mut Session) -> Vec<f64> {
        let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
        table.rows.iter().map(|row| match row[1] { TableCell::Real(value) => value, ref other => panic!("a real, found {other:?}") }).collect()
    }

    /// Asserts `found` is `expected` to a nanovolt.
    fn assert_close(found: &[f64], expected: [f64; 2]) {
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().zip(expected).all(|(value, wanted)| (value - wanted).abs() < 1e-9), "{found:?}, expected {expected:?}");
    }
}

#[test]
fn inst01_ac5_count_reads_param_host_sets_next_analysis() {
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("counted.msl");
    std::fs::write(&file, SOURCE).expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["a".into(), "b".into()], ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let listed = session.metadata().params;
    for path in ["Top.r1.m", "Top.x.copies"] {
        let param = listed.iter().find(|param| param.path == path).unwrap_or_else(|| panic!("no {path} in {listed:?}"));
        assert_eq!(param.structure, piperine_api::ParamStructure::Free, "`{path}` stays settable");
    }
    // 6 mA into 1 kOhm, then into two and three of them side by side
    CountedSession::assert_close(&CountedSession::potentials(&mut session), [6.0, 6.0]);
    // an operating point is run once: the next analysis is that of another session (host-iii AC 58, P0012)
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    session.set("r1.m", HostValue::Text("2.0".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    session.set("x.copies", HostValue::Text("3.0".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    CountedSession::assert_close(&CountedSession::potentials(&mut session), [3.0, 2.0]);
}
