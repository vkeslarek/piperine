//! A probe function (§14.1): a function of `std` or of a model whose body is one call of `potential` or `flow`
//! over its own parameters, as `fn v<N: Potential<Voltage>>(a: N, b: Option<N>) -> f64 { potential(a, b) }` is. A call
//! of one is a probe; what it reads is the role of the call its body is, and the nodes it may read are those whose
//! nature satisfies the bounds of its first parameter's type.

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, FnParamData, PomResolution};

use super::AnalogTyping;
use crate::types::carrier::nature_identity::NatureIdentity;
use crate::types::generics::bounds::BoundCheck;
use crate::types::generics::generics::GenericSignature;
use crate::types::{CheckedType, GenericValue};

/// What the bounds of a probe function say of the nature of a node it is called on.
pub(super) enum ProbeVerdict {
    /// The nature satisfies every bound.
    Admitted,
    /// The nature does not: the bound it misses, as written.
    Refused(String),
}

impl AnalogTyping<'_, '_> {
    /// Whether the probe function `function` may be called on `operand`, a node of a nature or a nature parameter: its first parameter is of a type
    /// parameter whose every bound `operand` satisfies, or of a nature that `operand` connects to.
    pub(super) fn probe_function_admits(&mut self, function: DeclarationId, operand: &CheckedType) -> ProbeVerdict {
        let design = self.state.design;
        let first = design.declaration_data(function).children.iter().copied().find(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::FnParam(FnParamData::Named { .. })));
        let Some(ty) = first.and_then(|parameter| design.declared_type(parameter)) else { return ProbeVerdict::Admitted };
        match design.type_resolution(ty) {
            PomResolution::Declaration(parameter) if matches!(design.declaration_data(parameter).kind, DeclarationKind::GenericParam(_)) => {
                let signature = GenericSignature::of(design, function);
                let bounds = signature.parameters().iter().find(|candidate| candidate.declaration == parameter).map(|candidate| candidate.bounds.clone()).unwrap_or_default();
                let missed = bounds.iter().find(|bound| !BoundCheck::new(&mut *self.checker).satisfies(operand, bound)).cloned();
                match missed {
                    Some(missed) => ProbeVerdict::Refused(self.generics().bound_name(&missed)),
                    None => ProbeVerdict::Admitted,
                }
            }
            PomResolution::Declaration(declared) if matches!(design.declaration_data(declared).kind, DeclarationKind::Nature(_)) => {
                // a nature parameter is opaque here: only a node has a nature to connect
                let CheckedType::Node(nature) = operand else { return ProbeVerdict::Admitted };
                if NatureIdentity::compatible(design, declared, *nature) {
                    ProbeVerdict::Admitted
                } else {
                    ProbeVerdict::Refused(design.declaration_data(declared).name.as_ref().map_or_else(String::new, |name| name.text.clone()))
                }
            }
            _ => ProbeVerdict::Admitted,
        }
    }

    /// Whether `operand` names a function parameter of a left-out type over a node `N`, `N` a nature or a parameter that stands for
    /// one: the optional second node of a probe function's branch, read through as a handle is (§3 rule 7).
    pub(super) fn is_optional_handle(&mut self, operand: BodyExpressionId) -> bool {
        let design = self.state.design;
        let BodyExpressionKind::Path(path) = &design.expression_node(operand).kind else { return false };
        let Some(PomResolution::Declaration(parameter)) = design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return false };
        if !matches!(design.declaration_data(parameter).kind, DeclarationKind::FnParam(FnParamData::Named { .. })) {
            return false;
        }
        self.expressions().infer(operand).is_some_and(|ty| self.is_optional_node(&ty))
    }

    /// Whether `ty` is a type whose value may be left out (`Omittable`, §3.2.2) over one node: a node of a nature, or a
    /// parameter that stands for one. This is the optional second node of a probe function.
    pub(super) fn is_optional_node(&mut self, ty: &CheckedType) -> bool {
        let CheckedType::Enum(nominal) = ty else { return false };
        let [GenericValue::Type(held)] = nominal.arguments.as_slice() else { return false };
        (matches!(held, CheckedType::Node(_)) || self.modules().is_nature_parameter(held)) && self.expressions().omission(ty).is_some()
    }

    /// Whether `operand` is `gnd` itself, the reference node of every continuous nature (§6 rule 1): a probe function reads
    /// it as it reads a handle, since it is no node of the function's own.
    pub(super) fn is_reference_node(&self, operand: BodyExpressionId) -> bool {
        let design = self.state.design;
        let BodyExpressionKind::Path(path) = &design.expression_node(operand).kind else { return false };
        matches!(design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Ground))
    }
}
