//! The nodes a binding holds (`constants/evaluator/nodes.rs`).

use piperine_ir::{AggregateId, TypeConstant};

use crate::elaboration::constants::{Bindings, ConstTree};
use crate::pom::DeclarationId;

impl Bindings {
    /// The handle a value with a node in a part is bound under: it is no entry of the IR's arena, which holds no node, and every read
    /// takes the value from its tree.
    const NODE_VALUE: TypeConstant = TypeConstant::Aggregate(AggregateId(u32::MAX));

    /// Binds `name` to `tree`, a value with a node in a part.
    pub(in crate::elaboration) fn bind_nodes(&mut self, name: DeclarationId, tree: ConstTree) {
        self.bind_composite(name, Self::NODE_VALUE, tree);
    }

    /// Whether `name` is bound to a value with a node in a part.
    pub(in crate::elaboration) fn holds_nodes(&self, name: DeclarationId) -> bool {
        self.get(name) == Some(Self::NODE_VALUE)
    }
}
