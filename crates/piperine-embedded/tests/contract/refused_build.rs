//! Builds that must fail, each beside a twin that builds: a small crate made of one file of `tests/refused/`, type-checked
//! with `cargo check` against `piperine-embedded` in a target directory of its own.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// A crate made of one source file.
pub struct SmallCrate {
    /// Its directory.
    directory: PathBuf,
}

/// What `cargo check` said of a small crate.
pub struct Checked {
    /// Whether it succeeded.
    pub passed: bool,
    /// Its diagnostics.
    pub messages: String,
}

impl SmallCrate {
    /// The crate `name` whose library is `source`, depending on `piperine-embedded` alone.
    pub fn of(name: &str, source: &str) -> SmallCrate {
        let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("refused").join(name);
        std::fs::create_dir_all(directory.join("src")).expect("the directory of the small crate");
        let embedded = env!("CARGO_MANIFEST_DIR");
        let manifest = format!(
            "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[dependencies]\n\
             piperine-embedded = {{ path = \"{embedded}\" }}\n\n[workspace]\n"
        );
        std::fs::write(directory.join("Cargo.toml"), manifest).expect("the manifest is written");
        std::fs::write(directory.join("src/lib.rs"), source).expect("the source is written");
        // The versions of the workspace's lock, so that nothing new is resolved.
        std::fs::copy(Path::new(embedded).join("../../Cargo.lock"), directory.join("Cargo.lock")).expect("the lock is copied");
        SmallCrate { directory }
    }

    /// Type-checks it, one small crate at a time, since they share one target directory.
    pub fn check(&self) -> Checked {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let output = Command::new(env!("CARGO"))
            .args(["check", "--offline", "--quiet", "--target-dir"])
            .arg(Path::new(env!("CARGO_TARGET_TMPDIR")).join("refused-target"))
            .current_dir(&self.directory)
            .output()
            .expect("cargo runs");
        Checked { passed: output.status.success(), messages: String::from_utf8_lossy(&output.stderr).into_owned() }
    }
}

#[test]
fn a_missing_capability_names_the_chip_and_the_trait() {
    let accepted = SmallCrate::of("missing-capability-accepted", include_str!("../refused/missing_capability_accepted.rs")).check();
    assert!(accepted.passed, "the twin builds:\n{}", accepted.messages);
    let refused = SmallCrate::of("missing-capability-refused", include_str!("../refused/missing_capability_refused.rs")).check();
    assert!(!refused.passed, "a firmware that asks for a watchdog does not build on a chip without one");
    let named = refused.messages.lines().any(|line| line.contains("E0277") && line.contains("Bare") && line.contains("ProvidesWatchdog"));
    assert!(named, "the error names the chip and the trait:\n{}", refused.messages);
}

#[test]
fn a_pin_without_the_function_stops_the_build_at_its_line() {
    let accepted = SmallCrate::of("pin-function-accepted", include_str!("../refused/pin_function_accepted.rs")).check();
    assert!(accepted.passed, "the twin builds:\n{}", accepted.messages);
    let source = include_str!("../refused/pin_function_refused.rs");
    let refused = SmallCrate::of("pin-function-refused", source).check();
    assert!(!refused.passed, "a constant of a pin without the function does not build");
    assert!(refused.messages.contains("pin 3 cannot be a DAC output"), "the error names the pin and the function:\n{}", refused.messages);
    // The line of `OUTPUT`, counted from 1.
    let line = source.lines().position(|line| line.starts_with("pub const OUTPUT")).expect("the constant") + 1;
    assert!(refused.messages.contains(&format!("src/lib.rs:{line}:")), "the error is at line {line}:\n{}", refused.messages);
}
