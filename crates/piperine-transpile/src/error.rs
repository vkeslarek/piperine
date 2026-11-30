//! Every way a transpilation, a build or a load fails (design "Data Models"), each naming what
//! the user acts on: the IR item, the form, the compiler, the directory or the file.

use std::fmt;
use std::path::PathBuf;

use piperine_ir::{Broken, IrOrigin};

#[derive(Debug, Clone, PartialEq)]
pub enum TranspileError {
    /// The `Ir` fails `check()`: its entries, each naming an item and its origin.
    Rejected(Vec<Broken>),
    /// A form with no Rust lowering, found while printing.
    Unsupported { form: String, path: String, origin: IrOrigin },
    /// No compiler where `PIPERINE_RUSTC` or `PATH` says, and none can be provisioned.
    NoCompiler { looked_for: String },
    CompilerTooOld { found: String, required: &'static str },
    /// The system linker `rustc` drives is missing; `hint` installs it.
    NoLinker { looked_for: String, hint: &'static str },
    /// The pinned toolchain could not be placed in `directory`.
    Toolchain { directory: PathBuf, cause: String },
    Download { url: String, cause: String },
    /// A downloaded archive is not the one pinned: it is removed, never unpacked.
    HashMismatch { file: PathBuf, expected: String, found: String },
    Unpack { file: PathBuf, cause: String },
    /// The compiler refused generated source: a transpiler defect, the source kept on disk.
    CompileFailed { stderr: String, source: PathBuf },
    Cache { directory: PathBuf, cause: String },
    Load { file: PathBuf, cause: String },
    /// A loaded module's shape differs from the plan's: a transpiler defect.
    ShapeMismatch { body: String, entry: String },
    Setting { name: &'static str, value: String, valid: &'static str },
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
            TranspileError::NoCompiler { looked_for } => write!(
                f,
                "the compiled backend needs `rustc` and none was found (looked for {looked_for}); install a Rust \
                 toolchain or set PIPERINE_RUSTC; the interpreter backend needs no compiler"
            ),
            TranspileError::CompilerTooOld { found, required } => {
                write!(f, "`rustc` {found} is too old: the compiled backend needs {required} or newer")
            }
            TranspileError::NoLinker { looked_for, hint } => write!(
                f,
                "the compiled backend needs the system linker and none was found (looked for {looked_for}); install it \
                 with `{hint}`; the interpreter backend needs no linker"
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
                write!(f, "rustc refused the generated source {} (a transpiler defect):\n{stderr}", source.display())
            }
            TranspileError::Cache { directory: dir, cause } => write!(f, "the cache directory {} cannot be used: {cause}", dir.display()),
            TranspileError::Load { file, cause } => write!(f, "the library {} cannot be loaded: {cause}", file.display()),
            TranspileError::ShapeMismatch { body, entry } => {
                write!(f, "the compiled `{body}` declares {entry} unlike its plan (a transpiler defect)")
            }
            TranspileError::Setting { name, value, valid } => write!(f, "{name} = `{value}` is not valid: {valid}"),
        }
    }
}

impl std::error::Error for TranspileError {}
