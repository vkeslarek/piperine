//! # piperine-language
//!
//! The MSL language front end, in two layers.
//!
//! * [`msl`]: lexer, parser, syntax tree and printer. Source text in, a
//!   recovered [`msl::ast::File`] and diagnostics out. The grammar is the specification's
//!   Appendix B.
//! * [`pom`]: the Piperine object model. One call turns source files into an immutable
//!   [`pom::Design`], a lossless model of what was written with every name resolved
//!   and classified, read through Java-reflection-style handles (`design.module("Front")`,
//!   `module.ports()`, `signal.writers()`). The model mirrors the source: a signal declared in
//!   module `abc` is found there and nowhere else, and resolution only adds links.
//!
//! * [`types`]: the type checker of the supported subset, a side table over POM ids.
//! * [`elaboration`]: elaboration of the supported subset, a `Design` and a top module in, an
//!   [`piperine_ir::Ir`] out. It is built *from* a `Design`, never into it.
//! * [`evaluation`]: the one evaluator of the value language (P3), which the checker and the elaborator both call: the
//!   known value of a required position, read from a `Design` and its `Types` and written into neither.
//! * [`refusal`]: the one owner of `P0001`, the refusal of a form the front end does not support yet.
//!
//! `stack` is the one stack-growing helper the recursive walkers of the crate share.
//!
//! Data path: `Lexer` → `File` (the syntax tree) → `Design` (the POM) → `Types` (the check) → `Elaborator` → `Ir`, the order in
//! which `Elaborator::run` calls them.
//! The reference documentation of the object model is under `docs/pom/` and its examples run
//! as doctests of [`pom::guide`].
//!
//! ```
//! use piperine_language::pom::{Design, Reflect};
//!
//! let design = Design::builder()
//!     .source("top.msl", "nature Bit; impl Discrete<bool> for Bit {}\nmodule Top(a: Bit) { signal s: Bit; s = a; }")
//!     .build();
//! let top = design.module("Top").unwrap();
//! assert_eq!(top.signal("s").unwrap().declared_in().unwrap().name(), Some("Top"));
//! assert_eq!(top.signal("s").unwrap().writers().len(), 1);
//! ```

#![deny(missing_docs)]

pub mod elaboration;
pub mod evaluation;
pub mod msl;
pub mod pom;
pub mod refusal;
pub mod types;
mod stack;
