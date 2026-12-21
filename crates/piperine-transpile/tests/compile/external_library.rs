//! The library of an external module (Part III §8.5.9, ABI §2.1, §11.3, §11.5): opened through a copy named by its
//! content, its device type the one `model` names or its only one, and every failure to open it or to choose the
//! device type `E0372` naming the module, its link, the resolved path and the cause; a file rewritten on disk is a new
//! copy, mapped anew.

use std::path::{Path, PathBuf};

use piperine_abi::raw::{MINOR, REVISION};
use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_transpile::{ExternalLibrary, TranspileError};

/// A design whose one extern module links a library, and the cache its copies go to.
struct LinkedDesign {
    /// The elaborated design.
    ir: Ir,
    /// The cache directory, removed when the test ends.
    cache: tempfile::TempDir,
}

impl LinkedDesign {
    /// The design whose module `Core` links `path`, naming `model` when given.
    fn linked_to(path: &Path, model: Option<&str>) -> LinkedDesign {
        let model = model.map(|model| format!(", model = \"{model}\"")).unwrap_or_default();
        let source = format!(
            "#[link(\"{}\"{model})]\nextern \"cosim\" module Core(out b: Bit<u8> = 0) {{ }}\nmodule Top() {{ signal s: Bit<u8>; let core = Core(s); }}\n",
            path.display()
        );
        LinkedDesign { ir: SourceElaboration::ir(&source, "Top"), cache: tempfile::tempdir().expect("a cache directory") }
    }

    /// The design linking the fixture library `name`.
    fn fixture(name: &str, model: Option<&str>) -> LinkedDesign {
        LinkedDesign::linked_to(&McuFixtureLibrary::path(name), model)
    }

    /// Opens the library `Core` links.
    fn open(&self) -> Result<ExternalLibrary, TranspileError> {
        ExternalLibrary::open(self.core(), self.cache.path())
    }

    /// The device type name `Core` binds, through `library`.
    fn device_type(&self, library: &ExternalLibrary) -> Result<&'static str, TranspileError> {
        library.device_type(self.core()).map(|device_type| device_type.name().as_str())
    }

    /// The body of `Core`.
    fn core(&self) -> piperine_ir::Body<'_> {
        self.ir.bodies().find(|body| body.name() == "Core").expect("the body of `Core`")
    }

    /// The cause of `failure`, after checking it is `E0372` of `Core` at `path`, at the line of its `#[link]`.
    fn cause(failure: TranspileError, path: &Path) -> String {
        match failure {
            TranspileError::External { code, module, origin, path: linked, cause } => {
                assert_eq!((code, module.as_str(), linked.as_path()), ("E0372", "Core", path), "{cause}");
                assert_eq!((origin.file.as_str(), origin.line), ("top.msl", 1), "at the module's link: {origin:?}");
                cause
            }
            other => panic!("an E0372, not {other}"),
        }
    }
}

#[test]
fn single_device_type_binds_without_model() {
    let design = LinkedDesign::fixture(McuFixtureLibrary::GOOD, None);
    let library = design.open().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(design.device_type(&library).unwrap_or_else(|e| panic!("{e}")), "mcu_io", "the library's only device type");
    assert_eq!(library.source(), McuFixtureLibrary::path(McuFixtureLibrary::GOOD), "the file the module links");
    let copy = library.copy();
    assert_eq!(copy.parent(), Some(design.cache.path().join("external").as_path()), "the copy is under <cache>/external");
    let bytes = std::fs::read(library.source()).expect("the library reads");
    let stem = copy.file_stem().and_then(|stem| stem.to_str()).expect("a named copy");
    assert_eq!(stem, piperine_transpile::CacheManifest::hash(&bytes), "named by the SHA-256 of its bytes");
    assert_eq!(std::fs::read(copy).expect("the copy reads"), bytes, "the copy holds the library's bytes");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(copy.parent().expect("a directory")).expect("the directory exists").permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "the copies' directory is private");
    }
}

#[test]
fn model_names_the_device_type() {
    let design = LinkedDesign::fixture(McuFixtureLibrary::DEVICES, Some("layout_differs"));
    let library = design.open().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(design.device_type(&library).unwrap_or_else(|e| panic!("{e}")), "layout_differs");
    assert_eq!(library.names().len(), 11, "the library holds every fixture device type");
}

#[test]
fn each_open_failure_is_e0372_with_path_and_cause() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    // a file that does not exist
    let missing = scratch.path().join("libmissing.so");
    let cause = LinkedDesign::cause(LinkedDesign::linked_to(&missing, None).open().expect_err("no file"), &missing);
    assert!(cause.starts_with("the file cannot be read: "), "{cause}");
    // a file that is no library
    let text = scratch.path().join("libtext.so");
    std::fs::write(&text, "not a library").expect("the scratch file writes");
    let cause = LinkedDesign::cause(LinkedDesign::linked_to(&text, None).open().expect_err("no library"), &text);
    assert!(cause.starts_with("cannot be opened: "), "{cause}");
    // a library with no entry, or with a descriptor ABI §11.3 or §11.5 refuses
    let refused = [
        (McuFixtureLibrary::NO_ENTRY, "has no symbol `piperine_abi_1`".to_string()),
        (McuFixtureLibrary::SMALL_SIZE, "Library.size 8 is smaller than the ".to_string()),
        (McuFixtureLibrary::NEWER_MINOR, format!("Library.minor {} is newer than the host's {MINOR}", MINOR + 1)),
        (McuFixtureLibrary::STALE_REVISION, format!("it was built against piperine-abi r{}, and this host reads piperine-abi r{REVISION}", REVISION + 1)),
    ];
    for (name, expected) in refused {
        let path: PathBuf = McuFixtureLibrary::path(name);
        let cause = LinkedDesign::cause(LinkedDesign::fixture(name, None).open().expect_err(name), &path);
        assert!(cause.starts_with(&expected), "{name}: {cause}");
    }
    // a library of several device types and no `model`, and a `model` the library lacks
    let devices = McuFixtureLibrary::path(McuFixtureLibrary::DEVICES);
    let design = LinkedDesign::fixture(McuFixtureLibrary::DEVICES, None);
    let library = design.open().unwrap_or_else(|e| panic!("{e}"));
    let cause = LinkedDesign::cause(design.device_type(&library).expect_err("several device types"), &devices);
    assert!(cause.starts_with("the library has 11 device types ([\"mcu_io\", ") && cause.ends_with("and the `#[link]` names no `model`"), "{cause}");
    let design = LinkedDesign::fixture(McuFixtureLibrary::GOOD, Some("absent"));
    let library = design.open().unwrap_or_else(|e| panic!("{e}"));
    let good = McuFixtureLibrary::path(McuFixtureLibrary::GOOD);
    let cause = LinkedDesign::cause(design.device_type(&library).expect_err("no such model"), &good);
    assert_eq!(cause, "the library has no device type `absent` (it has [\"mcu_io\"])");
}

#[test]
fn rebuilt_file_loads_anew() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let file = scratch.path().join("libfirmware.so");
    std::fs::copy(McuFixtureLibrary::path(McuFixtureLibrary::GOOD), &file).expect("the first build is in place");
    let design = LinkedDesign::linked_to(&file, None);
    let first = design.open().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(first.names(), ["mcu_io"]);
    // the user rebuilds the file in place: the next open maps the new bytes, the first library is untouched
    std::fs::copy(McuFixtureLibrary::path(McuFixtureLibrary::DEVICES), &file).expect("the rebuild is in place");
    let second = design.open().unwrap_or_else(|e| panic!("{e}"));
    assert_ne!(second.copy(), first.copy(), "new bytes are a new copy");
    assert_eq!(second.names().len(), 11, "the new library's code runs");
    assert_eq!(first.names(), ["mcu_io"], "the library opened first still answers as it did");
}
