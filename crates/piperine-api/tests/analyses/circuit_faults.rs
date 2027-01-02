//! The faults of a circuit no value can cure (`E0503`, §16): an island with no path to `gnd` and a loop of potential
//! contributions, told by `check` and before the first solve of a run, with the ties of the host counted.

use piperine_api::{At, Checked, CircuitFault, CircuitFaultKind, Failure, HostValue, Project, RequestOverrides, Session, Table};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// The modules the sources below place.
const DEVICES: &str = "\
pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
pub module Resistor(p: Electrical, n: Electrical) { r: f64 = 1k; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
pub module Inductor(p: Electrical, n: Electrical) { signal flux: Tracked; l: f64 = 1m; }\nanalog for Inductor { potential(flux) +> l * i(p, n); v(p, n) +> ddt(flux); }\n\
pub module Vcvs(p: Electrical, n: Electrical, cp: Electrical) { gain: f64 = 2.0; }\nanalog for Vcvs { v(p, n) +> gain * v(cp, gnd); }\n\
pub module Cccs(p: Electrical, n: Electrical, sp: Electrical, sn: Electrical) { k: f64 = 2.0; }\n\
analog for Cccs { v(sp, sn) +> 0.0; i(p, n) +> k * i(sp, sn); }\n\
pub module Switch(p: Electrical, n: Electrical) { closed: bool = false; signal held: Bit = false; }\n\
analog for Switch { if held == true { v(p, n) +> 0.0; } else { i(p, n) +> 0.0; } }\n";

/// A grounded source and resistor on the node `a`.
const GROUNDED: &str = "signal a: Electrical; let v1 = Vsource(a, gnd); let r1 = Resistor(a, gnd);";

/// The island of the user's circuit: a source across a resistor that meets nothing else.
const ISLAND: &str = "signal n4: Electrical; signal n5: Electrical; let v3 = Vsource(n4, n5); let r2 = Resistor(n4, n5);";

/// A design of the tests, written to a file of its own.
struct Design {
    /// The project of the file.
    project: Project,
    /// The directory the file is in.
    _directory: tempfile::TempDir,
}

impl Design {
    /// `source` after the devices.
    fn of(source: &str) -> Design {
        let directory = tempfile::tempdir().expect("tmp");
        let file = directory.path().join("circuit.msl");
        std::fs::write(&file, format!("{DEVICES}\n{source}\n")).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        Design { project, _directory: directory }
    }

    /// The design whose `Top` holds `body`.
    fn top(body: &str) -> Design {
        Design::of(&format!("module Top() {{ {body} }}"))
    }

    /// What `check` says.
    fn check(&self) -> Result<Checked, Vec<Failure>> {
        self.project.check()
    }

    /// The faults `check` fails with.
    fn errors(&self) -> Vec<CircuitFault> {
        let failures = self.check().expect_err("the check fails");
        failures
            .into_iter()
            .flat_map(|failure| match failure {
                Failure::Circuit { faults } => faults,
                other => panic!("no circuit fault: {other}"),
            })
            .collect()
    }

    /// A session of `analysis` on `Top`, which opens whatever the circuit is.
    fn session(&self, analysis: &str) -> Session {
        let frequency = (analysis == "ac").then_some(1e3);
        let overrides = RequestOverrides {
            analysis: Some(analysis.into()),
            top: Some("Top".into()),
            stop: (analysis == "transient").then_some(1e-6),
            from: frequency.map(|_| 1.0),
            to: frequency,
            points: frequency.map(|_| 3),
            ..RequestOverrides::default()
        };
        let spec = self.project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&self.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The run of `analysis`.
    fn run(&self, analysis: &str) -> Result<Table, Failure> {
        self.session(analysis).run(&mut Ignore)
    }

    /// The text of the failure of the run of `analysis`, whose code is `E0503`.
    fn refused(&self, analysis: &str) -> String {
        let failure = self.run(analysis).expect_err("the run fails");
        assert_eq!(failure.code().map(|code| code.as_str()), Some("E0503"), "{failure}");
        failure.to_string()
    }
}

#[test]
fn an_island_is_a_warning_of_check_and_the_failure_of_the_run() {
    let design = Design::top(&format!("{GROUNDED} {ISLAND}"));
    let checked = design.check().unwrap_or_else(|failures| panic!("{}", failures[0]));
    assert_eq!(checked.faults.len(), 1, "{:?}", checked.faults);
    let island = &checked.faults[0];
    assert_eq!(island.kind, CircuitFaultKind::NoPathToGround);
    assert_eq!(island.instances, ["Top.v3", "Top.r2"]);
    assert_eq!(island.nets, ["Top.n4", "Top.n5"]);
    assert_eq!(island.terminals, ["Top.v3.p", "Top.v3.n", "Top.r2.p", "Top.r2.n"]);
    assert!(checked.warnings.iter().any(|warning| warning.starts_with("warning: E0503: no path to gnd: Top.v3, Top.r2 ")), "{:?}", checked.warnings);
    let text = design.refused("op");
    assert!(text.starts_with("E0503: no path to gnd: Top.v3, Top.r2 (terminals Top.v3.p, "), "{text}");
}

#[test]
fn two_sources_in_parallel_are_an_error_of_check_and_of_the_run() {
    let design = Design::top(&format!("{GROUNDED} let v4 = Vsource(a, gnd) {{ dc: 5.0 }};"));
    let errors = design.errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].kind, CircuitFaultKind::PotentialLoop);
    assert_eq!(errors[0].instances, ["Top.v1", "Top.v4"]);
    assert_eq!(errors[0].nets, ["Top.a", "gnd"]);
    assert!(!errors[0].at_equilibrium);
    let text = design.refused("transient");
    assert!(text.starts_with("E0503: Top.v1, Top.v4 close a loop of voltage sources or shorts"), "{text}");
}

#[test]
fn a_loop_of_three_sources_off_gnd_and_a_source_on_one_net_are_loops() {
    let triangle = Design::top(
        "signal a: Electrical; signal b: Electrical; signal c: Electrical; let r = Resistor(a, gnd);\
         let v1 = Vsource(a, b); let v2 = Vsource(b, c); let v3 = Vsource(c, a);",
    );
    let errors = triangle.errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].instances, ["Top.v1", "Top.v2", "Top.v3"]);
    let own = Design::top(&format!("{GROUNDED} let v2 = Vsource(a, a);"));
    let errors = own.errors();
    assert_eq!(errors[0].instances, ["Top.v2"], "{errors:?}");
}

#[test]
fn a_controlled_source_beside_a_source_is_a_loop_and_feedback_that_solves_is_left_alone() {
    let beside = Design::top(&format!("{GROUNDED} signal c: Electrical; let rc = Resistor(c, gnd); let e = Vcvs(a, gnd, c);"));
    assert_eq!(beside.errors()[0].instances, ["Top.v1", "Top.e"]);
    // the current of the sense branch, in the loop with `v1` and `e`, drives `c`, which `e` reads: the loop is solved
    let feedback = Design::top(
        "signal a: Electrical; signal b: Electrical; signal c: Electrical;\
         let v1 = Vsource(a, b) { dc: 5.0 }; let e = Vcvs(a, gnd, c); let f = Cccs(c, gnd, b, gnd); let rc = Resistor(c, gnd);",
    );
    let checked = feedback.check().unwrap_or_else(|failures| panic!("{}", failures[0]));
    assert!(checked.faults.is_empty(), "{:?}", checked.faults);
    feedback.run("op").unwrap_or_else(|failure| panic!("{failure}"));
}

#[test]
fn a_source_beside_an_inductor_passes_check_and_is_told_before_the_operating_point() {
    let design = Design::top(&format!("{GROUNDED} let l = Inductor(a, gnd);"));
    let checked = design.check().unwrap_or_else(|failures| panic!("{}", failures[0]));
    assert!(checked.faults.is_empty(), "{:?}", checked.faults);
    for analysis in ["ac", "op"] {
        let text = design.refused(analysis);
        assert!(text.starts_with("E0503: Top.v1, Top.l close a loop") && text.contains("in an operating point"), "{analysis}: {text}");
    }
}

#[test]
fn an_island_a_host_holds_is_run() {
    let design = Design::top(&format!("{GROUNDED} {ISLAND}"));
    let mut session = design.session("transient");
    session.forceable("n5").unwrap_or_else(|f| panic!("{f}"));
    let refused = session.run(&mut Ignore).expect_err("nothing holds the island yet").to_string();
    assert!(refused.starts_with("E0503: no path to gnd"), "{refused}");
    session.force("n5", HostValue::Real(0.0), At::Now).unwrap_or_else(|f| panic!("{f}"));
    session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{failure}"));
}

#[test]
fn the_ports_of_a_top_that_a_parent_ties_are_no_fault() {
    let directory = tempfile::tempdir().expect("tmp");
    let manifest = "[package]\nname = \"divider\"\nversion = \"0.1.0\"\n\n[run.divider]\nbench = \"bench.msl\"\ntop = \"Divider\"\nanalysis = \"op\"\n";
    std::fs::write(directory.path().join("Piperine.toml"), manifest).expect("write");
    std::fs::create_dir(directory.path().join("src")).expect("src");
    std::fs::write(directory.path().join("src/lib.msl"), "").expect("write");
    let bench = format!("{DEVICES}\nmodule Divider(p: Electrical, n: Electrical) {{ let v = Vsource(p, n); let r = Resistor(p, n); }}\n");
    std::fs::write(directory.path().join("bench.msl"), bench).expect("write");
    let project = Project::at(directory.path()).unwrap_or_else(|f| panic!("{f}"));
    let checked = project.check().unwrap_or_else(|failures| panic!("{}", failures[0]));
    assert_eq!((checked.runs, checked.faults.len()), (1, 0), "{:?}", checked.faults);
}

#[test]
fn two_grounded_circuits_and_a_design_with_no_analog_part_are_no_fault() {
    let two = Design::top(&format!("{GROUNDED} signal b: Electrical; let v2 = Vsource(b, gnd); let r2 = Resistor(b, gnd);"));
    assert!(two.check().unwrap_or_else(|failures| panic!("{}", failures[0])).faults.is_empty());
    let digital = Design::top("signal q: Bit = false;");
    assert!(digital.check().unwrap_or_else(|failures| panic!("{}", failures[0])).faults.is_empty());
}

#[test]
fn a_switch_joins_its_ends_whatever_its_state() {
    let design = Design::top(&format!("{GROUNDED} {ISLAND} let s = Switch(n5, gnd);"));
    let checked = design.check().unwrap_or_else(|failures| panic!("{}", failures[0]));
    assert!(checked.faults.is_empty(), "{:?}", checked.faults);
}

#[test]
fn a_panic_of_a_model_is_told_at_its_time_and_a_stop_past_the_ticks_says_the_longest_run() {
    let design = Design::of("module Top() { signal n: Bit<u8> = 0; signal d: Bit<u8> = 3; }\ndigital for Top { on at(1n) { d <- d - 3; } on at(2n) { n <- 10 / d; } }");
    let run = |stop: f64| {
        let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(stop), ..RequestOverrides::default() };
        let spec = design.project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let mut session = Session::open(&design.project, &spec, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
        session.run(&mut Ignore).expect_err("the run fails").to_string()
    };
    let panicked = run(5e-9);
    assert!(panicked.contains("E0105: a model panicked in `Top` at t = 2 ns: integer division by zero"), "{panicked}");
    let past = run(9224.0);
    assert!(past.contains("E0502") && past.contains("the longest run at a resolution of 1 fs is") && past.contains("coarser `resolution`"), "{past}");
}
