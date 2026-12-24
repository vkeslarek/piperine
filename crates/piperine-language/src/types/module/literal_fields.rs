//! What a bundle literal is judged by beside its fields' names (§7 rule 8): the arguments on its head, and that of each literal nested in
//! it, against the type of the port, and an array of carriers or nodes written in place for a field.

use super::ModuleTyping;
use crate::types::carrier::nature_identity::NatureIdentity;
use crate::msl::ast::Direction;
use crate::pom::{BodyExpressionId, BodyExpressionKind, StructClass};
use crate::types::generics::inference::Inference;
use crate::types::{CheckedType, Nominal};

impl ModuleTyping<'_, '_> {
    /// Whether `value`, when it is a bundle literal, is one of the bundle `expected`: of its `struct`, with the arguments its head writes
    /// those of `expected`, and so each literal nested in it. `false` after the `E0251` of one that is not, as a bundle carrier of another
    /// type is refused (§7 rule 14).
    pub(super) fn literal_is_of(&mut self, value: BodyExpressionId, expected: &CheckedType) -> bool {
        let design = self.state.design;
        let literal = design.inside_parentheses(value);
        let node = design.expression_node(literal);
        let (CheckedType::Struct(bundle), BodyExpressionKind::Struct { path, fields, class: StructClass::BundleLiteral }) = (expected, &node.kind) else { return true };
        let file = self.file_of_expression(literal);
        let named = self.literal_names(*path);
        if named != Some(bundle.declaration) {
            let message = format!("a literal of `{}` is given where the bundle is `{}` (§7 rule 8)", self.struct_name(named), expected.name(design));
            self.coded(file, "E0251", node.span, message, "bundle of another type");
            return false;
        }
        let signature = self.generics().generic_signature(bundle.declaration);
        let mut head = Inference::new(&signature);
        if self.generics().explicit_arguments(&mut head, &signature, literal, bundle.declaration, file, node.span).is_none() {
            return false;
        }
        let arguments = signature.parameters().iter().zip(&bundle.arguments).map(|(parameter, given)| head.found().get(parameter.declaration).unwrap_or(given).clone()).collect();
        let written = CheckedType::Struct(Nominal { declaration: bundle.declaration, arguments });
        if !written.fits(expected) {
            let message = format!("a literal of `{}` is given where the bundle is `{}` (§7 rules 8 and 14)", written.name(design), expected.name(design));
            self.coded(file, "E0251", node.span, message, "bundle of another type");
            return false;
        }
        fields.iter().all(|field| match self.bundle_field(bundle, &field.name.text) {
            Some((_, declared)) => self.literal_is_of(field.value, &declared),
            None => true,
        })
    }

    /// Connects `value`, an array written in place of carriers or nodes of the nature the field `expected` holds, as an array port of
    /// the direction `direction` takes it (§8.1.10). `false`, with nothing done, for any other value.
    pub(super) fn connects_written_array(&mut self, value: BodyExpressionId, expected: &CheckedType, direction: Option<Direction>) -> bool {
        let is_array = matches!(expected, CheckedType::Array(..));
        // `[a, gnd]` is an array of nodes, though `gnd` names no carrier
        let given = self.written_references(value).or_else(|| self.written_nodes(value));
        if !is_array || !given.is_some_and(|given| self.same_elements(&given, expected)) {
            return false;
        }
        self.connect_array(value, direction, expected);
        true
    }

    /// The type of `value`, an array of nodes written in place and typed already. `None` for any other expression.
    fn written_nodes(&self, value: BodyExpressionId) -> Option<CheckedType> {
        let design = self.state.design;
        let written = design.inside_parentheses(value);
        let is_written = matches!(design.expression_node(written).kind, BodyExpressionKind::Array(_) | BodyExpressionKind::ArrayRepeat { .. });
        self.state.result.expressions[written.index()].clone().filter(|ty| is_written && matches!(ty.innermost(), CheckedType::Node(_)))
    }

    /// Whether the field `expected` of a bundle literal takes `value`, the carrier or the node `named` names, or `gnd`, a node of every
    /// continuous nature (§7 rule 8, §8.1.10). One it takes is typed as every connection is.
    pub(super) fn connects_reference(&mut self, value: BodyExpressionId, named: Option<&CheckedType>, expected: &CheckedType) -> bool {
        let Some(named) = named else {
            return matches!(expected, CheckedType::Node(_)) && self.expressions().infer(value) == Some(CheckedType::AnyNode);
        };
        let fits = match (expected, named) {
            (CheckedType::Node(wanted), CheckedType::Node(found)) => NatureIdentity::compatible(self.state.design, *wanted, *found),
            (wanted, found) => wanted == found,
        };
        if !fits {
            return false;
        }
        self.expressions().infer(value);
        self.carriers().note_chosen_elements(value, "the index in a connection");
        true
    }
}
