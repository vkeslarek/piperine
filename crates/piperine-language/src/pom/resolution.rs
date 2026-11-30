//! The values later stages write into the slots of body nodes. Every slot
//! starts as `Unresolved` / `Unclassified` / `Unknown`: lowering decides
//! nothing about names.

use serde::{Deserialize, Serialize};

use super::builtin::BuiltinId;
use super::ids::DeclarationId;

/// What a name refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PomResolution {
    /// Not looked at yet, or nothing has that name (then `E0161`).
    #[default]
    Unresolved,
    /// A declaration of this design.
    Declaration(DeclarationId),
    /// An entry of the built-in table.
    Builtin(BuiltinId),
    /// Needs type inference; no diagnostic.
    Deferred(DeferReason),
}

/// Why resolving a name must wait for type inference or classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeferReason {
    ReceiverTypeUnknown,
    AmbiguousAccess,
    /// An associated name written through a generic bounded by a catalogue trait.
    BuiltinTraitMember,
}

/// What a call expression is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CallClass {
    #[default]
    Unclassified,
    Function,
    /// A module instantiation; `via` is the template it was written through. `module` is `None` when the placement names no
    /// module of the design: a core module (`extern "intrinsic"`, whose body the simulator provides) or a template value.
    Instance { module: Option<DeclarationId>, via: Option<DeclarationId> },
    /// A call whose callee is a nature quantity (`v(p, n)`) or the built-in
    /// `potential` / `flow`.
    Probe,
}

/// What a `Path { ... }` expression is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StructClass {
    #[default]
    Unclassified,
    StructLiteral,
    BundleLiteral,
    Template(DeclarationId),
}

/// The kind of a module port, from its declared type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PortKind {
    #[default]
    Unknown,
    Carrier,
    Bundle,
    ValueInput,
}

/// The kind of a nature, from the fields it declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NatureKind {
    Discrete,
    Conservative,
    SignalFlow,
    Invalid,
}
