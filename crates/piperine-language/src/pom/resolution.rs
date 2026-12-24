//! The values later stages write into the slots of body nodes. Every slot
//! starts as `Unresolved` / `Unclassified` / `Unknown`: lowering decides
//! nothing about names.

use serde::{Deserialize, Serialize};

use super::ids::DeclarationId;

/// What a name refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PomResolution {
    /// Not looked at yet, or nothing has that name (then `E0161`).
    #[default]
    Unresolved,
    /// A declaration of this design.
    Declaration(DeclarationId),
    /// A prelude name of a family of number types (`u8`, `i32`, `f64`, `usize`; exception 7, P1.3): the intrinsic
    /// struct `UInt`, `Int` or `Float` of `std::core` with the width the name gives.
    PreludeFamily {
        /// The declaration of the family in `std::core`.
        declaration: DeclarationId,
        /// The width the name gives: `8` for `u8`, `64` for `usize`.
        width: u8,
    },
    /// The contextual keyword `gnd` (Appendix A rule 7): the reference node, which no declaration is.
    Ground,
    /// Needs type inference; no diagnostic.
    Deferred(DeferReason),
}

impl PomResolution {
    /// The spelling of the contextual keyword that resolves to [`PomResolution::Ground`] (Appendix A rule 7).
    pub const GROUND_KEYWORD: &'static str = "gnd";

    /// The declaration it is, when it is one.
    pub fn declaration(self) -> Option<DeclarationId> {
        match self {
            PomResolution::Declaration(declaration) => Some(declaration),
            _ => None,
        }
    }
}

/// Why resolving a name must wait for type inference or classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeferReason {
    /// Member lookup needs the receiver's inferred type.
    ReceiverTypeUnknown,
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

/// The kind of a nature, from its impls of `Discrete`, `Potential` and `Flow` (Part II §4 rule 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NatureKind {
    /// A discrete nature: one `impl Discrete<V>`.
    Discrete,
    /// A conservative nature: `impl Potential<Q>` and `impl Flow<R>`.
    Conservative,
    /// A signal-flow nature: `impl Potential<Q>` and no `Flow`.
    SignalFlow,
    /// The impls do not form one kind (`E0201`).
    Invalid,
}
