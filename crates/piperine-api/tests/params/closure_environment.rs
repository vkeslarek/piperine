//! The environment of a closure bound to a param follows a host `set` of the param it captured.


use piperine_api::{Project, RequestOverrides, Session, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::contract::{Coordinate, Point, ToleranceContract};
use piperine_parity::sinks::Ignore;

/// The device `f(v(c))` into a 1 ohm load, `c` held at 3 V, its closure capturing the param `k` of `Top`.
const CAPTURING: &str = "module Dev<F: Fn(f64) -> f64>(o: Electrical, c: Electrical) { f: F; }\nanalog<F> for Dev<F> { i(o) +> f(v(c)); }\n\
    module Load(p: Electrical) {}\nanalog for Load { i(p) +> v(p); }\n\
    module Vsource(p: Electrical) { dc: f64 = 3.0; }\nanalog for Vsource { v(p) +> dc; }\n\
    module Top() { k: f64 = 2.0; signal c: Electrical; signal o: Electrical; let s = Vsource(c); let d = Dev(o, c) { f: |x: f64| k * x * x }; let r = Load(o); }\n";

/// The same device placed by a module that passes on the closure it is given, whose law also calls a closure `let` over `k`.
const PASSED_ON: &str = "module Dev<F: Fn(f64) -> f64>(o: Electrical, c: Electrical) { f: F; }\nanalog<F> for Dev<F> { i(o) +> f(v(c)); }\n\
    module Outer<G: Fn(f64) -> f64>(o: Electrical, c: Electrical) { g: G; let d = Dev(o, c) { f: g }; }\n\
    module Load(p: Electrical) {}\nanalog for Load { i(p) +> v(p); }\n\
    module Vsource(p: Electrical) { dc: f64 = 3.0; }\nanalog for Vsource { v(p) +> dc; }\n\
    module Top() { k: f64 = 2.0; signal c: Electrical; signal o: Electrical; let s = Vsource(c); let half = k / 2.0; let law = |x: f64| half * x;\n\
    let d = Outer(o, c) { g: |x: f64| 2.0 * law(x) * x }; let r = Load(o); }\n";

#[test]
fn elab12_ac3_closure_captured_param_host_sets_computes_environment_again() {
    ClosureEnvironmentRun::assert_follows_the_param(CAPTURING);
}

#[test]
fn the_environment_of_a_closure_passed_on_follows_a_host_set() {
    ClosureEnvironmentRun::assert_follows_the_param(PASSED_ON);
}

/// A run of a design whose `Top.k` a closure captures.
struct ClosureEnvironmentRun;

impl ClosureEnvironmentRun {
    /// `v(o)` of `source` at the operating point follows `k`: `-k * 3^2`.
    fn assert_follows_the_param(source: &str) {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("design.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        for (params, wanted) in [(Vec::new(), -18.0), (vec![("k".to_string(), 3.0)], -27.0)] {
            let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("op".into()), print: vec!["o".into()], params: params.into_iter().map(|(path, value)| (path, piperine_api::HostValue::Real(value))).collect(), ..RequestOverrides::default() };
            let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
            let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
            let k = session.metadata().params.into_iter().find(|param| param.path == "Top.k").expect("`k` is listed");
            assert_eq!(k.structure, piperine_api::ParamStructure::Free, "the captured param stays settable");
            let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
            let TableCell::Real(found) = table.rows[0][1] else { panic!("a real in {table:?}") };
            ToleranceContract::DC_VOLTAGE.assert(&Point::new("closure environment", "v(o)", Coordinate::OperatingPoint), wanted, found);
        }
    }
}
