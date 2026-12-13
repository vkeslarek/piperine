//! `ChildIndex`: the placement of a child in its parent's body by the child's name, one table per body built in one
//! pass over the bodies' children. A body that places 100 000 children is asked
//! once per child instance: a scan of its children per question is quadratic in the design.

use std::collections::HashMap;

use piperine_ir::{BodyId, Ir};

/// The position of each child of each body, by the child's name.
#[derive(Clone, Debug, Default)]
pub struct ChildIndex {
    /// One table per body, by body index: a child's name to the first position that carries it.
    bodies: Vec<HashMap<String, usize>>,
}

impl ChildIndex {
    /// The index of every body of `ir`: each child name to the first of its positions, as a scan from the first
    /// child finds it.
    pub fn of(ir: &Ir) -> ChildIndex {
        let bodies = ir
            .bodies()
            .map(|body| {
                let mut positions = HashMap::with_capacity(body.children().len());
                for (position, child) in body.children().iter().enumerate() {
                    positions.entry(child.name.clone()).or_insert(position);
                }
                positions
            })
            .collect();
        ChildIndex { bodies }
    }

    /// The position of the child named `name` among the children of `body`; `None` when the body places no child of
    /// that name, or `body` is not a body of the design the index was built from.
    pub fn position(&self, body: BodyId, name: &str) -> Option<usize> {
        self.bodies.get(body.index())?.get(name).copied()
    }
}
