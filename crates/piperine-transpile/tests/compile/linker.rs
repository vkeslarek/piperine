//! The linker of a design's build: which one each setting gives on each host, with and without a `cc`, with and without a
//! `rust-lld` in the compiler's sysroot; the stand-ins its own linker reads; and a design built by it.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use piperine_ir::Ir;
use piperine_ir_fixtures::circuits::HandCircuits;
use piperine_solver::prelude::{AnalysisContext, NodeIdentifier};
use piperine_transpile::{
    AbiSource, CompilerSearch, Linker, LinkerChoice, LinkerHost, LinkerSearch, OwnLinkerReason, Rustc, Settings, StandIns, TranspileError,
    Transpiler,
};

/// A folder with a `cc` that answers and a compiler sysroot that carries `rust-lld` for both targets.
struct LinkerPlaces {
    folder: tempfile::TempDir,
}

impl LinkerPlaces {
    fn new() -> LinkerPlaces {
        let folder = tempfile::tempdir().expect("tmp");
        let cc = folder.path().join("cc");
        std::fs::write(&cc, "#!/bin/sh\nexit 0\n").expect("a cc");
        std::fs::set_permissions(&cc, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        for target in ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"] {
            let bin = folder.path().join("sysroot/lib/rustlib").join(target).join("bin");
            std::fs::create_dir_all(&bin).expect("a sysroot");
            std::fs::write(bin.join("rust-lld"), "").expect("a rust-lld");
        }
        let windows = folder.path().join("sysroot/lib/rustlib/x86_64-pc-windows-gnullvm/bin");
        std::fs::create_dir_all(&windows).expect("a sysroot");
        std::fs::write(windows.join("rust-lld.exe"), "").expect("a rust-lld");
        LinkerPlaces { folder }
    }

    /// What `linker` gives on `host`: the linker in a word, or the error's words.
    fn found(&self, choice: Option<LinkerChoice>, host: LinkerHost, cc: bool, lld: bool) -> String {
        let program = self.folder.path().join(if cc { "cc" } else { "no-cc" });
        let search = LinkerSearch { cc: program.clone(), xcode_select: program, host };
        let settings = Settings { linker: choice, ..Settings::new(None, PathBuf::from("/cache")) };
        let sysroot = self.folder.path().join(if lld { "sysroot" } else { "bare" });
        match Linker::locate(&settings, &search, || Ok(sysroot.clone())) {
            Ok(Linker::Cc) => "cc".to_string(),
            Ok(Linker::Own(own)) => {
                let program = if host.operating_system == "windows" { "bin/rust-lld.exe" } else { "bin/rust-lld" };
                assert_eq!(own.program, sysroot.join("lib/rustlib").join(host.own_target().expect("a target")).join(program));
                assert_eq!(own.stand_ins.map(|folder| folder.starts_with(Path::new("/cache/linker"))), (host.operating_system != "windows").then_some(true));
                format!("own: {}", own.reason)
            }
            Err(error) => error.to_string(),
        }
    }
}

// LW-02, LW-06, LW-07
#[test]
fn each_setting_gives_its_linker_or_says_why_not() {
    let places = LinkerPlaces::new();
    let linux = |architecture, gnu| LinkerHost { operating_system: "linux", architecture, gnu };
    let (x86, arm, musl) = (linux("x86_64", true), linux("aarch64", true), linux("x86_64", false));
    let mac = LinkerHost { operating_system: "macos", architecture: "aarch64", gnu: false };
    let (cc, own) = (Some(LinkerChoice::Cc), Some(LinkerChoice::Own));
    let no_cc = "own: no `cc` on PATH";
    let asked = "own: `PIPERINE_LINKER=own`";
    for host in [x86, arm] {
        assert_eq!(places.found(None, host, true, true), "cc");
        assert_eq!(places.found(None, host, false, true), no_cc);
        assert_eq!(places.found(cc, host, true, true), "cc");
        assert_eq!(places.found(own, host, true, true), asked);
        assert_eq!(places.found(own, host, false, true), asked);
        let missing = places.found(cc, host, false, true);
        assert!(missing.contains("`cc` on PATH") && missing.contains("build-essential") && missing.contains("a compiler that carries its linker"), "{missing}");
        let neither = places.found(None, host, false, false);
        assert!(neither.contains("build-essential") && neither.contains("bin/rust-lld") && neither.contains("a compiler that carries its linker"), "{neither}");
        let refused = places.found(own, host, true, false);
        assert!(refused.starts_with("Piperine cannot link: `PIPERINE_LINKER=own`:") && refused.contains("carries no `rust-lld`") && refused.contains("bare/lib/rustlib"), "{refused}");
    }
    for (host, why) in [(musl, "not GNU's"), (linux("riscv64", true), "neither x86-64 nor AArch64"), (mac, "Apple's SDK")] {
        assert_eq!(places.found(None, host, true, true), "cc");
        let refused = places.found(own, host, true, true);
        assert!(refused.starts_with("Piperine cannot link: `PIPERINE_LINKER=own`:") && refused.contains(why), "{refused}");
        let missing = places.found(None, host, false, true);
        assert!(missing.contains("needs the system linker") && !missing.contains("carries its linker"), "{missing}");
    }
    // a `cc` that is there and fails is told so, with what it wrote
    let broken = places.folder.path().join("cc");
    std::fs::write(&broken, "#!/bin/sh\necho 'cc: broken toolchain' >&2\nexit 1\n").expect("a cc");
    assert_eq!(places.found(None, x86, true, true), "own: the `cc` on PATH fails");
    let failed = places.found(cc, x86, true, true);
    assert!(failed.contains("the `cc` on PATH fails") && failed.contains("cc: broken toolchain") && !failed.contains("none was found"), "{failed}");
    std::fs::write(&broken, "#!/bin/sh\nexit 0\n").expect("a cc");
    // on Windows a compiler that carries its linker is linked with it, asked or not, and any other by itself
    let windows = LinkerHost { operating_system: "windows", architecture: "x86_64", gnu: false };
    assert_eq!(places.found(None, windows, false, true), "own: the compiler carries it");
    assert_eq!(places.found(None, windows, false, false), "cc");
    assert_eq!(places.found(cc, windows, false, true), "cc");
    assert_eq!(places.found(own, windows, false, true), asked);
    assert!(places.found(own, windows, false, false).contains("carries no `rust-lld`"));
    // a third value of the setting is refused by name
    let lookup = |name: &str| [("HOME", "/h"), ("PIPERINE_LINKER", "mold")].iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string());
    let error = Settings::resolve(&lookup).expect_err("no third linker");
    assert!(matches!(error, TranspileError::Setting { name: "PIPERINE_LINKER", .. }), "{error}");
    assert_eq!(OwnLinkerReason::Asked.to_string(), "`PIPERINE_LINKER=own`");
    // a `cc` that answers and cannot link: the source is not at fault, and the way out is named where there is one
    let stderr = "error: linking with `cc` failed: exit status: 1\ncannot find crti.o".to_string();
    let text = TranspileError::CompileFailed { stderr, source: PathBuf::from("/s/design.rs") }.to_string();
    assert!(text.starts_with("the linker failed on the library of /s/design.rs") && text.ends_with("cannot find crti.o"), "{text}");
    assert_eq!(text.contains("PIPERINE_LINKER=own"), LinkerHost::current().own_target().is_ok(), "{text}");
}

/// What the stand-ins of a folder lead to.
struct Entries;

impl Entries {
    /// The names of the entries of `folder`, in order, each a link that leads to a file or an archive.
    fn of(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .expect("the folder")
            .map(|entry| entry.expect("an entry").path())
            .inspect(|path| assert!(path.is_file(), "{} leads nowhere", path.display()))
            .map(|path| path.file_name().expect("a name").to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

// LW-04
#[test]
fn the_stand_ins_point_at_the_libraries_of_this_machine_or_are_empty_files() {
    let cache = tempfile::tempdir().expect("tmp");
    let own = cache.path().join("linker/this-process");
    StandIns::of_this_process(own.clone()).and_then(|stand_ins| stand_ins.make()).expect("made");
    assert_eq!(Entries::of(&own).len(), 7);

    // a made-up machine: five libraries, `libdl` and `librt` neither loaded nor beside the C library
    let machine = cache.path().join("lib");
    std::fs::create_dir_all(&machine).expect("a folder");
    let present = ["libc.so.6", "libm.so.6", "libgcc_s.so.1", "libutil-2.31.so", "libpthread.so.0"];
    let loaded: Vec<PathBuf> = present.iter().map(|file| machine.join(file)).collect();
    loaded.iter().for_each(|path| std::fs::write(path, "").expect("a library"));
    let folder = cache.path().join("linker/made-up");
    let stand_ins = StandIns::new(folder.clone(), loaded.clone());
    stand_ins.make().expect("made");
    let expected = ["libc.so", "libdl.a", "libgcc_s.so", "libm.so", "libpthread.so", "librt.a", "libutil.so"];
    assert_eq!(Entries::of(&folder), expected);

    // a library that is gone: its entry is made again, here from the archive's side
    std::fs::remove_file(&loaded[4]).expect("libpthread goes");
    stand_ins.make().expect("made again");
    assert_eq!(Entries::of(&folder), ["libc.so", "libdl.a", "libgcc_s.so", "libm.so", "libpthread.a", "librt.a", "libutil.so"]);
    assert_eq!(std::fs::read(folder.join("libpthread.a")).expect("an archive"), b"!<arch>\n");

    // no C library merges `libm`: without it nothing is made that would link and lack its functions
    std::fs::remove_file(&loaded[1]).expect("libm goes");
    let error = stand_ins.make().expect_err("no libm");
    assert!(error.to_string().starts_with("Piperine cannot link: `libm.so.6`"), "{error}");
}

/// One design built under a choice of linker, and what it gives.
struct Built {
    /// The voltage of the divider's middle node.
    mid: f64,
    /// The cache entry it was built into, named by its key.
    entry: PathBuf,
    /// How many times the compiler ran for it.
    invocations: u32,
}

impl Built {
    fn of(ir: &Ir, cache: &Path, linker: LinkerChoice) -> Built {
        let settings = Settings { linker: Some(linker), ..Settings::new(None, cache.to_path_buf()) };
        let compiled = Transpiler::new(Arc::new(ir.clone())).and_then(|transpiler| transpiler.compile(&settings)).unwrap_or_else(|error| panic!("{error}"));
        let mid = NodeIdentifier::Anonymous(ir.node_at("Divider.mid").expect("node mid").id().index());
        let mut circuit = compiled.circuit().expect("a circuit");
        let mid = circuit.dc(AnalysisContext::default()).expect("dc").solve().expect("solve").get_node(&mid).expect("v(mid)");
        let entry = compiled.source_path().parent().expect("its entry").to_path_buf();
        Built { mid, entry, invocations: compiled.report().rustc_invocations }
    }
}

// LW-01, LW-05, LW-08
#[test]
fn a_design_linked_by_the_compilers_own_linker_is_the_same_design() {
    let cache = tempfile::tempdir().expect("tmp");
    let ir = HandCircuits::divider();
    let system = Built::of(&ir, cache.path(), LinkerChoice::Cc);
    let own = Built::of(&ir, cache.path(), LinkerChoice::Own);
    assert_eq!(own.mid.to_bits(), system.mid.to_bits(), "{} and {}", own.mid, system.mid);
    assert_ne!(own.entry, system.entry);
    assert_eq!(own.invocations, 3, "nothing linked by `cc` is taken for it");

    // with no `cc` the compiler's own linker is found; a name it has no stand-in for fails the link by that name
    let mut search = CompilerSearch::from_environment();
    search.linker.cc = cache.path().join("no-cc");
    let rustc = Rustc::locate_with(&Settings::new(None, cache.path().to_path_buf()), &search).expect("no cc is needed");
    let Linker::Own(linker) = rustc.linker() else { panic!("{:?}", rustc.linker()) };
    assert_eq!(linker.reason, OwnLinkerReason::NoCc);
    let stand_ins = linker.stand_ins.as_ref().expect("stand-ins on Linux");
    let source = cache.path().join("abi");
    AbiSource::write_to(&source).expect("the ABI's source");
    let (abi, design) = (cache.path().join("libpiperine_abi.rlib"), cache.path().join("design.rs"));
    rustc.rlib(&source.join("lib.rs"), &abi).expect("the ABI builds");
    std::fs::write(&design, "pub extern \"C\" fn one() -> u8 { 1 }\n").expect("a source");
    // an empty archive links for a name whose symbols the C library holds; `std` takes nothing of `libutil`
    std::fs::remove_file(stand_ins.join("libutil.so")).expect("the stand-in of libutil");
    std::fs::write(stand_ins.join("libutil.a"), "!<arch>\n").expect("an empty archive");
    rustc.cdylib(&design, &abi, &cache.path().join("libarchive.so")).expect("an empty archive is a stand-in");
    std::fs::remove_file(stand_ins.join("libm.so")).expect("the stand-in of libm");
    let error = rustc.cdylib(&design, &abi, &cache.path().join("libdesign.so")).expect_err("no libm to link");
    let text = error.to_string();
    assert!(text.contains("unable to find library -lm") && !text.contains("defect") && !text.contains("PIPERINE_LINKER"), "{text}");
}
