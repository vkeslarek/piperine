//! `McuFixtureLibrary`: the file of a fixture library, built once per test process (planning decision 1). Each library
//! is an `[[example]]` of this package with `crate-type = ["cdylib"]`; the first request for a name runs
//! `cargo build -p piperine-mcu-fixtures --example <name> --offline --target-dir <target>/mcu-fixtures`, in a target
//! directory of its own so no lock is shared with the running `cargo test`, and later requests return the same file.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

/// The fixture libraries built in this process, by name, and how many builds ran.
#[derive(Default)]
struct BuiltLibraries {
    /// The file of each library built, by its example name.
    files: HashMap<String, PathBuf>,
    /// The number of `cargo build` runs this process made, by example name.
    builds: HashMap<String, usize>,
}

/// The file of a fixture library, built on its first request.
pub struct McuFixtureLibrary;

impl McuFixtureLibrary {
    /// The library `cosim_good`: the device of `McuIo`'s shape alone.
    pub const GOOD: &'static str = "cosim_good";
    /// The library `cosim_devices`: every device type, that one and each mismatch device.
    pub const DEVICES: &'static str = "cosim_devices";
    /// The library `cosim_no_entry`: no `piperine_abi_1`.
    pub const NO_ENTRY: &'static str = "cosim_no_entry";
    /// The library `cosim_stale_revision`: a build string naming the revision after this one.
    pub const STALE_REVISION: &'static str = "cosim_stale_revision";
    /// The library `cosim_small_size`: a `Library.size` under the `Library` a loader reads.
    pub const SMALL_SIZE: &'static str = "cosim_small_size";
    /// The library `cosim_newer_minor`: a `Library.minor` newer than this crate's.
    pub const NEWER_MINOR: &'static str = "cosim_newer_minor";

    /// The built file of the library `name` (an example of this package), built once per process. A build that fails
    /// panics with cargo's output: the fixture is broken, and a test of it cannot run.
    pub fn path(name: &str) -> PathBuf {
        let mut built = Self::built().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(file) = built.files.get(name) {
            return file.clone();
        }
        let file = Self::build(name);
        *built.builds.entry(name.to_string()).or_default() += 1;
        built.files.insert(name.to_string(), file.clone());
        file
    }

    /// The libraries built so far in this process.
    fn built() -> &'static Mutex<BuiltLibraries> {
        static BUILT: OnceLock<Mutex<BuiltLibraries>> = OnceLock::new();
        BUILT.get_or_init(|| Mutex::new(BuiltLibraries::default()))
    }

    /// Runs `cargo build` for the example `name` and returns the file it wrote.
    fn build(name: &str) -> PathBuf {
        let target = Self::target_directory();
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let output = Command::new(cargo)
            .current_dir(Self::workspace_root())
            .args(["build", "-p", "piperine-mcu-fixtures", "--example", name, "--offline", "--target-dir"])
            .arg(&target)
            .output()
            .unwrap_or_else(|error| panic!("cargo runs to build the fixture library {name}: {error}"));
        assert!(output.status.success(), "the fixture library {name} builds:\n{}", String::from_utf8_lossy(&output.stderr));
        let file = target.join("debug").join("examples").join(format!("{}{name}{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX));
        assert!(file.is_file(), "the build of {name} wrote {}", file.display());
        file
    }

    /// The root of the workspace, two directories above this crate.
    fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// `<target>/mcu-fixtures`, where `<target>` is `CARGO_TARGET_DIR` when set, else `target` under the workspace
    /// root (cargo's default). The path never derives from the test binary, which cargo may place in a per-crate
    /// directory, so every consumer shares one fixture directory.
    fn target_directory() -> PathBuf {
        let target = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).unwrap_or_else(|| Self::workspace_root().join("target"));
        target.join("mcu-fixtures")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl McuFixtureLibrary {
        /// How many builds ran for the library `name`.
        fn builds_of(name: &str) -> usize {
            Self::built().lock().expect("no test panicked holding the lock").builds.get(name).copied().unwrap_or(0)
        }
    }

    #[test]
    fn path_builds_each_library_once() {
        let first = McuFixtureLibrary::path(McuFixtureLibrary::GOOD);
        assert!(first.is_file(), "{} is a file", first.display());
        let built_at = std::fs::metadata(&first).and_then(|metadata| metadata.modified()).expect("the file has a modification time");
        let builds = McuFixtureLibrary::builds_of(McuFixtureLibrary::GOOD);
        let second = McuFixtureLibrary::path(McuFixtureLibrary::GOOD);
        assert_eq!(second, first, "a second request returns the same file");
        assert_eq!(McuFixtureLibrary::builds_of(McuFixtureLibrary::GOOD), builds, "a second request does not rebuild");
        let modified = std::fs::metadata(&second).and_then(|metadata| metadata.modified()).expect("the file has a modification time");
        assert_eq!(modified, built_at, "the file was not written again");
    }

    #[test]
    fn every_library_builds() {
        for name in [McuFixtureLibrary::GOOD, McuFixtureLibrary::DEVICES, McuFixtureLibrary::NO_ENTRY, McuFixtureLibrary::STALE_REVISION, McuFixtureLibrary::SMALL_SIZE, McuFixtureLibrary::NEWER_MINOR] {
            assert!(McuFixtureLibrary::path(name).is_file(), "{name} builds to a file");
        }
    }
}
