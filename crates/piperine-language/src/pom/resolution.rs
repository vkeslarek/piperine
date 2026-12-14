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
    /// Member lookup needs the receiver's inferred type.
    ReceiverTypeUnknown,
    /// Classification must distinguish the kind of access.
    AmbiguousAccess,
    /// An associated name written through a generic bounded by a catalogue trait.
    BuiltinTraitMember,
}

/// What a call expression is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CallClass {
    /// The call has not been classified.
    #[default]
    Unclassified,
    /// A function call.
    Function,
    /// A module instantiation; `via` is the template it was written through. `module` is `None` when the placement names no
    /// module of the design: a core module (`extern "intrinsic"`, whose body the simulator provides) or a template value.
    Instance {
        /// The instantiated module, if it is a module of the design.
        module: Option<DeclarationId>,
        /// The template through which the instance was written, if any.
        via: Option<DeclarationId>,
    },
    /// A call whose callee is a nature quantity (`v(p, n)`) or the built-in
    /// `potential` / `flow`.
    Probe,
}

/// What a `Path { ... }` expression is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StructClass {
    /// The expression has not been classified.
    #[default]
    Unclassified,
    /// A struct or variant literal.
    StructLiteral,
    /// A bundle literal.
    BundleLiteral,
    /// A module template with parameter bindings.
    Template(DeclarationId),
}

/// The kind of a module port, from its declared type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PortKind {
    /// The port type has not been classified.
    #[default]
    Unknown,
    /// A carrier port.
    Carrier,
    /// A bundle port.
    Bundle,
    /// A value input port.
    ValueInput,
}

/// The kind of a nature, from the fields it declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NatureKind {
    /// A discrete nature with a value field.
    Discrete,
    /// A nature with potential and flow fields.
    Conservative,
    /// A nature with a potential field and no flow field.
    SignalFlow,
    /// A nature declared with no body (`nature N;`): its kind is the one its impls of `Discrete`, `Potential` and `Flow`
    /// give, read by [`Design::nature_kind`](crate::pom::Design::nature_kind).
    ByCapability,
    /// The declared fields do not form a valid nature kind.
    Invalid,
}
