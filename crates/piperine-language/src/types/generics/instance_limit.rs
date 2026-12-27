//! [`InstanceLimit`]: the limit of Appendix C.2.1 on the arrays the arguments of a generic struct or enum give its fields. A field
//! `words: [u8; N]` has no number of elements where it is declared, and `Buffer<4294967297>` gives it one: each distinct instance is
//! judged once, `E0104` at the field, with the instances its own fields hold.

use crate::pom::{BodyTypeId, BodyTypeKind, DeclarationId, DeclarationKind, PomResolution};
use crate::types::check::Checker;
use crate::types::{CheckedType, GenericInstances, GenericSignature, Nominal, Substitution};

/// Holds the generic instances a check reads to the limit of the elements of one array.
pub(in crate::types) struct InstanceLimit<'c, 'd> {
    /// The check that typed the declarations of the instances.
    checker: &'c mut Checker<'d>,
}

impl<'c, 'd> InstanceLimit<'c, 'd> {
    /// The judge of the instances `checker` reads.
    pub(in crate::types) fn new(checker: &'c mut Checker<'d>) -> Self {
        InstanceLimit { checker }
    }

    /// Judges every instance a type the check recorded holds.
    pub(in crate::types) fn judge_recorded(&mut self) {
        let instances = self.checker.state.result.generic_instances();
        self.judge(instances);
    }

    /// Judges every instance written outside `std`, whether or not a top reaches the item that writes it. What else is wrong with the
    /// type of such an item is told by the check that reaches the item.
    pub(in crate::types) fn judge_written(&mut self) {
        let design = self.checker.state.design;
        let written: Vec<BodyTypeId> = (0..design.type_count()).map(|index| BodyTypeId(index as u32)).filter(|ty| self.is_a_written_instance(*ty)).collect();
        let mut instances = GenericInstances::default();
        for ty in written {
            if let Some(lowered) = self.type_written(ty) {
                lowered.generic_instances(&mut instances);
            }
        }
        self.judge(instances);
    }

    /// The type the node `ty` writes, with nothing reported for it: a node that gives none is refused where the check types its owner.
    fn type_written(&mut self, ty: BodyTypeId) -> Option<CheckedType> {
        let owner = self.checker.state.design.type_node(ty).owner;
        let reported = std::mem::take(&mut self.checker.state.diagnostics);
        self.checker.state.values.begin_declaration(owner);
        let lowered = self.checker.expressions().lower_reference_type(ty);
        self.checker.state.diagnostics = reported;
        lowered
    }

    /// Whether the type node `ty`, written outside `std`, names a generic struct or enum.
    fn is_a_written_instance(&self, ty: BodyTypeId) -> bool {
        let design = self.checker.state.design;
        let node = design.type_node(ty);
        if !matches!(node.kind, BodyTypeKind::Path(_)) || design.is_declared_in_std(node.owner) {
            return false;
        }
        let PomResolution::Declaration(declaration) = design.type_resolution(ty) else { return false };
        let data = design.declaration_data(declaration);
        data.generics_span.is_some() && matches!(data.kind, DeclarationKind::Struct(_) | DeclarationKind::Enum(_))
    }

    /// `E0104` at each field of `instances`, and of the instances their fields hold, that holds an array past the limit.
    fn judge(&mut self, mut instances: GenericInstances) {
        let mut next = 0;
        while let Some(nominal) = instances.at(next).cloned() {
            for (field, value_type) in self.fields_of(&nominal) {
                value_type.generic_instances(&mut instances);
                if let Some(message) = value_type.array_past_limit() {
                    let declared = self.checker.state.design.declaration_data(field);
                    let (file, span) = (declared.file, declared.span);
                    self.checker.coded(file, "E0104", span, message, "too many elements");
                }
            }
            next += 1;
        }
    }

    /// The fields of the instance `nominal`, those of every variant for an enum, each with the type the arguments give it. A bundle has
    /// no layout, for no value holds it: its fields are the types they write.
    fn fields_of(&mut self, nominal: &Nominal) -> Vec<(DeclarationId, CheckedType)> {
        let (design, declaration) = (self.checker.state.design, nominal.declaration);
        if design.is_bundle_struct(declaration) {
            return self.fields_of_bundle(nominal);
        }
        let owners = match &design.declaration_data(declaration).kind {
            DeclarationKind::Struct(_) => vec![declaration],
            _ => self.checker.expressions().variants_of(declaration),
        };
        owners.into_iter().flat_map(|owner| self.checker.state.result.instance_fields(owner, nominal)).map(|field| (field.declaration, field.value_type)).collect()
    }

    /// The fields the bundle `nominal` declares, each with the type the arguments give what it writes.
    fn fields_of_bundle(&mut self, nominal: &Nominal) -> Vec<(DeclarationId, CheckedType)> {
        let design = self.checker.state.design;
        let substitution = Substitution::of(&GenericSignature::of(design, nominal.declaration), &nominal.arguments);
        let mut fields = Vec::new();
        for child in design.declaration_data(nominal.declaration).children.iter().copied() {
            let DeclarationKind::Field(field) = &design.declaration_data(child).kind else { continue };
            if let Some(written) = self.type_written(field.value_type) {
                fields.push((child, substitution.instantiate(&self.checker.state.result, &written)));
            }
        }
        fields
    }
}
