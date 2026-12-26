//! Scope: run errors from source: small `.msl`
//! designs under `tests/run_errors/` that cannot be solved are loaded through `Bench` as the
//! compiled design, and the operating point fails with the Part V code and the names the author
//! wrote (instance paths and pins). No ngspice binary is involved.

use std::path::Path;

use piperine_api::{Failure, RequestOverrides, Project, Record, RunSink, Session};
use piperine_parity::bench::Bench;
use piperine_parity::host::HostRun;
use piperine_solver::prelude::AnalysisContext;

/// The message of the refusal a source gives at its operating point.
struct OperatingPointRefusal;

impl OperatingPointRefusal {
    /// The error text of the operating point of `tests/run_errors/<name>.msl`.
    fn operating_point_error(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/run_errors").join(format!("{name}.msl"));
        let mut bench = Bench::load_file(name, path);
        let error = bench
            .circuit()
            .dc(AnalysisContext::default())
            .and_then(|mut dc| dc.solve())
            .map(|_| ())
            .expect_err("the operating point of this design must fail");
        error.to_string()
    }
}

/// Two potential sources in parallel fail `E0503` naming both instance paths.
#[test]
fn a_loop_of_two_voltage_sources_from_source_is_e0503() {
    let text = OperatingPointRefusal::operating_point_error("source_loop");
    assert!(text.contains("E0503"), "{text}");
    assert!(text.contains("SourceLoop.v1"), "names v1: {text}");
    assert!(text.contains("SourceLoop.v2"), "names v2: {text}");
}

/// A node reached only through capacitors fails `E0503` naming the node by its declared name and pins.
#[test]
fn a_floating_node_from_source_is_e0503() {
    let text = OperatingPointRefusal::operating_point_error("floating");
    assert!(text.contains("E0503"), "{text}");
    assert!(
        text.contains("node Floating.a (Floating.c1.p, Floating.c2.p)"),
        "the node is named by its declared name and the pins bound to it: {text}"
    );
}

/// A NaN contribution fails `E0507` naming the instance.
#[test]
fn a_nan_contribution_from_source_is_e0507() {
    let text = OperatingPointRefusal::operating_point_error("nan");
    assert!(text.contains("E0507"), "{text}");
    assert!(text.contains("Nan.x1"), "names the instance: {text}");
}

/// The designs of `tests/run_errors/`, each failing its operating point.
struct RunErrors;

impl RunErrors {
    /// The failure the host library gives for the operating point of `tests/run_errors/<name>.msl`
    /// the file opened as a project, as `piperine run` does.
    fn failure(name: &str) -> Failure {
        Self::failure_of(name, RequestOverrides { analysis: Some("op".to_string()), ..RequestOverrides::default() })
    }

    /// The failure the host library gives for the analysis `overrides` ask of `tests/run_errors/<name>.msl`.
    fn failure_of(name: &str, overrides: RequestOverrides) -> Failure {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/run_errors").join(format!("{name}.msl"));
        let project = Project::file(&path).unwrap_or_else(|f| panic!("{name}: project: {f}"));
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{name}: request: {f}"));
        let mut session = Session::open(&project, &spec, &HostRun::settings()).unwrap_or_else(|f| panic!("{name}: open: {f}"));
        session.run(&mut Ignore).expect_err("the run of this design must fail")
    }
}

/// A sink that keeps nothing: these runs fail before they record.
struct Ignore;

impl RunSink for Ignore {
    fn record(&mut self, _: &Record) {}
}

/// An integer division by zero under known control fails the run
/// `E0105` naming the operation, the instance and the time.
#[test]
fn a_division_by_zero_under_known_control_fails_the_run_with_e0105() {
    let failure = RunErrors::failure("divide");
    let text = failure.to_string();
    assert!(matches!(failure, Failure::Host { code: "E0105", .. }), "{text}");
    assert!(text.contains("integer division by zero"), "the operation: {text}");
    assert!(text.contains("Divide.x1"), "the instance: {text}");
    assert!(text.contains("t = 0e0 s"), "the time: {text}");
}

/// An `unwrap` of `None` under known control is `E0105` too.
#[test]
fn an_unwrap_of_none_under_known_control_fails_the_run_with_e0105() {
    let failure = RunErrors::failure("unwrap");
    let text = failure.to_string();
    assert!(matches!(failure, Failure::Host { code: "E0105", .. }), "{text}");
    assert!(text.contains("Option::unwrap()"), "the operation: {text}");
    assert!(text.contains("Unwrap.x1"), "the instance: {text}");
    assert!(text.contains("t = 0e0 s"), "the time: {text}");
}

/// The outer choice of an event function is made before the one inside it (§1.8.3): its division by zero fails the run `E0105`
/// though the inner condition does not hold.
#[test]
fn the_fault_of_an_outer_event_choice_is_said_whatever_the_inner_one_is() {
    let overrides = RequestOverrides { top: Some("EventChoice".to_string()), analysis: Some("transient".to_string()), stop: Some(20e-9), max_step: Some(5e-9), ..RequestOverrides::default() };
    let failure = RunErrors::failure_of("event_choice", overrides);
    let text = failure.to_string();
    assert!(matches!(failure, Failure::Host { code: "E0105", .. }), "{text}");
    assert!(text.contains("integer division by zero"), "the operation: {text}");
}
