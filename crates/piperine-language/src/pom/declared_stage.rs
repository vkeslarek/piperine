//! The stage an item of `std` is written with, `#[stage(S)]` (Appendix A.1): the name `S` as the author wrote it, read from
//! the attribute and never stored in the design. What the name means, the order of the stages, is the checker's
//! (`types/stage.rs`).

use super::{AttributeArgumentNode, AttributeInputNode, DeclarationId, Design};

impl Design {
    /// The name of the attribute that writes a stage.
    const STAGE_ATTRIBUTE: &'static str = "stage";

    /// The stage `#[stage(S)]` on the declaration names, as written (`"solve"`); `None` when the declaration has no such
    /// attribute or its argument is not one plain name (the attribute catalogue reports the form).
    pub fn written_stage(&self, declaration: DeclarationId) -> Option<&str> {
        self.declaration_data(declaration).meta.attributes.iter().find_map(|attribute| {
            let segments = &self.path_node(attribute.path).segments;
            let [segment] = segments.as_slice() else { return None };
            if segment.name.text != Self::STAGE_ATTRIBUTE {
                return None;
            }
            let AttributeInputNode::List(arguments) = &attribute.input else { return None };
            let [AttributeArgumentNode::Path(argument)] = arguments.as_slice() else { return None };
            let [stage] = self.path_node(*argument).segments.as_slice() else { return None };
            Some(stage.name.text.as_str())
        })
    }
}
