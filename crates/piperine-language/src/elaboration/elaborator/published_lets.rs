//! Which part of a published `let` a node is (`structure/reach/published_lets.rs`).

use piperine_ir::Terminal;
use crate::elaboration::elaborator::Elaboration;
use crate::pom::DeclarationId;

impl Elaboration<'_, '_> {
    /// The published `let` the node `node` of the body holds a part of, and the part.
    pub(in crate::elaboration) fn published_part(&self, node: u32) -> Option<(DeclarationId, usize)> {
        let mut published = self.state.structure.frames.iter().flat_map(|frame| &frame.published);
        published.find_map(|(binding, nodes)| nodes.iter().position(|held| *held == Terminal::Node(node)).map(|part| (*binding, part)))
    }
}
