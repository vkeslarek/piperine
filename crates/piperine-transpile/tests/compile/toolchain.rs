//! Finding a compiler when the user has none: `PIPERINE_RUSTC`, then `rustc` on `PATH`, then
//! the pinned toolchain downloaded on first use. The toolchain here is a tiny fixture (a shell
//! `rustc` in a `.tar.gz`) served through a `file://` mirror, so nothing touches the network:
//! precedence, a one-time download, a hash mismatch that leaves nothing behind.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Mutex;

use piperine_transpile::{Component, CompilerSearch, TranspileError, Mirror, Rustc, Settings, Toolchain, LinkerSearch};
use sha2::{Digest, Sha256};

/// Writing an executable and exec'ing it races with another thread's `fork` (ETXTBSY).
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const VERSION: &str = "printf 'rustc 9.9.9 (fixture)\\nhost: fixture\\nrelease: 9.9.9\\n'";

struct Fixture {
    work: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture { work: tempfile::tempdir().unwrap() }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.work.path().join(name)
    }

    fn script(&self, name: &str, release: &str) -> PathBuf {
        let path = self.path(name);
        std::fs::write(&path, format!("#!/bin/sh\nprintf 'rustc {release}\\nrelease: {release}\\n'\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// The mirror directory holding `rustc-9.9.9-fixture.tar.gz`, a distribution-shaped archive
    /// whose `bin/rustc` reports 9.9.9; the toolchain that pins it (with `sha256`, or the
    /// archive's real hash).
    fn mirror(&self, sha256: Option<&str>) -> (Mirror, Toolchain) {
        let dist = self.path("dist");
        std::fs::create_dir_all(&dist).unwrap();
        let file = "rustc-9.9.9-fixture.tar.gz";
        let gz = flate2::write::GzEncoder::new(std::fs::File::create(dist.join(file)).unwrap(), flate2::Compression::fast());
        let mut builder = tar::Builder::new(gz);
        let body = format!("#!/bin/sh\n{VERSION}\n");
        for (name, bytes, mode) in [
            ("rustc-9.9.9-fixture/install.sh", "#!/bin/sh\nexit 1\n", 0o755),
            ("rustc-9.9.9-fixture/rustc/manifest.in", "file:bin/rustc\n", 0o644),
            ("rustc-9.9.9-fixture/rustc/bin/rustc", body.as_str(), 0o755),
        ] {
            let mut header = tar::Header::new_gnu();
            header.set_mode(mode);
            header.set_size(bytes.len() as u64);
            builder.append_data(&mut header, name, bytes.as_bytes()).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap();
        let real: String = Sha256::digest(std::fs::read(dist.join(file)).unwrap()).iter().map(|b| format!("{b:02x}")).collect();
        let component = Component { file: file.to_string(), sha256: sha256.map_or(real, str::to_string) };
        (Mirror::new(&format!("file://{}", dist.display())), Toolchain::new("9.9.9", "fixture", vec![component]))
    }

    fn settings(&self, rustc: Option<PathBuf>) -> Settings {
        Settings::new(rustc, self.path("cache"))
    }

    fn search(&self, on_path: PathBuf, provisioned: Option<(Mirror, Toolchain)>) -> CompilerSearch {
        let (mirror, toolchain) = match provisioned {
            Some((mirror, toolchain)) => (mirror, Some(toolchain)),
            None => (Mirror::new("file:///nowhere"), None),
        };
        CompilerSearch { on_path, toolchain, mirror, linker: LinkerSearch::from_environment() }
    }

    fn toolchain_root(&self) -> PathBuf {
        self.path("cache").join("toolchain")
    }
}

#[test]
fn the_variable_wins_then_the_path_then_the_provisioned_toolchain() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let fixture = Fixture::new();
    let named = fixture.script("named-rustc", "1.90.0");
    let on_path = fixture.script("path-rustc", "1.91.0");

    let search = fixture.search(on_path.clone(), Some(fixture.mirror(None)));
    let rustc = Rustc::locate_with(&fixture.settings(Some(named.clone())), &search).unwrap();
    assert_eq!(rustc.program(), named, "PIPERINE_RUSTC first");

    let rustc = Rustc::locate_with(&fixture.settings(None), &search).unwrap();
    assert_eq!(rustc.program(), on_path, "then PATH");
    assert!(!fixture.toolchain_root().exists(), "a usable PATH compiler downloads nothing");

    let missing = fixture.search(fixture.path("no-rustc"), Some(fixture.mirror(None)));
    let rustc = Rustc::locate_with(&fixture.settings(None), &missing).unwrap();
    assert_eq!(rustc.program(), fixture.toolchain_root().join("9.9.9-fixture/bin/rustc"), "then the toolchain");
    assert!(rustc.version_text().contains("release: 9.9.9"), "the cache key names the provisioned compiler");
    assert!(!fixture.toolchain_root().join("9.9.9-fixture/install.sh").exists(), "the installer is never unpacked");

    // a named compiler that is broken is refused, never passed over
    let error = Rustc::locate_with(&fixture.settings(Some(fixture.path("absent"))), &missing).expect_err("named, absent");
    assert!(matches!(error, TranspileError::NoCompiler { .. }), "{error:?}");
}

#[test]
fn a_path_compiler_too_old_falls_through_and_the_toolchain_is_downloaded_once() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let fixture = Fixture::new();
    let old = fixture.script("old-rustc", "1.70.0");
    let search = fixture.search(old.clone(), Some(fixture.mirror(None)));
    let first = Rustc::locate_with(&fixture.settings(None), &search).unwrap();
    assert!(first.program().starts_with(fixture.toolchain_root()));

    // the archive is gone from the mirror: a second locate uses what is unpacked
    std::fs::remove_dir_all(fixture.path("dist")).unwrap();
    let second = Rustc::locate_with(&fixture.settings(None), &search).unwrap();
    assert_eq!(second.program(), first.program());
    let leftovers: Vec<_> = std::fs::read_dir(fixture.toolchain_root())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".partial") || name.ends_with(".download"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");

    // with no toolchain pinned for the host, the PATH error stands
    let unpinned = fixture.search(old, None);
    let error = Rustc::locate_with(&Settings::new(None, fixture.path("other")), &unpinned).expect_err("too old");
    assert!(matches!(error, TranspileError::CompilerTooOld { .. }), "{error:?}");
}

#[test]
fn an_archive_of_another_hash_is_refused_and_leaves_nothing() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let fixture = Fixture::new();
    let search = fixture.search(fixture.path("no-rustc"), Some(fixture.mirror(Some(&"ab".repeat(32)))));
    let error = Rustc::locate_with(&fixture.settings(None), &search).expect_err("hash mismatch");
    assert!(matches!(&error, TranspileError::HashMismatch { expected, .. } if *expected == "ab".repeat(32)), "{error:?}");
    let left: Vec<String> = std::fs::read_dir(fixture.toolchain_root())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.ends_with(".lock"))
        .collect();
    assert!(left.is_empty(), "nothing but the lock file stays: {left:?}");
}

#[test]
fn the_real_pin_names_the_distribution_server() {
    if let Some(toolchain) = Toolchain::host() {
        let rustc = toolchain.components().iter().find(|c| c.file.starts_with("rustc-")).expect("rustc archive");
        assert_eq!(
            Mirror::new(Mirror::DEFAULT).url_of(&rustc.file),
            format!("https://static.rust-lang.org/dist/rustc-{}-{}.tar.gz", Toolchain::RELEASE, toolchain.target())
        );
    }
}

// A compiler on PATH that answers with a failure is passed over for the toolchain, and a download that then fails says why
// the compiler there was not used.
#[test]
fn a_download_that_stands_in_for_a_refused_compiler_says_why_it_was_refused() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let fixture = Fixture::new();
    let on_path = fixture.path("path-rustc");
    std::fs::write(&on_path, "#!/bin/sh\necho 'error: no default toolchain is configured' >&2\nexit 1\n").unwrap();
    std::fs::set_permissions(&on_path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let search = fixture.search(on_path, Some(fixture.mirror(Some(&"ab".repeat(32)))));
    let error = Rustc::locate_with(&fixture.settings(None), &search).expect_err("neither compiler");
    let TranspileError::CompilerPassedOver { passed_over, cause } = &error else { panic!("{error:?}") };
    assert!(passed_over.contains("on PATH") && passed_over.ends_with("error: no default toolchain is configured"), "{passed_over}");
    assert!(matches!(**cause, TranspileError::HashMismatch { .. }), "{cause:?}");
    assert!(error.to_string().contains(passed_over.as_str()), "{error}");
}

// A compiler on PATH that cannot be started for a passing reason (a file still open for writing) is an error of its own,
// and nothing is downloaded.
#[test]
fn a_compiler_that_cannot_be_started_for_now_brings_no_download() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let fixture = Fixture::new();
    let busy = fixture.script("path-rustc", "1.91.0");
    let _held = std::fs::OpenOptions::new().append(true).open(&busy).expect("open for writing");
    let search = fixture.search(busy, Some(fixture.mirror(None)));
    let error = Rustc::locate_with(&fixture.settings(None), &search).expect_err("busy for good");
    assert!(matches!(error, TranspileError::CompilerNotStarted { .. }), "{error:?}");
    assert!(!fixture.toolchain_root().exists(), "nothing is downloaded");
}
