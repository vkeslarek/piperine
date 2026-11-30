//! The compiled backend (feature `ir-rust`, MD-63): an elaborated [`Ir`] printed as one Rust
//! source text, built by `rustc` into a `cdylib` that exports `piperine_abi_1`, cached by hash
//! and loaded into the solver. Each body is planned by `piperine-plan`, the plan the interpreter
//! runs, so both backends give the solver the same shapes. Module `transpiler` holds the
//! [`Transpiler`]: planning, printing and compiling a design. Module `linker` checks that the host
//! can link a `cdylib`, and module `toolchain` downloads the pinned Rust compiler on first use.

#![deny(missing_docs)]

mod abi_source;
mod cache;
mod compiled;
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
pub use cache::{Cache, CacheEntry, Key, CacheManifest};
pub use compiled::{Compiled, CompiledReport};
pub use error::TranspileError;
pub use load::Loaded;
pub use linker::Linker;
pub use rustc::{CompilerSearch, Rustc};
pub use settings::{Mirror, Settings};
pub use toolchain::{Component, Toolchain};
pub use transpiler::Transpiler;
