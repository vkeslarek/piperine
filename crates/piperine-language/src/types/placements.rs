//! What a call places, and what a template applies to, once the head is typed (§8.4.1, §8.4.4, P5.5). The POM classifies the calls its declarations decide; a
//! template goes wherever a value of its type goes, so a head of any other form places the module its type names. The check
//! keeps those calls here, beside the POM, and every reader of the class of a call or of the placements of a module asks
//! [`Types`]. So is a block applied to a value of module type (`one { r: 1k }`).

use crate::pom::{BodyFieldInitializer, DeclarationId};


/// A template applied to a value whose module the type alone names.
#[derive(Debug, Clone)]
pub(super) struct TypedTemplate {
    /// The module of the type of the value.
    pub(super) module: DeclarationId,
    /// The params the block binds, linked to those of the module.
    pub(super) fields: Vec<BodyFieldInitializer>,
}
