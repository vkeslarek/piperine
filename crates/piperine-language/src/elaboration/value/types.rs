//! The type arena of one run: every struct and enum the check reached becomes one
//! [`TypeData`] of the IR, so a source type prints as one Rust type and a host reads
//! its variant names.
//!
//! The arena is built once, before any body is lowered, in the declaration order of the design, so
//! [`ValueTypes::of`](super::expressions::ValueTypes) only looks a declaration up. A unit enum is an IR
//! enum like any other: its tag is its `Repr` layout (§2 rule 5), so carried bytes do not change.

use super::ValueLowering;
use std::collections::BTreeMap;

use piperine_ir::{AggregateData, TypeConstant, Derives, TypeFieldsForm, TypeData, IrTypeId, ModelTypeKind, ValueType, TypeVariantData};

use crate::pom::{DeclarationId, DeclarationKind, DeclaredFieldsForm as SourceForm, LanguageItem};
use crate::types::{FieldType, Length, Nominal, CheckedType, TypeSpelling};
use crate::elaboration::constants::EqualityPlan;
use crate::refusal::ValueForm;

/// The entry of the IR's type arena each reached struct and enum declaration has.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct TypeArena {
    /// The arena index of each declaration.
    ids: BTreeMap<DeclarationId, IrTypeId>,
    /// The arena index of each instance of a generic struct or enum, by its declaration and arguments (`Pair<f64>`).
    instances: BTreeMap<Nominal, IrTypeId>,
    /// The IR types of the fields of each arena entry, by arena index: one list for a struct, one
    /// per variant for an enum.
    shapes: Vec<Vec<Vec<ValueType>>>,
}

impl TypeArena {
    /// The arena over `decls`, numbered in their order.
    fn over(decls: &[DeclarationId]) -> TypeArena {
        TypeArena { ids: decls.iter().enumerate().map(|(index, decl)| (*decl, IrTypeId(index as u32))).collect(), instances: BTreeMap::new(), shapes: Vec::new() }
    }

    /// The entry of the instance `nominal` of a generic struct or enum, `None` before it is registered.
    fn instance_id(&self, nominal: &Nominal) -> Option<IrTypeId> {
        self.instances.get(nominal).copied()
    }

    /// The entry of the type `nominal` names: the declaration's own, or its instance when it has arguments.
    fn nominal_id(&self, nominal: &Nominal) -> Option<IrTypeId> {
        if nominal.arguments.is_empty() { self.id_of(nominal.declaration) } else { self.instance_id(nominal) }
    }

    /// The IR types of the fields of the arena struct `id`, in declaration order.
    pub(in crate::elaboration) fn field_types(&self, id: IrTypeId) -> &[ValueType] {
        self.shapes.get(id.index()).and_then(|shape| shape.first()).map_or(&[], Vec::as_slice)
    }

    /// The IR types of the fields of variant `variant` of the arena enum `id`.
    /// Whether the enum `id` has no field in any variant: a value of it is its tag.
    pub(in crate::elaboration) fn is_unit_only(&self, id: IrTypeId) -> bool {
        self.shapes.get(id.index()).is_some_and(|variants| variants.iter().all(Vec::is_empty))
    }

    /// The types of the fields of variant `variant` of the enum `id`, in order; none for a variant of no
    /// field or an entry the arena does not hold.
    pub(in crate::elaboration) fn variant_field_types(&self, id: IrTypeId, variant: u32) -> &[ValueType] {
        self.shapes.get(id.index()).and_then(|shape| shape.get(variant as usize)).map_or(&[], Vec::as_slice)
    }

    /// Every instance of the generic struct or enum `decl` in the arena, with its entry.
    pub(super) fn instances_of(&self, decl: DeclarationId) -> Vec<(Nominal, IrTypeId)> {
        self.instances.iter().filter(|(nominal, _)| nominal.declaration == decl).map(|(nominal, id)| (nominal.clone(), *id)).collect()
    }

    /// The entry of the struct or enum `decl`, `None` when the check did not reach it.
    pub(super) fn id_of(&self, decl: DeclarationId) -> Option<IrTypeId> {
        self.ids.get(&decl).copied()
    }

    /// The IR type of `ty` where it is built of arena entries and scalars: a struct, an enum, a tuple
    /// or an array of them. `None` for an `Option` (a pair of values in value code, §2 of
    /// `compound.rs`) and for a type no value has.
    pub(in crate::elaboration) fn of(&self, ty: &CheckedType, scalar: impl Fn(&CheckedType) -> Option<ValueType> + Copy) -> Option<ValueType> {
        match ty {
            CheckedType::Struct(nominal) => self.nominal_id(nominal).map(ValueType::Struct),
            CheckedType::Enum(nominal) => self.nominal_id(nominal).map(ValueType::Enum),
            CheckedType::Tuple(items) => items.iter().map(|item| self.of(item, scalar).or_else(|| scalar(item))).collect::<Option<Vec<_>>>().map(ValueType::Tuple),
            CheckedType::Array(element, Length::Fixed(length)) => self.of(element, scalar).or_else(|| scalar(element)).map(|element| ValueType::Array(Box::new(element), *length)),
            _ => None,
        }
    }
}

impl ValueLowering<'_, '_, '_> {
    /// A folded value as the IR holds one of type `ty`: the constant evaluator names a unit variant
    /// by its position, which the IR holds as a composite constant of the variant.
    pub(in crate::elaboration) fn ir_constant(&mut self, value: TypeConstant, ty: &ValueType) -> TypeConstant {
        match (value, ty) {
            (TypeConstant::Integer(position), ValueType::Enum(_)) => {
                TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: ty.clone(), variant: Some(position as u32), parts: Vec::new() }))
            }
            (other, _) => other,
        }
    }

    /// Adds every struct and enum the check reached to the IR's type arena, in the order of the
    /// design (`TypeArena::over`), before any body is lowered.
    pub(in crate::elaboration) fn build_type_arena(&mut self) {
        // a generic declaration has no entry of its own: its fields mention parameters; each instance has one
        let decls: Vec<DeclarationId> = self.state.types.aggregate_types().into_iter().filter(|decl| self.state.design.declaration_data(*decl).generics_span.is_none()).collect();
        self.state.values.type_arena = TypeArena::over(&decls);
        // every instance has its number before any entry is built, so a field of a struct (or of another instance) that
        // holds one, `struct Cell { v: Logic<2> }`, finds the entry of its type
        let instances = self.reached_instances(&decls);
        for (position, nominal) in instances.iter().enumerate() {
            self.state.values.type_arena.instances.insert(nominal.clone(), IrTypeId((decls.len() + position) as u32));
        }
        for decl in decls {
            self.refuse_tag_wider_than_a_device(decl);
            let data = self.type_data(decl, &crate::types::Substitution::new());
            self.add_type_entry(data);
        }
        for nominal in &instances {
            let data = self.instance_data(nominal);
            self.add_type_entry(data);
        }
    }

    /// An enum whose `#[repr(uN)]` tag has more than 64 levels is legal to declare and to read in a const (§1.3.7), but no
    /// device lays out a tag of that width (ABI §3), so a design that holds one is refused by name.
    fn refuse_tag_wider_than_a_device(&mut self, decl: DeclarationId) {
        let wide = self.state.types.enum_tag(decl).is_some_and(|tag| tag.tag_levels > 64);
        if wide {
            let data = self.state.design.declaration_data(decl);
            let (file, span) = (data.file, data.span);
            self.refuse(file, span, ValueForm::EnumWhoseTagHasMoreThan64Levels);
        }
    }

    /// Every instance of a generic struct or enum the check reached: the ones a type of the check holds, the ones the
    /// fields of `decls` hold, and the ones the fields of an instance hold, each once.
    fn reached_instances(&self, decls: &[DeclarationId]) -> Vec<Nominal> {
        let mut found = self.state.types.generic_instances();
        for decl in decls {
            for owner in self.field_owners(*decl) {
                self.state.types.fields(owner).unwrap_or(&[]).iter().for_each(|field| field.value_type.generic_instances(&mut found));
            }
        }
        let mut next = 0;
        while let Some(nominal) = found.get(next).cloned() {
            for owner in self.field_owners(nominal.declaration) {
                self.state.types.instance_fields(owner, &nominal).iter().for_each(|field| field.value_type.generic_instances(&mut found));
            }
            next += 1;
        }
        // the enum `T?` is lowered as a presence and a payload, never as an entry of the arena
        let design = self.state.design;
        found.retain(|nominal| !CheckedType::Enum(nominal.clone()).is_optional(design));
        found
    }

    /// The declarations whose fields make the type `decl`: the struct itself, or each variant of an enum.
    fn field_owners(&self, decl: DeclarationId) -> Vec<DeclarationId> {
        match self.state.design.declaration_data(decl).kind {
            DeclarationKind::Struct(_) => vec![decl],
            _ => self.state.design.declaration_data(decl).children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::Variant(_))).collect(),
        }
    }

    /// Adds the arena entry `data`, after the ones before it.
    pub(super) fn add_type_entry(&mut self, data: TypeData) -> IrTypeId {
        let shape = match &data.kind {
            ModelTypeKind::Struct { fields, .. } => vec![fields.iter().map(|(_, ty)| ty.clone()).collect()],
            ModelTypeKind::Enum { variants, .. } => variants.iter().map(|v| v.fields.iter().map(|(_, ty)| ty.clone()).collect()).collect(),
        };
        self.state.values.type_arena.shapes.push(shape);
        self.state.builder.type_data(data)
    }

    /// The arena entry of every instance of a generic struct or enum the type `ty` holds, an instance's arguments
    /// before it, so a field of an instance finds its own type. A type that still mentions a parameter has none.
    pub(in crate::elaboration) fn register_instances(&mut self, ty: &CheckedType) {
        let mut found = Vec::new();
        ty.generic_instances(&mut found);
        let design = self.state.design;
        for nominal in found.into_iter().filter(|nominal| !CheckedType::Enum(nominal.clone()).is_optional(design)) {
            self.register_instance(&nominal);
        }
    }

    /// The arena entry of the instance `nominal` (nothing when it is registered), added after the ones before it.
    fn register_instance(&mut self, nominal: &Nominal) {
        if self.state.values.type_arena.instance_id(nominal).is_some() {
            return;
        }
        let data = self.instance_data(nominal);
        let id = self.add_type_entry(data);
        self.state.values.type_arena.instances.insert(nominal.clone(), id);
    }

    /// The entry of the instance `nominal`, named `Pair<f64>` and recording `instance`, its fields the declaration's with
    /// the arguments put in the place of the parameters.
    fn instance_data(&self, nominal: &Nominal) -> TypeData {
        let substitution = crate::types::Substitution::of(&crate::types::GenericSignature::of(self.state.design, nominal.declaration), &nominal.arguments);
        let mut data = self.type_data(nominal.declaration, &substitution);
        let arguments = nominal.arguments_spelled(self.state.design, TypeSpelling::Path);
        data.name = format!("{}{arguments}", data.name);
        data.path = format!("{}{arguments}", data.path);
        data.instance = Some(piperine_ir::GenericInstance { item: self.state.design.declaration_data(nominal.declaration).name.as_ref().map_or_else(String::new, |n| n.text.clone()), arguments: nominal.arguments.iter().map(|argument| argument.spell(self.state.design, TypeSpelling::Path)).collect() });
        data
    }

    /// The arena entry of the declaration `decl`: its name, path, origin, fields or variants and the
    /// traits it derives.
    fn type_data(&self, decl: DeclarationId, substitution: &crate::types::Substitution) -> TypeData {
        let data = self.state.design.declaration_data(decl);
        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let kind = match &data.kind {
            DeclarationKind::Struct(s) => ModelTypeKind::Struct { form: Self::fields_form(s.form), fields: self.field_list(decl, substitution) },
            _ => self.enum_kind(decl, substitution),
        };
        TypeData { name, path: TypeSpelling::Path.declaration(self.state.design, decl).unwrap_or_default(), origin: self.state.locator.declaration(decl), kind, derives: self.derives_of(decl, substitution), instance: None, repr: Default::default() }
    }

    /// The source's way of writing fields as the IR's.
    fn fields_form(form: SourceForm) -> TypeFieldsForm {
        match form {
            SourceForm::Named => TypeFieldsForm::Named,
            SourceForm::Tuple => TypeFieldsForm::Tuple,
            SourceForm::Unit => TypeFieldsForm::Unit,
        }
    }

    /// The fields of the struct or variant `owner` with their IR types; a positional field is named by
    /// its index.
    fn field_list(&self, owner: DeclarationId, substitution: &crate::types::Substitution) -> Vec<(String, ValueType)> {
        let fields: &[FieldType] = self.state.types.fields(owner).unwrap_or(&[]);
        fields.iter().enumerate().map(|(index, field)| (field.name.clone().unwrap_or_else(|| index.to_string()), self.field_type(&substitution.apply(&field.value_type)))).collect()
    }

    /// The IR type of a field: the type a value of it has, `Option` held as one value.
    fn field_type(&self, ty: &CheckedType) -> ValueType {
        match ty.optional_payload(self.state.design) {
            Some(inner) => ValueType::Option(Box::new(self.field_type(inner))),
            None if matches!(ty, CheckedType::Str) => ValueType::Text,
            None => self.value_type(ty).unwrap_or(ValueType::Unit),
        }
    }

    /// The IR type of a value held as one value, which a carrier, a param or a record field is: as
    /// `value_type`, with an `Option` kept as `ValueType::Option` (the pair of value code is for
    /// code that reads its halves) at any depth of a tuple or an array. `None` for a type no
    /// value has.
    pub(in crate::elaboration) fn stored_type(&self, ty: &CheckedType) -> Option<ValueType> {
        match ty {
            CheckedType::Unit => Some(ValueType::Unit),
            CheckedType::Enum(_) if let Some(inner) = ty.optional_payload(self.state.design) => self.stored_type(inner).map(|inner| ValueType::Option(Box::new(inner))),
            CheckedType::Tuple(items) => items.iter().map(|item| self.stored_type(item)).collect::<Option<Vec<_>>>().map(ValueType::Tuple),
            CheckedType::Array(element, Length::Fixed(length)) => self.stored_type(element).map(|element| ValueType::Array(Box::new(element), *length)),
            other => self.value_type(other),
        }
    }

    /// The tag and the variants of the enum `decl`.
    fn enum_kind(&self, decl: DeclarationId, substitution: &crate::types::Substitution) -> ModelTypeKind {
        let tag = self.state.types.enum_tag(decl);
        let variants = self.state.design.declaration_data(decl).children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Variant(_)));
        let variants = variants
            .enumerate()
            .map(|(index, variant)| {
                let data = self.state.design.declaration_data(variant);
                let form = match &data.kind {
                    DeclarationKind::Variant(v) => Self::fields_form(v.form),
                    _ => TypeFieldsForm::Unit,
                };
                let discriminant = tag.and_then(|t| t.discriminants.get(index).copied()).unwrap_or(index as i128);
                TypeVariantData { name: data.name.as_ref().map_or_else(String::new, |n| n.text.clone()), discriminant, form, fields: self.field_list(variant, substitution) }
            })
            .collect();
        ModelTypeKind::Enum { tag_levels: tag.map_or(0, |t| t.tag_levels), variants }
    }

    /// Whether the default of `ty` is the one the IR derives (H.8 rule 4): `None` for an `Option`, the default of each part
    /// for a tuple and an array, and for a struct that derives `Default` with fields whose defaults are derived; a type that
    /// writes its own `impl Default` is not.
    fn default_is_derived(&self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Tuple(items) => items.iter().all(|item| self.default_is_derived(item)),
            // the IR reads an `Option` by its payload, as it reads an array by its element
            CheckedType::Array(element, _) => self.default_is_derived(element),
            CheckedType::Enum(_) if let Some(inner) = ty.optional_payload(self.state.design) => self.default_is_derived(inner),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => {
                self.state.types.derives(nominal.declaration, LanguageItem::Default)
                    && self.state.types.instance_fields(nominal.declaration, nominal).iter().all(|field| self.default_is_derived(&field.value_type))
            }
            _ => true,
        }
    }

    /// The traits `decl`, its parameters given by `substitution`, derives. Every value of the language is copied where it is
    /// used (§1.4.6), so the generated Rust type always is `Clone` and `Copy`; a carried type needs `PartialEq` for its
    /// encoding, so `Repr` implies it. `Default` is derived in the IR only when the default of every field is derived too: a
    /// field whose type writes its own `impl Default` has a default only the elaborator builds (H.8 rule 4, `methods.rs`).
    fn derives_of(&self, decl: DeclarationId, substitution: &crate::types::Substitution) -> Derives {
        let listed = |item: LanguageItem| self.state.types.derives(decl, item);
        let repr = listed(LanguageItem::Repr);
        // a derived `==` over a part some written impl compares runs part by part (`derived_equality.rs`), never as the IR's `==`,
        // and so do the derives that require it
        let partial_eq = (listed(LanguageItem::PartialEq) && self.parts_compare_by_structure(decl, substitution)) || repr;
        Derives {
            clone: true,
            copy: true,
            partial_eq,
            eq: listed(LanguageItem::Eq) && partial_eq,
            partial_ord: listed(LanguageItem::PartialOrd) && partial_eq,
            ord: listed(LanguageItem::Ord) && partial_eq,
            default: listed(LanguageItem::Default) && self.state.types.fields(decl).unwrap_or(&[]).iter().all(|field| self.default_is_derived(&substitution.apply(&field.value_type))),
            debug: listed(LanguageItem::Debug),
            hash: listed(LanguageItem::Hash),
            repr,
        }
    }

    /// Whether every field of `decl` (of each variant of an enum), its parameters given by `substitution`, compares by the IR's
    /// structural `==`: none reaches a written `impl PartialEq`.
    fn parts_compare_by_structure(&self, decl: DeclarationId, substitution: &crate::types::Substitution) -> bool {
        let owners: Vec<DeclarationId> = match self.state.design.declaration_data(decl).kind {
            DeclarationKind::Enum(_) => self.state.constants.variants_of(decl),
            _ => vec![decl],
        };
        owners.iter().flat_map(|owner| self.state.types.fields(*owner).unwrap_or(&[]).iter()).all(|field| matches!(self.state.constants.equality_plan(&substitution.apply(&field.value_type)), EqualityPlan::Structural))
    }
}
