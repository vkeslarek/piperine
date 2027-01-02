//! Finding the compiler and running it (design "Rustc"). `rustc` is run directly
//! and `cargo` never; the flags are fixed so the cache key can name them.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::error::TranspileError;
use crate::linker::{Linker, LinkerSearch, StandIns};
use crate::settings::{Mirror, Settings};
use crate::spawn_gate::SpawnGate;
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
    /// Where the system's linker is looked for.
    pub linker: LinkerSearch,
}

impl CompilerSearch {
    /// The search this process uses: `rustc` on `PATH`, the toolchain pinned for this host and the
    /// mirror `PIPERINE_TOOLCHAIN_MIRROR` names.
    pub fn from_environment() -> CompilerSearch {
        CompilerSearch { on_path: PathBuf::from("rustc"), toolchain: Toolchain::host(), mirror: Mirror::from_environment(), linker: LinkerSearch::from_environment() }
    }
}

/// Why a compiler that was looked for cannot be used.
enum CompilerRejection {
    /// No program is there.
    Absent(TranspileError),
    /// A program is there and is no compiler Piperine can use, as long as nothing changes on the machine.
    Refused {
        /// The refusal, as the caller gets it when nothing stands in for the compiler.
        error: TranspileError,
        /// Why, in the words of a message that goes on to say what stands in.
        reason: String,
    },
    /// A program is there and could not be run to its end for a reason that may pass.
    NotStarted(TranspileError),
}

impl CompilerRejection {
    /// The error of a compiler nothing stands in for.
    fn error(self) -> TranspileError {
        match self {
            CompilerRejection::Absent(error) | CompilerRejection::Refused { error, .. } | CompilerRejection::NotStarted(error) => error,
        }
    }
}

/// A located compiler of an accepted version.
#[derive(Debug)]
pub struct Rustc {
    program: PathBuf,
    version_text: String,
    linker: Linker,
    builds: AtomicU32,
}

impl Rustc {
    /// The first release with edition 2024.
    pub const MINIMUM: &'static str = "1.85";

    /// The flags of every build: edition 2024, optimized, no debug information (the line tables of a compact model cost
    /// more than a third of its build; a panic still names its line of the generated source), lints capped so a newer
    /// compiler never breaks a user's build. They are part of the cache key.
    pub const FLAGS: &'static [&'static str] =
        &["--edition", "2024", "-C", "opt-level=2", "-C", "debuginfo=0", "--cap-lints", "warn"];

    /// The stack of the compiler's threads, in bytes: 256 MiB, reserved and not held. The branches of a body nest the scopes of
    /// its debug information, which LLVM walks by recursion: a transistor of a few thousand lines overflows the default 8 MiB.
    const STACK_BYTES: &'static str = "268435456";

    /// The compiler to build with, first found of: the one `settings` names (`PIPERINE_RUSTC`),
    /// `rustc` on `PATH`, the pinned toolchain downloaded on first use into the cache's
    /// `toolchain/` (see [`CompilerSearch`]). A named compiler is used or refused, never passed
    /// over: one that cannot be run is `TranspileError::NoCompiler`, one below [`Rustc::MINIMUM`]
    /// `TranspileError::CompilerTooOld`. A `PATH` compiler that is missing, too old or not usable as it is (it cannot be
    /// run, or `-vV` exits with a failure) falls through to the pinned toolchain, and the download and its failure say
    /// why one that is there was passed over ([`TranspileError::CompilerPassedOver`]); on a host none is pinned for, its
    /// error stands. One that is there and could not be started for a reason that may pass (no memory, no process or
    /// descriptor to spare, a file still being written, ended by a signal) is `TranspileError::CompilerNotStarted`, and
    /// nothing is downloaded. That a linker will be
    /// there is checked first ([`Linker::expect`]), so nothing is downloaded that could not link;
    /// the compiler's own linker is then looked for in its sysroot and its stand-ins are made.
    pub fn locate(settings: &Settings) -> Result<Rustc, TranspileError> {
        Rustc::locate_with(settings, &CompilerSearch::from_environment())
    }

    /// [`Rustc::locate`] with the `PATH` program, the pinned toolchain and its mirror given.
    pub fn locate_with(settings: &Settings, search: &CompilerSearch) -> Result<Rustc, TranspileError> {
        let expected = Linker::expect(settings, &search.linker)?;
        let mut rustc = Rustc::find(settings, search)?;
        rustc.linker = Linker::settle(expected, settings, &search.linker, || rustc.sysroot())?;
        if let Linker::Own(own) = &rustc.linker
            && let Some(stand_ins) = &own.stand_ins
        {
            StandIns::of_this_process(stand_ins.clone())?.make()?;
        }
        Ok(rustc)
    }

    /// The compiler of [`Rustc::locate`], its linker not yet settled.
    fn find(settings: &Settings, search: &CompilerSearch) -> Result<Rustc, TranspileError> {
        if let Some(path) = &settings.rustc {
            return Rustc::probe(path, &format!("PIPERINE_RUSTC={}", path.display())).map_err(CompilerRejection::error);
        }
        let (error, passed_over) = match Rustc::probe(&search.on_path, &format!("`{}` on PATH", search.on_path.display())) {
            Ok(rustc) => return Ok(rustc),
            Err(CompilerRejection::NotStarted(error)) => return Err(error),
            Err(CompilerRejection::Absent(error)) => (error, None),
            Err(CompilerRejection::Refused { error, reason }) => (error, Some(reason)),
        };
        let Some(toolchain) = &search.toolchain else { return Err(error) };
        let root = settings.cache.join("toolchain");
        let program = toolchain.provision(&root, &search.mirror, passed_over.as_deref()).map_err(|cause| match passed_over {
            Some(passed_over) => TranspileError::CompilerPassedOver { passed_over, cause: Box::new(cause) },
            None => cause,
        })?;
        Rustc::probe(&program, &format!("the provisioned Rust {} at {}", toolchain.release(), program.display())).map_err(CompilerRejection::error)
    }

    /// `program -vV`, accepted when it runs and is at least [`Rustc::MINIMUM`].
    fn probe(program: &Path, looked_for: &str) -> Result<Rustc, CompilerRejection> {
        let not_started = |cause: String| CompilerRejection::NotStarted(TranspileError::CompilerNotStarted { looked_for: looked_for.to_string(), cause });
        let refused = |why: String| {
            let reason = format!("{looked_for}: {why}");
            CompilerRejection::Refused { error: TranspileError::NoCompiler { looked_for: reason.clone() }, reason }
        };
        let output = match Rustc::version_output(program) {
            Ok(output) => output,
            Err(error) if Rustc::may_pass(&error) => return Err(not_started(error.to_string())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(CompilerRejection::Absent(TranspileError::NoCompiler { looked_for: format!("{looked_for}: {error}") }));
            }
            Err(error) => return Err(refused(error.to_string())),
        };
        if let Some(signal) = Rustc::ending_signal(output.status) {
            return Err(not_started(format!("`-vV` was ended by signal {signal}")));
        }
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            let said = said.lines().find(|line| !line.trim().is_empty()).map_or_else(String::new, |line| format!(": {}", line.trim()));
            return Err(refused(format!("`-vV` exited with {}{said}", output.status)));
        }
        let version_text = String::from_utf8_lossy(&output.stdout).into_owned();
        let release = version_text
            .lines()
            .find_map(|l| l.strip_prefix("release: "))
            .map(str::trim)
            .unwrap_or("unknown")
            .to_string();
        if !Rustc::accepts(&release) {
            let reason = format!("{looked_for}: it is Rust {release}, and Piperine needs {} or newer", Rustc::MINIMUM);
            return Err(CompilerRejection::Refused { error: TranspileError::CompilerTooOld { found: release, required: Rustc::MINIMUM }, reason });
        }
        Ok(Rustc { program: program.to_path_buf(), version_text, linker: Linker::Cc, builds: AtomicU32::new(0) })
    }

    /// Whether a start that failed with `error` may succeed with nothing changed but the moment: the system was short of
    /// memory, processes or descriptors, or the file was still open for writing.
    fn may_pass(error: &std::io::Error) -> bool {
        use std::io::ErrorKind::{ExecutableFileBusy, Interrupted, OutOfMemory, ResourceBusy, WouldBlock};
        // Unix's `ENFILE` and `EMFILE`, which have no kind of their own
        matches!(error.kind(), ExecutableFileBusy | Interrupted | OutOfMemory | ResourceBusy | WouldBlock) || (cfg!(unix) && matches!(error.raw_os_error(), Some(23 | 24)))
    }

    /// How many times [`Rustc::version_output`] starts a program that could not be started for a passing reason before it
    /// reports the error.
    const BUSY_ATTEMPTS: u32 = 200;

    /// How long [`Rustc::version_output`] waits before it starts such a program again.
    const BUSY_WAIT: std::time::Duration = std::time::Duration::from_millis(10);

    /// The output of `program -vV`, the first run of a compiler this process may have just written (a provisioned
    /// toolchain, a test's stand-in). A thread that forks while the file is open for writing gives its child a copy of the
    /// write descriptor, which the child keeps until its own `exec` closes it (every descriptor Rust opens is close-on-exec);
    /// while any copy is open the kernel refuses to run the file (`ETXTBSY`, [`std::io::ErrorKind::ExecutableFileBusy`]),
    /// whatever its name, so moving the file into place does not help. The copies close within the fork-to-exec time of the
    /// children and none can appear after the writer closed its own, so the run is started again, up to
    /// [`Rustc::BUSY_ATTEMPTS`] times [`Rustc::BUSY_WAIT`] apart; once it starts, no later run can find the file busy.
    /// Every other reason that may pass ([`Rustc::may_pass`]) is waited out the same way.
    fn version_output(program: &Path) -> std::io::Result<std::process::Output> {
        let mut attempt = 1;
        loop {
            match SpawnGate::output(Command::new(program).arg("-vV")) {
                Err(e) if Rustc::may_pass(&e) && attempt < Rustc::BUSY_ATTEMPTS => {
                    attempt += 1;
                    std::thread::sleep(Rustc::BUSY_WAIT);
                }
                other => return other,
            }
        }
    }

    /// The compiler this runs.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// What links the `cdylib`s this builds.
    pub fn linker(&self) -> &Linker {
        &self.linker
    }

    /// The compiler's sysroot (`--print sysroot`), where its own linker is.
    fn sysroot(&self) -> Result<PathBuf, TranspileError> {
        let failed = |cause: String| TranspileError::NoCompiler { looked_for: format!("{} --print sysroot: {cause}", self.program.display()) };
        let output = SpawnGate::output(Command::new(&self.program).args(["--print", "sysroot"])).map_err(|error| failed(error.to_string()))?;
        if !output.status.success() {
            return Err(failed(format!("exited with {}", output.status)));
        }
        Ok(PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()))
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
        self.build(src, out, &["--crate-type", "rlib", "--crate-name", "piperine_abi"], &[])
    }

    /// Builds the runtime crate `src` (`Runtime::CRATE_ROOT`) into the `rlib` `out`, linking `abi`, built by
    /// [`Rustc::rlib`]; the compiler's standard error on success.
    pub fn runtime_rlib(&self, src: &Path, abi: &Path, out: &Path) -> Result<String, TranspileError> {
        self.build(src, out, &["--crate-type", "rlib", "--crate-name", "piperine_runtime"], &[("piperine_abi", abi)])
    }

    /// Builds the source `src`, which names no runtime, into the `cdylib` `out`, linking the `rlib` built by
    /// [`Rustc::rlib`] as `piperine_abi`; the compiler's standard error on success.
    pub fn cdylib(&self, src: &Path, extern_abi: &Path, out: &Path) -> Result<String, TranspileError> {
        self.build(src, out, &["--crate-type", "cdylib", "--crate-name", "design"], &[("piperine_abi", extern_abi)])
    }

    /// Builds the design `src` into the `cdylib` `out`, linking `abi` and `runtime`, the `rlib`s of [`Rustc::rlib`] and
    /// [`Rustc::runtime_rlib`]; the compiler's standard error on success.
    pub fn design_cdylib(&self, src: &Path, abi: &Path, runtime: &Path, out: &Path) -> Result<String, TranspileError> {
        let externs = [("piperine_abi", abi), ("piperine_runtime", runtime)];
        self.build(src, out, &["--crate-type", "cdylib", "--crate-name", "design"], &externs)
    }

    /// How many builds this compiler has run; `-vV` is not one.
    pub fn invocations(&self) -> u32 {
        self.builds.load(Ordering::SeqCst)
    }

    /// The signal that ended a process of this `status`; `None` for one that exited.
    #[cfg(unix)]
    fn ending_signal(status: ExitStatus) -> Option<i32> {
        std::os::unix::process::ExitStatusExt::signal(&status)
    }

    /// The signal that ended a process of this `status`: none on a system without signals.
    #[cfg(not(unix))]
    fn ending_signal(_status: ExitStatus) -> Option<i32> {
        None
    }

    /// Runs the compiler for the requested library kind and returns its standard error on success.
    fn build(&self, src: &Path, out: &Path, kind: &[&str], externs: &[(&str, &Path)]) -> Result<String, TranspileError> {
        self.builds.fetch_add(1, Ordering::SeqCst);
        let mut command = Command::new(&self.program);
        command.env("RUST_MIN_STACK", Rustc::STACK_BYTES).args(Rustc::FLAGS).args(kind);
        for (name, rlib) in externs {
            command.arg("--extern").arg(format!("{name}={}", rlib.display()));
            if let Some(dir) = rlib.parent() {
                command.arg("-L").arg(format!("dependency={}", dir.display()));
            }
        }
        if kind.contains(&"cdylib") {
            command.args(self.linker.arguments());
        }
        command.arg(src).arg("-o").arg(out);
        let output = SpawnGate::output(&mut command)
            .map_err(|e| TranspileError::NoCompiler { looked_for: format!("{}: {e}", self.program.display()) })?;
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if output.status.success() {
            Ok(stderr)
        } else if let Some(signal) = Rustc::ending_signal(output.status) {
            let bytes = std::fs::metadata(src).map_or(0, |metadata| metadata.len());
            Err(TranspileError::CompilerKilled { signal, source: src.to_path_buf(), bytes })
        } else {
            Err(TranspileError::CompileFailed { stderr, source: src.to_path_buf() })
        }
    }
}
