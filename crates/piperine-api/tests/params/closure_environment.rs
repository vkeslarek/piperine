//! The environment of a closure bound to a param follows a host `set` of the param it captured (ELAB-12 AC 3).

use std::cell::RefCell;
use std::rc::Rc;

use piperine_api::{ApiProject, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// The device `f(v(c))` into a 1 ohm load, `c` held at 3 V, its closure capturing the param `k` of `Top`.
const CAPTURING: &str = "module Dev<F: Fn(f64) -> f64>(o: Electrical, c: Electrical) { f: F; }\nanalog for Dev { i(o) +> f(v(c)); }\n\
    module Load(p: Electrical) {}\nanalog for Load { i(p) +> v(p); }\n\
    module Vsource(p: Electrical) { dc: f64 = 3.0; }\nanalog for Vsource { v(p) +> dc; }\n\
    module Top() { k: f64 = 2.0; signal c: Electrical; signal o: Electrical; let s = Vsource(c); let d = Dev(o, c) { f: |x: f64| k * x * x }; let r = Load(o); }\n";

#[test]
fn elab12_ac3_closure_captured_param_host_sets_recompute_environment() {
    let directory = tempfile::tempdir().expect("tmp");
    let file = directory.path().join("design.msl");
    std::fs::write(&file, CAPTURING).expect("write");
    let project = ApiProject::file(&file).unwrap_or_else(|f| panic!("{f}"));
    // `v(o)` is `-k * 3^2`
    for (params, wanted) in [(Vec::new(), -18.0), (vec![("k".to_string(), 3.0)], -27.0)] {
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["o".into()], params, ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        let k = session.metadata().params.into_iter().find(|param| param.path == "Top.k").expect("`k` is listed");
        assert!(!k.structural, "the captured param stays settable");
        let table = session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("{f}"));
        let TableCell::Real(found) = table.rows[0][1] else { panic!("a real in {table:?}") };
        ToleranceContract::DC_VOLTAGE.assert(&Point::new("closure environment", "v(o)", Coordinate::OperatingPoint), wanted, found);
    }
}
