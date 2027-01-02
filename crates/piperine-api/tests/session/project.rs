//! `Project` over packages on disk: discovery
//! upward, the runs of the package's own manifest, and the crate graph of a run, rooted at a
//! bench crate `bench` over the package and its direct dependencies, at the package's crate, or
//! at a lone file. Every package is written by the test into a temporary directory.

use std::fs;
use std::path::{Path, PathBuf};

use piperine_api::{RequestAnalysis, Failure, RequestOverrides, Project, Session};

/// A resistor, as `examples/rc/src/lib.msl` writes it.
const RESISTOR: &str = "/// Ideal resistor.\npub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n";
/// A capacitor, the dependency's one module.
const CAPACITOR: &str = "/// Ideal capacitor.\npub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 where c > 0.0; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\n";
/// A bench that reaches the package `rc` and its dependency `parts` by their names.
const BENCH: &str = "use rc::Resistor;\nuse parts::Capacitor;\n\nmodule Top() {\n    signal a: Electrical;\n    let r1 = Resistor(a, gnd) { r: 1k };\n    let c1 = Capacitor(a, gnd) { c: 1n };\n}\n";

/// A package written to disk, with the packages it depends on, and the project opened over it.
struct PackageOnDisk;

impl PackageOnDisk {
    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().expect("a parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }

    /// A package `name` at `dir` with `src/lib.msl` = `lib` and the manifest tail `rest`.
    fn package(dir: &Path, name: &str, lib: &str, rest: &str) {
        PackageOnDisk::write(&dir.join("Piperine.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n{rest}"));
        PackageOnDisk::write(&dir.join("src/lib.msl"), lib);
    }

    /// The package `rc` depending on `parts` (a sibling directory), with `runs`.
    fn rc_with_parts(root: &Path, runs: &str) -> PathBuf {
        let rc = root.join("rc");
        PackageOnDisk::package(&root.join("parts"), "parts", CAPACITOR, "");
        PackageOnDisk::package(&rc, "rc", RESISTOR, &format!("\n[dependencies]\nparts = {{ path = \"../parts\" }}\n\n{runs}"));
        PackageOnDisk::write(&rc.join("benches/top.msl"), BENCH);
        rc
    }

    fn open(dir: &Path) -> Project {
        Project::at(dir).unwrap_or_else(|f| panic!("{f}"))
    }
}

/// The overrides that ask for an operating point.
struct OperatingPointRequest;

impl OperatingPointRequest {
    fn op() -> RequestOverrides {
        RequestOverrides { analysis: Some("op".into()), ..RequestOverrides::default() }
    }
}

#[test]
fn discover_takes_the_nearest_manifest_upward() {
    // CLI-02 AC 1
    let tmp = tempfile::tempdir().expect("tmp");
    let outer = tmp.path().join("outer");
    PackageOnDisk::package(&outer, "outer", RESISTOR, "");
    fs::create_dir_all(outer.join("benches/deep")).expect("mkdir");
    let found = Project::discover(&outer.join("benches/deep")).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(found.directory(), outer.canonicalize().expect("canonical"));
    assert_eq!(found.name(), "outer");
    // an inner package wins over the outer one
    let inner = outer.join("inner");
    PackageOnDisk::package(&inner, "inner", RESISTOR, "");
    fs::create_dir_all(inner.join("x")).expect("mkdir");
    let found = Project::discover(&inner.join("x")).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!((found.name(), found.directory()), ("inner", inner.canonicalize().expect("canonical").as_path()));
}

#[test]
fn a_dependencys_run_table_is_ignored() {
    // CLI-02 AC 5: `parts` holds a run table that is malformed by CLI-03 (an unknown key, no
    // analysis); the project loads and its runs are the root package's only
    let tmp = tempfile::tempdir().expect("tmp");
    let rc = PackageOnDisk::rc_with_parts(tmp.path(), "[run.op]\nanalysis = \"op\"\n");
    PackageOnDisk::write(&tmp.path().join("parts/Piperine.toml"), "[package]\nname = \"parts\"\nversion = \"0.1.0\"\n\n[run.broken]\nstopp = 1\n");
    let project = PackageOnDisk::open(&rc);
    let names: Vec<&str> = project.runs().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["op"]);
    assert!(project.faults().is_empty(), "the dependency's table is not read");
    let spec = project.request(None, &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    let design = project.design(&spec).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(design.diagnostics(), &[], "the graph with the dependency loads");
}

#[test]
fn a_bench_is_the_root_crate_over_the_package_and_its_dependencies() {
    // CLI-02 AC 7: the bench uses `rc::Resistor` (the package by its name) and
    // `parts::Capacitor` (a direct dependency by its name); both resolve
    let tmp = tempfile::tempdir().expect("tmp");
    let rc = PackageOnDisk::rc_with_parts(tmp.path(), "[run.top]\nbench = \"benches/top.msl\"\nanalysis = \"op\"\n");
    let project = PackageOnDisk::open(&rc);
    let spec = project.request(Some("top"), &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    let design = project.design(&spec).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(design.diagnostics(), &[], "both paths resolve from the bench");
    let root = design.root_crate();
    assert_eq!(root.name(), "bench");
    let deps: Vec<(&str, &str)> = root.dependencies().into_iter().map(|(n, c)| (n, c.name())).collect();
    assert_eq!(deps, [("rc", "rc"), ("parts", "parts")]);
    // the package keeps its own edge to `parts`
    let rc_crate = design.crate_named("rc").expect("the package crate");
    assert_eq!(rc_crate.dependency("parts").map(|c| c.name()), Some("parts"));
}

#[test]
fn a_run_without_a_bench_roots_at_the_package() {
    // CLI-02 AC 8
    let tmp = tempfile::tempdir().expect("tmp");
    let rc = PackageOnDisk::rc_with_parts(tmp.path(), "[run.lib]\nanalysis = \"op\"\n");
    let project = PackageOnDisk::open(&rc);
    let spec = project.request(Some("lib"), &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    let design = project.design(&spec).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(design.root_crate().name(), "rc");
    assert_eq!(design.diagnostics(), &[]);
}

#[test]
fn a_lone_file_with_no_manifest_is_a_crate_alone() {
    // CLI-02 AC 9: the file and `std`, nothing else
    let tmp = tempfile::tempdir().expect("tmp");
    let file = tmp.path().join("divider.msl");
    PackageOnDisk::write(&file, &format!("{RESISTOR}\nmodule Divider() {{\n    signal a: Electrical;\n    let r1 = Resistor(a, gnd) {{ r: 1k }};\n}}\n"));
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(project.name(), "divider");
    let spec = project.request(None, &OperatingPointRequest::op()).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!((spec.name.as_str(), &spec.analysis), ("divider", &RequestAnalysis::Op));
    let design = project.design(&spec).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(design.diagnostics(), &[]);
    let crates: Vec<&str> = design.crates().into_iter().map(|c| c.name()).collect();
    assert_eq!(crates, ["divider", "std"]);
}

#[test]
fn a_file_under_a_package_is_its_bench() {
    // CLI-02 AC 10
    let tmp = tempfile::tempdir().expect("tmp");
    let rc = PackageOnDisk::rc_with_parts(tmp.path(), "");
    let project = Project::file(&rc.join("benches/top.msl")).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(None, &OperatingPointRequest::op()).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(spec.name, "top", "a lone file's run is named by its stem");
    let design = project.design(&spec).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(design.diagnostics(), &[]);
    let root = design.root_crate();
    assert_eq!(root.name(), "bench");
    assert_eq!(root.dependency("rc").map(|c| c.name()), Some("rc"), "the root depends on the package");
}

#[test]
fn a_file_under_src_is_refused_with_p0010() {
    // CLI-02 AC 11
    let tmp = tempfile::tempdir().expect("tmp");
    let rc = PackageOnDisk::rc_with_parts(tmp.path(), "");
    PackageOnDisk::write(&rc.join("src/a.msl"), "module A() {}\n");
    let refused = Project::file(&rc.join("src/a.msl")).expect_err("a file of the crate is no bench");
    match &refused {
        Failure::Host { code, message } => {
            assert_eq!(*code, "P0010");
            assert!(message.contains("part of the crate"), "{message}");
        }
        other => panic!("P0010, found {other:?}"),
    }
}

#[test]
fn a_missing_bench_file_is_p0010_at_the_value() {
    // CLI-03 AC 8: the span is the string
    let tmp = tempfile::tempdir().expect("tmp");
    let rc = PackageOnDisk::rc_with_parts(tmp.path(), "[run.none]\nbench = \"benches/none.msl\"\nanalysis = \"op\"\n");
    let refused = PackageOnDisk::open(&rc).request(Some("none"), &RequestOverrides::default()).expect_err("no such bench");
    match &refused {
        Failure::Request { diagnostic, text, file } => {
            assert_eq!(diagnostic.code, "P0010");
            let span = diagnostic.primary.0;
            assert_eq!(&text[span.start..span.end], "\"benches/none.msl\"");
            assert!(file.ends_with("Piperine.toml"), "{file:?}");
        }
        other => panic!("a located P0010, found {other:?}"),
    }
}

#[test]
fn the_only_run_is_run_without_a_name() {
    // CLI-03 AC 9
    let tmp = tempfile::tempdir().expect("tmp");
    let rc = PackageOnDisk::rc_with_parts(tmp.path(), "[run.only]\nanalysis = \"op\"\n");
    let spec = PackageOnDisk::open(&rc).request(None, &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!((spec.name.as_str(), &spec.analysis), ("only", &RequestAnalysis::Op));
    // two runs and no name: the request names both (CLI-03 AC 10's rule, in the library)
    let two = PackageOnDisk::rc_with_parts(&tmp.path().join("two"), "[run.a]\nanalysis = \"op\"\n\n[run.b]\nanalysis = \"op\"\n");
    match PackageOnDisk::open(&two).request(None, &RequestOverrides::default()) {
        Err(Failure::NoRun { asked: None, runs }) => assert_eq!(runs, ["a", "b"]),
        other => panic!("NoRun naming a and b, found {other:?}"),
    }
}

/// What a failed `Project::check` reports.
struct CheckFailure;

impl CheckFailure {
    /// The codes of the `typeck` diagnostics of a failed check, or a panic naming what else failed.
    fn type_check_codes(checked: Result<piperine_api::Checked, Vec<Failure>>) -> Vec<String> {
        let failures = checked.expect_err("the check fails");
        assert_eq!(failures.len(), 1, "one failure: {failures:?}");
        match &failures[0] {
            Failure::Diagnostics { stage: "typeck", found, .. } => found.iter().map(|d| d.diagnostic.code.to_string()).collect(),
            other => panic!("a typeck failure, found {other:?}"),
        }
    }
}

#[test]
fn a_library_package_with_no_run_is_type_checked() {
    // GN-08 AC 2: `rc` has no `[run]` table; a function nothing calls is wrong
    let tmp = tempfile::tempdir().expect("tmp");
    let rc = PackageOnDisk::rc_with_parts(tmp.path(), "");
    let clean = PackageOnDisk::open(&rc).check().unwrap_or_else(|f| panic!("{f:?}"));
    assert_eq!((clean.runs, clean.typed), (0, true), "the package is typed with no run");
    PackageOnDisk::write(&rc.join("src/lib.msl"), &format!("{RESISTOR}fn broken(x: f64) -> bool {{ x + 1.0 }}\n"));
    assert_eq!(CheckFailure::type_check_codes(PackageOnDisk::open(&rc).check()), ["E0180"]);
}

#[test]
fn a_dependency_crate_is_type_checked() {
    // GN-08 AC 1: the error is in `parts`, a dependency of the package
    let tmp = tempfile::tempdir().expect("tmp");
    let rc = PackageOnDisk::rc_with_parts(tmp.path(), "");
    PackageOnDisk::write(&tmp.path().join("parts/src/lib.msl"), &format!("{CAPACITOR}pub fn broken(x: f64) -> bool {{ x + 1.0 }}\n"));
    assert_eq!(CheckFailure::type_check_codes(PackageOnDisk::open(&rc).check()), ["E0180"]);
}

#[test]
fn the_project_a_check_hands_over_runs_the_design_the_check_read() {
    let tmp = tempfile::tempdir().expect("tmp");
    let rc = PackageOnDisk::rc_with_parts(tmp.path(), "[run.op]\nbench = \"benches/top.msl\"\nanalysis = \"op\"\n");
    let project = PackageOnDisk::open(&rc);
    let checked = project.check().unwrap_or_else(|f| panic!("{f:?}"));
    PackageOnDisk::write(&rc.join("src/lib.msl"), "module Resistor(");
    let request = |of: &Project| of.request(Some("op"), &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    let settings = piperine_parity::compile_cache::CompileCache::shared().settings();
    Session::open(checked.project(), &request(checked.project()), &settings).unwrap_or_else(|f| panic!("{f}"));
    assert!(Session::open(&project, &request(&project), &settings).is_err(), "the project checked reads the files again");
}

#[test]
fn diag04_ac5_e0705_reported_input_file_message_carry_file() {
    // DIAG-04 AC 5 (§22.2.15 rule 6): the `E0705` of a run over a file names the call by its `file:line:column`
    let tmp = tempfile::tempdir().expect("tmp");
    let file = tmp.path().join("outside.msl");
    let text = "module Level(p: Electrical) { volts: f64 = 0.0; }\nanalog for Level { v(p, gnd) +> volts; }\nmodule Top() { signal i: Electrical; signal o: Electrical; let src = Level { volts: 6.0 }(i); }\nanalog for Top { v(o, gnd) +> table_model(v(i), [(0.0, 0.0), (5.0, 5.0)], \"1EE\"); }\n";
    PackageOnDisk::write(&file, text);
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(None, &OperatingPointRequest::op()).unwrap_or_else(|f| panic!("{f}"));
    let settings = piperine_parity::compile_cache::CompileCache::shared().settings();
    let mut session = piperine_api::Session::open(&project, &spec, &settings).unwrap_or_else(|f| panic!("{f}"));
    let failure = session.run(&mut piperine_parity::sinks::Ignore).expect_err("v(i) of 6 V is outside the table");
    let message = failure.to_string();
    assert!(matches!(failure, Failure::Host { code: "E0705", .. }), "{message}");
    assert!(message.contains("outside.msl:4:31"), "{message}");
}
