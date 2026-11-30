//! Analog naming: the `AnalogNetlist` mapping nodes and branch currents to MNA
//! unknown indices — node/branch identity (`NodeIdentifier`,
//! `BranchIdentifier`, `AnalogVariable`), the `AnalogReference` → MNA
//! unknown-index map, and DC initial values — the analog view of the
//! circuit handed to MNA assembly.
use crate::math::linear::AsIndex;
use bimap::BiMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Identity of an analog node, including the ground reference.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum NodeIdentifier {
    /// An unnamed node identified by its assigned number.
    Anonymous(usize),
    /// The ground reference node.
    Gnd,
}

impl NodeIdentifier {
    /// Returns whether this is the ground reference node.
    pub fn is_ground(&self) -> bool {
        matches!(self, NodeIdentifier::Gnd)
    }
}

impl fmt::Display for NodeIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NodeIdentifier::Anonymous(n) => write!(f, "n{}", n),
            NodeIdentifier::Gnd => write!(f, "gnd"),
        }
    }
}


/// The ground reference node.
pub const GND: NodeIdentifier = NodeIdentifier::Gnd;

/// Identity of a branch belonging to a component.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct BranchIdentifier {
    /// Component that owns the branch.
    pub component: String,
    /// Optional branch name within the component.
    pub name: Option<String>,
}

impl BranchIdentifier {
    /// Returns a branch identified by its component and branch names.
    pub fn new(component_name: impl Into<String>, branch_name: impl Into<String>) -> Self {
        Self {
            component: component_name.into(),
            name: Some(branch_name.into()),
        }
    }

    /// Kept for a host that names a branch from a component, as the solver's net layer does.
    pub fn from_component(component_name: impl Into<String>) -> Self {
        Self {
            component: component_name.into(),
            name: None,
        }
    }
}

impl From<String> for BranchIdentifier {
    fn from(val: String) -> Self {
        BranchIdentifier {
            component: val,
            name: None,
        }
    }
}

impl From<&str> for BranchIdentifier {
    fn from(val: &str) -> Self {
        BranchIdentifier {
            component: val.to_string(),
            name: None,
        }
    }
}

/// A named analog unknown or independent variable.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum AnalogVariable {
    /// Potential at a node.
    Node(NodeIdentifier),
    /// Flow through a branch.
    Branch(BranchIdentifier),
    /// Simulation time.
    Time,
    /// Analysis frequency.
    Frequency,
    /// Iteration number.
    Iteration,
}

impl AnalogVariable {
    /// Returns whether this variable is the ground node.
    pub fn is_ground(&self) -> bool {
        match self {
            AnalogVariable::Node(identifier) => identifier.is_ground(),
            _ => false,
        }
    }

    /// Returns whether this variable identifies a branch.
    pub fn is_branch(&self) -> bool {
        matches!(self, AnalogVariable::Branch(_))
    }

    /// Returns whether this variable identifies a node.
    pub fn is_node(&self) -> bool {
        matches!(self, AnalogVariable::Node(_))
    }
}

/// An analog variable paired with its optional linear-system unknown index.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AnalogReference {
    variable: Arc<AnalogVariable>,
    index: Option<usize>,
}

impl AnalogReference {
    /// Returns a reference mapped to the given unknown index.
    pub fn new(variable: Arc<AnalogVariable>, idx: usize) -> Self {
        Self {
            variable,
            index: Some(idx),
        }
    }

    /// Returns a reference without a linear-system unknown index.
    fn new_unmapped(variable: Arc<AnalogVariable>) -> Self {
        Self {
            variable,
            index: None,
        }
    }

    /// Create a ground reference (idx = None, variable = GND).
    pub fn ground() -> Self {
        Self::new_unmapped(Arc::new(AnalogVariable::Node(NodeIdentifier::Gnd)))
    }

    /// Returns the shared variable identified by this reference.
    pub fn variable(&self) -> &Arc<AnalogVariable> {
        &self.variable
    }

    /// Returns the unknown index, or `None` for an unmapped reference.
    pub fn index(&self) -> Option<usize> {
        self.index
    }

    /// Returns whether the referenced variable is a branch.
    pub fn is_branch(&self) -> bool {
        self.variable.is_branch()
    }

    /// Returns whether the referenced variable is a node.
    pub fn is_node(&self) -> bool {
        self.variable.is_node()
    }
}

impl From<AnalogReference> for Arc<AnalogVariable> {
    fn from(val: AnalogReference) -> Self {
        val.variable
    }
}

impl AsIndex for AnalogReference {
    fn as_index(&self) -> Option<usize> {
        self.index
    }
}

/// Assigns linear-system unknown indices to connected nodes and branches.
pub struct AnalogNetlist {
    circuit_map: BiMap<AnalogReference, Arc<AnalogVariable>>,
    last_seen_index: AtomicUsize,
}

impl Default for AnalogNetlist {
    fn default() -> Self {
        Self::new()
    }
}

impl AnalogNetlist {
    /// Returns an empty mapping with the first unknown index at zero.
    pub fn new() -> Self {
        Self {
            circuit_map: BiMap::new(),
            last_seen_index: AtomicUsize::new(0),
        }
    }

    /// Returns the node's reference, assigning an index unless it is ground.
    pub fn connect_node(&mut self, node: NodeIdentifier) -> AnalogReference {
        let circuit_reference = AnalogVariable::Node(node);
        if let Some(existing_ref) = self.circuit_map.get_by_right(&circuit_reference) {
            return existing_ref.clone();
        }

        if circuit_reference.is_ground() {
            let reference = AnalogReference::new_unmapped(Arc::new(circuit_reference));
            self.circuit_map.insert(
                reference.clone(),
                Arc::new(AnalogVariable::Node(NodeIdentifier::Gnd)),
            );
            return reference;
        }

        let ref_arc = Arc::new(circuit_reference.clone());
        let idx = self.last_seen_index.fetch_add(1, Ordering::SeqCst);
        let identifier = AnalogReference::new(ref_arc.clone(), idx);

        self.circuit_map.insert(identifier.clone(), ref_arc);

        identifier
    }

    /// Returns the branch's reference, assigning an index on first connection.
    pub fn connect_branch(&mut self, branch: BranchIdentifier) -> AnalogReference {
        let circuit_reference = AnalogVariable::Branch(branch);
        if let Some(existing_ref) = self.circuit_map.get_by_right(&circuit_reference) {
            return existing_ref.clone();
        }

        let ref_arc = Arc::new(circuit_reference.clone());
        let idx = self.last_seen_index.fetch_add(1, Ordering::SeqCst);
        let identifier = AnalogReference::new(ref_arc.clone(), idx);

        self.circuit_map.insert(identifier.clone(), ref_arc);

        identifier
    }

    /// Returns all connected references in unspecified order.
    pub fn all_references(&self) -> Vec<&AnalogReference> {
        self.circuit_map.left_values().collect()
    }

    /// Returns the connected reference for a variable, if present.
    pub fn reference_for(&self, variable: &AnalogVariable) -> Option<&AnalogReference> {
        self.circuit_map.get_by_right(variable)
    }

    /// Map a solved-variable → value map (e.g. a `DcAnalysisResult`'s
    /// `values()`) into `InitialValue` rows by resolving each variable to
    /// its dense [`AnalogReference`]. Variables with no reference in this
    /// netlist are skipped, mirroring the previous `as_iv` behavior.
    pub fn initial_values(
        &self,
        values: &std::collections::HashMap<std::sync::Arc<AnalogVariable>, f64>,
    ) -> Vec<crate::math::initial_value::InitialValue<AnalogReference, f64>> {
        let mut initial_values = Vec::with_capacity(values.len());
        for (var, value) in values {
            if let Some(reference) = self.reference_for(var).cloned() {
                initial_values.push(crate::math::initial_value::InitialValue {
                    reference,
                    value: *value,
                });
            }
        }
        initial_values
    }

    /// Returns the connected variable for a reference, if present.
    pub fn variable_for(&self, identifier: &AnalogReference) -> Option<&Arc<AnalogVariable>> {
        self.circuit_map.get_by_left(identifier)
    }

    /// Returns the largest assigned unknown index, or `None` if none is assigned.
    pub fn max_index(&self) -> Option<usize> {
        self.all_references().into_iter().filter_map(|id| id.index()).max()
    }
}
