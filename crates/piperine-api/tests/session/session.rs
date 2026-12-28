//! `Session::open` over MSL on disk (spec edges 5 and 6): the
//! choice of the top, the compiler's refusals, one compile per design, and a top whose ports are
//! discrete or continuous. Every session builds into a cache directory of its own
//! test, passed through `Settings`; no test sets a variable or writes the user's cache.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use piperine_api::{CompileStage, SessionBuilt, Failure, RequestAnalysis, RequestOverrides, Project, RunSpec, Session, TableCell, Advanced, At, HostValue};
use piperine_solver::prelude::{AnalysisContext, TransientAnalysisOptions};
use piperine_transpile::Settings;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::{Ignore, Kept};

/// Writing an executable and exec'ing it races with another thread's `fork` holding the write
/// descriptor (ETXTBSY); the tests that build take turns.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// The devices of `examples/rc/src/lib.msl`, in one file.
const DEVICES: &str = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n";

/// A lone file of a design, and the examples project.
struct LoneSource;

impl LoneSource {
    /// `module <name>()` holding a source across a resistor.
    fn portless(name: &str) -> String {
        format!("module {name}() {{\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: 1.0 }};\n    let r1 = Resistor(a, gnd) {{ r: 1k }};\n}}\n")
    }

    /// A lone file holding `text`, in its own temporary directory.
    fn lone(text: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("bench.msl");
        fs::write(&file, text).expect("write");
        (dir, file)
    }

    fn examples_rc() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rc")
    }
}

/// A session opened with flags and no settings, and the message of its refusal.
struct SessionOpening;

impl SessionOpening {
    fn flags(analysis: &str, top: Option<&str>) -> RequestOverrides {
        RequestOverrides { analysis: Some(analysis.into()), top: top.map(str::to_string), ..RequestOverrides::default() }
    }

    /// The compiler settings of this test target: one compile cache for every design it builds.
    fn shared() -> Settings {
        CompileCache::shared().settings()
    }

    /// A session of the lone file `text` with `overrides`; a refusal of the request is the failure.
    fn open(text: &str, overrides: &RequestOverrides, settings: &Settings) -> Result<Session, Failure> {
        let (_dir, file) = LoneSource::lone(text);
        let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
        let spec = project.request(None, overrides)?;
        Session::open(&project, &spec, settings)
    }

    fn p0011(result: Result<Session, Failure>) -> String {
        match result {
            Err(Failure::Host { code: "P0011", message }) => message,
            Err(other) => panic!("P0011, found {other}"),
            Ok(s) => panic!("P0011, found a session with top {}", s.top()),
        }
    }
}

/// A compiler wrapper in a directory of its own: logs each call's arguments, then runs the
/// real `rustc`.
struct Counting {
    _directory: tempfile::TempDir,
    log: PathBuf,
    settings: Settings,
}

impl Counting {
    fn new() -> Counting {
        let dir = tempfile::tempdir().expect("a temp dir");
        let program = dir.path().join("rustc");
        let log = dir.path().join("rustc.log");
        let text = format!("#!/bin/sh\nREAL=$(command -v rustc)\necho \"$@\" >> {}\nexec \"$REAL\" \"$@\"\n", log.display());
        fs::write(&program, text).expect("write the wrapper");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("chmod");
        let settings = Settings::new(Some(program), dir.path().join("cache"));
        Counting { _directory: dir, log, settings }
    }

    /// The builds of a design's library so far (`--crate-name design`); the ABI library and
    /// the `-vV` probes are not counted.
    fn design_builds(&self) -> usize {
        fs::read_to_string(&self.log).unwrap_or_default().lines().filter(|l| l.contains("--crate-name design")).count()
    }
}

#[test]
fn a_run_fails_on_an_unreached_error_with_the_check_diagnostic() {
    // GN-09 AC 1: `broken` is called by nothing and the top is clean, yet `open` fails with the
    // diagnostic `Types::check_model` (and so `piperine check`) gives
    let text = format!("{DEVICES}\n{}\nfn broken(x: f64) -> bool {{ x + 1.0 }}\n", LoneSource::portless("Only"));
    let (_dir, file) = LoneSource::lone(&text);
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(None, &SessionOpening::flags("op", None)).unwrap_or_else(|f| panic!("{f}"));
    let design = project.design(&spec).unwrap_or_else(|f| panic!("{f}"));
    let expected = piperine_language::types::Types::check_model(&design).expect_err("the model check fails");
    match Session::open(&project, &spec, &SessionOpening::shared()) {
        Err(Failure::Diagnostics { stage: "typeck", found, .. }) => {
            assert_eq!(found, expected);
            assert_eq!(found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0180"]);
        }
        Err(other) => panic!("a typeck failure, found {other}"),
        Ok(s) => panic!("a session with top {}", s.top()),
    }
}

#[test]
fn the_top_key_names_the_module() {
    // CLI-04 AC 1: two modules without ports; `top` picks one
    let text = format!("{DEVICES}\n{}\n{}", LoneSource::portless("A"), LoneSource::portless("B"));
    let session = SessionOpening::open(&text, &SessionOpening::flags("op", Some("B")), &SessionOpening::shared()).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(session.top(), "B");
    assert_eq!(Advanced::ir(&session).top().path(), "B", "the elaborated top is B");
}

#[test]
fn the_one_portless_module_is_the_top() {
    // CLI-04 AC 2: `Resistor` and `Vsource` have ports; `Only` is the one without
    let text = format!("{DEVICES}\n{}", LoneSource::portless("Only"));
    let session = SessionOpening::open(&text, &SessionOpening::flags("op", None), &SessionOpening::shared()).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(session.top(), "Only");
}

#[test]
fn no_top_or_several_is_p0011_with_candidates() {
    // CLI-04 AC 3
    let none = SessionOpening::p0011(SessionOpening::open(DEVICES, &SessionOpening::flags("op", None), &SessionOpening::shared()));
    assert!(none.contains("no module without ports"), "{none}");
    let text = format!("{DEVICES}\n{}\n{}", LoneSource::portless("A"), LoneSource::portless("B"));
    let several = SessionOpening::p0011(SessionOpening::open(&text, &SessionOpening::flags("op", None), &SessionOpening::shared()));
    assert!(several.contains("A, B"), "both candidates named: {several}");
}

#[test]
fn a_module_with_a_result_is_no_candidate_top() {
    // §23.1 rule 1: `ramp` has no ports and a result, so the lone `Only` is the top; alone, it leaves no candidate
    let ramp = "module ramp() -> f64 { 1.0 }";
    let text = format!("{DEVICES}\n{ramp}\n{}", LoneSource::portless("Only"));
    let session = SessionOpening::open(&text, &SessionOpening::flags("op", None), &SessionOpening::shared()).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(session.top(), "Only");
    let none = SessionOpening::p0011(SessionOpening::open(ramp, &SessionOpening::flags("op", None), &SessionOpening::shared()));
    assert!(none.contains("no module without ports"), "{none}");
}

#[test]
fn a_missing_rustc_names_rustc() {
    // CLI-04 AC 5, IR-P2 AC 9: the failure names `rustc` and no other way to run the design
    let cache = tempfile::tempdir().expect("tmp");
    let settings = Settings::new(Some(PathBuf::from("/nonexistent/bin/rustc")), cache.path().to_path_buf());
    let text = format!("{DEVICES}\n{}", LoneSource::portless("Top"));
    match SessionOpening::open(&text, &SessionOpening::flags("op", None), &settings) {
        Err(Failure::Backend(message)) => assert!(message.contains("rustc") && message.contains("PIPERINE_RUSTC") && !message.contains("interp"), "{message}"),
        Err(other) => panic!("a backend failure, found {other}"),
        Ok(_) => panic!("no rustc, no session"),
    }
}

#[test]
fn a_run_compiles_once_and_never_during_an_analysis() {
    // CLI-04 AC 9, under a compiler wrapper that counts
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let compiler = Counting::new();
    let project = Project::at(&LoneSource::examples_rc()).unwrap_or_else(|f| panic!("{f}"));
    let spec: RunSpec = project.request(Some("step"), &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &compiler.settings).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(compiler.design_builds(), 1, "one build of the design");
    assert!(matches!(session.built(), SessionBuilt::Compiled { .. }), "{:?}", session.built());
    // a transient of the bound circuit: 5 us, the `step` run's stop
    let circuit = Advanced::circuit(&mut session).expect("a circuit before any run");
    let result = circuit.transient(TransientAnalysisOptions::new(5e-6, 5e-9), AnalysisContext::default()).expect("tran").solve().unwrap_or_else(|e| panic!("{e}"));
    assert!(result.len() > 1, "the transient ran");
    assert_eq!(compiler.design_builds(), 1, "no analysis ran the compiler");
    // a second session on the same cache builds nothing
    let again = Session::open(&project, &spec, &compiler.settings).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(compiler.design_builds(), 1, "the second session found the design in the cache");
    assert!(matches!(again.built(), SessionBuilt::Cached { .. }), "{:?}", again.built());
}

#[test]
fn an_analysis_gives_the_same_bits_whatever_the_session_ran_before_it() {
    // the pivot order a solve keeps is its analysis's own: none is carried from one analysis to the next
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let settings = CompileCache::shared().settings();
    let project = Project::at(&LoneSource::examples_rc()).unwrap_or_else(|f| panic!("{f}"));
    let spec: RunSpec = project.request(Some("step"), &RequestOverrides::default()).unwrap_or_else(|f| panic!("{f}"));
    let transient = |before: Option<f64>| {
        let mut session = Session::open(&project, &spec, &settings).unwrap_or_else(|f| panic!("{f}"));
        let circuit = Advanced::circuit(&mut session).expect("a circuit");
        if let Some(stop) = before {
            circuit.transient(TransientAnalysisOptions::new(stop, 5e-10), AnalysisContext::default()).expect("tran").solve().unwrap_or_else(|e| panic!("{e}"));
        }
        let result = circuit.transient(TransientAnalysisOptions::new(5e-6, 5e-9), AnalysisContext::default()).expect("tran").solve().unwrap_or_else(|e| panic!("{e}"));
        (0..result.len())
            .map(|point| {
                let step = result.get(point).expect("a point of the run");
                let mut values: Vec<(String, u64)> = step.values().iter().map(|(name, value)| (format!("{name:?}"), value.to_bits())).collect();
                values.sort();
                (step.time().to_bits(), values)
            })
            .collect::<Vec<_>>()
    };
    let alone = transient(None);
    assert!(alone.len() > 1, "the transient ran");
    assert_eq!(transient(Some(3e-7)), alone);
}

#[test]
fn a_top_with_discrete_in_ports_starts_them_at_their_initial_values() {
    // spec edge 5: the port `en` is a net of the top that nothing writes after its initial value
    // `true` (contract "The top")
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let settings = CompileCache::shared().settings();
    let text = format!(
        "{DEVICES}\nmodule Top(in en: Bit = true) {{\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: 1.0 }};\n    let r1 = Resistor(a, gnd) {{ r: 1k }};\n}}\n"
    );
    let mut session = SessionOpening::open(&text, &SessionOpening::flags("op", Some("Top")), &settings).unwrap_or_else(|f| panic!("{f}"));
    assert!(Advanced::ir(&session).net_at("Top.en").is_some(), "the port is a net of the top");
    let circuit = Advanced::circuit(&mut session).expect("a circuit");
    let result = circuit.transient(TransientAnalysisOptions::new(1e-9, 1e-10), AnalysisContext::default()).expect("tran").solve().unwrap_or_else(|e| panic!("{e}"));
    // the first step is the operating point; a `Bit` is laid out as its value byte (ABI §4.2):
    // nothing wrote `en` after its initial value, so it holds `true`
    let first = result.get(0).expect("the operating point");
    let en = first.digital_named("Top.en").expect("the net `Top.en` in the result");
    assert_eq!(en.get(0), Some(&1), "`en` holds its initial value: {en:?}");
}

#[test]
fn an_undriven_top_port_without_default_refuses_the_analysis() {
    // EU-04 (§3.3.4): an `in` port with no initial value, no `Default` and no value from the host
    // when the analysis starts refuses it with `E0187` naming the port; a drive at 0 gives it its
    // first value and the analysis runs
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let settings = CompileCache::shared().settings();
    let text = format!(
        "{DEVICES}\nmodule Top(in en: Bit) {{\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: 1.0 }};\n    let r1 = Resistor(a, gnd) {{ r: 1k }};\n}}\n"
    );
    let mut refused = SessionOpening::open(&text, &SessionOpening::flags("op", Some("Top")), &settings).unwrap_or_else(|f| panic!("{f}"));
    match refused.run(&mut Ignore) {
        Err(Failure::Host { code: "E0187", message }) => assert!(message.contains("`en`"), "the port is named: {message}"),
        other => panic!("E0187 naming `en`, found {other:?}"),
    }
    let mut driven = SessionOpening::open(&text, &SessionOpening::flags("op", Some("Top")), &settings).unwrap_or_else(|f| panic!("{f}"));
    driven.drive("en", HostValue::Bool(true), At::Start).expect("a drive at 0");
    driven.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
}

#[test]
fn a_module_typed_param_is_not_set_by_text() {
    // PI-04, design D13, §8.1.19: a param of module type is bound in the source, so a request param that
    // names it is E0803 at elaboration (re-pinned from E0802: §23.1 rule 7 gives a set of a param of an
    // elaboration-value type E0803, as of a `str` param); the design itself opens
    let devices = format!("{DEVICES}\nmodule Cell(p: Electrical) {{ r: f64 = 1k; }}\nanalog for Cell {{ i(p, gnd) +> v(p, gnd) / r; }}\n");
    let top = "module Top() {\n    cell: Cell = Cell { r: 2k };\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.0 };\n    let c1 = cell(a);\n}\n";
    let text = format!("{devices}\n{top}");
    // "the design opens" is its description: elaborated, no run
    let (_dir, file) = LoneSource::lone(&text);
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(None, &SessionOpening::flags("op", Some("Top"))).unwrap_or_else(|f| panic!("{f}"));
    Session::describe(&project, &spec, &|| Ok(SessionOpening::shared())).unwrap_or_else(|f| panic!("the design opens: {f}"));
    let overrides = RequestOverrides { params: vec![("Top.cell".to_string(), HostValue::Real(1.0))], ..SessionOpening::flags("op", Some("Top")) };
    match SessionOpening::open(&text, &overrides, &SessionOpening::shared()) {
        Err(Failure::Diagnostics { found, .. }) => {
            assert_eq!(found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0803"], "{found:?}");
            assert!(found[0].diagnostic.message.contains("Top.cell"), "{}", found[0].diagnostic.message);
        }
        Err(other) => panic!("E0803 from elaboration, found {other}"),
        Ok(_) => panic!("a text value was given to a module-typed param"),
    }
    // a param declared as an array of templates is bound in the source the same way (generics T121)
    let pair = "module Top() {\n    pair: [Cell; 2] = [Cell { r: 2k }, Cell { r: 3k }];\n    signal a: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.0 };\n    let c1 = pair[1](a);\n}\n";
    let overrides = RequestOverrides { params: vec![("Top.pair".to_string(), HostValue::Real(1.0))], ..SessionOpening::flags("op", Some("Top")) };
    match SessionOpening::open(&format!("{devices}\n{pair}"), &overrides, &SessionOpening::shared()) {
        Err(Failure::Diagnostics { found, .. }) => assert_eq!(found.iter().map(|d| d.diagnostic.code.to_string()).collect::<Vec<_>>(), ["E0803"], "{found:?}"),
        Err(other) => panic!("E0803 from elaboration, found {other}"),
        Ok(_) => panic!("a text value was given to a param of an array of templates"),
    }
}

#[test]
fn a_session_returns_the_statistics_of_its_last_transient() {
    // TP-01 AC 4: no print grid, so the table has one row per accepted step after the operating
    // point's; before any run the session has no statistics
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins/tran_rc.msl");
    let project = Project::file(&path).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides {
        analysis: Some("transient".into()),
        stop: Some(10e-6),
        print: vec!["out".into()],
        ..RequestOverrides::default()
    };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &SessionOpening::shared()).unwrap_or_else(|f| panic!("{f}"));
    assert!(session.outcome().statistics.is_none(), "no statistics before a run");

    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));

    let statistics = session.outcome().statistics.as_ref().expect("statistics after a transient");
    assert!(statistics.steps().accepted() > 10);
    assert_eq!(statistics.steps().accepted() as usize, table.rows.len() - 1, "one row per accepted step after the first");
    assert_eq!(statistics.steps().accepted() as usize, statistics.analog().steps_accepted);
}

#[test]
fn a_session_times_the_setup_the_steps_and_the_teardown_of_its_transient() {
    // the phases of a run: none before it; after it, the three parts lie within the wall the host timed
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins/tran_rc.msl");
    let project = Project::file(&path).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(10e-6), print: vec!["out".into()], ..RequestOverrides::default() };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let mut session = Session::open(&project, &spec, &SessionOpening::shared()).unwrap_or_else(|f| panic!("{f}"));
    assert!(session.outcome().timing.is_none(), "no timing before a run");

    let started = std::time::Instant::now();
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let wall = started.elapsed();

    let timing = session.outcome().timing.expect("the phases of a transient");
    assert!(timing.steps() > std::time::Duration::ZERO, "the steps after the start took time");
    assert!(timing.setup() + timing.steps() + timing.teardown() <= wall, "the phases lie within the run");
}

/// Opens the transient of `tran_rc.msl` and returns the session with the wall the open took.
struct TimedOpen;

impl TimedOpen {
    fn rc() -> (Session, std::time::Duration) {
        TimedOpen::rc_with(&SessionOpening::shared())
    }

    /// `rc` built into the cache of `settings`.
    fn rc_with(settings: &Settings) -> (Session, std::time::Duration) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e/twins/tran_rc.msl");
        let project = Project::file(&path).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { analysis: Some("transient".into()), stop: Some(10e-6), print: vec!["out".into()], ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        let started = std::time::Instant::now();
        let session = Session::open(&project, &spec, settings).unwrap_or_else(|f| panic!("{f}"));
        (session, started.elapsed())
    }
}

#[test]
fn the_stages_of_an_open_sum_to_the_open() {
    // FS-01: the eight stages are present and their sum is within 5 % of the open the host timed. The open builds into
    // a cache of its own: one that finds the design prints no source
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let counting = Counting::new();
    let (session, wall) = TimedOpen::rc_with(&counting.settings);
    let timing = session.compile_timing();
    for stage in CompileStage::ALL {
        assert!(timing.stage(stage) > std::time::Duration::ZERO, "the stage `{}` took no time: {timing:?}", stage.name());
    }
    let total = timing.total().as_secs_f64();
    assert!((total - wall.as_secs_f64()).abs() <= 0.05 * wall.as_secs_f64(), "the stages sum to {total} s, the open took {} s", wall.as_secs_f64());
}

#[test]
fn a_cached_open_reports_no_compiler_run() {
    // FS-01 and FS-P1 AC 2: the second open of one design finds it in the cache; the compiler does not run, and the
    // build stage of that open is the time of the lookup alone: above zero, and a small fraction of the first open's
    // build. The first open builds into a cache of its own, so it is cold whatever ran before.
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let counting = Counting::new();
    let (first, _) = TimedOpen::rc_with(&counting.settings);
    assert!(first.compile_timing().compiler_ran(), "the first open of an empty cache builds: {:?}", first.compile_timing());
    let (second, _) = TimedOpen::rc_with(&counting.settings);
    let timing = second.compile_timing();
    assert!(!timing.compiler_ran(), "the compiler ran on the second open: {timing:?}");
    assert_eq!(timing.stage(CompileStage::Print), std::time::Duration::ZERO, "a design found in the cache prints no source: {timing:?}");
    let lookup = timing.stage(CompileStage::Build);
    let built = first.compile_timing().stage(CompileStage::Build);
    assert!(lookup > std::time::Duration::ZERO, "the lookup took no time: {timing:?}");
    assert!(lookup * 10 < built, "the lookup {lookup:?} is not a small fraction of the first build {built:?}");
}

/// A leaf with an integer, an enum and an `Option` param, on a source across a resistor, as
/// The param writes of a session write them.
const TYPED_PARAMS: &str = "#[derive(Repr, PartialEq)]\nenum Mode { Fast, Slow }\n#[derive(Repr, PartialEq)]\nenum Rating { Conductance(f64), Resistance(f64) }\n\
    pub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\n\
    module Leaf(p: Electrical) { n: u8 = 4; md: Mode = Mode::Fast; rs: Option<f64>; rating: Rating = Rating::Conductance(1.0); big: u64 = 0; }\n\
    analog for Leaf { i(p, gnd) +> (n as f64) * v(p) / 1k + match md { Mode::Fast => 1.0, Mode::Slow => 3.0 } * v(p) / rs.unwrap_or(1k); }\n\
    module Top() { signal a: Electrical; let v1 = Vsource(a, gnd) { dc: 1.0 }; let l = Leaf(a); }\n";

/// The session of `TYPED_PARAMS` and what it shows: the owner of the helpers the typed-param tests share.
struct Typed;

impl Typed {
    /// A session of `TYPED_PARAMS`, with the `--param` texts `texts` given before the run.
    fn session_with(texts: &[(&str, &str)]) -> Result<Session, Failure> {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let settings = CompileCache::shared().settings();
        let params = texts.iter().map(|(entry, text)| (entry.to_string(), HostValue::Text(text.to_string()))).collect();
        let overrides = RequestOverrides { params, ..SessionOpening::flags("op", Some("Top")) };
        SessionOpening::open(TYPED_PARAMS, &overrides, &settings)
    }

    /// A session with no `--param`.
    fn session() -> Session {
        Typed::session_with(&[]).unwrap_or_else(|f| panic!("{f}"))
    }

    /// The value the session shows for `Top.l.<param>`.
    fn shown(session: &Session, param: &str) -> piperine_api::TableCell {
        session.metadata().params.into_iter().find(|p| p.path == format!("Top.l.{param}")).unwrap_or_else(|| panic!("no param `{param}`")).value
    }

    /// The language's literal of the composite value `cell` shows (`Some(2500)`, `None`).
    fn literal(cell: piperine_api::TableCell) -> String {
        match cell {
            piperine_api::TableCell::Composite(value) => value.literal(&|leaf| match leaf {
                piperine_api::TableCell::Real(v) => v.to_string(),
                other => format!("{other:?}"),
            }),
            other => panic!("a composite value, found {other:?}"),
        }
    }
}

#[test]
fn an_integer_param_set_by_text_in_range() {
    // PI-01 AC 4 (D24): a decimal, `0x`, `0b` literal with `_` in the range of `u8` is the value.
    let mut session = Typed::session();
    for (text, wanted) in [("6", 6), ("0x1F", 31), ("0b101", 5), ("2_0", 20), ("255", 255)] {
        session.set("Top.l.n", HostValue::Text(text.into()), At::Start).unwrap_or_else(|f| panic!("`{text}`: {f}"));
        assert_eq!(Typed::shown(&session, "n"), piperine_api::TableCell::Integer(wanted), "`{text}`");
    }
}

#[test]
fn an_integer_out_of_range_is_e0802() {
    // PI-01 AC 4: 256 does not fit `u8`, `-1` is no `u8`, and `1.5` is no integer literal: each is E0802 naming
    // the param and the value, and the param keeps its value.
    let mut session = Typed::session();
    for text in ["256", "-1", "1.5", "six"] {
        match session.set("Top.l.n", HostValue::Text(text.into()), At::Start) {
            Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("Top.l.n") && message.contains(text), "{message}"),
            other => panic!("`{text}`: E0802, found {other:?}"),
        }
    }
    assert_eq!(Typed::shown(&session, "n"), piperine_api::TableCell::Integer(4), "a refused set changes nothing");
}

#[test]
fn an_enum_param_set_by_variant_name() {
    // PI-02 AC 3: `Slow` is the variant, bare or as `Mode::Slow`.
    let mut session = Typed::session();
    assert_eq!(Typed::shown(&session, "md"), piperine_api::TableCell::Text("Fast".into()), "the default");
    session.set("Top.l.md", HostValue::Text("Slow".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::shown(&session, "md"), piperine_api::TableCell::Text("Slow".into()));
    session.set("Top.l.md", HostValue::Text("Mode::Fast".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::shown(&session, "md"), piperine_api::TableCell::Text("Fast".into()));
}

#[test]
fn a_unit_enum_of_a_wide_tag_is_shown_and_set_by_its_variant_names() {
    // PI-02 AC 3 at any width: a tag of 2^63 and more is read exactly, and an enum of more than 64 bits is set by name
    let source = "#[repr(u64)]\n#[derive(Repr, PartialEq)]\nenum Big { A = 1, B = 0x8000_0000_0000_0001, C = 0x8000_0000_0000_0002 }\n\
                  #[repr(u128)]\n#[derive(Repr, PartialEq)]\nenum Huge { A = 1, B = 0x1_0000_0000_0000_0001 }\n\
                  module Leaf() { m: Big = Big::C; h: Huge = Huge::A; signal y: Bit<u8> = 0; }\n\
                  module Top() { let l = Leaf(); }\n";
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let overrides = SessionOpening::flags("op", Some("Top"));
    let mut session = SessionOpening::open(source, &overrides, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::shown(&session, "m"), piperine_api::TableCell::Text("C".into()));
    session.set("Top.l.m", HostValue::Text("B".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::shown(&session, "m"), piperine_api::TableCell::Text("B".into()));
    session.set("Top.l.h", HostValue::Text("Huge::B".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::shown(&session, "h"), piperine_api::TableCell::Text("B".into()));
}

#[test]
fn an_unknown_variant_is_e0802_listing_the_variants() {
    // PI-02 AC 4: a name `Mode` does not declare is E0802 naming the param and listing the variants.
    let mut session = Typed::session();
    match session.set("Top.l.md", HostValue::Text("Medium".into()), At::Start) {
        Err(Failure::Host { code: "E0802", message }) => {
            assert!(message.contains("Top.l.md") && message.contains("`Medium`"), "{message}");
            assert!(message.contains("`Fast`") && message.contains("`Slow`"), "the variants are listed: {message}");
        }
        other => panic!("E0802, found {other:?}"),
    }
}

#[test]
fn an_option_param_set_to_a_value_or_none() {
    // PI-03 AC 4: a value of `f64` is `Some` of it, bare or as `Some(..)`, and `None` is `None`.
    let mut session = Typed::session();
    assert_eq!(Typed::literal(Typed::shown(&session, "rs")), "None", "left out: `None`");
    session.set("Top.l.rs", HostValue::Text("2500".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::literal(Typed::shown(&session, "rs")), "Some(2500)");
    session.set("Top.l.rs", HostValue::Text("None".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::literal(Typed::shown(&session, "rs")), "None");
    session.set("Top.l.rs", HostValue::Text("Some(10)".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::literal(Typed::shown(&session, "rs")), "Some(10)");
    assert!(matches!(session.set("Top.l.rs", HostValue::Text("lots".into()), At::Start), Err(Failure::Host { code: "E0802", .. })));
}

#[test]
fn a_value_with_a_written_repr_is_shown_as_its_levels_and_not_set_by_text() {
    // Part VIII, the hand-written `Repr`: the host runs no `decode`, so `C`, whose Gray code is the levels 1 and 1, reads `[true, true]`
    // on a net, in a struct and as a param, and a text for the param is E0802
    let source = "enum Gray { A, B, C }\n\
                  impl Repr for Gray { const WIDTH: u32 = 2; fn encode(self) -> [bool; 2] { match self { Gray::A => [false, false], Gray::B => [true, false], Gray::C => [true, true] } }\n\
                  fn decode(levels: [bool; 2]) -> Option<Gray> { if levels[0] { if levels[1] { Some(Gray::C) } else { Some(Gray::B) } } else if levels[1] { None } else { Some(Gray::A) } } }\n\
                  #[derive(Repr)] struct Pair { g: Gray, n: u4 }\n\
                  module Leaf() { g: Gray = Gray::C; signal net: Bit<Gray> = Gray::C; signal pair: Bit<Pair> = Pair { g: Gray::B, n: 5 }; }\n\
                  module Top() { let l = Leaf(); }\n";
    let print = ["Top.l.net", "Top.l.pair", "Top.l.net[1]", "Top.l.pair.g[1]"].map(String::from).to_vec();
    let overrides = RequestOverrides { print, ..SessionOpening::flags("op", Some("Top")) };
    let mut session = SessionOpening::open(source, &overrides, &CompileCache::shared().settings()).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::literal(Typed::shown(&session, "g")), "[Bool(true), Bool(true)]");
    match session.set("Top.l.g", HostValue::Text("C".into()), At::Start) {
        Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("Top.l.g") && message.contains("written by hand"), "{message}"),
        other => panic!("E0802, found {other:?}"),
    }
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("{f}"));
    let shown = |name: &str| table.rows.iter().find(|row| row[0] == TableCell::Text(name.into())).unwrap_or_else(|| panic!("no row {name}: {:?}", table.rows))[1].clone();
    assert_eq!(Typed::literal(shown("Top.l.net")), "[Bool(true), Bool(true)]");
    assert_eq!(Typed::literal(shown("Top.l.pair")), "Pair { g: [Bool(true), Bool(false)], n: Integer(5) }");
    assert_eq!((shown("Top.l.net[1]"), shown("Top.l.pair.g[1]")), (TableCell::Bool(true), TableCell::Bool(false)));
}

#[test]
fn a_payload_enum_param_is_set_by_its_leaves_not_by_text() {
    // PI-02, §8.1.15: an enum with fields is a composite param, shown as its variant and set by leaves like any composite (D13):
    // a text for the whole param is E0802 naming the param and pointing at its leaves.
    let mut session = Typed::session();
    assert!(matches!(Typed::shown(&session, "rating"), piperine_api::TableCell::Composite(_)), "{:?}", Typed::shown(&session, "rating"));
    match session.set("Top.l.rating", HostValue::Text("Resistance".into()), At::Start) {
        Err(Failure::Host { code: "E0802", message }) => assert!(message.contains("Top.l.rating") && message.contains("leaves"), "{message}"),
        other => panic!("E0802, found {other:?}"),
    }
}

#[test]
fn a_param_flag_is_read_by_the_params_type_before_the_run() {
    // PI-01 AC 4, PI-02 AC 4, PI-03 AC 4, D24: a `--param` is read by the type of its param whatever it looks like: a number for an
    // integer param is an integer literal of the type and range (a point, an exponent, a negative for an unsigned or a value past the
    // range is `E0802`), a unit enum takes a variant name only (a number is `E0802`), and a value of `T` for an `Option<T>` is `Some`.
    for (entry, text) in [("Top.l.n", "6.5"), ("Top.l.n", "1e1"), ("Top.l.n", "-1"), ("Top.l.n", "256"), ("Top.l.md", "1"), ("Top.l.md", "Medium")] {
        match Typed::session_with(&[(entry, text)]) {
            Err(Failure::Host { code: "E0802", message }) => assert!(message.contains(entry) && message.contains(text), "{entry}={text}: {message}"),
            Err(other) => panic!("{entry}={text}: E0802, found {other}"),
            Ok(_) => panic!("{entry}={text}: accepted"),
        }
    }
    let session = Typed::session_with(&[("Top.l.n", "0x6"), ("Top.l.md", "Slow"), ("Top.l.rs", "10")]).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::shown(&session, "n"), piperine_api::TableCell::Integer(6));
    assert_eq!(Typed::shown(&session, "md"), piperine_api::TableCell::Text("Slow".into()));
    assert_eq!(Typed::literal(Typed::shown(&session, "rs")), "Some(10)", "a number for an `Option<f64>` param is `Some` of it");
}

#[test]
fn an_integer_above_2_pow_53_is_set_exactly() {
    // PI-01 AC 4, D24: a literal of a `u64` is the value: 2^53 + 1 is not rounded to 2^53, and the highest `u64` is accepted.
    for (text, wanted) in [("9007199254740993", 9_007_199_254_740_993_i128), ("18446744073709551615", i128::from(u64::MAX))] {
        let session = Typed::session_with(&[("Top.l.big", text)]).unwrap_or_else(|f| panic!("{text}: {f}"));
        assert_eq!(Typed::shown(&session, "big"), piperine_api::TableCell::Integer(wanted), "{text}");
    }
    // the description of the design (`Session::describe`, built nothing) shows the same exact value
    let (_dir, file) = LoneSource::lone(TYPED_PARAMS);
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { params: vec![("Top.l.big".to_string(), HostValue::Text("9007199254740993".to_string()))], ..SessionOpening::flags("op", Some("Top")) };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let (_, metadata) = Session::describe(&project, &spec, &|| Ok(SessionOpening::shared())).unwrap_or_else(|f| panic!("{f}"));
    let shown = metadata.params.into_iter().find(|p| p.path == "Top.l.big").expect("the param").value;
    assert_eq!(shown, piperine_api::TableCell::Integer(9_007_199_254_740_993));
}

/// A design whose branches are selected by structural params: a switch that forces its node to 0.25 V unless it is `Open`, and a
/// source that forces its node to its value when it has one; both nodes hang on a 1 V supply behind 1 kOhm.
const STRUCTURAL: &str = "#[derive(Repr, PartialEq)]\nenum Mode { Short, Open }\n\
    module Supply(o: Electrical) { signal s: Electrical; let v1 = Level(s); let r1 = Resistor(s, o) { r: 1k }; }\n\
    module Level(p: Electrical) { volts: f64 = 1.0; }\nanalog for Level { v(p, gnd) +> volts; }\n\
    module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\n\
    module Sw(a: Electrical) { md: Mode = Mode::Short; }\nanalog for Sw { match md { Mode::Short => { v(a, gnd) +> 0.25; } Mode::Open => {} } }\n\
    module Ow(c: Electrical) { vs: Option<f64>; }\nanalog for Ow { match vs { Some(x) => { v(c, gnd) +> x; } None => {} } }\n\
    module SwTop() { signal a: Electrical; let sup = Supply(a); let m = Sw(a); }\n\
    module OwTop() { signal c: Electrical; let sup = Supply(c); let o = Ow(c); }\n\
    module SwWrap(a: Electrical) { md: Mode = Mode::Short; let s = Sw { md: md }(a); }\n\
    module SwWrapTop() { signal a: Electrical; let sup = Supply(a); let w = SwWrap(a); }\n";

/// The runs of `STRUCTURAL` with `--param` texts for structural params.
struct Structural;

impl Structural {
    /// The voltage of `node` at the operating point of `top` with the `--param` texts `texts`; the failure when it does not open.
    fn volts(top: &str, node: &str, texts: &[(&str, &str)]) -> Result<f64, Failure> {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let settings = CompileCache::shared().settings();
        let params = texts.iter().map(|(entry, text)| (entry.to_string(), HostValue::Text(text.to_string()))).collect();
        let overrides = RequestOverrides { params, print: vec![node.to_string()], ..SessionOpening::flags("op", Some(top)) };
        let mut session = SessionOpening::open(STRUCTURAL, &overrides, &settings)?;
        let table = session.run(&mut Ignore)?;
        match &table.rows[0][1] {
            piperine_api::TableCell::Real(value) => Ok(*value),
            other => panic!("a real, found {other:?}"),
        }
    }
}

/// A design whose structure a leaf of a composite param selects: 1 V, 1 S to `b`, and from `b` to ground one conductance `2 * p.0` for each
/// of `p.1` and 1 S for each of `n[1]`: `b` rests at `1 / (1 + 2 * p.0 * p.1 + n[1])`.
/// `Own` has an `analog` block too, so its params have pins: `c` rests at `1 / (1 + p.0 + p.1)`.
struct StructuralLeaves;

impl StructuralLeaves {
    const SOURCE: &'static str = "module Source(a: Electrical) { dc: f64 = 1.0; }\nanalog for Source { v(a, gnd) +> dc; }\n\
        module Conductance(a: Electrical, b: Electrical) { g: f64 = 1.0; }\nanalog for Conductance { i(a, b) +> v(a, b) * g; }\n\
        module Mid(a: Electrical, b: Electrical) {\n    p: (f64, i8) = (1.0, 1);\n    n: [i8; 2] = [5, 0];\n    g: f64 = 2.0 * p.0;\n    \
        for k in 0..(p.1 as usize) { let branch = Conductance(a, b) { g: g }; }\n    for k in 0..(n[1] as usize) { let more = Conductance(a, b); }\n}\n\
        module Own(a: Electrical, b: Electrical) { p: (f64, i8) = (1.0, 1); for k in 0..(p.1 as usize) { let branch = Conductance(a, b); } }\n\
        analog for Own { i(a, b) +> v(a, b) * p.0; }\n\
        module Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    signal c: Electrical;\n    let source = Source(a);\n    \
        let series = Conductance(a, b);\n    let m = Mid(b, gnd);\n    let other = Conductance(a, c);\n    let own = Own(c, gnd);\n}\n";

    /// The session of the operating point, `b` and `c` printed, with the `--param` numbers `numbers` and texts `texts`.
    fn open(numbers: &[(&str, f64)], texts: &[(&str, &str)]) -> Result<Session, Failure> {
        let numbers = numbers.iter().map(|(entry, value)| (entry.to_string(), HostValue::Real(*value)));
        let params = numbers.chain(texts.iter().map(|(entry, text)| (entry.to_string(), HostValue::Text(text.to_string())))).collect();
        let overrides = RequestOverrides { params, print: vec!["b".to_string(), "c".to_string()], ..SessionOpening::flags("op", Some("Top")) };
        SessionOpening::open(StructuralLeaves::SOURCE, &overrides, &CompileCache::shared().settings())
    }

    /// The voltages of `b` and `c` with those params.
    fn volts(numbers: &[(&str, f64)], texts: &[(&str, &str)]) -> Result<[f64; 2], Failure> {
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut session = StructuralLeaves::open(numbers, texts)?;
        let table = session.run(&mut Ignore)?;
        Ok([0, 1].map(|row| match &table.rows[row][1] {
            TableCell::Real(value) => *value,
            other => panic!("a real, found {other:?}"),
        }))
    }
}

#[test]
fn a_leaf_of_a_structural_param_selects_the_structure() {
    // §23.1 rules 2 and 3: a `--param` of one leaf of a param that selects the structure reaches elaboration as the whole param does,
    // and what reads the other leaf, the default of `g`, follows it
    let near = |wanted: [f64; 2], got: Result<[f64; 2], Failure>| {
        let got = got.unwrap_or_else(|f| panic!("{f}"));
        assert!(wanted.iter().zip(got).all(|(wanted, got)| (got - wanted).abs() < 1e-9), "wanted {wanted:?}, got {got:?}");
    };
    let written = 1.0 / 3.0;
    near([written, written], StructuralLeaves::volts(&[], &[]));
    near([1.0 / 7.0, written], StructuralLeaves::volts(&[("Top.m.p.1", 3.0)], &[]));
    near([1.0 / 7.0, written], StructuralLeaves::volts(&[], &[("Top.m.p.1", "3")]));
    near([1.0 / 9.0, written], StructuralLeaves::volts(&[("Top.m.p.0", 4.0)], &[]));
    near([1.0 / 25.0, written], StructuralLeaves::volts(&[("Top.m.p.0", 4.0)], &[("Top.m.p.1", "3")]));
    near([1.0 / 5.0, written], StructuralLeaves::volts(&[("Top.m.n[1]", 2.0)], &[]));
    // three branches of 1 S and the 1 S of the `analog` block below 1 S: 0.2 V, and the other leaf alone, 3 S and 1 S: 0.2 V
    near([written, 0.2], StructuralLeaves::volts(&[("Top.own.p.1", 3.0)], &[]));
    near([written, 0.2], StructuralLeaves::volts(&[], &[("Top.own.p.0", "3")]));
}

#[test]
fn a_leaf_of_a_structural_param_is_refused_by_name() {
    // Part VIII §23.1: no leaf of that name is `E0801`, a value the leaf does not hold is `E0802`, and a `set` once the session is open is
    // `E0803`, as of the whole param (rule 7)
    for (entry, text, code) in [("Top.m.p.2", "1", "E0801"), ("Top.m.p.1", "1.5", "E0802")] {
        match StructuralLeaves::volts(&[], &[(entry, text)]) {
            Err(Failure::Diagnostics { found, .. }) => assert!(found.iter().any(|d| d.diagnostic.code == code && d.diagnostic.message.contains(entry)), "{entry}={text}: {found:?}"),
            other => panic!("{entry}={text}: {code}, found {other:?}"),
        }
    }
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut session = StructuralLeaves::open(&[], &[]).unwrap_or_else(|f| panic!("{f}"));
    match session.set("Top.m.p.1", HostValue::Real(2.0), At::Start) {
        Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("`Top.m.p` is a structural param") || message.contains("Top.m.p.1"), "{message}"),
        other => panic!("E0803, found {other:?}"),
    }
}

#[test]
fn a_structural_params_text_selects_its_variant() {
    // PI-02 AC 3, PI-03 AC 2 and AC 4, D24: the text of a `--param` of a structural param reaches elaboration as that value, read by the
    // param's type: the variant `Open` of an enum, `Some(0.5)`, a plain `0.5` (`Some` of it) and `None` of an `Option<f64>`.
    let near = |wanted: f64, got: f64| assert!((got - wanted).abs() < 1e-9, "wanted {wanted}, got {got}");
    near(0.25, Structural::volts("SwTop", "a", &[]).unwrap_or_else(|f| panic!("{f}")));
    near(1.0, Structural::volts("SwTop", "a", &[("m.md", "Open")]).unwrap_or_else(|f| panic!("{f}")));
    near(0.25, Structural::volts("SwTop", "a", &[("m.md", "Short")]).unwrap_or_else(|f| panic!("{f}")));
    near(1.0, Structural::volts("OwTop", "c", &[]).unwrap_or_else(|f| panic!("{f}")));
    near(0.5, Structural::volts("OwTop", "c", &[("o.vs", "Some(0.5)")]).unwrap_or_else(|f| panic!("{f}")));
    near(0.5, Structural::volts("OwTop", "c", &[("o.vs", "0.5")]).unwrap_or_else(|f| panic!("{f}")));
    near(1.0, Structural::volts("OwTop", "c", &[("o.vs", "None")]).unwrap_or_else(|f| panic!("{f}")));
}

#[test]
fn a_structural_params_bad_text_is_e0802() {
    // D24: a text that is no value of the structural param's type is `E0802` at elaboration, never ignored: a variant the enum lacks, a
    // number for an enum, text for an `Option<f64>`.
    for (entry, text) in [("m.md", "Medium"), ("m.md", "1"), ("o.vs", "lots")] {
        let top = if entry.starts_with("m.") { "SwTop" } else { "OwTop" };
        match Structural::volts(top, "a", &[(entry, text)]) {
            Err(Failure::Diagnostics { found, .. }) => assert!(found.iter().any(|d| d.diagnostic.code == "E0802" && d.diagnostic.message.contains(text)), "{entry}={text}: {found:?}"),
            other => panic!("{entry}={text}: E0802 at elaboration, found {other:?}"),
        }
    }
}

#[test]
fn a_leaf_text_is_read_by_the_leafs_type() {
    // composite-values D13 with D24: a leaf of a composite param takes the literal syntax of its type: a `bool` leaf `true` or `false`
    // (`1` is E0802), an integer leaf an integer literal (`0x3`), a real leaf a number.
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let source = "struct Cfg { en: bool, n: u8, g: f64 }\nmodule Top() { cfg: Cfg = Cfg { en: false, n: 1, g: 1.0 }; signal a: Electrical; }\nanalog for Top { v(a, gnd) +> 0.0; }\n";
    let settings = CompileCache::shared().settings();
    let with = |entry: &str, text: &str| {
        let overrides = RequestOverrides { params: vec![(entry.to_string(), HostValue::Text(text.to_string()))], ..SessionOpening::flags("op", Some("Top")) };
        SessionOpening::open(source, &overrides, &settings)
    };
    with("Top.cfg.en", "true").unwrap_or_else(|f| panic!("{f}"));
    with("Top.cfg.n", "0x3").unwrap_or_else(|f| panic!("{f}"));
    with("Top.cfg.g", "2.5").unwrap_or_else(|f| panic!("{f}"));
    for (entry, text) in [("Top.cfg.en", "1"), ("Top.cfg.n", "1.5"), ("Top.cfg.n", "true"), ("Top.cfg.g", "yes")] {
        assert!(matches!(with(entry, text), Err(Failure::Host { code: "E0802", .. })), "{entry}={text}");
    }
}

/// Params passed through a wrapper's placement (`{ n: n }`): a design whose inner module reads an integer, an enum with no derive and an
/// `Option`, and whose wrapper hands its own params down.
const WRAPPED: &str = "enum Mode { Fast, Slow }\n\
    module Vsource(p: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, gnd) +> dc; }\n\
    module Inner(p: Electrical) { n: u8 = 1; md: Mode = Mode::Fast; rs: Option<f64>; big: u64 = 0; md2: Mode = Mode::Fast; rs2: Option<f64>; md3: Mode = Mode::Fast; rs3: Option<f64>; rs4: Option<f64>; r: f64 = 0.0; }\n\
    analog for Inner { i(p, gnd) +> (n as f64) * v(p) / 1k + match md { Mode::Fast => 1.0, Mode::Slow => 3.0 } * v(p) / 1k + v(p) / rs.unwrap_or(1k) + (if big > 9007199254740992 { 1.0 } else { 0.0 }) * v(p) / 1k + match md2 { Mode::Fast => 0.0, Mode::Slow => 1.0 } * v(p) / 1k; }\n\
    module Wrap(p: Electrical) { n: u8 = 4; md: Mode = Mode::Fast; rs: Option<f64>; big: u64 = 0; slow: bool = false; rt: f64 = 3000.0; k: u8 = 0; a: f64 = 1.0; b: f64 = 2.0; \
      let i = Inner { rs3: rt * 2.0, rs4: a + b, r: match md { Mode::Fast => 1000.0, Mode::Slow => 3000.0 }, rs2: rt, md3: match k { 0 => Mode::Fast, _ => Mode::Slow }, n: n, md: md, rs: rs, big: big, md2: if slow { Mode::Slow } else { Mode::Fast } }(p); }\n\
    module Top() { signal a: Electrical; let v1 = Vsource(a); let w = Wrap { rs: 2k }(a); }\n";

const PASSED: &str = "enum Mode { Fast, Slow }\n#[derive(Repr, PartialEq)]\nstruct Cfg { g: f64, n: u8 }\n\
    module Inner(p: Electrical) { n: u8 = 1; md: Mode = Mode::Fast; rs: Option<f64>; cfg: Cfg = Cfg { g: 1.0, n: 1 }; r: f64 = 1.0; big: u64 = 0; }\n\
    analog for Inner { i(p, gnd) +> (n as f64) * v(p) / 1k + match md { Mode::Fast => 1.0, Mode::Slow => 3.0 } * v(p) / rs.unwrap_or(1k) + cfg.g * v(p) / 1k + r * v(p) / 1k; }\n\
    module Wrap(p: Electrical) { n: u8 = 4; md: Mode = Mode::Fast; rs: Option<f64>; cfg: Cfg = Cfg { g: 1.0, n: 1 }; rt: f64 = 3000.0; big: u64 = 0; \
      let i = Inner { n: n, md: md, rs: rs, cfg: cfg, r: rt * 2.0, big: big }(p); }\n\
    module Top() { signal a: Electrical; let w = Wrap(a); }\n";

#[test]
fn a_description_shows_the_values_a_run_reads_for_every_param_kind() {
    // F38, HII-10: `Session::describe` and `Session::open` apply a host value through the one write path (`PinPins`), so the child of every
    // param a placement passes down reads the same in the description as in the run: an integer, an enum, an `Option`, a leaf of a
    // composite, a scalar a placement scales, and an integer above 2^53
    let (_dir, file) = LoneSource::lone(PASSED);
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let settings = || CompileCache::shared().settings();
    let texts = [("Top.w.n", "6"), ("Top.w.md", "Slow"), ("Top.w.rs", "3000"), ("Top.w.cfg.g", "2.5"), ("Top.w.rt", "2500"), ("Top.w.big", "9007199254740993")];
    let overrides = RequestOverrides { params: texts.iter().map(|(entry, text)| (entry.to_string(), HostValue::Text(text.to_string()))).collect(), ..SessionOpening::flags("op", Some("Top")) };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let (_, described) = Session::describe(&project, &spec, &|| Ok(settings())).unwrap_or_else(|f| panic!("{f}"));
    let session = Session::open(&project, &spec, &settings()).unwrap_or_else(|f| panic!("{f}"));
    let run = session.metadata();
    let value = |metadata: &piperine_api::Metadata, path: &str| metadata.params.iter().find(|p| p.path == path).map(|p| p.value.clone()).unwrap_or_else(|| panic!("no `{path}`"));
    for param in ["n", "md", "rs", "cfg", "r", "big"] {
        let path = format!("Top.w.i.{param}");
        assert_eq!(value(&described, &path), value(&run, &path), "{path}: the description is what the run reads");
    }
    // and they are the values written, not the defaults
    assert_eq!(value(&described, "Top.w.i.n"), piperine_api::TableCell::Integer(6));
    assert_eq!(value(&described, "Top.w.i.md"), piperine_api::TableCell::Text("Slow".into()));
    assert_eq!(Typed::literal(value(&described, "Top.w.i.rs")), "Some(3000)");
    assert_eq!(value(&described, "Top.w.i.r"), piperine_api::TableCell::Real(5000.0));
    assert_eq!(value(&described, "Top.w.i.big"), piperine_api::TableCell::Integer(9_007_199_254_740_993));
    let cfg = |metadata: &piperine_api::Metadata| format!("{:?}", value(metadata, "Top.w.i.cfg"));
    assert!(cfg(&described).contains("2.5"), "a leaf of a composite reaches the child: {}", cfg(&described));
}

#[test]
fn a_described_option_and_leaf_reach_the_child() {
    // F38: `Top.w.rs=3000` shows `Some(3000)` in the child, not `None`; `Top.w.cfg.g=2.5` shows 2.5, not 1.0 (numeric `--param` form too)
    let (_dir, file) = LoneSource::lone(PASSED);
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { params: vec![("Top.w.cfg.g".into(), HostValue::Real(2.5)), ("Top.w.rs".to_string(), HostValue::Text("3000".to_string()))], ..SessionOpening::flags("op", Some("Top")) };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let (_, metadata) = Session::describe(&project, &spec, &|| Ok(CompileCache::shared().settings())).unwrap_or_else(|f| panic!("{f}"));
    let value = |path: &str| metadata.params.iter().find(|p| p.path == path).map(|p| p.value.clone()).unwrap_or_else(|| panic!("no `{path}`"));
    assert_eq!(Typed::literal(value("Top.w.i.rs")), "Some(3000)");
    assert!(format!("{:?}", value("Top.w.i.cfg")).contains("2.5"), "{:?}", value("Top.w.i.cfg"));
}

#[test]
fn describing_a_request_shows_the_values_a_run_derives_of_every_param_type() {
    // F36, HII-10, IR-P3 AC 1: `describe` of a request with `Top.w.n = 6` and `Top.w.md = Slow` evaluates what the placement passes to the child
    // (an integer, an enum) through the compiled derive, so it shows the values a run uses, not a refusal
    let (_dir, file) = LoneSource::lone(WRAPPED);
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let settings = CompileCache::shared().settings();
    let overrides = RequestOverrides { params: vec![("Top.w.n".to_string(), HostValue::Text("6".to_string())), ("Top.w.md".to_string(), HostValue::Text("Slow".to_string()))], ..SessionOpening::flags("op", Some("Top")) };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let (_, metadata) = Session::describe(&project, &spec, &|| Ok(Settings::new(settings.rustc.clone(), settings.cache.clone()))).unwrap_or_else(|f| panic!("{f}"));
    let value = |path: &str| metadata.params.iter().find(|p| p.path == path).map(|p| p.value.clone());
    assert_eq!(value("Top.w.i.n"), Some(piperine_api::TableCell::Integer(6)));
    assert_eq!(value("Top.w.i.md"), Some(piperine_api::TableCell::Text("Slow".into())));
}

#[test]
fn describing_a_request_that_sets_no_param_builds_nothing() {
    // IR-P3 AC 2: a request that sets no param, or that sets one on a design where no placement derives a param, is described
    // without the settings: nothing is compiled
    let asked = std::cell::Cell::new(0);
    let settings = || -> Result<Settings, Failure> {
        asked.set(asked.get() + 1);
        Err(Failure::Backend("the settings were asked for".into()))
    };
    let (_dir, file) = LoneSource::lone(WRAPPED);
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let spec = project.request(None, &SessionOpening::flags("op", Some("Top"))).unwrap_or_else(|f| panic!("{f}"));
    let (top, metadata) = Session::describe(&project, &spec, &settings).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(top, "Top");
    let value = |metadata: &piperine_api::Metadata, path: &str| metadata.params.iter().find(|p| p.path == path).map(|p| p.value.clone());
    assert_eq!(value(&metadata, "Top.w.i.n"), Some(piperine_api::TableCell::Integer(4)), "the elaborated value");
    let underived = format!("{DEVICES}\nmodule Top() {{ level: f64 = 1.0; signal a: Electrical; let v1 = Vsource(a, gnd) {{ dc: 2.0 }}; let r1 = Resistor(a, gnd) {{ r: 1k }}; }}\n");
    let (_dir, file) = LoneSource::lone(&underived);
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let overrides = RequestOverrides { params: vec![("Top.level".to_string(), HostValue::Real(3.0))], ..SessionOpening::flags("op", Some("Top")) };
    let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
    let (_, metadata) = Session::describe(&project, &spec, &settings).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(value(&metadata, "Top.level"), Some(piperine_api::TableCell::Real(3.0)), "the set is shown");
    assert_eq!(asked.get(), 0, "the settings are never asked for");
}

#[test]
fn params_passed_through_a_wrappers_placement_run() {
    // §3.2 and §8.4: a placement binds the child's param to the parent's own (`{ n: n }`, `{ md: md }`, `{ rs: rs }`, an `Option` to an
    // `Option`): the child reads the parent's value, and a `set` of the parent's integer or enum reaches the child. The `Option`
    // keeps the value it elaborated to (a composite is not recomputed): setting it is E0802 pointing at the child.
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let settings = CompileCache::shared().settings();
    let mut session = SessionOpening::open(WRAPPED, &SessionOpening::flags("op", Some("Top")), &settings).unwrap_or_else(|f| panic!("{f}"));
    let shown = |session: &Session, param: &str| session.metadata().params.into_iter().find(|p| p.path == format!("Top.w.i.{param}")).unwrap_or_else(|| panic!("no `{param}`")).value;
    assert_eq!(shown(&session, "n"), piperine_api::TableCell::Integer(4));
    assert_eq!(shown(&session, "md"), piperine_api::TableCell::Text("Fast".into()));
    assert!(matches!(shown(&session, "rs"), piperine_api::TableCell::Composite(_)), "the `Option` reached the child: {:?}", shown(&session, "rs"));
    session.set("Top.w.n", HostValue::Text("6".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    session.set("Top.w.md", HostValue::Text("Slow".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(shown(&session, "n"), piperine_api::TableCell::Integer(6), "the child follows the wrapper's integer");
    assert_eq!(shown(&session, "md"), piperine_api::TableCell::Text("Slow".into()), "and its enum");
    // §8.1.23, PI-03 AC 4: a `set` of the wrapper's `Option` recomputes the value bound from it, a wrapper with no pin included
    session.set("Top.w.rs", HostValue::Text("3000".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::literal(shown(&session, "rs")), "Some(3000)", "a plain value is `Some` of it in the child");
    session.set("Top.w.rs", HostValue::Text("None".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::literal(shown(&session, "rs")), "None");
    // a derived enum value (an `if` over a `bool` param) is recomputed as the variant it selects (F29)
    assert_eq!(shown(&session, "md2"), piperine_api::TableCell::Text("Fast".into()));
    session.set("Top.w.slow", HostValue::Text("true".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(shown(&session, "md2"), piperine_api::TableCell::Text("Slow".into()));
    // an `Option` bound to a plain value of the parent's (`{ rs2: rt }`) is `Some` of it, and follows a `set`; a `match` over an integer picks the variant
    assert_eq!(Typed::literal(shown(&session, "rs2")), "Some(3000)");
    session.set("Top.w.rt", HostValue::Text("2500".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::literal(shown(&session, "rs2")), "Some(2500)");
    assert_eq!(shown(&session, "md3"), piperine_api::TableCell::Text("Fast".into()));
    session.set("Top.w.k", HostValue::Text("2".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(shown(&session, "md3"), piperine_api::TableCell::Text("Slow".into()));
    // an integer above 2^53 crosses a derive function exactly (PI-01 AC 4): the child holds the wrapper's value, and the param a placement
    // gives takes no write of its own
    session.set("Top.w.big", HostValue::Text("9007199254740993".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(shown(&session, "big"), piperine_api::TableCell::Integer(9_007_199_254_740_993), "the child reads the exact integer");
    for entry in ["Top.w.i.big"] {
        match session.set(entry, HostValue::Text("5".into()), At::Start) {
            Err(Failure::Host { code: "E0802", .. }) => {}
            other => panic!("{entry}: E0802, found {other:?}"),
        }
        match session.set(entry, HostValue::Text("9007199254740993".into()), At::Start) {
            Err(Failure::Host { code: "E0802", .. }) => {}
            other => panic!("{entry}: E0802, found {other:?}"),
        }
    }
    // an `Option` bound to an expression over params follows them (§8.1.19, §8.1.23): `rt * 2.0` and `a + b`
    assert_eq!(Typed::literal(shown(&session, "rs3")), "Some(5000)");
    assert_eq!(Typed::literal(shown(&session, "rs4")), "Some(3)");
    session.set("Top.w.b", HostValue::Text("5".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(Typed::literal(shown(&session, "rs4")), "Some(6)", "`a + b` over two params");
    // a value computed by `match` over an enum param, before and after a set
    assert_eq!(shown(&session, "r"), piperine_api::TableCell::Real(3000.0), "`md` was set to Slow above");
    session.set("Top.w.md", HostValue::Text("Fast".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    assert_eq!(shown(&session, "r"), piperine_api::TableCell::Real(1000.0));
    // a wrapper with no pin: `None` where the child already holds `None` changes nothing and succeeds (F30)
    session.set("Top.w.rs", HostValue::Text("None".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
    session.set("Top.w.rs", HostValue::Text("None".into()), At::Start).unwrap_or_else(|f| panic!("{f}"));
}

#[test]
fn a_structural_enum_passed_through_a_wrapper_selects_the_variant() {
    // a structural param handed down (`{ md: md }`): the wrapper's `--param w.md=Open` reaches the inner `Sw` at elaboration, so its
    // node is the supply's 1 V; the default `Short` forces 0.25 V.
    let near = |wanted: f64, got: f64| assert!((got - wanted).abs() < 1e-9, "wanted {wanted}, got {got}");
    near(0.25, Structural::volts("SwWrapTop", "a", &[]).unwrap_or_else(|f| panic!("{f}")));
    near(1.0, Structural::volts("SwWrapTop", "a", &[("w.md", "Open")]).unwrap_or_else(|f| panic!("{f}")));
}

#[test]
fn a_refused_text_is_named_as_the_user_wrote_it() {
    // CORE-03 AC 2: the instance runs nothing, so no pin holds the param and nothing derives from it; the `set` is the
    // host's table's alone and is accepted, an enum's variant and an `Option` alike.
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let settings = CompileCache::shared().settings();
    let source = "enum Mode { Short, Open }\nmodule Top() { md: Mode = Mode::Short; vs: Option<f64>; signal a: Electrical; }\n";
    for (entry, text) in [("Top.md", "Open"), ("Top.vs", "Some(0.5)")] {
        let overrides = RequestOverrides { params: vec![(entry.to_string(), HostValue::Text(text.to_string()))], ..SessionOpening::flags("op", Some("Top")) };
        if let Err(refused) = SessionOpening::open(source, &overrides, &settings) {
            panic!("{entry}={text}: accepted, found {refused}");
        }
    }
}

/// A top whose param `count` is the const generic argument of a placement: the param fixes structure.
const GENERIC_ARGUMENT: &str = "module Taps<const N: usize>(a: Electrical) { signal rails: [Electrical; N]; }\n\
    module Top() { count: usize = 2; signal x: Electrical; let t = Taps::<{ count }>(x); }\nanalog for Top { v(x, gnd) +> 1.0; }\n";

#[test]
fn a_structural_param_overrides_before_the_run_and_is_refused_during_it() {
    // GN-20 AC 2 and 3 (§8.1.2, MD-71 item 3): `count` is read by a const generic argument, so a `--param` of it elaborates
    // with its value (`Taps::<3>`, not `Taps::<2>`), and a host `set` of it once the session is open is `E0803` naming it
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let settings = CompileCache::shared().settings();
    let overrides = RequestOverrides { params: vec![("Top.count".to_string(), HostValue::Text("3".to_string()))], stop: Some(1e-6), ..SessionOpening::flags("transient", Some("Top")) };
    let mut session = SessionOpening::open(GENERIC_ARGUMENT, &overrides, &settings).unwrap_or_else(|failure| panic!("{failure}"));
    let bodies: Vec<String> = Advanced::ir(&session).bodies().map(|body| body.name().to_string()).collect();
    assert!(bodies.iter().any(|name| name == "Taps::<3>") && !bodies.iter().any(|name| name == "Taps::<2>"), "the instance takes the overridden value: {bodies:?}");
    match session.set("Top.count", HostValue::Real(4.0), At::Time(5e-7)) {
        Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("`Top.count` is a structural param"), "{message}"),
        other => panic!("E0803, found {other:?}"),
    }
    // a sweep of it is refused before anything compiles, naming it as structural
    let sweep = RequestOverrides { sweep: Some("Top.count".to_string()), from: Some(1.0), to: Some(3.0), step: Some(1.0), ..SessionOpening::flags("dc", Some("Top")) };
    match SessionOpening::open(GENERIC_ARGUMENT, &sweep, &settings) {
        Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("`Top.count` is a structural param"), "{message}"),
        Err(other) => panic!("E0803, found {other:?}"),
        Ok(_) => panic!("E0803, the sweep of a structural param opened"),
    }
}

/// Digital carriers whose value is a struct with an `f32` field, written at the first rising edge of a clock.
const F32_CARRIERS: &str = "#[derive(Repr, PartialEq)]\nstruct K { v: f32 }\n#[derive(Repr, PartialEq)]\nstruct G<T> { v: T }\n\
module Osc(out clk: Bit = false) { f: f64 = 500M where f > 0.0; }\ndigital for Osc { on clk.changed() { clk <- !clk after 0.5 / f; } }\n\
module Drive(in clk: Bit, out k: Bit<K> = K { v: 0.0 }, out g: Bit<G<f32>> = G { v: 0.0 }) {}\n\
digital for Drive { on clk.rise() { k <- K { v: 2.5 }; g <- G { v: 1.5 }; } }\n\
module Top() { signal clk: Bit; signal k: Bit<K>; signal g: Bit<G<f32>>; let o = Osc(clk); let d = Drive(clk, k, g); }\n";

#[test]
fn a_carrier_of_a_struct_with_an_f32_field_prints() {
    // NAME-07 (merge point 4g round 3): the table of a `Bit<K>` with `struct K { v: f32 }` and of a `Bit<G<f32>>` prints the values the
    // reaction committed, 2.5 and 1.5 (both exact in `f32`), where it failed with "cannot decode a value of type t0: no carrier holds it"
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let overrides = RequestOverrides { analysis: Some("transient".into()), top: Some("Top".into()), stop: Some(5e-9), max_step: Some(1e-9), print: vec!["k".into(), "g".into()], ..RequestOverrides::default() };
    let mut session = SessionOpening::open(F32_CARRIERS, &overrides, &SessionOpening::shared()).unwrap_or_else(|f| panic!("{f}"));
    let table = session.run(&mut Ignore).unwrap_or_else(|f| panic!("the table prints: {f}"));
    assert_eq!(table.columns, ["time", "Top.k", "Top.g"]);
    let last = table.rows.last().expect("a row");
    let leaf = |cell: &TableCell| match cell {
        TableCell::Composite(value) => value.literal(&|leaf| match leaf {
            TableCell::Float(float) => format!("{:?}", float.nearest_f64()),
            other => format!("{other:?}"),
        }),
        other => panic!("a composite, found {other:?}"),
    };
    assert_eq!(leaf(&last[1]), "K { v: 2.5 }");
    assert_eq!(leaf(&last[2]), "G<f32> { v: 1.5 }");
}

/// The designs a transient stop is tried on: analog alone, mixed, and digital alone.
struct StopDesigns;

impl StopDesigns {
    /// An RC of 1 us on a source: `Top.b` is printed.
    fn analog() -> String {
        format!("{DEVICES}pub module Capacitor(p: Electrical, n: Electrical) {{ signal q: Charge; c: f64 = 1.0; }}\nanalog for Capacitor {{ charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }}\nmodule Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Vsource(a, gnd) {{ dc: 1.0 }};\n    let r1 = Resistor(a, b) {{ r: 1k }};\n    let c1 = Capacitor(b, gnd) {{ c: 1.0e-9 }};\n}}\n")
    }

    /// The RC beside a digital module that raises `Top.q` at 20 fs.
    fn mixed() -> String {
        let analog = Self::analog().replace("    let v1", "    signal q: Bit;\n    let m = Late(q);\n    let v1");
        format!("module Late(out q: Bit = false) {{}}\ndigital for Late {{ on at(2e-14) {{ q <- true; }} }}\n{analog}")
    }

    /// The digital module alone.
    fn digital() -> String {
        "module Late(out q: Bit = false) {}\ndigital for Late { on at(2e-14) { q <- true; } }\nmodule Top() {\n    signal q: Bit;\n    let m = Late(q);\n}\n".to_string()
    }

    /// Each design with the signal it prints.
    fn all() -> [(&'static str, String, &'static str); 3] {
        [("analog", Self::analog(), "Top.b"), ("mixed", Self::mixed(), "Top.b"), ("digital", Self::digital(), "Top.q")]
    }

    /// The times of the rows of a transient of `source` to `stop`, on the grid `print_step` when given.
    fn times(source: &str, signal: &str, stop: f64, print_step: Option<f64>, settings: &Settings) -> Result<Vec<f64>, Failure> {
        let overrides = RequestOverrides { stop: Some(stop), print_step, print: vec![signal.to_string()], ..SessionOpening::flags("transient", Some("Top")) };
        let table = SessionOpening::open(source, &overrides, settings)?.run(&mut Ignore)?;
        Ok(table.rows.iter().map(|row| match row[0] {
            TableCell::Real(time) => time,
            ref other => panic!("a time, found {other:?}"),
        }).collect())
    }
}

/// Half the default tick of 1 fs: what a time may lie from the instant the host asked for (§15 T2).
const HALF_TICK: f64 = 0.5e-15;

#[test]
fn a_transient_ends_at_the_tick_of_a_stop_off_the_grid() {
    // §15 T2: the stop is scheduled at the tick nearest the time the host gave, and a run that reaches that tick is
    // complete, whether the tick lies below the stop or above it; on a print grid the last row is at the stop
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let settings = CompileCache::shared().settings();
    for (name, source, signal) in StopDesigns::all() {
        for stop in [3.3333333333e-8, 3.3333333333e-9, 3.3333333333e-10, 1.0000004e-9, 1.0005e-13, 6.6666666667e-10] {
            let times = StopDesigns::times(&source, signal, stop, None, &settings).unwrap_or_else(|failure| panic!("{name} to {stop:e}: {failure}"));
            let last = *times.last().expect("rows");
            assert!((last - stop).abs() <= HALF_TICK, "{name} to {stop:e}: the last row is at {last:e}");
            let grid = StopDesigns::times(&source, signal, stop, Some(stop / 10.0), &settings).unwrap_or_else(|failure| panic!("{name} to {stop:e} on a grid: {failure}"));
            assert_eq!(grid.len(), 11, "{name} to {stop:e}: {grid:?}");
            assert!((grid[10] - stop).abs() <= HALF_TICK, "{name} to {stop:e}: {grid:?}");
        }
    }
}

#[test]
fn a_stop_or_a_max_step_of_zero_ticks_is_refused_and_one_that_rounds_to_a_tick_runs() {
    // §15 T2: the stop and `max_step` are each the tick nearest the time given. 0.4 fs is zero ticks, so no step
    // reaches it; 0.6 fs is one tick
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let settings = CompileCache::shared().settings();
    for (name, source, signal) in StopDesigns::all() {
        let refused = StopDesigns::times(&source, signal, 4e-16, None, &settings).expect_err("no step fits in zero ticks").to_string();
        assert!(refused.contains("4e-16") && refused.contains("no step reaches it"), "{name}: {refused}");
        for stop in [6e-16, 1e-15, 2e-15, 3e-15] {
            let times = StopDesigns::times(&source, signal, stop, None, &settings).unwrap_or_else(|failure| panic!("{name} to {stop:e}: {failure}"));
            assert!((times.last().expect("rows") - stop).abs() <= HALF_TICK, "{name} to {stop:e}: {times:?}");
        }
    }
    let largest = |max_step: f64| RequestOverrides { stop: Some(2e-14), max_step: Some(max_step), print: vec!["Top.b".into()], ..SessionOpening::flags("transient", Some("Top")) };
    match SessionOpening::open(&StopDesigns::analog(), &largest(4e-16), &settings) {
        Err(Failure::Host { code: "P0010", message }) => assert!(message.contains("`max_step`") && message.contains("zero ticks"), "{message}"),
        Err(other) => panic!("P0010 naming max_step, found {other}"),
        Ok(_) => panic!("a max_step of zero ticks is accepted"),
    }
    // the longest step of the run is `max_step` on the grid: 0.6 fs is 1 tick and 1.6 fs is 2
    for (max_step, ticks) in [(6e-16, 1.0), (1.4e-15, 1.0), (1.6e-15, 2.0)] {
        let mut session = SessionOpening::open(&StopDesigns::analog(), &largest(max_step), &settings).unwrap_or_else(|failure| panic!("{failure}"));
        let table = session.run(&mut Ignore).unwrap_or_else(|failure| panic!("max_step {max_step:e}: {failure}"));
        let times: Vec<f64> = table.rows.iter().map(|row| match row[0] { TableCell::Real(time) => time, ref other => panic!("a time, found {other:?}") }).collect();
        // the last step is left out: it ends at the stop when its end lies within two ticks of it (C.2.1)
        // the first step too is on the grid
        assert!(times.iter().all(|time| (time / 1e-15 - (time / 1e-15).round()).abs() < 1e-6), "max_step {max_step:e}: {times:?}");
        let longest = times[..times.len() - 1].windows(2).map(|pair| pair[1] - pair[0]).fold(0.0, f64::max);
        assert!((longest - ticks * 1e-15).abs() <= HALF_TICK, "max_step {max_step:e}: the longest step is {longest:e} in {times:?}");
    }
}

#[test]
fn a_finish_on_the_tick_of_the_stop_keeps_the_last_print_row() {
    // §15 T2: 3.3333333333 ns and 3.33333333333 ns are the same tick, so the last multiple of the print step, which
    // lies a third of a tick past it, is the finishing point
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let settings = CompileCache::shared().settings();
    let source = format!("module Ends() {{}}\ndigital for Ends {{ on at(3.33333333333e-9) {{ finish(); }} }}\n{}", StopDesigns::analog().replace("    let v1", "    let e = Ends();\n    let v1"));
    let times = StopDesigns::times(&source, "Top.b", 3.3333333333e-9, Some(1.1111111111e-9), &settings).unwrap_or_else(|failure| panic!("{failure}"));
    assert_eq!(times.len(), 4, "{times:?}");
}

#[test]
fn e0502_says_whether_an_at_or_a_commit_scheduled_the_time() {
    // §15 T2: the report names the statement that scheduled the time, the `at` or the commit
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let settings = CompileCache::shared().settings();
    let top = "module Top() {\n    signal q: Bit;\n    let m = Far(q);\n}\n";
    for (statement, what) in [("on at(1e30) { q <- true; }", "`at`"), ("on init() { q <- true after 1e30; }", "commit")] {
        let source = format!("module Far(out q: Bit = false) {{}}\ndigital for Far {{ {statement} }}\n{top}");
        let failure = StopDesigns::times(&source, "Top.q", 1e-9, None, &settings).expect_err("1e30 s is no tick").to_string();
        for part in ["E0502", what, "`Top.m`"] {
            assert!(failure.contains(part), "{statement}: `{failure}` does not name {part}");
        }
    }
}

/// An RC of 1 us that a step charges, watched for the crossing of 0.321 V.
struct CrossingRc;

impl CrossingRc {
    /// The time of the one crossing a transient of 1 us locates with the session's `ttol`.
    fn found_at(ttol: Option<f64>, settings: &Settings) -> f64 {
        let source = format!("{DEVICES}pub module Capacitor(p: Electrical, n: Electrical) {{ signal q: Charge; c: f64 = 1.0; }}\nanalog for Capacitor {{ charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }}\nmodule Step(p: Electrical, n: Electrical, in go: Bit) {{}}\nanalog for Step {{ v(p, n) +> if go {{ 1.0 }} else {{ 0.0 }}; }}\nmodule Raise(out q: Bit = false) {{}}\ndigital for Raise {{ on at(1e-15) {{ q <- true; }} }}\nmodule Watch(a: Electrical) {{ signal over: Tracked; }}\nanalog for Watch {{ potential(over) +> v(a) - 0.321; }}\ndigital for Watch {{ on cross(over) {{ emit(\"hit\", k: 1); }} }}\nmodule Top() {{\n    signal a: Electrical;\n    signal b: Electrical;\n    signal go: Bit;\n    let k = Raise(go);\n    let v1 = Step(a, gnd, go);\n    let r1 = Resistor(a, b) {{ r: 1k }};\n    let c1 = Capacitor(b, gnd) {{ c: 1.0e-9 }};\n    let w = Watch(b);\n}}\n");
        let overrides = RequestOverrides { stop: Some(1e-6), ttol, ..SessionOpening::flags("transient", Some("Top")) };
        let mut session = SessionOpening::open(&source, &overrides, settings).unwrap_or_else(|failure| panic!("{failure}"));
        let mut records = Kept::default();
        session.run(&mut records).unwrap_or_else(|failure| panic!("{failure}"));
        assert_eq!(records.0.len(), 1, "{:?}", records.0);
        records.0[0].time.expect("a time")
    }
}

#[test]
fn a_looser_ttol_locates_a_crossing_later() {
    // Appendix C.2.1: `ttol` is the session's crossing time tolerance. The source steps to 1 V at the first tick and
    // the RC charges with tau = R C = 1 us, so v(b) = 1 - exp(-t / tau) crosses 0.321 V at
    // t = -tau ln(1 - 0.321) = 1e-6 x 0.387134 = 3.87134e-7 s (the step at 1e-15 s does not show at this scale). By
    // default (1e-12 s) the crossing is located there, within the integration's error; with `ttol` 1e-8 s the search
    // stops once the bracket is under 10 ns, past the crossing by more than 1 ns and by no more than 10 ns
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let settings = CompileCache::shared().settings();
    let found = |ttol: Option<f64>| CrossingRc::found_at(ttol, &settings);
    let analytic = -1e-6 * (1.0_f64 - 0.321).ln();
    let (default, loose) = (found(None), found(Some(1e-8)));
    assert!((default - analytic).abs() < 1e-10, "by default the crossing is at {default:e}, analytically {analytic:e}");
    assert!(loose - analytic > 1e-9 && loose - analytic <= 1e-8, "with ttol 1e-8 it is at {loose:e}, analytically {analytic:e}");
}

#[test]
fn core03_ac3_where_run_key_ttol_dt_min_given() {
    // CORE-03 AC 3, Appendix C.2.1: `dt_min` is the smallest step the transient takes and `ttol` the session's
    // crossing time tolerance: a `ttol` of 10 ns locates a crossing more than 1 ns after the default does.
    // An RC to 1 us with `dt_min = max_step = 0.1 us` takes no step under 0.1 us;
    // a value that is not finite and positive is refused before anything compiles, naming the key
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let settings = CompileCache::shared().settings();
    let source = "pub module Resistor(p: Electrical, n: Electrical) { r: f64 where r > 0.0; }\nanalog for Resistor { i(p, n) +> v(p, n) / r; }\npub module Capacitor(p: Electrical, n: Electrical) { signal q: Charge; c: f64 = 1.0; }\nanalog for Capacitor { charge(q) +> c * v(p, n); i(p, n) +> ddt(q); }\npub module Vsource(p: Electrical, n: Electrical) { dc: f64 = 1.0; }\nanalog for Vsource { v(p, n) +> dc; }\nmodule Top() {\n    signal a: Electrical;\n    signal b: Electrical;\n    let v1 = Vsource(a, gnd) { dc: 1.0 };\n    let r1 = Resistor(a, b) { r: 1k };\n    let c1 = Capacitor(b, gnd) { c: 1.0e-9 };\n}\n";
    let run = |ttol: Option<f64>, dt_min: Option<f64>| {
        let overrides = RequestOverrides { stop: Some(1e-6), max_step: Some(1e-7), ttol, dt_min, ..SessionOpening::flags("transient", Some("Top")) };
        SessionOpening::open(source, &overrides, &settings)
    };
    let mut session = run(Some(1e-9), Some(1e-7)).unwrap_or_else(|failure| panic!("{failure}"));
    session.run(&mut Ignore).unwrap_or_else(|failure| panic!("{failure}"));
    let smallest = session.outcome().statistics.as_ref().expect("a transient ran").analog().min_time_step;
    assert!(smallest >= 1e-7 * (1.0 - 1e-9), "no step is under dt_min: {smallest:e}");
    let (default, loose) = (CrossingRc::found_at(None, &settings), CrossingRc::found_at(Some(1e-8), &settings));
    assert!(loose - default > 1e-9, "the `ttol` given is the one the crossing is located with: {loose:e} against {default:e}");
    for (ttol, dt_min, key) in [(Some(0.0), None, "ttol"), (Some(f64::INFINITY), None, "ttol"), (None, Some(-1e-15), "dt_min"), (None, Some(f64::NAN), "dt_min"), (None, Some(1e-6), "dt_min")] {
        match run(ttol, dt_min) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains(&format!("`{key}`")), "{key}: {message}"),
            Err(other) => panic!("{key}: P0010 naming it, found {other}"),
            Ok(_) => panic!("{key}: accepted"),
        }
    }
}

#[test]
fn a_dc_request_a_host_wrote_is_held_to_the_rules_of_a_project() {
    // the request rules a project file and the flags pass by: a step that is not 0 and points toward `to`
    let (_dir, file) = LoneSource::lone(&format!("{DEVICES}{}", LoneSource::portless("Top")));
    let project = Project::file(&file).unwrap_or_else(|f| panic!("{f}"));
    let swept = |to: f64, step: f64| {
        let mut spec = project.request(None, &SessionOpening::flags("op", Some("Top"))).unwrap_or_else(|f| panic!("{f}"));
        spec.analysis = RequestAnalysis::Dc { sweep: "v1.dc".into(), from: 1.0, to, step };
        Session::open(&project, &spec, &SessionOpening::shared()).and_then(|mut session| session.run(&mut Ignore))
    };
    assert_eq!(swept(3.0, 1.0).unwrap_or_else(|f| panic!("{f}")).rows.len(), 3);
    assert_eq!(swept(-1.0, -1.0).unwrap_or_else(|f| panic!("{f}")).rows.len(), 3);
    for (to, step, text) in [(3.0, -1.0, "`step` -1 points away from `to` (1 to 3)"), (-1.0, 1.0, "`step` 1 points away from `to` (1 to -1)"), (3.0, 0.0, "`step` must not be 0")] {
        match swept(to, step) {
            Err(Failure::Host { code: "P0010", message }) => assert!(message.contains(text), "{message}"),
            other => panic!("P0010 for a step of {step} to {to}, found {other:?}"),
        }
    }
}
