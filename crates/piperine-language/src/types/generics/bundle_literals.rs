//! What a bundle literal written at a port teaches a placement (§7 rule 8, §3.8.7): `M(P { a: b })` at `p: P<T>` gives `T` what a bundle
//! carrier of that `struct` would, from the arguments written on the literal's head, then from what each of its fields names.

use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, StructClass};

use super::GenericsSolver;
use super::inference::Inference;
use crate::types::CheckedType;

impl GenericsSolver<'_, '_> {
    /// Learns the open parameters of a placement from the connection `value` when it is a literal of the bundle the port of type `port`
    /// takes: `false` for any other connection, `None` after a refusal. `natures` is the one of `learn_from_reference`.
    pub(super) fn learn_from_bundle_literal(&mut self, inference: &mut Inference<'_>, natures: &mut Vec<(DeclarationId, DeclarationId)>, port: &CheckedType, value: BodyExpressionId) -> Option<bool> {
        let design = self.state.design;
        let literal = design.inside_parentheses(value);
        let node = design.expression_node(literal);
        let (CheckedType::Struct(bundle), BodyExpressionKind::Struct { path, fields, class: StructClass::BundleLiteral }) = (port, &node.kind) else { return Some(false) };
        if self.modules().literal_names(*path) != Some(bundle.declaration) {
            return Some(false);
        }
        let signature = self.generic_signature(bundle.declaration);
        let mut head = Inference::new(&signature);
        let file = self.file_of_expression(literal);
        self.explicit_arguments(&mut head, &signature, literal, bundle.declaration, file, node.span)?;
        for (parameter, declared) in signature.parameters().iter().zip(&bundle.arguments) {
            if let Some(written) = head.found().get(parameter.declaration) {
                inference.unify_value(declared, written);
            }
        }
        for field in fields {
            let Some((_, declared)) = self.modules().bundle_field(bundle, &field.name.text) else { continue };
            if self.learn_from_bundle_literal(inference, natures, &declared, field.value)? {
                continue;
            }
            // a field that names neither is `E0263` where the literal is connected
            let named = self.carriers().declared_port(field.value).map(|(_, ty)| ty);
            if let Some(given) = named.or_else(|| self.modules().bundle_named_type(field.value)).or_else(|| self.modules().written_references(field.value)) {
                self.learn_from_reference(inference, natures, &declared, &given, field.value)?;
            }
        }
        Some(true)
    }
}
