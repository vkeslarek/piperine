//! Finding the compiler and running it (design "Rustc"; RS-03, RS-Q4). `rustc` is run directly
//! and `cargo` never; the flags are fixed so the cache key can name them.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::error::TranspileError;
use crate::linker::Linker;
use crate::settings::{Mirror, Settings};
use crate::toolchain::Toolchain;

/// Where [`Rustc::locate_with`] looks when `PIPERINE_RUSTC` is unset: the `PATH` program, then
/// the pinned `toolchain` (none on an unsupported host) fetched from `mirror`.
#[derive(Clone, Debug)]
pub struct CompilerSearch {
    /// The compiler program to probe on the path.
    pub on_path: PathBuf,
    /// The pinned toolchain to provision if the path compiler is unusable.
    pub toolchain: Option<Toolchain>,
    /// The source of the pinned toolchain archives.
    pub mirror: Mirror,
}

impl CompilerSearch {
    /// The search this process uses: `rustc` on `PATH`, the toolchain pinned for this host and the
    /// mirror `PIPERINE_TOOLCHAIN_MIRROR` names.
    pub fn from_environment() -> CompilerSearch {
        CompilerSearch { on_path: PathBuf::from("rustc"), toolchain: Toolchain::host(), mirror: Mirror::from_environment() }
    }
}

/// A located compiler of an accepted version.
#[derive(Debug)]
pub struct Rustc {
    program: PathBuf,
    version_text: String,
    builds: AtomicU32,
}

impl Rustc {
    /// The first release with edition 2024 (RS-Q4, RS-03 AC 4).
    pub const MINIMUM: &'static str = "1.85";

    /// The flags of every build (RS-Q4): edition 2024, optimized, line tables kept so a
    /// backtrace names the generated source, lints capped so a newer compiler never breaks a
    /// user's build. They are part of the cache key.
    pub const FLAGS: &'static [&'static str] =
        &["--edition", "2024", "-C", "opt-level=2", "-C", "debuginfo=1", "--cap-lints", "warn"];

    /// The compiler to build with, first found of: the one `settings` names (`PIPERINE_RUSTC`),
    /// `rustc` on `PATH`, the pinned toolchain downloaded on first use into the cache's
    /// `toolchain/` (see [`CompilerSearch`]). A named compiler is used or refused, never passed
    /// over: one that cannot be run is `TranspileError::NoCompiler`, one below [`Rustc::MINIMUM`]
    /// `TranspileError::CompilerTooOld`. A `PATH` compiler that is missing or too old falls through to the
    /// pinned toolchain; on a host none is pinned for, its error stands. The system linker is
    /// checked first (`TranspileError::NoLinker`), so nothing is downloaded that could not link.
    pub fn locate(settings: &Settings) -> Result<Rustc, TranspileError> {
        Rustc::locate_with(settings, &CompilerSearch::from_environment())
    }

    /// [`Rustc::locate`] with the `PATH` program, the pinned toolchain and its mirror given.
    pub fn locate_with(settings: &Settings, search: &CompilerSearch) -> Result<Rustc, TranspileError> {
        Linker::require()?;
        if let Some(path) = &settings.rustc {
            return Rustc::probe(path, &format!("PIPERINE_RUSTC={}", path.display()));
        }
        let on_path = Rustc::probe(&search.on_path, &format!("`{}` on PATH", search.on_path.display()));
        match (on_path, &search.toolchain) {
            (Ok(rustc), _) => Ok(rustc),
            (Err(error), None) => Err(error),
            (Err(_), Some(toolchain)) => {
                let root = settings.cache.join("toolchain");
                let program = toolchain.provision(&root, &search.mirror)?;
                Rustc::probe(&program, &format!("the provisioned Rust {} at {}", toolchain.release(), program.display()))
            }
        }
    }

    /// `program -vV`, accepted when it runs and is at least [`Rustc::MINIMUM`].
    fn probe(program: &Path, looked_for: &str) -> Result<Rustc, TranspileError> {
        let output = Command::new(program)
            .arg("-vV")
            .output()
            .map_err(|e| TranspileError::NoCompiler { looked_for: format!("{looked_for}: {e}") })?;
        if !output.status.success() {
            return Err(TranspileError::NoCompiler { looked_for: format!("{looked_for}: `-vV` exited with {}", output.status) });
        }
        let version_text = String::from_utf8_lossy(&output.stdout).into_owned();
        let release = version_text
            .lines()
            .find_map(|l| l.strip_prefix("release: "))
            .map(str::trim)
            .unwrap_or("unknown")
            .to_string();
        if !Rustc::accepts(&release) {
            return Err(TranspileError::CompilerTooOld { found: release, required: Rustc::MINIMUM });
        }
        Ok(Rustc { program: program.to_path_buf(), version_text, builds: AtomicU32::new(0) })
    }

    /// The compiler this runs.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Whether `release` (`1.98.0`, `1.86.0-nightly`) is at least [`Rustc::MINIMUM`].
    fn accepts(release: &str) -> bool {
        let mut parts = release.split('.').map(|p| p.split('-').next().unwrap_or("").parse::<u32>());
        let (Some(Ok(major)), Some(Ok(minor))) = (parts.next(), parts.next()) else { return false };
        (major, minor) >= (1, 85)
    }

    /// The output of `rustc -vV`, whole: it is part of the cache key.
    pub fn version_text(&self) -> &str {
        &self.version_text
    }

    /// Builds the `piperine_abi` library from `src` (its `lib.rs`) into `out`; the compiler's
    /// standard error, which holds any warning, on success.
    pub fn rlib(&self, src: &Path, out: &Path) -> Result<String, TranspileError> {
        self.build(src, out, &["--crate-type", "rlib", "--crate-name", "piperine_abi"], None)
    }

    /// Builds the design `src` into the `cdylib` `out`, linking the `rlib` built by
    /// [`Rustc::rlib`] as `piperine_abi`; the compiler's standard error on success.
    pub fn cdylib(&self, src: &Path, extern_abi: &Path, out: &Path) -> Result<String, TranspileError> {
        self.build(src, out, &["--crate-type", "cdylib", "--crate-name", "design"], Some(extern_abi))
    }

    /// How many builds this compiler has run; `-vV` is not one.
    pub fn invocations(&self) -> u32 {
        self.builds.load(Ordering::SeqCst)
    }

    /// Runs the compiler for the requested library kind and returns its standard error on success.
    fn build(&self, src: &Path, out: &Path, kind: &[&str], extern_abi: Option<&Path>) -> Result<String, TranspileError> {
        self.builds.fetch_add(1, Ordering::SeqCst);
        let mut command = Command::new(&self.program);
        command.args(Rustc::FLAGS).args(kind);
        if let Some(rlib) = extern_abi {
            command.arg("--extern").arg(format!("piperine_abi={}", rlib.display()));
            if let Some(dir) = rlib.parent() {
                command.arg("-L").arg(format!("dependency={}", dir.display()));
            }
        }
        command.arg(src).arg("-o").arg(out);
        let output = command
            .output()
            .map_err(|e| TranspileError::NoCompiler { looked_for: format!("{}: {e}", self.program.display()) })?;
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if output.status.success() {
            Ok(stderr)
        } else {
            Err(TranspileError::CompileFailed { stderr, source: src.to_path_buf() })
        }
    }
}
