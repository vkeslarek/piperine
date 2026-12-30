//! Locating and running `rustc` (checks C14, C15, C17): a
//! compiler that is not there is named with how to provide one, and so is a missing linker; one below 1.85 is refused
//! with both versions; `rustc` runs directly and no `cargo` is ever called. The compilers here
//! are shell wrappers written into a temp dir.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use piperine_transpile::{TranspileError, Rustc, Settings};

/// Writing an executable and exec'ing it races with another thread's `fork` holding the write
/// descriptor (ETXTBSY); the tests here take turns.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A script standing in for the compiler, and the settings that point at it.
struct CompilerScript;

impl CompilerScript {
    fn script(path: &Path, body: &str) {
        std::fs::write(path, format!("#!/bin/sh\n{body}\n")).expect("write script");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }

    fn settings(rustc: &Path) -> Settings {
        Settings::new(Some(rustc.to_path_buf()), PathBuf::from("unused"))
    }
}

// RS-03 AC 2, IR-P2 AC 9: no compiler -> an error that names `rustc` as missing and how to provide
// it, and names no fallback.
#[test]
fn a_missing_compiler_is_named_with_how_to_provide_one() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("no-such-rustc");
    let err = Rustc::locate(&CompilerScript::settings(&missing)).expect_err("no compiler there");
    assert!(matches!(err, TranspileError::NoCompiler { .. }), "{err:?}");
    let text = err.to_string();
    assert!(text.contains("rustc"), "{text}");
    assert!(text.contains("no-such-rustc"), "names where it looked: {text}");
    assert!(text.contains("install a Rust toolchain or set PIPERINE_RUSTC"), "how to provide one: {text}");
    // the path looked at is the test's own directory, whatever its name: the rest of the text names no fallback
    assert!(!text.replace(&missing.display().to_string(), "").contains("interp"), "{text}");
}

// IR-P2 AC 9: no system linker -> an error that names the linker, where it looked and the command
// that installs it, and names no fallback.
#[test]
fn a_missing_linker_is_named_with_its_install_hint() {
    let err = TranspileError::NoLinker { looked_for: "`cc` on PATH".to_string(), hint: "sudo apt install build-essential", own_possible: false };
    let text = err.to_string();
    assert!(text.contains("system linker"), "{text}");
    assert!(text.contains("`cc` on PATH"), "names where it looked: {text}");
    assert!(text.contains("install it with `sudo apt install build-essential`"), "the install hint: {text}");
    assert!(!text.contains("interp"), "{text}");
}

// RS-03 AC 4: below 1.85 -> an error naming the version found and the version required.
#[test]
fn a_compiler_below_1_85_is_refused_with_both_versions() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("rustc");
    CompilerScript::script(&old, "printf 'rustc 1.70.0 (90c541806 2023-05-31)\\nbinary: rustc\\nrelease: 1.70.0\\n'");
    let err = Rustc::locate(&CompilerScript::settings(&old)).expect_err("1.70 is too old");
    assert_eq!(err, TranspileError::CompilerTooOld { found: "1.70.0".into(), required: "1.85" });
    let text = err.to_string();
    assert!(text.contains("1.70.0") && text.contains("1.85"), "{text}");

    // the edge: 1.85 itself, and a newer pre-release, are accepted
    CompilerScript::script(&old, "printf 'rustc 1.85.0\\nrelease: 1.85.0\\n'");
    assert!(Rustc::locate(&CompilerScript::settings(&old)).is_ok());
    CompilerScript::script(&old, "printf 'rustc 1.86.0-nightly\\nrelease: 1.86.0-nightly\\n'");
    assert!(Rustc::locate(&CompilerScript::settings(&old)).is_ok());
}

// RS-03 AC 1: a compiler still open for writing when it is first run (`ETXTBSY`, the descriptor a forked child of another thread
// holds until its `exec`) is run once the descriptor closes, not refused; one that stays busy is still named as unusable.
#[test]
fn a_compiler_still_open_for_writing_runs_once_the_writer_closes_it() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let busy = dir.path().join("rustc");
    CompilerScript::script(&busy, "printf 'rustc 1.98.0\\nrelease: 1.98.0\\n'");
    let writer = std::fs::OpenOptions::new().append(true).open(&busy).expect("open for writing");
    let closer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(writer);
    });
    let rustc = Rustc::locate(&CompilerScript::settings(&busy));
    closer.join().unwrap();
    assert!(rustc.is_ok(), "{rustc:?}");

    let _held = std::fs::OpenOptions::new().append(true).open(&busy).expect("open for writing");
    let err = Rustc::locate(&CompilerScript::settings(&busy)).expect_err("busy for good");
    assert!(matches!(&err, TranspileError::NoCompiler { looked_for } if looked_for.contains("busy")), "{err:?}");
}

// RS-03 AC 1: the compiler named is run, `cargo` is not run, not even one beside it.
#[test]
fn the_compiler_is_run_directly_and_cargo_never() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("rustc.log");
    let cargo_log = dir.path().join("cargo.log");
    // `cargo` beside the wrapper logs any call; the wrapper puts its own directory first on
    // PATH, so a `cargo` run by anything under it would be this one.
    CompilerScript::script(&dir.path().join("cargo"), &format!("echo \"$@\" >> {}", cargo_log.display()));
    let wrapper = dir.path().join("rustc");
    CompilerScript::script(
        &wrapper,
        &format!(
            "REAL=$(command -v rustc)\nPATH=\"{}:$PATH\"\necho \"$@\" stack=$RUST_MIN_STACK >> {}\nexec \"$REAL\" \"$@\"",
            dir.path().display(),
            log.display()
        ),
    );

    let rustc = Rustc::locate(&CompilerScript::settings(&wrapper)).expect("the real rustc behind the wrapper");
    assert!(rustc.version_text().contains("release: "));
    let src = dir.path().join("abi.rs");
    std::fs::write(&src, "pub fn f() -> u32 { 1 }\n").unwrap();
    let out = dir.path().join("libpiperine_abi.rlib");
    let warnings = rustc.rlib(&src, &out).expect("the rlib builds");
    assert!(out.is_file());
    assert_eq!(warnings, "", "no warning on a clean source");
    assert_eq!(rustc.invocations(), 1, "one build; `-vV` is not one");

    let calls = std::fs::read_to_string(&log).unwrap();
    assert!(calls.lines().any(|l| l.starts_with("-vV ")), "the version is asked: {calls}");
    let build = calls.lines().find(|l| l.contains("--crate-type rlib")).expect("the build call");
    for flag in ["--edition 2024", "opt-level=2", "debuginfo=0", "--cap-lints warn"] {
        assert!(build.contains(flag), "RS-Q4 flag {flag}: {build}");
    }
    assert!(build.ends_with("stack=268435456"), "the threads of a build have a stack a large device does not overflow: {build}");
    assert!(!cargo_log.exists(), "cargo was called: {:?}", std::fs::read_to_string(&cargo_log));

    // a failing build is CompileFailed with the compiler's stderr and the source's path
    std::fs::write(&src, "pub fn f( {").unwrap();
    let err = rustc.rlib(&src, &out).expect_err("bad source");
    match err {
        TranspileError::CompileFailed { stderr, source } => {
            assert!(stderr.contains("error"), "{stderr}");
            assert_eq!(source, src);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_compiler_ended_by_a_signal_is_its_own_error() {
    // the system ends a compiler that runs out of memory by a signal: the source was not refused, and the error says
    // what ended the build, how large the source is and that memory is the usual cause
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let wrapper = dir.path().join("rustc");
    CompilerScript::script(&wrapper, "if [ \"$1\" = \"-vV\" ]; then exec rustc -vV; fi\nkill -9 $$");
    let rustc = Rustc::locate(&CompilerScript::settings(&wrapper)).expect("the stand-in answers `-vV`");
    let src = dir.path().join("abi.rs");
    std::fs::write(&src, "pub fn f() -> u32 { 1 }\n").unwrap();
    let err = rustc.rlib(&src, &dir.path().join("libpiperine_abi.rlib")).expect_err("ended by a signal");
    let TranspileError::CompilerKilled { signal, source, bytes } = &err else { panic!("{err:?}") };
    assert_eq!((*signal, source.as_path(), *bytes), (9, src.as_path(), 24));
    let text = err.to_string();
    assert!(text.contains("signal 9") && text.contains("24 bytes") && text.contains("memory"), "{text}");
    assert!(!text.contains("defect") && !text.contains("refused"), "{text}");
}
