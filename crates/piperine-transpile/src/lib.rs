//! The transpiler (feature `ir-rust`, MD-63): an elaborated [`Ir`] printed as one Rust
//! source text, built by `rustc` into a `cdylib` that exports `piperine_abi_1`, cached by hash
//! and loaded into the solver. Each body is planned by `piperine-plan`, the plan the transpiler prints, so pins and
//! shapes have one source. Module `transpiler` holds the
//! [`Transpiler`]: planning, printing and compiling a design; module `compiled` holds the [`Compiled`] library it returns. Module `linker` checks that the host
//! can link a `cdylib`, and module `toolchain` downloads the pinned Rust compiler on first use.
//!
//! - `transpiler`, `print`, `runtime`, `abi_source`: the design printed as Rust, with the runtime and the ABI sources it links;
//! - `rustc`, `toolchain`, `linker`, `settings`: finding or downloading the compiler, linking, and the environment it reads;
//! - `cache`, `load`, `shape_check`, `descriptor_check`, `error`: the cache of built libraries, loading one (or an external module's library, by content address) and holding it to the plan's shape (a foreign descriptor to its module's
//!   interface), and every way it fails.
//!
//! Data path: `Ir` → `BodyPlan` → `Transpiler` → `Compiled` (cached in a `Cache`, loaded as `Loaded`).

#![deny(missing_docs)]

mod abi_source;
mod cache;
mod compiled;
mod descriptor_check;
mod error;
mod linker;
mod load;
pub mod print;
pub mod runtime;
mod rustc;
mod shape_check;
mod settings;
mod transpiler;
mod toolchain;

pub use abi_source::AbiSource;
pub use cache::{AbiLibrary, Cache, CacheEntry, CacheLimit, CachedFile, Key, CacheManifest};
pub use compiled::{Compiled, CompiledReport};
pub use descriptor_check::DescriptorCheck;
pub use error::TranspileError;
pub use load::{ExternalLibraries, ExternalLibrary, Loaded};
pub use linker::Linker;
pub use rustc::{CompilerSearch, Rustc};
pub use settings::{Mirror, Settings};
pub use toolchain::{Component, Toolchain};
pub use transpiler::Transpiler;
