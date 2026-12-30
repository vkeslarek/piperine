//! The transpiler (feature `ir-rust`, MD-63): an elaborated [`Ir`] printed as one Rust
//! source text, built by `rustc` into a `cdylib` that exports `piperine_abi_1`, cached by hash
//! and loaded into the solver. Each body is planned by `piperine-plan`, the plan the transpiler prints, so pins and
//! shapes have one source. Module `transpiler` holds the
//! [`Transpiler`]: planning, printing and compiling a design; module `compiled` holds the [`Compiled`] library it returns. Module `linker` finds what links a
//! `cdylib`, `cc` or the compiler's own, and module `toolchain` downloads the pinned Rust compiler on first use.
//!
//! - `transpiler`, `print`, `runtime`, `abi_source`: the design printed as Rust, with the runtime and the ABI sources it links;
//! - `written_design`: a design with its partials written and its units, made only on a miss;
//! - `design_digest`: what decides a design's text, known without writing it: the key of the cache;
//! - `compiled_text`: a printed source as the compiler reads it, its comments out: what a shared library is keyed by;
//! - `rustc`, `toolchain`, `linker`, `settings`, `spawn_gate`: finding or downloading the compiler, linking, the environment it reads,
//!   and starting a child process apart from the cache's checks of its locks;
//! - `cache`, `load`, `shape_check`, `descriptor_check`, `error`: the cache of built libraries, loading one (or an external module's library, by content address) and holding it to the plan's shape (a foreign descriptor to its module's
//!   interface), and every way it fails.
//!
//! Data path: `Ir` → `BodyPlan` → `Transpiler` → `Compiled` (cached in a `Cache`, loaded as `Loaded`).

#![deny(missing_docs)]

mod abi_source;
mod cache;
mod compiled;
mod compiled_text;
mod descriptor_check;
mod design_digest;
mod error;
mod linker;
mod load;
pub mod print;
pub mod runtime;
mod rustc;
mod shape_check;
mod spawn_gate;
mod settings;
mod transpiler;
mod written_design;
mod toolchain;

pub use abi_source::AbiSource;
pub use cache::{Cache, CacheEntry, CacheLimit, CachedFile, Key, CacheManifest};
pub use compiled::{Compiled, CompiledReport};
pub use descriptor_check::{DescriptorCheck, ExternalStructure};
pub use design_digest::DesignDigest;
pub use error::TranspileError;
pub use load::{ExternalLibraries, ExternalLibrary, Loaded};
pub use linker::{Linker, LinkerChoice, LinkerHost, LinkerSearch, OwnLinker, OwnLinkerReason, StandIns};
pub use rustc::{CompilerSearch, Rustc};
pub use settings::{Mirror, Settings};
pub use spawn_gate::SpawnGate;
pub use toolchain::{Component, Toolchain};
pub use transpiler::{BuildStep, Transpiler};
