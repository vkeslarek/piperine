//! A const term of a placed module, read where the module is placed (§8.1.2, §8.2.8): the length `n` of `t: [f64; n]` in `c.t` is the
//! `n` of the instance `c`, and the one of `C { n: 3, t: value }` is the `n` this placement gives. Neither is a param of the module
//! that writes the read, not even when that module places itself, so each keeps the placement it is read through.

use crate::pom::BodyExpressionId;
use crate::types::ConstTerm;

/// A const term over the params and the generic arguments of a placed module, with the placement that gives them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlacedTerm {
    /// The expression that names the instance (`c` of `c.t`), or the value the placement gives a param or a port.
    pub(in crate::types) placement: BodyExpressionId,
    /// The term, as the placed module writes it.
    pub(in crate::types) term: ConstTerm,
}

impl PlacedTerm {
    /// The expression that names the instance, or the value given.
    pub fn placement(&self) -> BodyExpressionId {
        self.placement
    }

    /// The term as the placed module writes it.
    pub fn term(&self) -> &ConstTerm {
        &self.term
    }

    /// The same placement with `term` in the place of its term.
    pub(super) fn with_term(&self, term: ConstTerm) -> PlacedTerm {
        PlacedTerm { placement: self.placement, term }
    }
}
