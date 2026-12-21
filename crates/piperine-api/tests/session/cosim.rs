//! A design with an `extern "cosim"` module through `Session` (Part III §8.5.9 to §8.5.11): its library opens when the
//! session opens, and the design runs a transient; a library that cannot be opened (`E0372`) or does not match the module
//! (`E0373`) fails the open as a coded diagnostic at the extern module's declaration (its `#[link]` first), never as a silent empty body.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use piperine_api::{ApiProject, Failure, RequestOverrides, Session};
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

    /// A transient of the design to 1 µs, opened.
    fn open(&self) -> Result<Session, Failure> {
        let project = ApiProject::file(&self.directory.path().join("top.msl")).unwrap_or_else(|f| panic!("{f}"));
        let overrides = RequestOverrides { top: Some("Top".into()), analysis: Some("transient".into()), stop: Some(1e-6), ..RequestOverrides::default() };
        let spec = project.request(None, &overrides).unwrap_or_else(|f| panic!("{f}"));
        Session::open(&project, &spec, &CompileCache::shared().settings())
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

#[test]
fn library_opens_when_the_session_opens() {
    let library = McuFixtureLibrary::path(McuFixtureLibrary::GOOD);
    let design = CosimDesign::linked_to(&library, "mcu_io");
    let mut session = design.open().unwrap_or_else(|f| panic!("{}", f.report()));
    let core = session.ir().bodies().find(|body| body.name() == "Core").expect("the body of `Core`");
    assert_eq!(core.external().map(|external| external.library.as_path()), Some(library.as_path()), "the body links the fixture library");
    session.run(Rc::new(RefCell::new(Ignore))).unwrap_or_else(|f| panic!("the transient runs: {}", f.report()));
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
