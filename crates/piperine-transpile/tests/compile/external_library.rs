//! The library of an external module (Part III §8.5.9, ABI §2.1, §11.3, §11.5): opened through a copy named by its
//! content, its device type the one `model` names or its only one, and every failure to open it or to choose the
//! device type `E0372` naming the module, its link, the resolved path and the cause; a file rewritten on disk is a new
//! copy, mapped anew. A compiled design binds each external body to its library's device type, each distinct library
//! opened once, and prints no code for it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use piperine_abi::raw::{MINOR, REVISION, RawDeviceType};
use piperine_ir::Ir;
use piperine_language_fixtures::elaboration::SourceElaboration;
use piperine_mcu_fixtures::fixture_library::McuFixtureLibrary;
use piperine_plan::Modules;
use piperine_solver::prelude::ParamValue;
use piperine_transpile::{Compiled, ExternalLibrary, TranspileError, Transpiler};

use crate::compiled::CompileTarget;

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
        ExternalLibrary::open(self.core(), &piperine_transpile::Cache::at(self.cache.path()).unwrap_or_else(|e| panic!("{e}")))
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
                assert_eq!((&*origin.file, origin.line), ("top.msl", 1), "at the module's link: {origin:?}");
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
    let bytes = std::fs::read(library.source()).expect("the library reads");
    let hash = piperine_transpile::CacheManifest::hash(&bytes);
    let entry = design.cache.path().join("rust").join(format!("external-{hash}"));
    assert_eq!(copy.parent(), Some(entry.as_path()), "the copy is the cache entry external-<sha256>");
    let stem = copy.file_stem().and_then(|stem| stem.to_str()).expect("a named copy");
    assert_eq!(stem, hash, "named by the SHA-256 of its bytes");
    assert_eq!(std::fs::read(copy).expect("the copy reads"), bytes, "the copy holds the library's bytes");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let rust = copy.parent().and_then(Path::parent).expect("the cache's directory");
        let mode = std::fs::metadata(rust).expect("the directory exists").permissions().mode();
        assert_eq!(mode & 0o777, 0o700, "the copies live in the cache's private directory");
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
fn a_library_is_opened_by_its_path_alone() {
    let directory = tempfile::tempdir().expect("a cache directory");
    let cache = piperine_transpile::Cache::at(directory.path()).unwrap_or_else(|e| panic!("{e}"));
    let path = McuFixtureLibrary::path(McuFixtureLibrary::GOOD);
    let library = ExternalLibrary::at(&path, &cache).unwrap_or_else(|cause| panic!("{cause}"));
    assert_eq!(library.source(), path);
    assert_eq!(library.device_types().iter().map(|device_type| device_type.name().as_str()).collect::<Vec<_>>(), ["mcu_io"]);
    // a file that does not exist, one that is no library, and a library with no entry: the cause alone, as `open` words it after its `E0372`
    let missing = directory.path().join("libmissing.so");
    let text = directory.path().join("libtext.so");
    std::fs::write(&text, "not a library").expect("the scratch file writes");
    let refused = [(missing, "the file cannot be read: "), (text, "cannot be opened: "), (McuFixtureLibrary::path(McuFixtureLibrary::NO_ENTRY), "has no symbol `piperine_abi_1`")];
    for (path, expected) in refused {
        let cause = ExternalLibrary::at(&path, &cache).expect_err("no device library");
        assert!(cause.starts_with(expected), "{}: {cause}", path.display());
    }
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

/// A design compiled whole, its external modules linking fixture libraries.
struct CompiledExternal;

impl CompiledExternal {
    /// `McuIo`, as the fixture devices' ports lay it out.
    const MCU_IO: &'static str = "\
struct McuIo {
    out drive: [Bit<u8>; 64] = [2; 64],
    out pull: [Bit<u8>; 64] = [0; 64],
    out sense: [Bit<u8>; 64] = [1; 64],
    out watch: [Bit<u8>; 64] = [0; 64],
    in level: [Bit<u8>; 64] = [2; 64],
    in edge: [Bit<u32>; 64] = [0; 64],
    out adc_sample: [Bit<u8>; 16] = [0; 16],
    out adc_convert: [Bit<u32>; 16] = [0; 16],
    in adc_done: [Bit<u32>; 16] = [0; 16],
    in adc_code: [Bit<u32>; 16] = [0; 16],
    out dac_code: [Bit<u32>; 4] = [0; 4],
    in pads: Bit<u8> = 64,
    in adc_channels: Bit<u8> = 16,
    in dac_channels: Bit<u8> = 4,
    in adc_bits: Bit<u8> = 12,
    in dac_bits: Bit<u8> = 8,
    in brown_out: Bit<u8> = 0,
}
";

    /// The extern module `name` over `McuIo`, linking `library` with `model`, listing `watchdog`.
    fn module(name: &str, library: &Path, model: &str) -> String {
        format!("#[link(\"{}\", model = \"{model}\")]\nextern \"cosim\" module {name}(io: McuIo) {{ watchdog: f64 = 10.0; }}\n", library.display())
    }

    /// `source` compiled into the cache the compile tests share.
    fn compiled(source: &str) -> Compiled {
        let ir = SourceElaboration::ir(source, "Top");
        let transpiler = Transpiler::new(Arc::new(ir)).unwrap_or_else(|e| panic!("{e}"));
        transpiler.compile(&CompileTarget::shared()).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The module `compiled` binds the body named `name` to.
    fn module_of(compiled: &Compiled, name: &str) -> &'static RawDeviceType {
        let body = compiled.ir().bodies().find(|body| body.name() == name).unwrap_or_else(|| panic!("the body of `{name}`"));
        compiled.module(body.id()).unwrap_or_else(|| panic!("`{name}` is bound"))
    }
}

#[test]
fn external_instance_binds_to_the_library_device() {
    let library = McuFixtureLibrary::path(McuFixtureLibrary::GOOD);
    let source = format!("{}{}module Top() {{ signal io: McuIo; let core = Core(io) {{ watchdog: 5.0 }}; }}\n", CompiledExternal::MCU_IO, CompiledExternal::module("Core", &library, "mcu_io"));
    let compiled = CompiledExternal::compiled(&source);
    let opened = compiled.external_libraries();
    assert_eq!(opened.iter().map(ExternalLibrary::source).collect::<Vec<_>>(), [library.as_path()], "the one library the design links");
    let core = compiled.ir().bodies().find(|body| body.name() == "Core").expect("the body of `Core`");
    let device = opened[0].device_type(core).unwrap_or_else(|e| panic!("{e}"));
    assert!(std::ptr::eq(CompiledExternal::module_of(&compiled, "Core"), device), "the body binds the library's device type");
    assert!(compiled.loaded().module("Core").is_none(), "the design's library prints no module for an external body");
    let circuit = compiled.circuit().unwrap_or_else(|e| panic!("the circuit binds: {e}"));
    assert_eq!(circuit.given("Top.core").expect("the core is placed"), [("watchdog".to_string(), ParamValue::Real(5.0))], "its listed param is given");
}

#[test]
fn one_library_opens_once_for_two_instances() {
    let library = McuFixtureLibrary::path(McuFixtureLibrary::DEVICES);
    let source = format!(
        "{}{}{}module Top() {{ signal a: McuIo; signal b: McuIo; signal c: McuIo; let first = Core(a); let second = Core(b); let spare = Spare(c); }}\n",
        CompiledExternal::MCU_IO,
        CompiledExternal::module("Core", &library, "mcu_io"),
        CompiledExternal::module("Spare", &library, "mcu_io")
    );
    let compiled = CompiledExternal::compiled(&source);
    assert_eq!(compiled.external_libraries().len(), 1, "two modules and three instances over one path open it once");
    assert!(std::ptr::eq(CompiledExternal::module_of(&compiled, "Core"), CompiledExternal::module_of(&compiled, "Spare")), "both bind the one device type");
    let circuit = compiled.circuit().unwrap_or_else(|e| panic!("the circuit binds: {e}"));
    for path in ["Top.first", "Top.second", "Top.spare"] {
        assert!(circuit.given(path).is_some(), "{path} is placed");
    }
}
