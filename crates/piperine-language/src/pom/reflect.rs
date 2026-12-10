//! The reflection face: `Copy` handles that borrow a [`Design`], and the
//! [`Reflect`] trait every declaration handle shares.
//!
//! One file per handle family: `nature.rs`, `module.rs`, `behavior.rs`, `instance.rs` for the
//! hardware declarations, `items.rs` for the value items, `body.rs` for expressions, statements,
//! patterns, types and paths; `handle.rs` holds what every handle shares, `lookups.rs` the
//! lookups of the design.

mod alias;
mod attribute;
mod behavior;
mod body;
mod crates;
mod handle;
mod index;
mod instance;
mod items;
mod lookups;
mod module;
mod nature;

use super::Design;
use super::ids::DeclarationId;

pub use alias::ReflectedAlias;
pub use attribute::ReflectedAttribute;
pub use behavior::{Behavior, ReflectedReaction};
pub use body::{ReflectedArgument, ReflectedBlock, ReflectedCommit, ReflectedContribution, ReflectedExpression, FieldBinding, ReflectedPattern, ReflectedPath, SourceFile, ReflectedStatement, ReflectedType};
pub use crates::Crate;
pub use handle::Reflect;
pub use index::{ReflectedReference, ReflectedWriter};
pub use instance::ReflectedInstance;
pub use items::{Const, Enum, ReflectedField, ReflectedFnParam, ReflectedFunction, ReflectedGenericParam, Impl, ImportRef, Namespace, Struct, ReflectedTrait, Use, ReflectedVariant};
pub use module::{ReflectedBinding, Definition, GenerationArm, Generation, Let, ReflectedModule, ReflectedParam, ReflectedPort, Signal};
pub use nature::{ReflectedNature, ReflectedQuantity};

/// The generic declaration handle: any kind, read through [`Declaration::kind`].
#[derive(Clone, Copy)]
pub struct Declaration<'d> {
    design: &'d Design,
    id: DeclarationId,
}
