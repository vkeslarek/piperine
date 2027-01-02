//! Every way a transpilation, a build or a load fails (design "Data Models"), each naming what
//! the user acts on: the IR item, the form, the compiler, the directory or the file.

use std::fmt;
use std::path::PathBuf;

use piperine_ir::{Broken, IrOrigin};
use piperine_plan::PlanError;

use crate::linker::{Linker, LinkerChoice, LinkerHost};

/// A failure to print, compile, cache, load, or configure a transpiled design.
#[derive(Debug, Clone, PartialEq)]
pub enum TranspileError {
    /// The `Ir` fails `check()`: its entries, each naming an item and its origin.
    Rejected(Vec<Broken>),
    /// A form with no Rust lowering, found while printing.
    Unsupported {
        /// The form that cannot be lowered.
        form: String,
        /// The IR item containing the form.
        path: String,
        /// The source location of the item.
        origin: IrOrigin,
    },
    /// A sound body a build with gradients cannot differentiate (LRM §23.3, `P0010`).
    WithoutGradient {
        /// The body, and what keeps it from being differentiated.
        refused: PlanError,
        /// The source location of the body.
        origin: IrOrigin,
    },
    /// No compiler where `PIPERINE_RUSTC` or `PATH` says, and none can be provisioned.
    NoCompiler {
        /// The compiler search or invocation that failed.
        looked_for: String,
    },
    /// A compiler is there and could not be started, for a reason that may pass; nothing stands in for it.
    CompilerNotStarted {
        /// Which compiler it is.
        looked_for: String,
        /// Why it did not start.
        cause: String,
    },
    /// The compiler on `PATH` could not be used, and the download that was to stand in for it failed.
    CompilerPassedOver {
        /// Why the compiler on `PATH` was not used.
        passed_over: String,
        /// Why the download failed.
        cause: Box<TranspileError>,
    },
    /// The located compiler is older than the minimum supported release.
    CompilerTooOld {
        /// The compiler release found.
        found: String,
        /// The minimum supported release.
        required: &'static str,
    },
    /// The system linker `rustc` drives is missing; `hint` installs it.
    NoLinker {
        /// The linker search that failed.
        looked_for: String,
        /// A command suggesting how to install the linker.
        hint: &'static str,
    },
    /// The system linker is there and fails; `said` is how it ended and its last lines, `other_way` what else would do
    /// (empty where nothing else would) and `hint` what installs it again.
    LinkerFails {
        /// The exit status and the last lines of the linker.
        said: String,
        /// The other way out, with its separator.
        other_way: String,
        /// A command suggesting how to install the linker.
        hint: &'static str,
    },
    /// The pinned toolchain could not be placed in `directory`.
    Toolchain {
        /// The directory where provisioning failed.
        directory: PathBuf,
        /// The underlying provisioning failure.
        cause: String,
    },
    /// A toolchain archive could not be downloaded.
    Download {
        /// The archive URL.
        url: String,
        /// The underlying download failure.
        cause: String,
    },
    /// A downloaded archive is not the one pinned: it is removed, never unpacked.
    HashMismatch {
        /// The downloaded archive.
        file: PathBuf,
        /// The pinned SHA-256.
        expected: String,
        /// The SHA-256 of the downloaded bytes.
        found: String,
    },
    /// A toolchain archive could not be unpacked.
    Unpack {
        /// The archive being unpacked.
        file: PathBuf,
        /// The underlying unpacking failure.
        cause: String,
    },
    /// The compiler refused generated source, a transpiler defect, or could not link what it made of it; the source is
    /// kept on disk.
    CompileFailed {
        /// The compiler's standard error.
        stderr: String,
        /// The retained generated source.
        source: PathBuf,
    },
    /// The system ended the compiler by a signal before it answered: nothing says the source is wrong.
    CompilerKilled {
        /// The signal that ended it.
        signal: i32,
        /// The retained generated source.
        source: PathBuf,
        /// The size of that source.
        bytes: u64,
    },
    /// A cache directory or its contents could not be used.
    Cache {
        /// The affected cache directory.
        directory: PathBuf,
        /// The underlying cache failure.
        cause: String,
    },
    /// The design could not be walked to key the cache: a transpiler defect.
    Digest(String),
    /// A compiled library could not be loaded.
    Load {
        /// The library being loaded.
        file: PathBuf,
        /// The underlying load failure.
        cause: String,
    },
    /// A loaded module's shape differs from the plan's: a transpiler defect.
    ShapeMismatch {
        /// The body whose compiled shape differs.
        body: String,
        /// The first differing entry and its values.
        entry: String,
    },
    /// The library of an external module could not be opened (`E0372`) or does not match the module's interface
    /// (`E0373`): Part III §8.5.9 and §8.5.11.
    External {
        /// The language's code of the failure: `E0372` or `E0373`.
        code: &'static str,
        /// The extern module's name.
        module: String,
        /// Where the module's link is written.
        origin: IrOrigin,
        /// The library's resolved path.
        path: PathBuf,
        /// What failed.
        cause: String,
    },
    /// A compiler setting is missing or invalid.
    Setting {
        /// The setting's name.
        name: &'static str,
        /// The value supplied, or an empty string when absent.
        value: String,
        /// The accepted value or how to provide a default.
        valid: &'static str,
    },
}

impl TranspileError {
    /// Writes that a compiler that is there did not start, and that nothing stood in for it.
    fn write_not_started(f: &mut fmt::Formatter<'_>, looked_for: &str, cause: &str) -> fmt::Result {
        write!(
            f,
            "`rustc` is there and could not be started ({looked_for}: {cause}); nothing was downloaded; run again, or set \
             PIPERINE_RUSTC"
        )
    }

    /// Writes why nothing can link: what was looked for and the command that installs it, or, with no `hint`, the refusal
    /// alone.
    fn write_no_linker(f: &mut fmt::Formatter<'_>, looked_for: &str, hint: &str) -> fmt::Result {
        if hint.is_empty() {
            return write!(f, "Piperine cannot link: {looked_for}");
        }
        write!(f, "Piperine needs the system linker and none was found (looked for {looked_for}); install it with `{hint}`")
    }

    /// Writes what a `CompileFailed` says: a link that failed is the machine's matter, not the source's, and where the
    /// system's linker failed the compiler's own may link.
    fn write_refused(f: &mut fmt::Formatter<'_>, stderr: &str, source: &std::path::Path) -> fmt::Result {
        if !stderr.contains("error: linking with `") {
            return write!(f, "rustc refused the generated source {} (a transpiler defect):\n{stderr}", source.display());
        }
        write!(f, "the linker failed on the library of {}", source.display())?;
        if stderr.contains("error: linking with `cc` failed") && LinkerHost::current().own_target().is_ok() {
            write!(
                f,
                "; the C toolchain of this machine may be incomplete: install the whole of it ({}), or set `{}=own` to link with the compiler's own linker",
                Linker::INSTALL,
                LinkerChoice::SETTING
            )?;
        }
        write!(f, ":\n{stderr}")
    }

    /// Writes what a `CompilerKilled` says.
    fn write_killed(f: &mut fmt::Formatter<'_>, signal: i32, source: &std::path::Path, bytes: u64) -> fmt::Result {
        write!(
            f,
            "rustc was ended by signal {signal} while it built the generated source {} ({bytes} bytes); the usual cause is that the memory ran out, of the machine or of the limit on this process",
            source.display()
        )
    }
}

impl fmt::Display for TranspileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = |o: &IrOrigin| format!("{}:{}:{}", o.file, o.line, o.column);
        match self {
            TranspileError::Rejected(entries) => {
                write!(f, "the IR fails check() with {} entries", entries.len())?;
                for e in entries {
                    write!(f, "\n  {} @ {}: {}", e.item, at(&e.origin), e.what)?;
                }
                Ok(())
            }
            TranspileError::Unsupported { form, path, origin } => {
                write!(f, "`{form}` has no Rust lowering yet: {path} @ {}", at(origin))
            }
            TranspileError::WithoutGradient { refused, origin } => write!(f, "{refused} @ {}", at(origin)),
            TranspileError::NoCompiler { looked_for } => write!(
                f,
                "Piperine needs `rustc` and none was found (looked for {looked_for}); install a Rust toolchain or \
                 set PIPERINE_RUSTC"
            ),
            TranspileError::CompilerNotStarted { looked_for, cause } => TranspileError::write_not_started(f, looked_for, cause),
            TranspileError::CompilerPassedOver { passed_over, cause } => write!(f, "{cause}\nthe compiler on PATH was not used: {passed_over}"),
            TranspileError::CompilerTooOld { found, required } => {
                write!(f, "`rustc` {found} is too old: Piperine needs {required} or newer")
            }
            TranspileError::NoLinker { looked_for, hint } => TranspileError::write_no_linker(f, looked_for, hint),
            TranspileError::LinkerFails { said, other_way, hint } => write!(
                f,
                "Piperine needs the system linker and the `cc` on PATH fails (`cc --version`); install it again with `{hint}`{other_way}. `cc` ended with {said}"
            ),
            TranspileError::Toolchain { directory, cause } => {
                write!(f, "the Rust toolchain cannot be provisioned in {}: {cause}", directory.display())
            }
            TranspileError::Download { url, cause } => write!(
                f,
                "cannot download {url}: {cause}; set PIPERINE_TOOLCHAIN_MIRROR to a reachable mirror, or install a Rust \
                 toolchain or set PIPERINE_RUSTC"
            ),
            TranspileError::HashMismatch { file, expected, found } => write!(
                f,
                "the downloaded {} has SHA-256 {found}, not the pinned {expected}; it was removed and nothing was unpacked",
                file.display()
            ),
            TranspileError::Unpack { file, cause } => write!(f, "cannot unpack {}: {cause}", file.display()),
            TranspileError::CompileFailed { stderr, source } => {
                TranspileError::write_refused(f, stderr, source)
            }
            TranspileError::CompilerKilled { signal, source, bytes } => TranspileError::write_killed(f, *signal, source, *bytes),
            TranspileError::Cache { directory: dir, cause } => write!(f, "the cache directory {} cannot be used: {cause}", dir.display()),
            TranspileError::Digest(cause) => write!(f, "the design cannot be keyed (a transpiler defect): {cause}"),
            TranspileError::Load { file, cause } => write!(f, "the library {} cannot be loaded: {cause}", file.display()),
            TranspileError::ShapeMismatch { body, entry } => {
                write!(f, "the compiled `{body}` declares {entry} unlike its plan (a transpiler defect)")
            }
            TranspileError::External { code, module, origin, path, cause } => {
                write!(f, "{code}: the extern module `{module}` at {} links {}: {cause}", at(origin), path.display())
            }
            TranspileError::Setting { name, value, valid } => write!(f, "{name} = `{value}` is not valid: {valid}"),
        }
    }
}

impl std::error::Error for TranspileError {}
