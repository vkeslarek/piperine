//! What a const expression reads whose value the checker does not have while it checks a definition (§1.2.3, §3.8.3, §8.1.2): the
//! generic parameters of the item, which an instantiation gives, the params of the module, which a body gives, and the values of a
//! body, which no constant is. Every path of the expression is read, whatever form it stands in, so no form is left out.

use super::associated_length::AssociatedConstants;
use crate::pom::{BindingOrigin, BodyExpressionId, BodyWalk, DeclarationId, DeclarationKind, Design, PathId, PomResolution};

/// The declarations the paths of one const expression name.
pub(in crate::types) struct ConstantReads<'d> {
    /// The design the expression is read from.
    design: &'d Design,
    /// The expression.
    expression: BodyExpressionId,
    /// Every path written in it, in source order.
    paths: Vec<PathId>,
}

impl<'d> ConstantReads<'d> {
    /// What `expression` of `design` reads.
    pub(in crate::types) fn of(design: &'d Design, expression: BodyExpressionId) -> ConstantReads<'d> {
        ConstantReads { design, expression, paths: BodyWalk::new(design).paths_in(expression) }
    }

    /// Every path written in the expression, in source order.
    pub(super) fn paths(&self) -> &[PathId] {
        &self.paths
    }

    /// Every declaration a segment of a path names, but for those the expression declares itself.
    fn declarations(&self) -> impl Iterator<Item = DeclarationId> + '_ {
        let segments = self.paths.iter().flat_map(move |path| &self.design.path_node(*path).segments);
        let named = segments.filter_map(|segment| match segment.resolution {
            PomResolution::Declaration(declaration) => Some(declaration),
            _ => None,
        });
        named.filter(move |declaration| !self.declares(*declaration))
    }

    /// Whether `declaration` is written inside the expression: a `let` of a block, a name a pattern binds, the parameter of a closure.
    pub(super) fn declares(&self, declaration: DeclarationId) -> bool {
        let node = self.design.expression_node(self.expression);
        let data = self.design.declaration_data(declaration);
        data.file == self.design.declaration_data(node.owner).file && node.span.start <= data.span.start && data.span.end <= node.span.end
    }

    /// The generic parameters it reads, and the `impl` or the trait whose `Self` it reads an item through while that is open.
    pub(in crate::types) fn generic_parameters(&self) -> Vec<DeclarationId> {
        let constants = AssociatedConstants::of(self.design);
        let owners = self.paths.iter().filter_map(|path| constants.owner(self.design.path_node(*path)));
        self.declarations().filter(|declaration| matches!(self.design.declaration_data(*declaration).kind, DeclarationKind::GenericParam(_))).chain(owners).collect()
    }

    /// Whether its value waits for an instantiation of the item.
    pub(in crate::types) fn reads_a_generic_parameter(&self) -> bool {
        !self.generic_parameters().is_empty()
    }

    /// The params of modules it reads.
    pub(in crate::types) fn module_params(&self) -> Vec<DeclarationId> {
        self.declarations().filter(|declaration| matches!(self.design.declaration_data(*declaration).kind, DeclarationKind::Param(_))).collect()
    }

    /// Whether it names a port, a signal, a parameter of a function or a binding it does not declare.
    pub(in crate::types) fn names_a_value_of_a_body(&self) -> bool {
        self.declarations().any(|declaration| matches!(self.design.declaration_data(declaration).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_) | DeclarationKind::FnParam(_) | DeclarationKind::Binding(_)))
    }

    /// Whether the elaborator gives its value, for each instantiation or for each body: it reads a generic parameter or a param of a
    /// module, and no value the code computes. A `let` of a module and the index of a generation are known where a body is lowered.
    pub(in crate::types) fn waits_for_the_elaborator(&self) -> bool {
        let is_computed = |declaration| match &self.design.declaration_data(declaration).kind {
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) | DeclarationKind::FnParam(_) => true,
            DeclarationKind::Binding(binding) => !matches!(binding.origin, BindingOrigin::BodyLet | BindingOrigin::GenerationFor),
            _ => false,
        };
        (self.reads_a_generic_parameter() || !self.module_params().is_empty()) && !self.declarations().any(is_computed)
    }
}
