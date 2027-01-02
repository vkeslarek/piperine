//! # The Piperine object model (POM)
//!
//! One call turns MSL sources into an immutable [`Design`]:
//!
//! ```text
//! sources ─► parse ─► lower ─► resolve ─► Design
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
//!   links, and the syntax tree can be rebuilt from the design, which proves nothing was dropped
//!   (`piperine-language-fixtures` holds that walk). A transform that needs another shape is a side
//!   artifact built from a design.
//! * **Serialization.** Every storage type implements `Serialize` and `Deserialize`. Tables that
//!   follow from the declarations are built on first use and are not serialized.
//!
//! The reference documentation is under `docs/pom/` (overview, storage model, reflection,
//! construct-to-POM mapping, name resolution), and its `rust` examples are the doctests of
//! [`guide`].

pub mod guide;
mod body; mod body_walk; mod bundles; mod constant_names;
mod aliases;
mod analog_lets;
mod assignments;
mod capabilities;
mod check;
mod crates;
mod declaration;
mod declaration_order;
mod declared_stage;
mod design;
mod ids;
mod index; mod intrinsic_binding; mod language_items;
mod lower;
mod meta;
mod operands;
mod reflect;
mod resolve;
mod resolution;
mod source;
mod standard_library;
mod standard_parses;

pub use body::*;
pub use declaration::*; pub(crate) use bundles::{BundleLeaf, BundlePlace, ElementNaming, PlacePart}; pub use bundles::BundleView;
pub use design::{DesignBuilder, DesignDiagnostic, SourceFileData};
pub use index::{ImplementationIndex, PomIndex, ReferenceId, WriterId}; pub use language_items::{ItemShape, LanguageItem, LanguageItems, NumberFamily, PrimitiveType}; pub use standard_library::StandardLibrary; pub use intrinsic_binding::CalleeMethod;
pub use crates::{CrateData, CrateGraph, CrateNode, DependencyData, GraphError};
pub use ids::{CrateId, DeclarationId, BodyExpressionId, FileId, PathId, PatternId, BodyStatementId, BodyTypeId};
pub use meta::{AttributeArgumentNode, AttributeInputNode, AttributeNode, PomDoc, PomMetadata};
pub use reflect::{Crate, ReflectedAlias, ReflectedArgument, ReflectedAttribute, ReflectedBlock, FieldBinding, Behavior, ReflectedBinding, ReflectedCommit, Const, ReflectedContribution, Definition, GenerationArm, Generation, ReflectedInstance, Let, ReflectedReference, ReflectedWriter, ReflectedModule, ReflectedNature, ReflectedParam, ReflectedPort, ReflectedReaction, Signal, Declaration, Enum, ReflectedExpression, ReflectedField, ReflectedFnParam, ReflectedFunction, ReflectedGenericParam, Impl, ImportRef, Namespace, ReflectedPath, ReflectedPattern, Reflect, SourceFile, ReflectedStatement, Struct, ReflectedTrait, ReflectedType, Use, ReflectedVariant};
pub(crate) use body_walk::BodyWalk;
pub(crate) use declaration_order::DeclarationOrder;
pub use resolution::*;
pub use source::{DiskSources, MemorySources, SourceProvider};

use serde::{Deserialize, Serialize};
use design::{Derived, Tables};

/// The immutable object model of one set of sources. Build it with
/// [`Design::builder`]; nothing mutates it afterwards.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Design {
    files: Vec<SourceFileData>,
    /// The crates in graph order, `std` last.
    crates: Vec<CrateData>,
    root_crate: CrateId,
    std_crate: CrateId,
    declarations: Vec<DeclarationData>,
    expressions: Vec<ExpressionNode>,
    statements: Vec<StatementNode>,
    patterns: Vec<PatternNode>,
    types: Vec<TypeNode>,
    paths: Vec<PathNode>,
    diagnostics: Vec<DesignDiagnostic>,
    /// Whether the grammar refused one of the files.
    #[serde(default)]
    syntax_refused: bool,
    /// The reverse tables (`index::PomIndex`), built on first use and never serialized.
    #[serde(skip)]
    index: Derived<index::PomIndex>,
    /// The expression that contains each expression (see `ReflectedExpression::parent`), by `BodyExpressionId`; filled once
    /// after lowering.
    expression_parent: Vec<Option<BodyExpressionId>>,
    /// The statement that holds each expression directly, by `BodyExpressionId`; filled with `expression_parent`.
    expression_statement: Vec<Option<BodyStatementId>>,
    /// The declaration each field of a bundle port or signal becomes (`pom/bundles.rs`): a side table, the authored
    /// `children` stay as written.
    #[serde(default)]
    bundle_leaves: bundles::BundleLeaves,
    /// The expression of each constant written as a lone name where a type may stand (`pom/constant_names.rs`): a side table too.
    #[serde(default)]
    constant_names: constant_names::ConstantNames,
    /// The by-name lookup tables, built on first use and never serialized.
    #[serde(skip)]
    names: Derived<Tables>,
    /// The declarations of `std` the compiler gives a meaning to: found once when the design is resolved (or, for a
    /// design read from JSON, on first use), never serialized.
    #[serde(skip)]
    language_items: Derived<LanguageItems>,
    /// The impls of each type (`index::ImplementationIndex`), built on first use after resolution and never serialized.
    #[serde(skip)]
    implementations: Derived<ImplementationIndex>,
    /// How many times a declaration was read (`Design::declaration_reads`); counted in a build with debug assertions
    /// alone, so that a test holds the front end linear in the instances of a design without reading a clock.
    #[serde(skip)]
    reads: Derived<std::sync::atomic::AtomicUsize>,
}

