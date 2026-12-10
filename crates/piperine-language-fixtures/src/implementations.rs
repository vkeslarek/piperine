//! The scan the impl index of a design replaces: every declaration visited, per question. A reader for the tests that
//! hold the index to it; not in the product.

use piperine_language::pom::{BodyTypeKind, DeclarationId, DeclarationKind, Design, PomResolution};

/// The `impl` blocks of a type, found by visiting every declaration of a design.
pub struct ImplementationScan<'design> {
    /// The design scanned.
    design: &'design Design,
}

impl<'design> ImplementationScan<'design> {
    /// A scan over `design`.
    pub fn new(design: &'design Design) -> Self {
        ImplementationScan { design }
    }

    /// The `impl` blocks whose self type, under arrays and `flip`, is a path that resolved to `target`, in declaration
    /// order.
    pub fn impls_of(&self, target: DeclarationId) -> Vec<DeclarationId> {
        (0..self.design.declaration_count())
            .map(|at| DeclarationId(at as u32))
            .filter(|id| match &self.design.declaration_data(*id).kind {
                DeclarationKind::Impl(data) => self.resolution_of(data.self_value_type) == PomResolution::Declaration(target),
                _ => false,
            })
            .collect()
    }

    /// What the path of a type names, under arrays and `flip`; `Unresolved` for a type that is no path.
    fn resolution_of(&self, mut at: piperine_language::pom::BodyTypeId) -> PomResolution {
        loop {
            match &self.design.type_node(at).kind {
                BodyTypeKind::Array { element, .. } | BodyTypeKind::Flip(element) => at = *element,
                BodyTypeKind::Path(path) => return self.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |segment| segment.resolution),
                _ => return PomResolution::Unresolved,
            }
        }
    }
}
