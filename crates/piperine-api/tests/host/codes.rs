//! The code of each failure, and the circuit through `Advanced`.

use std::path::PathBuf;
use std::sync::Arc;

use piperine_api::{Advanced, Code, Failure, Project, RequestOverrides, Session};
use piperine_language::msl::{Diagnostic, Span};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;
use piperine_project::PackageError;

/// Two resistors and a source.
const DIVIDER: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\n\
analog for Resistor { i(p, n) +> v(p, n) / r; }\n\
module Source(p: Electrical) { }\n\
analog for Source { v(p) +> 1.0; }\n\
module Top() {\n signal a: Electrical;\n signal b: Electrical;\n\
 let v1 = Source(a);\n let r1 = Resistor(a, b) { r: 1k };\n let r2 = Resistor(b, gnd) { r: 1k };\n}\n";

/// A node only a capacitor touches: its operating point is singular (§17.1).
const FLOATING: &str = "pub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1n; }\n\
analog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n\
module Top() { signal a: Electrical; signal b: Electrical; let c = Capacitor(a, b); }\n";

/// A net that toggles itself with no delay, so its instant never goes quiet (§15).
const ENDLESS: &str = "module Source(p: Electrical) { }\nanalog for Source { v(p) +> 1.0; }\n\
module Flip(out q: Bit = false) {}\ndigital for Flip {\n    on init() || q.changed() { q <- !q; }\n}\n\
module Top() { signal a: Electrical; signal q: Bit; let v1 = Source(a); let f = Flip(q); }\n";

/// The same net, quiet until 100 ns: the solver wraps the fault with the time of the step.
const ENDLESS_LATER: &str = "module Source(p: Electrical) { }\nanalog for Source { v(p) +> 1.0; }\n\
module Flip(out q: Bit = false) {}\ndigital for Flip {\n    on at(100n) || q.rise() || q.fall() { q <- !q; }\n}\n\
module Top() { signal a: Electrical; signal q: Bit; let v1 = Source(a); let f = Flip(q); }\n";

/// The failures of the tests.
struct Failed;

impl Failed {
    /// A session over `source` for an operating point.
    fn open(source: &str) -> Result<Session, Failure> {
        Failed::analysis(source, RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() })
    }

    /// A session over `source` for the analysis of `overrides`.
    fn analysis(source: &str, overrides: RequestOverrides) -> Result<Session, Failure> {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("codes.msl");
        std::fs::write(&file, source).expect("write");
        let project = Project::file(&file)?;
        let overrides = RequestOverrides { top: Some("Top".into()), ..overrides };
        let spec = project.request(None, &overrides)?;
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// Why the operating point of `source` fails, at open or in the run.
    fn of(source: &str) -> Failure {
        let ended = Failed::open(source).and_then(|mut session| session.run(&mut Ignore));
        ended.err().unwrap_or_else(|| panic!("`{source}` fails"))
    }

    /// A diagnostic of `code` at the head of a text.
    fn diagnostic(code: &'static str) -> Diagnostic {
        Diagnostic::new(code, "a fault", Span::new(0, 0), "here")
    }

    /// A package error of `code`.
    fn package(code: &'static str) -> PackageError {
        PackageError { file: PathBuf::from("Piperine.toml"), text: String::new(), diagnostic: Failed::diagnostic(code) }
    }

    /// The code `failure` gives, as text.
    fn code(failure: &Failure) -> Option<&'static str> {
        failure.code().map(Code::as_str)
    }
}

#[test]
fn each_failure_gives_its_code() {
    // HIII-21 AC 61: what each variant names in its own report is what `code` gives
    let host = Failure::Host { code: "E0801", message: "no such path".into() };
    assert_eq!(Failed::code(&host), Some("E0801"));
    assert_eq!(Failed::code(&Failure::Request { diagnostic: Failed::diagnostic("P0010"), file: PathBuf::from("Piperine.toml"), text: String::new() }), Some("P0010"));
    let package = Failure::Package(vec![Failed::package("E0171"), Failed::package("E0173")]);
    assert_eq!(Failed::code(&package), Some("E0171"), "of several diagnostics the first");
    assert_eq!(Failed::code(&Failure::Structure { values: "sections = 3".into(), cause: Arc::new(package) }), Some("E0171"), "a point that did not build has its cause's");

    // a failure of the language, one a field of the solver's error holds, and one only its text names
    let unknown = Failed::of("analog for Nope { }\nmodule Top() { }\n");
    assert!(matches!(unknown, Failure::Diagnostics { .. }), "{unknown}");
    assert_eq!(Failed::code(&unknown), Some("E0401"));
    // the floating capacitor is an island, which the session judges before its first solve
    let floating = Failed::of(FLOATING);
    assert!(matches!(floating, Failure::Circuit { .. }), "{floating}");
    assert_eq!(Failed::code(&floating), Some("E0503"), "{floating}");
    for (source, code) in [(ENDLESS, "E0501")] {
        let failure = Failed::of(source);
        assert!(matches!(failure, Failure::Solver { .. }), "{failure}");
        assert!(failure.to_string().contains(code), "{failure}");
        assert_eq!(Failed::code(&failure), Some(code), "{failure}");
    }
    // the fault of a step is under the error that says when: its code is the one under it
    let transient = RequestOverrides { analysis: Some("transient".into()), stop: Some(1e-6), ..RequestOverrides::default() };
    let later = Failed::analysis(ENDLESS_LATER, transient).and_then(|mut session| session.run(&mut Ignore)).expect_err("an instant that never goes quiet");
    assert_eq!(Failed::code(&later), Some("E0501"), "{later}");

    let none = [
        Failure::NoRun { asked: None, runs: Vec::new() },
        Failure::Io { path: PathBuf::from("absent.msl"), error: std::io::Error::from(std::io::ErrorKind::NotFound) },
        Failure::Cancelled,
        Failure::Backend("the compiler is missing".into()),
        Failure::Infeasible { constraint: "gain".into(), margin: -1.0, values: Vec::new() },
    ];
    for failure in none {
        assert_eq!(Failed::code(&failure), None, "{failure}");
    }
}

#[test]
fn the_circuit_is_reached_through_advanced() {
    // HIII-21 AC 61: the bound circuit until the run takes it, and the design it was bound from
    let mut session = Failed::open(DIVIDER).unwrap_or_else(|f| panic!("{f}"));
    let paths: Vec<&str> = ["Top.a", "Top.b"].into_iter().filter(|path| Advanced::ir(&session).node_at(path).is_some()).collect();
    assert_eq!(paths, ["Top.a", "Top.b"]);
    assert_eq!(Advanced::ir(&session).top().path(), session.top());
    let circuit = Advanced::circuit(&mut session).expect("a session that has not run holds its circuit");
    assert!(!circuit.net_written("Top.a"), "the host wrote nothing");
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    assert!(Advanced::circuit(&mut session).is_none(), "the run took it");
}

#[test]
fn a_fault_of_a_run_is_framed_at_the_placements_it_names() {
    // a node only two capacitors hold: the solve is singular, and the report shows both placements and what to do
    let between = FLOATING.replace("let c = Capacitor(a, b);", "let c1 = Capacitor(a, b); let c2 = Capacitor(b, gnd); let c3 = Capacitor(a, gnd);");
    // the frame reads the source again, so its file outlives the run
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("between.msl");
    std::fs::write(&file, &between).expect("write");
    let project = Project::file(&file).expect("the file is a project");
    let spec = project.request(None, &RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() }).expect("the request");
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    let report = session.run(&mut Ignore).err().expect("a singular circuit").report();
    for text in ["E0503", "let c1 = Capacitor(a, b);", "is placed here", "help: look for a node with no DC path"] {
        assert!(report.contains(text), "{text}:\n{report}");
    }
    assert!(!report.contains("Newton:") && !report.contains("DC:"), "no name of a part of the solver:\n{report}");
    // a file edited after the build is not framed: its lines are others
    let mut session = Session::open(&project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    std::fs::write(&file, format!("// moved\n{between}")).expect("write");
    let report = session.run(&mut Ignore).err().expect("a singular circuit").report();
    assert!(report.contains("changed since the design was built") && !report.contains("is placed here") && report.contains("help: "), "{report}");
}
