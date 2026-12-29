//! A design with an `extern "cosim"` module through `Session` (Part III §8.5.9 to §8.5.11): its library opens when the
//! session opens, and the design runs a transient; a library that cannot be opened (`E0372`) or does not match the module
//! (`E0373`) fails the open as a coded diagnostic at the extern module's declaration (its `#[link]` first), never as a silent empty body.

use std::path::Path;

use piperine_abi::raw::REVISION_BUILD;
use piperine_api::{CancelToken, Failure, Project, Record, RequestOverrides, RunSink, Session, Advanced, At, HostValue};
use piperine_mcu_fixtures::fixture_libraries::FixtureLibraries;
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_parity::compile_cache::CompileCache;
use piperine_parity::sinks::Ignore;

/// A design whose module `Core` links a library, written to a directory of its own.
struct CosimDesign {
    /// The directory the source is written to, removed when the test ends.
    directory: tempfile::TempDir,
}

impl CosimDesign {
    /// The interface of the fixture device `mcu_io`, as a bundle.
    const MCU_IO: &'static str = "\
struct McuIo {
    out drive: [Bit<u8>; 16] = [2; 16],
    out pull: [Bit<u8>; 16] = [0; 16],
    in level: [Bit<u8>; 16] = [0; 16],
    out adc_request: [Bit<u32>; 4] = [0; 4],
    in adc_reply: [Bit<u32>; 4] = [0; 4],
    in adc_code: [Bit<u32>; 4] = [0; 4],
    out dac_code: [Bit<u32>; 2] = [0; 2],
    in adc_bits: Bit<u8> = 12,
    in dac_bits: Bit<u8> = 8,
}
";

    /// An absolute path no file is at.
    const MISSING: &'static str = "/nonexistent/libnothing.so";

    /// The design whose `Core` links `library` with the model `model`, placed once in `Top`. The module's declaration, its `#[link]` first, starts at line 12.
    fn linked_to(library: &Path, model: &str) -> CosimDesign {
        let source = format!(
            "{}#[link(\"{}\", model = \"{model}\")]\nextern \"cosim\" module Core(io: McuIo) {{ watchdog: f64 = 10.0; }}\nmodule Top() {{ signal io: McuIo; let core = Core(io); }}\n",
            CosimDesign::MCU_IO,
            library.display()
        );
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        CosimDesign { directory }
    }

    /// The design whose `Core` runs the firmware library `library` (its one device type) with the watchdog `watchdog`
    /// seconds, placed once in `Top`.
    fn firmware(library: &str, watchdog: f64) -> CosimDesign {
        let source = format!(
            "{}#[link(\"{}\")]\nextern \"cosim\" module Core(io: McuIo) {{ watchdog: f64 = {watchdog:?}; }}\nmodule Top() {{ signal io: McuIo; let core = Core(io); }}\n",
            CosimDesign::MCU_IO,
            McuFixtureLibrary::path(library).display()
        );
        let directory = tempfile::tempdir().expect("a directory for the design");
        std::fs::write(directory.path().join("top.msl"), source).expect("the design is written");
        CosimDesign { directory }
    }

    /// A transient of the design to 1 µs, opened.
    fn open(&self) -> Result<Session, Failure> {
        self.open_to(1e-6)
    }

    /// A transient of the design to `stop` seconds, opened.
    fn open_to(&self, stop: f64) -> Result<Session, Failure> {
        self.open_with(RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), ..RequestOverrides::default() })
    }

    /// The request `overrides` of the design, its top `Top`, opened.
    fn open_with(&self, overrides: RequestOverrides) -> Result<Session, Failure> {
        self.open_cancelled_by(overrides, None)
    }

    /// [`CosimDesign::open_with`], the run stopped by `cancel` when one is given.
    fn open_cancelled_by(&self, overrides: RequestOverrides, cancel: Option<CancelToken>) -> Result<Session, Failure> {
        let project = Project::file(&self.directory.path().join("top.msl")).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), ..overrides };
        let mut spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        spec.options.cancel = cancel;
        Session::open(&project, &spec, &CompileCache::shared().settings())
    }

    /// The report of the failure the transient to `stop` ends with; a run that succeeds panics.
    fn run_failure(&self, stop: f64) -> String {
        self.run_failure_with(RequestOverrides { analysis: Some("transient".into()), stop: Some(stop), ..RequestOverrides::default() })
    }

    /// The report of the failure the run of the request `overrides` ends with; a run that succeeds panics.
    fn run_failure_with(&self, overrides: RequestOverrides) -> String {
        let mut session = self.open_with(overrides).unwrap_or_else(|f| panic!("{}", f.report()));
        session.run(&mut Ignore).err().expect("the firmware fails the run").report()
    }

    /// The one diagnostic of `failure`, after checking it is the `link` stage's: its code, its message and the source text
    /// its span covers.
    fn diagnostic(failure: &Failure) -> (String, String, String) {
        let Failure::Diagnostics { stage, design, found } = failure else { panic!("a coded diagnostic, not {failure:?}") };
        assert_eq!(*stage, "link", "the stage that opens the libraries");
        assert_eq!(found.len(), 1, "one diagnostic: {failure}");
        let files = design.files();
        let text = files[found[0].file.index()].text();
        let covered = text.get(found[0].diagnostic.span().range()).unwrap_or_default();
        (found[0].diagnostic.code.to_string(), found[0].diagnostic.message.clone(), covered.lines().next().unwrap_or_default().to_string())
    }
}

/// A sink that cancels its token at the first record and counts them.
struct CancelAtFirstRecord {
    /// The token of the run.
    token: CancelToken,
    /// The records so far.
    records: usize,
}

impl RunSink for CancelAtFirstRecord {
    fn record(&mut self, _record: &Record) {
        self.records += 1;
        self.token.cancel();
    }
}

#[test]
fn library_opens_when_the_session_opens() {
    let library = McuFixtureLibrary::path(McuFixtureLibrary::GOOD);
    let design = CosimDesign::linked_to(&library, "mcu_io");
    let mut session = design.open().unwrap_or_else(|f| panic!("{}", f.report()));
    let core = Advanced::ir(&session).bodies().find(|body| body.name() == "Core").expect("the body of `Core`");
    assert_eq!(core.external().map(|external| external.library.as_path()), Some(library.as_path()), "the body links the fixture library");
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
}

#[test]
fn open_failure_is_a_coded_failure_at_the_extern_line() {
    // a library that does not exist: `E0372`, never an empty body that runs
    let design = CosimDesign::linked_to(Path::new(CosimDesign::MISSING), "mcu_io");
    let failure = design.open().err().expect("a missing library fails the open");
    let (code, message, at) = CosimDesign::diagnostic(&failure);
    assert_eq!((code.as_str(), at.as_str()), ("E0372", "#[link(\"/nonexistent/libnothing.so\", model = \"mcu_io\")]"), "at the module, from its `#[link]`: {message}");
    assert!(message.starts_with("the extern module `Core` links /nonexistent/libnothing.so: "), "the module, then the resolved path: {message}");
    let report = failure.report();
    assert!(report.starts_with("E0372") && report.contains("top.msl:12:1"), "rendered as a language diagnostic, at the module: {report}");
    // a device whose ports differ from the module's: `E0373`, at the same line
    let library = McuFixtureLibrary::path(McuFixtureLibrary::DEVICES);
    let design = CosimDesign::linked_to(&library, "port_count_differs");
    let failure = design.open().err().expect("a mismatched device fails the open");
    let (code, message, at) = CosimDesign::diagnostic(&failure);
    assert_eq!((code.as_str(), at.as_str()), ("E0373", format!("#[link(\"{}\", model = \"port_count_differs\")]", library.display()).as_str()), "at the same module: {message}");
    assert!(message.contains("the device type `port_count_differs` "), "the cause names the device type: {message}");
}


#[test]
fn firmware_panic_fails_with_path_time_and_message() {
    // `PanicAtPass` waits 1 ms a pass and panics in its third: the run fails naming the instance, the firmware time and
    // the panic's message, and the transient stops there, not at 3 ms
    let report = CosimDesign::firmware(McuFixtureLibrary::PANIC, 10.0).run_failure(3e-3);
    assert!(report.contains("`Top.core`"), "the instance path: {report}");
    assert!(report.contains("the firmware panicked at t = 2.003e-3 s: the fixture firmware panics in pass 2"), "the firmware time and the message: {report}");
}

#[test]
fn spinning_firmware_trips_the_watchdog() {
    // `Spinner` loops with no HAL call after its setup: a 0.2 s watchdog fails the run naming the instance and the firmware
    // time of its last call, and the run returns (the thread is detached). The watchdog is given three ways, each the
    // value the core is created with: the module's default, a numeric request param and a text one (`--param`); the
    // descriptor marks it STRUCTURAL, and a request value is written before the run all the same
    let source = CosimDesign::firmware(McuFixtureLibrary::SPIN, 0.2);
    let requested = CosimDesign::firmware(McuFixtureLibrary::SPIN, 10.0);
    let transient = || RequestOverrides { analysis: Some("transient".into()), stop: Some(3e-3), ..RequestOverrides::default() };
    let runs = [
        (&source, transient()),
        (&requested, RequestOverrides { params: vec![("core.watchdog".into(), HostValue::Real(0.2))], ..transient() }),
        (&requested, RequestOverrides { params: vec![("core.watchdog".into(), HostValue::Text("0.2".into()))], ..transient() }),
    ];
    for (detached, (design, overrides)) in (1..).zip(runs) {
        let started = std::time::Instant::now();
        let report = design.run_failure_with(overrides);
        assert!(report.contains("`Top.core`"), "the instance path: {report}");
        // the hangs of this process in `mcu_spin`, counted: a thread cannot be stopped, so the fault says it is detached
        let fault = format!("the firmware made no HAL call for 0.2 s of real time after t = 1e-6 s (a loop with no HAL call?); its thread is detached and holds one core until the process exits ({detached} detached in this firmware library)");
        assert!(report.contains(&fault), "the watchdog, the last firmware time and the detached thread: {report}");
        assert!(started.elapsed() < std::time::Duration::from_secs(10), "the run ends at the watchdog, not the default 10 s");
    }
}

#[test]
fn a_cancelled_run_stops_the_firmware_blocked_in_its_call() {
    // `SerialHello` prints at 0 and then once a millisecond; the token is cancelled at the first record, with the firmware
    // thread blocked in a HAL call for its next turn. The run ends before the next steps, and its end unwinds and joins that
    // thread at once: a drop that had to give the thread up would last the whole watchdog
    let token = CancelToken::new();
    let transient = RequestOverrides { analysis: Some("transient".into()), stop: Some(1.0), ..RequestOverrides::default() };
    let mut session = CosimDesign::firmware(McuFixtureLibrary::SERIAL, 60.0).open_cancelled_by(transient, Some(token.clone())).unwrap_or_else(|f| panic!("{}", f.report()));
    let mut sink = CancelAtFirstRecord { token, records: 0 };
    let started = std::time::Instant::now();
    let ended = session.run(&mut sink);
    drop(session);
    assert!(matches!(ended, Err(Failure::Cancelled)), "{ended:?}");
    assert!((1..100).contains(&sink.records), "{} records of the thousand of the whole run", sink.records);
    assert!(started.elapsed() < std::time::Duration::from_secs(30), "the firmware thread ended with the run, not at its watchdog of 60 s");
}

#[test]
fn abort_build_faults_at_create() {
    // `mcu_abort` is `Blink` built with `panic = "abort"`: `create` faults when the session binds, before any run
    let failure = CosimDesign::firmware(McuFixtureLibrary::ABORT, 10.0).open_to(3e-3).err().expect("an abort build fails the open");
    let report = failure.report();
    assert!(report.contains("instance `Top.core`: create: fault"), "the instance and the call: {report}");
    assert!(report.contains("a firmware panic would abort the simulator"), "why: {report}");
}

#[test]
fn stale_abi_revision_is_e0372_naming_both() {
    let design = CosimDesign::linked_to(&McuFixtureLibrary::path(McuFixtureLibrary::STALE_REVISION), "mcu_io");
    let failure = design.open().err().expect("a stale revision fails the open");
    let (code, message, _) = CosimDesign::diagnostic(&failure);
    assert_eq!(code, "E0372", "{message}");
    let both = format!("it was built against {}, and this host reads {REVISION_BUILD}", FixtureLibraries::stale_build());
    assert!(message.ends_with(&both), "the library's revision and the host's: {message}");
}

#[test]
fn host_set_of_a_core_param_is_e0803() {
    // the core reads its params once, at `create` (STRUCTURAL in its descriptor): a set before the run and one at 1 ms are
    // both refused, naming the param, and the run goes on with the value the session opened with
    let design = CosimDesign::firmware(McuFixtureLibrary::BLINK, 10.0);
    let mut session = design.open_to(3e-3).unwrap_or_else(|f| panic!("{}", f.report()));
    for at in [0.0, 1e-3] {
        match session.set("core.watchdog", HostValue::Real(5.0), At::Time(at)) {
            Err(Failure::Host { code: "E0803", message }) => assert!(message.contains("`Top.core.watchdog`"), "{message}"),
            other => panic!("E0803 at {at} s, found {other:?}"),
        }
    }
    session.run(&mut Ignore).unwrap_or_else(|f| panic!("the refusals changed nothing: {}", f.report()));
}

#[test]
fn every_write_of_a_core_param_is_e0803_by_one_rule() {
    // the descriptor marks `watchdog` STRUCTURAL (Part III §8.5.10): a set as text after the open and a `dc` sweep of it are
    // refused like a structural param of the language, naming it and why; a batch (`sweeps`) gives each value a session
    let design = CosimDesign::firmware(McuFixtureLibrary::BLINK, 10.0);
    let mut session = design.open_to(1e-6).unwrap_or_else(|f| panic!("{}", f.report()));
    let why = "`Top.core.watchdog` is a structural param: the descriptor of its extern module reads it when the instance is created";
    match session.set("core.watchdog", HostValue::Text("5.0".into()), At::Start) {
        Err(Failure::Host { code: "E0803", message }) => assert!(message.starts_with(why), "{message}"),
        other => panic!("E0803 for the set as text, found {other:?}"),
    }
    let sweep = RequestOverrides { analysis: Some("dc".into()), sweep: Some("Top.core.watchdog".into()), from: Some(1.0), to: Some(2.0), step: Some(1.0), ..RequestOverrides::default() };
    match design.open_with(sweep) {
        Err(Failure::Host { code: "E0803", message }) => assert!(message.starts_with(why), "{message}"),
        other => panic!("E0803 for the sweep, found {:?}", other.map(|_| ())),
    }
}

#[test]
fn an_unlisted_descriptor_param_names_no_param() {
    // `Core` lists `watchdog` alone: the descriptor's `lookahead` keeps its foreign default and is no param of the design
    // (Part III §8.5.10, §21 lists the body's params), so a host path to it is E0801
    let design = CosimDesign::firmware(McuFixtureLibrary::BLINK, 10.0);
    let mut session = design.open_to(1e-6).unwrap_or_else(|f| panic!("{}", f.report()));
    match session.set("core.lookahead", HostValue::Real(1e-7), At::Start) {
        Err(Failure::Host { code: "E0801", message }) => assert!(message.contains("core.lookahead"), "{message}"),
        other => panic!("E0801, found {other:?}"),
    }
}
