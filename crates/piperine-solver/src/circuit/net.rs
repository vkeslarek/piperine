//! `Net` — the unified public identity of a solved signal.
//!
//! Analog nodes, analog branch currents, and digital nets are named different
//! ways inside the solver ([`AnalogReference`] over an [`AnalogVariable`], and
//! the digital engine's net ids). Those stay as the fast-path types the hot
//! loops use. `Net` is the one *public* identity over all of them: a
//! dense index for the fast path paired with a [`CoreNetKind`] and a stable label,
//! so diagnostics, queries, and result mapping treat `v(out)`, `i(vsrc)`, a
//! digital net, and `gnd` symmetrically.

use std::fmt;
use std::sync::Arc;

use piperine_analog_solver::netlist::{AnalogReference, AnalogVariable, AnalogNetlist};

use crate::circuit::ground::GroundName;

/// What kind of solved signal a [`CoreNet`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoreNetKind {
    /// An analog node voltage.
    Node,
    /// An analog branch current.
    Branch,
    /// A digital logic net.
    Digital,
    /// A reference signal with no solved unknown of its own (e.g. ground).
    Pseudo,
}

/// The unified identity of a solved signal. Pairs the fast dense index with a
/// [`CoreNetKind`] and a stable label. For analog nets, also retains the
/// originating [`AnalogVariable`] so result types can look up the solved
/// value by `Net` without an extra map. `dense == usize::MAX` means the signal
/// has no solved unknown (a pseudo net such as ground, or an as-yet-unmapped
/// variable).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CoreNet {
    dense: usize,
    kind: CoreNetKind,
    label: String,
    /// Set when the net originated from an [`AnalogVariable`] (the typical
    /// case for solver results); `None` for digital and pseudo nets where the
    /// dense index already identifies the signal.
    analog: Option<Arc<AnalogVariable>>,
}

impl CoreNet {
    /// The `v(node)` / `i(branch)` label an analog variable carries as a [`CoreNet`].
    fn analog_label(variable: &AnalogVariable) -> String {
        match variable {
            AnalogVariable::Node(node) => format!("v({node})"),
            AnalogVariable::Branch(branch) => match &branch.name {
                Some(name) => format!("i({}.{})", branch.component, name),
                None => format!("i({})", branch.component),
            },
            AnalogVariable::Time => "time".into(),
            AnalogVariable::Frequency => "freq".into(),
            AnalogVariable::Iteration => "iter".into(),
        }
    }

    const NONE: usize = usize::MAX;

    /// An analog node voltage at dense index `dense`.
    pub fn node(dense: usize, label: impl Into<String>) -> Self {
        Self {
            dense,
            kind: CoreNetKind::Node,
            label: label.into(),
            analog: None,
        }
    }

    /// An analog branch current at dense index `dense`.
    pub fn branch(dense: usize, label: impl Into<String>) -> Self {
        Self {
            dense,
            kind: CoreNetKind::Branch,
            label: label.into(),
            analog: None,
        }
    }

    /// A digital net at dense index `dense`.
    pub fn digital(dense: usize, label: impl Into<String>) -> Self {
        Self {
            dense,
            kind: CoreNetKind::Digital,
            label: label.into(),
            analog: None,
        }
    }

    /// The ground pseudo net: no solved unknown, label `gnd` (its one spelling, [`GroundName`]).
    pub fn ground() -> Self {
        Self {
            dense: Self::NONE,
            kind: CoreNetKind::Pseudo,
            label: GroundName::TEXT.into(),
            analog: None,
        }
    }

    /// The dense solve index, or `None` for a pseudo/unmapped net.
    pub fn dense(&self) -> Option<usize> {
        (self.dense != Self::NONE).then_some(self.dense)
    }

    pub fn kind(&self) -> CoreNetKind {
        self.kind
    }

    /// Replaces the label (a node the builder was given a name for).
    pub(crate) fn relabel(&mut self, label: String) {
        self.label = label;
    }

    /// The stable source-level label, for diagnostics and result mapping.
    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn is_ground(&self) -> bool {
        self.kind == CoreNetKind::Pseudo && self.dense == Self::NONE
    }

    /// The originating [`AnalogVariable`] if this is an analog net. `None` for
    /// digital and pseudo nets.
    pub fn analog_variable(&self) -> Option<&Arc<AnalogVariable>> {
        self.analog.as_ref()
    }
}

impl fmt::Display for CoreNet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}


impl From<&AnalogReference> for CoreNet {
    fn from(reference: &AnalogReference) -> Self {
        let label = CoreNet::analog_label(reference.variable());
        let dense = reference.index().unwrap_or(CoreNet::NONE);
        let variable: Arc<AnalogVariable> = reference.variable().clone();
        let kind = match reference.variable().as_ref() {
            AnalogVariable::Node(node) if node.is_ground() => return CoreNet::ground(),
            AnalogVariable::Branch(_) => CoreNetKind::Branch,
            _ => CoreNetKind::Node,
        };
        CoreNet {
            dense,
            kind,
            label,
            analog: Some(variable),
        }
    }
}

impl CoreNet {
    /// Every analog variable of a netlist as a unified [`CoreNet`] — the public naming
    /// layer for result mapping, queries, and diagnostics. A digital net is named
    /// with [`CoreNet::digital`].
    pub fn analog_nets(netlist: &AnalogNetlist) -> Vec<CoreNet> {
        netlist.all_references().into_iter().map(Into::into).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_analog_solver::netlist::{AnalogReference, AnalogVariable, BranchIdentifier, NodeIdentifier};
    use std::sync::Arc;

    #[test]
    fn analog_node_and_branch_map_to_named_nets() {
        let node = AnalogReference::new(
            Arc::new(AnalogVariable::Node(NodeIdentifier::Anonymous(12))),
            3,
        );
        let net: CoreNet = (&node).into();
        assert_eq!(net.kind(), CoreNetKind::Node);
        assert_eq!(net.dense(), Some(3));
        assert_eq!(net.label(), "v(n12)");
        assert!(!net.is_ground());

        let branch = AnalogReference::new(
            Arc::new(AnalogVariable::Branch(BranchIdentifier::from_component("vsrc"))),
            5,
        );
        let net: CoreNet = (&branch).into();
        assert_eq!(net.kind(), CoreNetKind::Branch);
        assert_eq!(net.dense(), Some(5));
        assert_eq!(net.label(), "i(vsrc)");
    }

    #[test]
    fn ground_is_a_pseudo_net_with_no_index() {
        let net: CoreNet = (&AnalogReference::ground()).into();
        assert_eq!(net.kind(), CoreNetKind::Pseudo);
        assert_eq!(net.dense(), None);
        assert!(net.is_ground());
        assert_eq!(net.label(), "gnd");
    }

    #[test]
    fn digital_net_maps_symmetrically() {
        let net = CoreNet::digital(7, "d7");
        assert_eq!(net.kind(), CoreNetKind::Digital);
        assert_eq!(net.dense(), Some(7));
        assert_eq!(net.label(), "d7");
    }

    #[test]
    fn analog_net_carries_its_variable_for_lookup() {
        let node = AnalogReference::new(
            Arc::new(AnalogVariable::Node(NodeIdentifier::Anonymous(0))),
            0,
        );
        let net: CoreNet = (&node).into();
        let var = net.analog_variable().expect("analog net must carry its variable");
        assert_eq!(var.as_ref(), &AnalogVariable::Node(NodeIdentifier::Anonymous(0)));
    }

    #[test]
    fn digital_and_pseudo_nets_have_no_analog_variable() {
        let digital = CoreNet::digital(3, "d3");
        assert!(digital.analog_variable().is_none());

        let ground = CoreNet::ground();
        assert!(ground.analog_variable().is_none());
    }
}
