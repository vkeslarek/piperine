//! A design compiled once that opens many sessions (SMO-17): it crosses threads, a session of it calls no `rustc`, the sessions
//! of eight threads give what one gives alone, a request of another structure is refused naming its key, and `Session::open` is
//! the build and then a session.

use std::path::{Path, PathBuf};

use piperine_api::{CompiledDesign, Failure, Project, Record, RequestOverrides, RunSpec, SessionBuilt, Session, Settings, Table, TableCell};
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Kept;

/// `Sw` is a potential source of 0.25 V while `short` selects it and an open branch otherwise, so `short` is structural; `r` of
/// `r1` is not. Behind 1 kOhm from 1 V.
const SWITCHED: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\npub module Sw(a: Electrical, b: Electrical) { short: f64 = 1.0; }\nanalog for Sw { if short > 0.5 { v(a, b) +> 0.25; } else { i(a, b) +> 0.0; } }\nmodule Top() {\n    signal s: Electrical;\n    signal a: Electrical;\n    let v1 = Vsource(s, gnd) { dc: 1.0 };\n    let r1 = Resistor(s, a) { r: 1k };\n    let m = Sw(a, gnd);\n}\nmodule Other() { signal a: Electrical; let v1 = Vsource(a, gnd); }\n";

/// The settings, the requests and the readings this module shares.
struct DesignRun;

impl DesignRun {
    /// The package `examples/rc` and its run `step`: a transient with a record and a check.
    fn step() -> (Project, RunSpec) {
        let project = Project::at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rc")).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(Some("step"), &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
        (project, spec)
    }

    /// `SWITCHED` written in `dir`, and the operating point of `a` in its `Top`.
    fn switched(dir: &Path) -> (Project, RunSpec) {
        let file = dir.join("switched.msl");
        std::fs::write(&file, SWITCHED).expect("write");
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), print: vec!["a".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        (project, spec)
    }

    /// `spec` with `change` made to it.
    fn with(spec: &RunSpec, change: impl FnOnce(&mut RunSpec)) -> RunSpec {
        let mut changed = spec.clone();
        change(&mut changed);
        changed
    }

    /// The settings of the tests' one cache.
    fn shared() -> Settings {
        CompileCache::shared().settings()
    }

    /// The table and the records of `session`.
    fn results(mut session: Session) -> (Table, Vec<Record>) {
        let mut kept = Kept(Vec::new());
        let table = session.run(&mut kept).unwrap_or_else(|f| panic!("{f}"));
        (table, kept.0)
    }

    /// Every cell of `table`, a real by its bits.
    fn cells(table: &Table) -> Vec<Vec<String>> {
        let cell = |cell: &TableCell| match cell {
            TableCell::Real(value) => format!("{:016x}", value.to_bits()),
            other => format!("{other:?}"),
        };
        table.rows.iter().map(|row| row.iter().map(cell).collect()).collect()
    }

    /// The names in the cache's directory of entries, sorted.
    fn entries(cache: &Path) -> Vec<PathBuf> {
        let mut names: Vec<PathBuf> = std::fs::read_dir(cache.join("rust")).expect("the entries").map(|entry| entry.expect("an entry").path()).collect();
        names.sort();
        names
    }

    /// The voltage of `a` at the operating point of `design` for `spec`.
    fn volts(design: &CompiledDesign, spec: &RunSpec) -> f64 {
        let (table, _) = DesignRun::results(design.session(spec).unwrap_or_else(|f| panic!("{f}")));
        match &table.rows[0][1] {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }
    }

    /// Asserts that `design` refuses a session of `spec` with a `P0010` that names `key`.
    fn refuses(design: &CompiledDesign, spec: &RunSpec, key: &str) {
        match design.session(spec) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains(&format!("`{key}`")), "{key}: {message}"),
            other => panic!("{key}: P0010, found {:?}", other.map(|_| "a session")),
        }
    }
}

/// What holds at compile time: a type several threads use at once.
struct ThreadMark;

impl ThreadMark {
    /// Compiles only for a `T` threads may share and own.
    fn holds<T: Send + Sync>(_: &T) {}
}

#[test]
fn smo17_ac2_a_built_design_is_send_and_sync() {
    let (project, spec) = DesignRun::step();
    let design = CompiledDesign::build(&project, &spec, &DesignRun::shared()).unwrap_or_else(|f| panic!("{f}"));
    ThreadMark::holds(&design);
    ThreadMark::holds(&project);
    ThreadMark::holds(&spec);
    assert_eq!(design.top(), "Step");
}

#[test]
fn smo17_ac3_a_second_session_calls_no_rustc() {
    // a cache of its own, so that the entries counted are this test's
    let cache = tempfile::tempdir().expect("tmp");
    let (project, spec) = DesignRun::step();
    let mut announced = Vec::new();
    let design = CompiledDesign::build_announced(&project, &spec, &Settings::new(None, cache.path().to_path_buf()), &mut |top| announced.push(top.to_string())).unwrap_or_else(|f| panic!("{f}"));
    assert!(matches!(design.built(), SessionBuilt::Compiled { .. }), "{:?}", design.built());
    assert!(design.compile_timing().compiler_ran());
    let entries = DesignRun::entries(cache.path());
    let sessions: Vec<Session> = (0..3).map(|_| design.session(&spec).unwrap_or_else(|f| panic!("{f}"))).collect();
    assert_eq!(sessions.len(), 3);
    assert_eq!(DesignRun::entries(cache.path()), entries, "three sessions add nothing to the cache");
    assert_eq!(announced, ["Step"], "the build called `rustc` once and no session did");
}

#[test]
fn smo17_ac4_eight_sessions_on_eight_threads_give_the_table_of_one() {
    let (project, spec) = DesignRun::step();
    let settings = DesignRun::shared();
    let (table, records) = DesignRun::results(Session::open(&project, &spec, &settings).unwrap_or_else(|f| panic!("{f}")));
    assert!(!records.is_empty(), "the run has records to compare");
    let design = CompiledDesign::build(&project, &spec, &settings).unwrap_or_else(|f| panic!("{f}"));
    let given: Vec<(Table, Vec<Record>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8).map(|_| scope.spawn(|| DesignRun::results(design.session(&spec).unwrap_or_else(|f| panic!("{f}"))))).collect();
        workers.into_iter().map(|worker| worker.join().expect("the worker")).collect()
    });
    assert_eq!(given.len(), 8);
    for (index, (one, kept)) in given.iter().enumerate() {
        assert_eq!(one.columns, table.columns, "session {index}");
        assert_eq!(DesignRun::cells(one), DesignRun::cells(&table), "session {index}");
        assert_eq!(kept, &records, "session {index}");
    }
}

#[test]
fn smo17_ac5_another_top_print_or_structure_is_p0010() {
    let dir = tempfile::tempdir().expect("tmp");
    let (project, spec) = DesignRun::switched(dir.path());
    let design = CompiledDesign::build(&project, &spec, &DesignRun::shared()).unwrap_or_else(|f| panic!("{f}"));
    DesignRun::refuses(&design, &DesignRun::with(&spec, |spec| spec.bench = Some(PathBuf::from("other.msl"))), "bench");
    DesignRun::refuses(&design, &DesignRun::with(&spec, |spec| spec.top = Some("Other".into())), "top");
    DesignRun::refuses(&design, &DesignRun::with(&spec, |spec| spec.print = vec!["s".into()]), "print");
    let open = DesignRun::with(&spec, |spec| spec.params = vec![("m.short".into(), 0.0)]);
    DesignRun::refuses(&design, &open, "params");
    DesignRun::refuses(&design, &DesignRun::with(&spec, |spec| spec.param_texts = vec![("Top.m.short".into(), "0".into())]), "params");
    // any other param is a session's own: 1 kOhm or 2 kOhm, the source of `Sw` holds `a` at 0.25 V
    let resistance = DesignRun::with(&spec, |spec| spec.params = vec![("r1.r".into(), 2000.0)]);
    assert!((DesignRun::volts(&design, &resistance) - 0.25).abs() < 1e-9);
    // and `variant` gives the design of the request refused: the branch open, `a` is the source's 1 V
    let other = design.variant(&open).unwrap_or_else(|f| panic!("{f}"));
    assert!((DesignRun::volts(&other, &open) - 1.0).abs() < 1e-9);
    DesignRun::refuses(&other, &spec, "params");
    assert!((DesignRun::volts(&design, &spec) - 0.25).abs() < 1e-9, "the first design is as it was");
}

#[test]
fn smo17_ac6_open_is_build_then_session() {
    let (project, spec) = DesignRun::step();
    let settings = DesignRun::shared();
    let (opened, opened_records) = DesignRun::results(Session::open(&project, &spec, &settings).unwrap_or_else(|f| panic!("{f}")));
    let design = CompiledDesign::build(&project, &spec, &settings).unwrap_or_else(|f| panic!("{f}"));
    let (built, built_records) = DesignRun::results(design.session(&spec).unwrap_or_else(|f| panic!("{f}")));
    assert_eq!(built.columns, opened.columns);
    assert_eq!(DesignRun::cells(&built), DesignRun::cells(&opened));
    assert_eq!(built_records, opened_records);
}

#[test]
fn a_design_that_places_a_firmware_does_not_elaborate_yet() {
    // `CompiledDesign::shares_state_between_sessions` answers false for every design because none can place an `extern "cosim"`
    // module. When this refusal goes, that method must read the external ABI of the design's bodies, and this test become:
    // a design with a firmware answers true, one without answers false.
    let dir = tempfile::tempdir().expect("tmp");
    let file = dir.path().join("firmware.msl");
    std::fs::write(&file, "#[link(\"firmware.so\")]\nextern \"cosim\" module Firmware(in a: Bit = false) {}\nmodule Top() { signal a: Bit = false; let f = Firmware(a); }\n").expect("write");
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("op".into()), top: Some("Top".into()), ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    match CompiledDesign::build(&project, &spec, &DesignRun::shared()) {
        Err(Failure::Diagnostics { found, .. }) => assert!(found.iter().any(|d| d.diagnostic.code == "P0001"), "{found:?}"),
        other => panic!("P0001, found {other:?}"),
    }
    let (project, spec) = DesignRun::step();
    let design = CompiledDesign::build(&project, &spec, &DesignRun::shared()).unwrap_or_else(|f| panic!("{f}"));
    assert!(!design.shares_state_between_sessions());
}
