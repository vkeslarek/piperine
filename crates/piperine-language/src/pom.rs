//! # The Piperine object model (POM)
//!
//! One call turns MSL sources into an immutable [`Design`]:
//!
//! ```text
//! sources ─► parse ─► lower ─► resolve ─► index ─► Design
//! ```
//!
//! * **Storage.** Arenas of declarations ([`DeclarationData`]), expressions, statements, patterns,
//!   types and paths, addressed by typed ids ([`DeclarationId`], [`BodyExpressionId`], ..). Nodes never move or
//!   disappear after the build.
//! * **Reflection.** `Copy` handles that borrow a design ([`ReflectedModule`], [`ReflectedPort`], [`Signal`],
//!   [`ReflectedInstance`], ..) and the [`Reflect`] trait they share. Ask a module for its ports, a
//!   signal for the module it is declared in, an instance for the module it places, a
//!   declaration for its [`references`](Reflect::references).
//! * **Resolution.** Names, calls, struct expressions, ports and members are resolved and
//!   classified into slots of the existing nodes (`Resolution`, `CallClass`, `PortKind`, ..);
//!   what needs type inference is `Deferred`. Problems are `diagnostics()`, never a failure:
//!   `build()` always returns a design.
//! * **The one rule.** The model's navigability mirrors the source. Hierarchy and generation are
//!   held as written (a `for` over a thousand items is one declaration), resolution only adds
//!   links, and a lossless [`SourceFile::to_ast`] proves nothing was dropped. A transform that
//!   needs another shape is a side artifact built from a design.
//! * **Serialization.** Every storage type implements `Serialize` and `Deserialize`; the retained
//!   syntax tree is rebuilt from the file text.
//!
//! The reference documentation is under `docs/pom/` (overview, storage model, reflection,
//! construct-to-POM mapping, name resolution), and its `rust` examples are the doctests of
//! [`guide`].

pub mod guide;
mod body; mod body_walk; mod bundles;
mod builtin;
mod check; mod connections;
mod crates;
mod declaration;
mod design;
mod ids;
mod index; mod language_items;
mod lower;
mod meta;
mod reflect;
mod resolve;
mod resolution;
mod source;
mod standard_library;
mod to_ast;

pub use body::*;
pub use builtin::{BUILTINS, BuiltinId, BuiltinInfo, BuiltinKind, BuiltinRole, CarrierMethod, NumberFamily, builtin, builtin_method};
pub use declaration::*; pub(crate) use connections::PortArguments; pub(crate) use bundles::{BundleLeaf, BundlePlace, ElementNaming}; pub use bundles::BundleView;
pub use design::{Design, DesignBuilder, DesignDiagnostic, SourceFileData, SourceFileRepr};
pub use index::{PomIndex, ReferenceId, WriterId}; pub use language_items::{CoreFunctionClass, ItemShape, LanguageItem, LanguageItems}; pub use standard_library::StandardLibrary;
pub use crates::{CrateData, CrateGraph, CrateNode, DependencyData, GraphError};
pub use ids::{CrateId, DeclarationId, BodyExpressionId, FileId, PathId, PatternId, BodyStatementId, BodyTypeId};
pub use meta::{AttributeArgumentNode, AttributeInputNode, AttributeNode, PomDoc, PomMetadata};
pub use reflect::{Crate, ReflectedArgument, ReflectedAttribute, ReflectedBlock, FieldBinding, Behavior, ReflectedBinding, ReflectedCommit, Const, ReflectedContribution, Definition, GenerationArm, Generation, ReflectedInstance, Let, ReflectedReference, ReflectedWriter, ReflectedModule, ReflectedNature, ReflectedParam, ReflectedPort, ReflectedQuantity, ReflectedReaction, Signal, Declaration, Enum, ReflectedExpression, ReflectedField, ReflectedFnParam, ReflectedFunction, ReflectedGenericParam, Impl, ImportRef, Namespace, ReflectedPath, ReflectedPattern, Reflect, SourceFile, ReflectedStatement, Struct, ReflectedTrait, ReflectedType, Use, ReflectedVariant};
pub(crate) use body_walk::BodyWalk;
pub use resolution::*;
pub use source::{DiskSources, MemorySources, SourceProvider};
