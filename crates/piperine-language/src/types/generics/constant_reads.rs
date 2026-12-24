//! What a const expression reads whose value the checker does not have while it checks a definition (§1.2.3, §3.8.3, §8.1.2): the
//! generic parameters of the item, which an instantiation gives, the params of the module, which a body gives, and the values of a
//! body, which no constant is. Every path of the expression is read, whatever form it stands in, so no form is left out.

use super::associated_length::AssociatedConstants;
use crate::elaboration::ConstEval;
use crate::pom::{BindingOrigin, BodyExpressionId, BodyWalk, DeclarationId, DeclarationKind, Design, GenericParamData, PathId, PomResolution};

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

    /// Whether it reads a type parameter: a value of a type, or by a function, that only an instantiation gives.
    pub(in crate::types) fn reads_a_type_parameter(&self) -> bool {
        self.declarations().any(|declaration| matches!(self.design.declaration_data(declaration).kind, DeclarationKind::GenericParam(GenericParamData::Type { .. })))
    }

    /// Whether its value waits for an instantiation of the item.
    pub(in crate::types) fn reads_a_generic_parameter(&self) -> bool {
        !self.generic_parameters().is_empty()
    }

    /// Every declaration it names, and every one the value of a `let` of the module it names is computed from, through every such `let`.
    fn reached(&self) -> Vec<DeclarationId> {
        let mut reached: Vec<DeclarationId> = self.declarations().collect();
        let mut at = 0;
        while let Some(declaration) = reached.get(at).copied() {
            at += 1;
            let Some(value) = ConstEval::body_let_source(self.design, declaration) else { continue };
            for read in ConstantReads::of(self.design, value).declarations() {
                if !reached.contains(&read) {
                    reached.push(read);
                }
            }
        }
        reached
    }

    /// The params of modules it reads, by their names or through a `let` of the module.
    pub(in crate::types) fn module_params(&self) -> Vec<DeclarationId> {
        self.reached().into_iter().filter(|declaration| matches!(self.design.declaration_data(*declaration).kind, DeclarationKind::Param(_))).collect()
    }

    /// Whether its value is known only where a body of the module is lowered: it names a param or a `let` of the module, or the index
    /// of a generation.
    pub(in crate::types) fn is_known_in_a_body(&self) -> bool {
        self.declarations().any(|declaration| match &self.design.declaration_data(declaration).kind {
            DeclarationKind::Param(_) => true,
            DeclarationKind::Binding(binding) => matches!(binding.origin, BindingOrigin::BodyLet | BindingOrigin::GenerationFor),
            _ => false,
        })
    }

    /// Whether it reads the index of a generation, by its name or through a `let` of the module: each iteration gives it a value.
    pub(in crate::types) fn reads_a_generation_index(&self) -> bool {
        self.reached().into_iter().any(|declaration| matches!(&self.design.declaration_data(declaration).kind, DeclarationKind::Binding(binding) if binding.origin == BindingOrigin::GenerationFor))
    }

    /// Whether it names a port, a signal, a parameter of a function or a binding it does not declare.
    pub(in crate::types) fn names_a_value_of_a_body(&self) -> bool {
        self.declarations().any(|declaration| matches!(self.design.declaration_data(declaration).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_) | DeclarationKind::FnParam(_) | DeclarationKind::Binding(_)))
    }

    /// Whether the elaborator gives its value, for each instantiation or for each body: it reads a generic parameter, or a
    /// name whose value is known where a body is lowered, and no value the code computes. A `let` of the module that reads a value of
    /// the run is refused by the stage of its position (Appendix B.2.1).
    pub(in crate::types) fn waits_for_the_elaborator(&self) -> bool {
        let is_computed = |declaration| match &self.design.declaration_data(declaration).kind {
            DeclarationKind::Port(_) | DeclarationKind::Signal(_) | DeclarationKind::FnParam(_) => true,
            DeclarationKind::Binding(binding) => !matches!(binding.origin, BindingOrigin::BodyLet | BindingOrigin::GenerationFor),
            _ => false,
        };
        (self.reads_a_generic_parameter() || self.is_known_in_a_body()) && !self.declarations().any(is_computed)
    }
}
