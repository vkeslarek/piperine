//! An optional reference has no expression (§3.2.8, exception 1; P2.12): a parameter of type `H?`, `H` a nature type, is bound by
//! a reference or left out, and `None` or `Some(n)` written for it is `E0180`. A type rule would accept both, so the refusal is
//! one of its own.

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, PomResolution};
use crate::types::CheckedType;

use super::ExpressionTyping;

impl ExpressionTyping<'_, '_> {
    /// The argument `expr` of a parameter of type `expected`, when that is an optional reference: `false` for any other type,
    /// which the plain argument rule judges. A reference of the payload's type is taken, lifted (§3.2.3).
    pub(in crate::types) fn optional_reference_argument(&mut self, expr: BodyExpressionId, expected: &CheckedType) -> bool {
        let design = self.state.design;
        let Some(payload) = expected.optional_payload(design).cloned() else { return false };
        if !matches!(payload, CheckedType::Carrier { .. } | CheckedType::Node(_) | CheckedType::AnyNode) {
            return false;
        }
        if matches!(expected, CheckedType::Enum(nominal) if self.writes_a_variant_of(expr, nominal.declaration)) {
            let (file, span) = (self.file_of_expression(expr), design.expression_node(expr).span);
            let message = format!("a parameter of the reference type `{}` takes a reference or is left out: `None` and `Some(..)` are not written for it (§3.2.8)", expected.name(design));
            self.coded(file, "E0180", span, message, "an optional reference has no expression");
            self.state.result.expressions[expr.index()] = Some(expected.clone());
            return true;
        }
        if let CheckedType::Carrier { value, .. } = &payload
            && self.reference_stands(expr, &payload)
        {
            self.lift_read_reference(expr, value);
            return true;
        }
        false
    }

    /// Refuses each of `nodes`, the nodes a probe or a function over a carrier is given, that is written as a value of `Option`, `None` or `Some(..)`: `true` when there is one.
    /// These calls judge their nodes by nature, not each by the type of its parameter, so the refusal is asked for by itself.
    pub(in crate::types) fn refuse_optional_nodes(&mut self, nodes: impl IntoIterator<Item = BodyExpressionId>) -> bool {
        let design = self.state.design;
        let mut refused = false;
        for node in nodes {
            if !design.names_none(node) && !design.applies_some(node) {
                continue;
            }
            let (file, span) = (self.file_of_expression(node), design.expression_node(node).span);
            let message = "the node of a branch is a reference: it is named, or the second one left out, and `None` and `Some(..)` are not written for it (§3.2.8)".to_string();
            self.coded(file, "E0180", span, message, "an optional reference has no expression");
            refused = true;
        }
        refused
    }

    /// The type a parameter of type `ty` has inside its function (§3.2.8): the optional of a discrete reference is read as the
    /// optional of the value its carrier holds, since the caller passes what it reads (`lift_read_reference`); every other
    /// type is itself. A parameter read so is noted, as it stands for the reference the call names.
    pub(super) fn parameter_in_the_body(&mut self, parameter: DeclarationId, ty: CheckedType) -> CheckedType {
        let read = self.read_in_the_body(ty.clone());
        if read != ty {
            self.state.result.handles.insert_optional(parameter);
        }
        read
    }

    /// The type a parameter of type `ty` is read as, noting nothing ([`Self::parameter_in_the_body`]).
    pub(super) fn read_in_the_body(&self, ty: CheckedType) -> CheckedType {
        let design = self.state.design;
        let read = match ty.optional_payload(design) {
            Some(CheckedType::Carrier { value, .. }) => CheckedType::optional(design, (**value).clone()),
            _ => None,
        };
        read.unwrap_or(ty)
    }

    /// Whether `expr` is written as a variant of `enumeration`, alone or applied to its payload.
    fn writes_a_variant_of(&self, expr: BodyExpressionId, enumeration: DeclarationId) -> bool {
        let design = self.state.design;
        let variant = |path: BodyExpressionId| match design.expression_node(path).kind {
            BodyExpressionKind::Path(path) => matches!(design.path_node(path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Declaration(found)) if design.declaration_data(found).parent == Some(enumeration)),
            _ => false,
        };
        match &design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.writes_a_variant_of(*inner, enumeration),
            BodyExpressionKind::Path(_) => variant(expr),
            BodyExpressionKind::Call { callee, .. } => variant(*callee),
            _ => false,
        }
    }
}
