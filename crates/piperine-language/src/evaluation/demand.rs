//! Demand-driven order (P3.2): a const position is typed, then evaluated, and the evaluation demands the check and the value
//! of each function and constant it reaches, when it reaches them. The checker asks the same evaluator for a length or a
//! const argument it cannot read off the expression, and keeps the answer in the type it builds.
//!
//! A demand that reaches a declaration whose own demand is still open depends on itself: the [`DemandChain`] names each
//! declaration from that one back to it (`const A: usize = B + 1; const B: usize = A + 1;` is `` `A` -> `B` -> `A` ``), and the
//! position that asked reports it once as `E0188` (§1.2.3, §3.9.5).

use crate::pom::{DeclarationId, Design};

/// The declarations of a demand that reached itself, in demand order, the first one repeated at the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemandChain {
    /// The declarations, the reached one first and last.
    links: Vec<DeclarationId>,
}

impl DemandChain {
    /// The chain the demand of `reached` closes over the `open` demands (outermost first), when `reached` is one of them.
    pub fn closed_by(open: &[DeclarationId], reached: DeclarationId) -> Option<DemandChain> {
        let start = open.iter().position(|decl| *decl == reached)?;
        let links = open[start..].iter().copied().chain(std::iter::once(reached)).collect();
        Some(DemandChain { links })
    }

    /// The declarations of the chain, the reached one first and last.
    pub fn links(&self) -> &[DeclarationId] {
        &self.links
    }

    /// The chain as a message writes it: each declaration's name in backquotes, joined by `->`.
    pub fn spelled(&self, design: &Design) -> String {
        let named = |decl: &DeclarationId| design.declaration_data(*decl).name.as_ref().map_or_else(|| "`_`".to_string(), |name| format!("`{}`", name.text));
        self.links.iter().map(named).collect::<Vec<_>>().join(" -> ")
    }
}
