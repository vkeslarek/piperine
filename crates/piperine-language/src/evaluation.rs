//! The one evaluator of the value language (P3): the meaning an expression has in a `const`, a param default, a length, a
//! const generic argument, a guard, a reaction and `analog` alike.
//!
//! It reads the POM and the check's [`Types`](crate::types::Types) and writes neither. Its modes are files of their own:
//!
//! * `known.rs`: [`Evaluator::known`], the required mode (P3.2): an expression to its [`KnownValue`], building no IR.
//!
//! The engine under it is the constant evaluator of `elaboration/constants`, which the evaluator replaces piece by piece
//! (the family table of the landing says which positions call it); every position that asks for a known value asks it here.

mod known;

pub use known::{Environment, Evaluator, KnownValue};
