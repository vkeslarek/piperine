//! The values of generic structs and enums (part I §3.8, §1.3): a constructor of a generic
//! type finds the type's arguments from the fields it is given and the type it is expected to
//! have, a field read and a pattern see the field types with the arguments substituted, and a
//! derive holds for the arguments that implement it (H.8 rule 6).

use crate::msl::Span;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, FileId};

use crate::types::value::aggregate::FieldType;
use super::GenericsSolver;
use super::inference::Inference;
use crate::types::{GenericSignature, GenericValue, Nominal, Substitution, CheckedType};

impl GenericsSolver<'_, '_> {
    /// The type of the generic declaration `decl` written over its own parameters (`Pair<T, U>`), which
    /// the field types of its layout mention; the type itself, plain, for a declaration that is not generic.
    pub(in crate::types) fn open_type(&mut self, decl: DeclarationId) -> CheckedType {
        let signature = GenericSignature::of(self.state.design, decl);
        let arguments = signature
            .parameters()
            .iter()
            .map(|parameter| match parameter.kind {
                crate::types::ParameterKind::Const(_) => GenericValue::Const(crate::types::ConstTerm::Param(parameter.declaration)),
                _ => GenericValue::Type(CheckedType::Param(parameter.declaration)),
            })
            .collect();
        let nominal = Nominal { declaration: decl, arguments };
        if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Enum(_)) { CheckedType::Enum(nominal) } else { CheckedType::Struct(nominal) }
    }

    /// What the parameters of the type of `ty` are replaced by: its own arguments.
    pub(in crate::types) fn nominal_substitution(&self, nominal: &Nominal) -> Substitution {
        Substitution::of(&GenericSignature::of(self.state.design, nominal.declaration), &nominal.arguments)
    }

    /// The fields of `owner` (a struct, or a variant) as the instance `scrutinee` has them: the declared
    /// field types with the arguments of the type substituted.
    pub(in crate::types) fn instance_layout(&mut self, owner: DeclarationId, scrutinee: &CheckedType) -> Option<Vec<FieldType>> {
        let layout = self.expressions().fields_of(owner)?;
        let (CheckedType::Struct(nominal) | CheckedType::Enum(nominal)) = scrutinee else { return Some(layout) };
        if nominal.arguments.is_empty() {
            return Some(layout);
        }
        let substitution = self.nominal_substitution(nominal);
        Some(layout.into_iter().map(|field| FieldType { value_type: self.substitute(&substitution, &field.value_type), ..field }).collect())
    }

    /// The type a constructor builds once its arguments are found, and the field types under them. A
    /// type that is not generic is `open` and its `layout` as they are. For a generic one each
    /// `(field position, value)` of `values` gives what its type says about the arguments, the type the
    /// expression is expected to have (`call_expected`) the rest, a default fills a parameter left
    /// open, and a parameter nothing gives is `E0181`; each argument must satisfy its bounds (`E0187`).
    pub(in crate::types) fn close_constructor(&mut self, expr: BodyExpressionId, open: CheckedType, layout: Vec<FieldType>, values: &[(usize, BodyExpressionId)], file: FileId, span: Span) -> Option<(CheckedType, Vec<FieldType>)> {
        let (CheckedType::Struct(nominal) | CheckedType::Enum(nominal)) = &open else { return Some((open, layout)) };
        if nominal.arguments.is_empty() {
            return Some((open, layout));
        }
        let type_decl = nominal.declaration;
        let signature = self.generic_signature(type_decl);
        let mut inference = Inference::new(&signature);
        self.learn_from_expected(&mut inference, expr, &open);
        let known = inference.found().clone();
        // the values whose type does not depend on their position first, then the literals, which take the type found
        // (and the types a `Lift` position may take, `settle_deferred`) or else their default (§1.4.2)
        for literals in [false, true] {
            if literals {
                inference.settle_deferred();
            }
            for (position, value) in values {
                let Some(field) = layout.get(*position) else { continue };
                if Self::closed(&field.value_type, &known) || self.expressions().literal_waits_for_position(*value) != literals || (literals && !self.mentions_open_parameter(&field.value_type, &inference)) {
                    continue;
                }
                if let Some(given) = self.expressions().infer(*value) {
                    inference.unify(&field.value_type, &given);
                }
            }
        }
        let substitution = self.complete_arguments(&mut inference, &signature, type_decl, type_decl, file, span)?;
        let arguments: Vec<GenericValue> = signature.parameters().iter().filter_map(|parameter| substitution.get(parameter.declaration).cloned()).collect();
        self.arguments_satisfy_bounds(&signature, &arguments, (type_decl, &Substitution::new()), file, span)?;
        let closed = Nominal { declaration: type_decl, arguments };
        let ty = if matches!(self.state.design.declaration_data(type_decl).kind, DeclarationKind::Enum(_)) { CheckedType::Enum(closed) } else { CheckedType::Struct(closed) };
        let fields = layout.into_iter().map(|field| FieldType { value_type: self.substitute(&substitution, &field.value_type), ..field }).collect();
        Some((ty, fields))
    }
}
