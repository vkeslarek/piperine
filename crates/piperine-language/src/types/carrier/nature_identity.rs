//! When two natures connect (part II §4 rule 13, exception 2): one type, or two continuous natures that
//! agree on the quantity `Q` of their `Potential<Q>` and, where both implement one, of their `Flow<Q>`.

use crate::pom::{DeclarationId, Design, ProbeRole};

/// The one rule of "these two natures connect", asked by every place that joins a node to a port or a probe to a node.
pub(in crate::types) struct NatureIdentity;

impl NatureIdentity {
    /// Whether two natures connect: the same nature, or the same quantity `Q` of `Potential<Q>` and, where both
    /// implement one, the same `Q` of `Flow<Q>`. A quantity is a declared type, so two quantities declared apart do
    /// not connect whatever their spelling. A signal-flow `VSignal` meets an `Electrical` port this way.
    pub(in crate::types) fn compatible(design: &Design, left: DeclarationId, right: DeclarationId) -> bool {
        if left == right {
            return true;
        }
        let same = |role: ProbeRole| match (design.quantity_identity(left, role), design.quantity_identity(right, role)) {
            (Some(left), Some(right)) => Some(left.same(&right)),
            _ => None,
        };
        same(ProbeRole::Potential) == Some(true) && same(ProbeRole::Flow) != Some(false)
    }
}
