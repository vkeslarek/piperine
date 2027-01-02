//! `McuRunnerProgram`: the program `piperine-mcu` with its loader, built once per test process and placed beside the running
//! test program, where a core with `isolated: true` finds it.

use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use piperine_mcu::isolated_link::RunnerProgram;

use crate::fixture_library::McuFixtureLibrary;

/// The program an isolated firmware runs in.
pub struct McuRunnerProgram;

impl McuRunnerProgram {
    /// The program beside the running test, built and placed at the first call. A build that fails panics with cargo's output:
    /// a test of the isolated form cannot run without it.
    pub fn placed() -> PathBuf {
        static PLACED: OnceLock<PathBuf> = OnceLock::new();
        PLACED.get_or_init(|| McuRunnerProgram::place(McuRunnerProgram::build())).clone()
    }

    /// Runs `cargo build` for the program, in the target directory of the fixture libraries, and gives the file it wrote.
    fn build() -> PathBuf {
        let target = McuFixtureLibrary::target_directory();
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let output = Command::new(cargo)
            .current_dir(McuFixtureLibrary::workspace_root())
            .args(["build", "-p", "piperine-mcu", "--features", "runner", "--bin", RunnerProgram::NAME, "--offline", "--target-dir"])
            .arg(&target)
            .output()
            .unwrap_or_else(|error| panic!("cargo runs to build the runner: {error}"));
        assert!(output.status.success(), "the runner builds:\n{}", String::from_utf8_lossy(&output.stderr));
        let file = target.join("debug").join(format!("{}{}", RunnerProgram::NAME, std::env::consts::EXE_SUFFIX));
        assert!(file.is_file(), "the build of the runner wrote {}", file.display());
        file
    }

    /// Links `built` beside the running program under a name of this process, then renames it: a test program that runs at the
    /// same time finds the program whole or not at all.
    fn place(built: PathBuf) -> PathBuf {
        let running = std::env::current_exe().unwrap_or_else(|error| panic!("the running program has a file: {error}"));
        let placed = running.with_file_name(built.file_name().unwrap_or_default());
        let link = running.with_file_name(format!("{}.{}", RunnerProgram::NAME, std::process::id()));
        std::fs::hard_link(&built, &link).unwrap_or_else(|error| panic!("{} links to {}: {error}", link.display(), built.display()));
        std::fs::rename(&link, &placed).unwrap_or_else(|error| panic!("{} is placed: {error}", placed.display()));
        // Two links to one file: the rename left both, and the first has done its work.
        let _ = std::fs::remove_file(&link);
        placed
    }
}
