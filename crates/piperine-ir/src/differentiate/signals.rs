//! The derivative through an explicit signal that keeps its unknown (§6 rule 19, §14.2.3). The potential of such a signal is the
//! expression of its one contribution, whether or not the solver holds an unknown for it (Appendix C.1.2, note 7). A read of it is
//! an [`crate::model::Expression::Probe`] like any other, so the code given to the pass says which local holds the value
//! contributed: the tangent of the probe is the tangent of that local.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{IrOrigin, Terminal};

use super::shape::Tangent;
use super::{Differentiation, NotDifferentiable, Variable};

/// The explicit signals the code given to the pass reads the unknown of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignalValues {
    /// The local that holds the value of each signal, by the number of its node: the code binds it before it reads the node.
    pub held: BTreeMap<u32, u32>,
    /// The nodes of the signals whose value the code cannot name: a derivative through one is refused.
    pub out_of_reach: BTreeSet<u32>,
}

impl SignalValues {
    /// The locals that hold the values of the ends `ends` of a probe.
    pub(crate) fn locals_of(&self, ends: [Terminal; 2]) -> impl Iterator<Item = u32> {
        ends.into_iter().filter_map(|end| match end {
            Terminal::Node(node) => self.held.get(&node).copied(),
            _ => None,
        })
    }
}

impl Variable {
    /// Whether the variable is the potential between `plus` and `minus`, in either direction.
    pub(crate) fn is_between(self, plus: Terminal, minus: Terminal) -> bool {
        matches!(self, Variable::Potential { plus: p, minus: m } if (plus, minus) == (p, m) || (plus, minus) == (m, p))
    }
}

impl Differentiation<'_> {
    /// The form named when a derivative reads an explicit signal where the value contributed to it is not known: outside the code
    /// that contributes it, or in a statement its value is made from.
    pub const SIGNAL_OUT_OF_REACH: &'static str = "a read of a signal where the value contributed to it is not known";

    /// The tangent of the potential between `plus` and `minus`, which is not the variable: the difference of the tangents of its two
    /// ends.
    pub(crate) fn signal_tangent(&mut self, plus: Terminal, minus: Terminal, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let above = self.end_tangent(plus, origin)?;
        let below = self.end_tangent(minus, origin)?;
        Ok(match (above, below) {
            (above, Tangent::Zero) => above,
            (Tangent::Zero, Tangent::Of(below)) => Tangent::Of(self.negate(below, origin)),
            (Tangent::Of(above), Tangent::Of(below)) => Tangent::Of(self.difference(above, below, origin)),
        })
    }

    /// The tangent of the potential of `end`: that of the value contributed to an explicit signal, 0 for any other node.
    fn end_tangent(&mut self, end: Terminal, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let Terminal::Node(node) = end else { return Ok(Tangent::Zero) };
        let out_of_reach = || NotDifferentiable { form: Self::SIGNAL_OUT_OF_REACH, origin: origin.clone(), pass: None };
        if self.signals.out_of_reach.contains(&node) {
            return Err(out_of_reach());
        }
        let Some(local) = self.signals.held.get(&node).copied() else { return Ok(Tangent::Zero) };
        if !self.frame.as_ref().is_some_and(|frame| frame.is_bound(local)) {
            return Err(out_of_reach());
        }
        self.local(local, origin).map_err(|refused| if refused.form == Self::TANGENT_NOT_WRITTEN { out_of_reach() } else { refused })
    }
}
