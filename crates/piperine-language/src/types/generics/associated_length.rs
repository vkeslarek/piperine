//! A constant of a trait read through a type the generic item leaves open (`T::COUNT`, `Self::COUNT`, §3.7.1): a const term as a
//! const parameter is (§1.2.5, §3.8.3), whichever trait declares it. This says of a path whether it is one, and which parameters
//! its value depends on.

use crate::msl::words::PathWord;
use crate::pom::{BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, Design, GenericParamData, PathNode, PathSegment, PomResolution};
use crate::types::{CheckedType, ConstTerm, GenericBound, GenericSignature, GenericValue};

/// Reads of a design the constants its generic items read through a type they leave open.
pub(in crate::types) struct AssociatedConstants<'d> {
    /// The design.
    design: &'d Design,
}

impl<'d> AssociatedConstants<'d> {
    /// The reader of `design`.
    pub(in crate::types) fn of(design: &'d Design) -> AssociatedConstants<'d> {
        AssociatedConstants { design }
    }

    /// The item whose `Self` or type parameter `path` reads a constant through, when that type is open: the type parameter of
    /// `T::COUNT`, the trait of `Self::COUNT` in a trait, the generic `impl` of `Self::COUNT` in one, a function called through `Self`
    /// as a constant is. `None` for any other path.
    pub(in crate::types) fn owner(&self, path: &PathNode) -> Option<DeclarationId> {
        let [owner, member] = path.segments.as_slice() else { return None };
        if owner.name.text == PathWord::SELF_TYPE {
            return self.enclosing_owner(path).filter(|enclosing| !matches!(self.design.declaration_data(*enclosing).kind, DeclarationKind::Impl(_)) || self.is_open_in(*enclosing, member));
        }
        let PomResolution::Declaration(constant) = member.resolution else { return None };
        if !matches!(self.design.declaration_data(constant).kind, DeclarationKind::Const(_)) {
            return None;
        }
        let PomResolution::Declaration(parameter) = owner.resolution else { return None };
        matches!(self.design.declaration_data(parameter).kind, DeclarationKind::GenericParam(GenericParamData::Type { .. })).then_some(parameter)
    }

    /// The parameters the constant read through `owner` ([`AssociatedConstants::owner`]) depends on, each standing for itself:
    /// those of the `impl`; the trait's `Self` and parameters; the type parameter, with those beside it that its bounds may name.
    pub(in crate::types) fn standing(&self, owner: DeclarationId) -> Vec<(DeclarationId, GenericValue)> {
        let data = self.design.declaration_data(owner);
        let itself = (owner, GenericValue::Type(CheckedType::Param(owner)));
        match data.kind {
            DeclarationKind::Impl(_) => self.parameters_of(owner),
            DeclarationKind::Trait(_) => std::iter::once(itself).chain(self.parameters_of(owner)).collect(),
            _ => {
                let beside = data.parent.filter(|parent| self.is_bounded_with_arguments(*parent, owner)).map_or_else(Vec::new, |parent| self.parameters_of(parent));
                std::iter::once(itself).chain(beside.into_iter().filter(|(parameter, _)| *parameter != owner)).collect()
            }
        }
    }

    /// The `impl` or the trait `path` is written in, whose `Self` it names.
    pub(super) fn enclosing_owner(&self, path: &PathNode) -> Option<DeclarationId> {
        let mut at = Some(path.owner);
        while let Some(declaration) = at {
            let data = self.design.declaration_data(declaration);
            if matches!(data.kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)) {
                return Some(declaration);
            }
            at = data.parent;
        }
        None
    }

    /// Whether the value of `member`, read through `Self` of the `impl` `implementation`, may differ between its instances: the
    /// `impl` has parameters, and the member is no constant of its own written as a number, no function that names none of them and
    /// no variant.
    fn is_open_in(&self, implementation: DeclarationId, member: &PathSegment) -> bool {
        if GenericSignature::of(self.design, implementation).parameters().is_empty() {
            return false;
        }
        let PomResolution::Declaration(item) = member.resolution else { return true };
        let data = self.design.declaration_data(item);
        match &data.kind {
            DeclarationKind::Const(written) => data.parent != Some(implementation) || !written.value.is_some_and(|value| matches!(self.design.expression_node(value).kind, BodyExpressionKind::Literal(_))),
            DeclarationKind::Fn(_) => self.names_a_parameter_of_an_item(item),
            DeclarationKind::Variant(_) => false,
            _ => true,
        }
    }

    /// Whether the declaration `item` names a generic parameter or `Self` in its signature or its body.
    fn names_a_parameter_of_an_item(&self, item: DeclarationId) -> bool {
        let paths = BodyWalk::new(self.design).paths_in_declaration(item);
        paths.iter().flat_map(|path| &self.design.path_node(*path).segments).any(|segment| {
            let is_a_parameter = matches!(segment.resolution, PomResolution::Declaration(named) if matches!(self.design.declaration_data(named).kind, DeclarationKind::GenericParam(_)));
            is_a_parameter || segment.name.text == PathWord::SELF_TYPE
        })
    }

    /// Whether the type parameter `parameter` of `item` has a bound written with arguments, which may name parameters beside it.
    fn is_bounded_with_arguments(&self, item: DeclarationId, parameter: DeclarationId) -> bool {
        let signature = GenericSignature::of(self.design, item);
        signature.parameters().iter().filter(|own| own.declaration == parameter).flat_map(|own| &own.bounds).any(|bound| matches!(bound, GenericBound::Trait { arguments, .. } if !arguments.is_empty()))
    }

    /// The generic parameters of `item`, each standing for itself.
    fn parameters_of(&self, item: DeclarationId) -> Vec<(DeclarationId, GenericValue)> {
        GenericSignature::of(self.design, item)
            .parameters()
            .iter()
            .map(|parameter| {
                let standing = match self.design.declaration_data(parameter.declaration).kind {
                    DeclarationKind::GenericParam(GenericParamData::Const { .. }) => GenericValue::Const(ConstTerm::Param(parameter.declaration)),
                    _ => GenericValue::Type(CheckedType::Param(parameter.declaration)),
                };
                (parameter.declaration, standing)
            })
            .collect()
    }
}
