//! `piperine-numbers`: numbers of any width, as embeddable source.
//!
//! Item 1 binds every file of this crate: no dependency (only `core` and `std`), no `unsafe`, no macro, no panic. The same
//! files are written verbatim into a design's cache entry as `runtime/numbers/*.rs` and compiled with the generated code, so a
//! file refers to a sibling only as `super::<file>::`, and an operation the language makes a panic returns `Option` here and
//! the runtime raises it. `tests/purity.rs` enforces these rules mechanically.
//!
//! - `limbs`, `wide`: magnitude arithmetic on `u64` limbs, and the integers of any width over it;
//! - `format`, `arithmetic`, `convert`, `decimal`: the IEEE 754 formats, their exact operations, `as` between widths, and
//!   decimal text;
//! - `half`, `quad`: `Float16`, and `Float128` with its correctly rounded transcendental methods;
//! - `precision`, `constants`, `reduction`, `elementary`, `power`, `ziv`: the multi-precision intervals and the
//!   correctly rounded functions built on them;
//! - `interpolant`: the interpolant of a `table_model`, which an `x` outside its table under `E` leaves as `TableOutside`;
//! - `dynamic`: the integer of any width that the constant evaluator folds; it is compiled with the crate but not embedded in
//!   generated code.
//!
//! Data path: `Limbs` → `WideInteger` → `MultiPrecision` → `Float128`.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod arithmetic;
pub mod constants;
pub mod convert;
pub mod decimal;
pub mod dynamic;
pub mod elementary;
pub mod format;
pub mod half;
pub mod interpolant;
pub mod limbs;
pub mod power;
pub mod precision;
pub mod quad;
pub mod reduction;
pub mod wide;
pub mod ziv;
