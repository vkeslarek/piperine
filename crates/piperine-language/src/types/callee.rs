//! What a call or a placement of the reachable set refers to: the row of a method, a built-in, a callee.

use crate::pom::{DeclarationId, LanguageItem};

use super::Intrinsic;

/// A method the checker treats as part of the language: the change and the history of a carrier (part I §3.3.7).
/// `rise` and `fall` are not among them: they are `std` methods compiled from their bodies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    /// `c.changed() -> Event`.
    Changed,
    /// `c.prev() -> T`: the value before the most recent change.
    Prev,
    /// `p.inflow() -> f64`: the flow entering the module at its port `p` (§6 rule 5).
    Inflow,
    /// `c.others() -> V` on a resolved carrier: the resolution of every drive but the module's own (§5.2.7).
    Others,
}

impl Builtin {
    /// The carrier method the language item `item` is: a method of the carrier traits of `std::core`.
    pub fn of(item: LanguageItem) -> Option<Builtin> {
        match item {
            LanguageItem::ChangesChanged => Some(Builtin::Changed),
            LanguageItem::ChangesPrevious => Some(Builtin::Prev),
            LanguageItem::SharedOthers => Some(Builtin::Others),
            LanguageItem::ConservedInflow => Some(Builtin::Inflow),
            _ => None,
        }
    }

    /// The carrier method a method name resolved to, by the identity of its declaration.
    pub fn resolved(design: &crate::pom::Design, resolution: crate::pom::PomResolution) -> Option<Builtin> {
        design.language_items().resolved(resolution).and_then(Builtin::of)
    }
}

/// What a call or a placement of the reachable set refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Callee {
    /// A function by its declaration.
    Function(DeclarationId),
    /// A core module of `std/core.msl` (§14), by its language item: an `extern "intrinsic"` module whose body the simulator
    /// provides (`ddt`, `cross`).
    CoreModule(LanguageItem),
    /// A core function of `std/core.msl` (§14), by its language item: the simulator gives its value.
    CoreFunction(LanguageItem),
    /// A module by its declaration.
    Module(DeclarationId),
    /// A method of the project called on a value, by the function it resolves to (§3.7.8).
    Method(DeclarationId),
    /// A method a type parameter's bound gives, by the trait's function: the instance a call reaches is
    /// the implementation for the concrete type, found where the function is instantiated.
    Bound {
        /// The trait's function.
        item: DeclarationId,
    },
    /// A function of §22.1 typed by its contract at the concrete type (`merge`, `same`, `cast`,
    /// `logic`, `matches_bits`), until `generics` lets it compile from its stdlib source.
    Intrinsic(Intrinsic),
}
