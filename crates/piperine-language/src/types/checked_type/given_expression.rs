//! What a term given to a generic module reads (`generics/given_expression.rs`).

use crate::types::generics::constant_reads::ConstantReads;
use crate::pom::{DeclarationId, Design};
use crate::types::ConstTerm;

impl ConstTerm {
    /// Whether an expression of the term names a param, a `let` or a generation index of a module.
    pub(in crate::types) fn reads_a_name_of_a_module(&self, design: &Design) -> bool {
        self.expressions().into_iter().any(|expression| ConstantReads::of(design, expression).is_known_in_a_body())
    }

    /// The names of the indexes of generations the term reads, whose value each iteration gives.
    pub fn generation_indexes(&self, design: &Design) -> Vec<DeclarationId> {
        self.expressions().into_iter().flat_map(|expression| ConstantReads::of(design, expression).generation_indexes()).collect()
    }

    /// The params of modules the term reads, those of the arguments it is given included.
    pub fn module_params(&self, design: &Design) -> Vec<DeclarationId> {
        self.expressions().into_iter().flat_map(|expression| ConstantReads::of(design, expression).module_params()).collect()
    }
}
