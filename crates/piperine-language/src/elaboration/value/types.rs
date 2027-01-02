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
use crate::types::{CheckedType, FieldType, GenericInstances, GenericSignature, Length, Nominal, Substitution, TypeSpelling};
use crate::elaboration::constants::EqualityPlan;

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

    /// How many entries the arena holds, which names the next one apart from them all.
    pub(super) fn entry_count(&self) -> usize {
        self.shapes.len()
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
    /// or an array of them. `None` for a type no value has.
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
        let mut found = self.state.types.generic_instances();
        // a bundle is its carriers, and no value
        found.keep(|nominal| !self.state.design.is_bundle_struct(nominal.declaration));
        for decl in &decls {
            self.add_field_instances(&Nominal::plain(*decl), &mut found);
        }
        let instances = self.with_field_instances(found);
        for (position, nominal) in instances.iter().enumerate() {
            self.state.values.type_arena.instances.insert(nominal.clone(), IrTypeId((decls.len() + position) as u32));
        }
        for decl in decls {
            let data = self.type_data(&Nominal::plain(decl));
            self.add_type_entry(data);
        }
        for nominal in &instances {
            self.refuse_mistyped_constant(nominal);
            self.refuse_fields_past_limit(nominal);
            let data = self.instance_data(nominal);
            self.add_type_entry(data);
        }
    }

    /// `found`, instances of generic structs and enums, and after them the ones the fields of an instance hold, each once.
    fn with_field_instances(&self, mut found: GenericInstances) -> Vec<Nominal> {
        let mut next = 0;
        while let Some(nominal) = found.at(next).cloned() {
            self.add_field_instances(&nominal, &mut found);
            next += 1;
        }
        found.into_ordered()
    }

    /// Adds to `found` the instances of generic structs and enums the fields of the type `nominal` hold, each once.
    fn add_field_instances(&self, nominal: &Nominal, found: &mut GenericInstances) {
        for owner in self.field_owners(nominal.declaration) {
            self.fields_of_instance(owner, nominal).iter().for_each(|field| field.value_type.generic_instances(found));
        }
    }

    /// The fields of `owner` (the struct `nominal` names, or a variant of the enum it names) with the arguments of `nominal` in the
    /// place of the parameters: every length and const argument they decide is a number, `T::WIDTH` included.
    pub(in crate::elaboration) fn fields_of_instance(&self, owner: DeclarationId, nominal: &Nominal) -> Vec<FieldType> {
        let substitution = Substitution::of(&GenericSignature::of(self.state.design, nominal.declaration), &nominal.arguments);
        self.state.types.instance_fields(owner, nominal).into_iter().map(|field| FieldType { value_type: self.with_widths_of(&substitution, &field.value_type), ..field }).collect()
    }

    /// The declarations whose fields make the type `decl`: the struct itself, or each variant of an enum.
    pub(in crate::elaboration) fn field_owners(&self, decl: DeclarationId) -> Vec<DeclarationId> {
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

    /// [`Self::value_type`] of the type `ty` of what a body declares, whose instances of generic types that only the arguments and the
    /// params of its module name (`S<n>`, `A<N>` under `M<2>`) are entered in the IR's types first.
    pub(in crate::elaboration) fn held_value_type(&mut self, ty: &CheckedType) -> Option<ValueType> {
        self.register_instances(ty);
        self.value_type(ty)
    }

    /// The arena entry of every instance of a generic struct or enum the type `ty` holds, and of every one the fields of
    /// those hold (`Outer<2>` holds an `Inner<2>`). A type that still mentions a parameter has none. Every new instance has
    /// its number before any entry is built, as in [`ValueLowering::build_type_arena`], so a field finds the entry of its type.
    pub(in crate::elaboration) fn register_instances(&mut self, ty: &CheckedType) {
        let mut found = GenericInstances::default();
        ty.generic_instances(&mut found);
        // the fields of a registered instance are registered: only a new one is opened
        found.keep(|nominal| self.state.values.type_arena.instance_id(nominal).is_none());
        if found.is_empty() {
            return;
        }
        let mut added = self.with_field_instances(found);
        added.retain(|nominal| self.state.values.type_arena.instance_id(nominal).is_none());
        let first = self.state.values.type_arena.entry_count();
        for (position, nominal) in added.iter().enumerate() {
            self.state.values.type_arena.instances.insert(nominal.clone(), IrTypeId((first + position) as u32));
        }
        for nominal in &added {
            self.refuse_mistyped_constant(nominal);
            self.refuse_fields_past_limit(nominal);
            let data = self.instance_data(nominal);
            self.add_type_entry(data);
        }
    }

    /// `E0180` at the const parameter the instance `nominal` gives a value its type does not take (`W<{ n }>` of `struct W<const N: u8>` with
    /// `n` 300, §3.8.3): one written over a param has its value here alone.
    fn refuse_mistyped_constant(&mut self, nominal: &Nominal) {
        let signature = GenericSignature::of(self.state.design, nominal.declaration);
        let Some((index, message)) = signature.refused_constant(&nominal.arguments) else { return };
        let declared = self.state.design.declaration_data(signature.parameters()[index].declaration);
        let (file, span) = (declared.file, declared.span);
        self.report(file, crate::msl::Diagnostic::new("E0180", message, span, "a const argument of another type"));
    }

    /// `E0104` at each field of the instance `nominal` that holds an array past the limit of Appendix C.2.1 for its arguments
    /// (`Buffer<8589934592>` of `struct Buffer<const N: usize> { words: [u8; N] }`).
    fn refuse_fields_past_limit(&mut self, nominal: &Nominal) {
        for owner in self.field_owners(nominal.declaration) {
            for field in self.state.types.instance_fields(owner, nominal) {
                let declared = self.state.design.declaration_data(field.declaration);
                let (file, span) = (declared.file, declared.span);
                self.refuse_array_past_limit(file, span, &field.value_type);
            }
        }
    }

    /// The entry of the instance `nominal`, named `Pair<f64>` and recording `instance`, its fields the declaration's with
    /// the arguments put in the place of the parameters.
    fn instance_data(&self, nominal: &Nominal) -> TypeData {
        let mut data = self.type_data(nominal);
        let arguments = nominal.arguments_spelled(self.state.design, TypeSpelling::Path);
        data.name = format!("{}{arguments}", data.name);
        data.path = format!("{}{arguments}", data.path);
        data.instance = Some(piperine_ir::GenericInstance { item: self.state.design.declaration_data(nominal.declaration).name.as_ref().map_or_else(String::new, |n| n.text.clone()), arguments: nominal.arguments.iter().map(|argument| argument.spell(self.state.design, TypeSpelling::Path)).collect() });
        data
    }

    /// The arena entry of the declaration `nominal` names: its name, path, origin, fields or variants (with the arguments of
    /// `nominal`) and the traits it derives.
    fn type_data(&self, nominal: &Nominal) -> TypeData {
        let decl = nominal.declaration;
        let data = self.state.design.declaration_data(decl);
        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let kind = match &data.kind {
            DeclarationKind::Struct(s) => ModelTypeKind::Struct { form: Self::fields_form(s.form), fields: self.field_list(decl, nominal) },
            _ => self.enum_kind(nominal),
        };
        TypeData { name, path: TypeSpelling::Path.declaration(self.state.design, decl).unwrap_or_default(), origin: self.state.locator.declaration(decl), kind, derives: self.derives_of(nominal), instance: None, repr: Default::default() }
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
    fn field_list(&self, owner: DeclarationId, nominal: &Nominal) -> Vec<(String, ValueType)> {
        self.fields_of_instance(owner, nominal).into_iter().enumerate().map(|(index, field)| (field.name.unwrap_or_else(|| index.to_string()), self.field_type(&field.value_type))).collect()
    }

    /// The IR type of a field: the type a value of it has.
    fn field_type(&self, ty: &CheckedType) -> ValueType {
        match ty {
            CheckedType::Str => ValueType::Text,
            other => self.value_type(other).unwrap_or(ValueType::Unit),
        }
    }

    /// The tag and the variants of the enum `nominal`.
    fn enum_kind(&self, nominal: &Nominal) -> ModelTypeKind {
        let decl = nominal.declaration;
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
                TypeVariantData { name: data.name.as_ref().map_or_else(String::new, |n| n.text.clone()), discriminant, form, fields: self.field_list(variant, nominal) }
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
            CheckedType::Array(element, _) => self.default_is_derived(element),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => {
                self.state.types.derives(nominal.declaration, LanguageItem::Default)
                    && self.state.types.instance_fields(nominal.declaration, nominal).iter().all(|field| self.default_is_derived(&field.value_type))
            }
            _ => true,
        }
    }

    /// The traits the type `nominal` derives. Every value of the language is copied where it is
    /// used (§1.4.6), so the generated Rust type always is `Clone` and `Copy`; a carried type needs `PartialEq` for its
    /// encoding, so `Repr` implies it. `Default` is derived in the IR only when the default of every field is derived too: a
    /// field whose type writes its own `impl Default` has a default only the elaborator builds (H.8 rule 4, `methods.rs`).
    fn derives_of(&self, nominal: &Nominal) -> Derives {
        let decl = nominal.declaration;
        let listed = |item: LanguageItem| self.state.types.derives(decl, item);
        let repr = listed(LanguageItem::Repr);
        // a derived `==` over a part some written impl compares runs part by part (`derived_equality.rs`), never as the IR's `==`,
        // and so do the derives that require it
        let partial_eq = (listed(LanguageItem::PartialEq) && self.parts_compare_by_structure(nominal)) || repr;
        Derives {
            clone: true,
            copy: true,
            partial_eq,
            eq: listed(LanguageItem::Eq) && partial_eq,
            partial_ord: listed(LanguageItem::PartialOrd) && partial_eq,
            ord: listed(LanguageItem::Ord) && partial_eq,
            default: listed(LanguageItem::Default) && self.fields_of_instance(decl, nominal).iter().all(|field| self.default_is_derived(&field.value_type)),
            debug: listed(LanguageItem::Debug),
            hash: listed(LanguageItem::Hash),
            repr,
        }
    }

    /// Whether every field of the type `nominal` (of each variant of an enum) compares by the IR's
    /// structural `==`: none reaches a written `impl PartialEq`.
    fn parts_compare_by_structure(&self, nominal: &Nominal) -> bool {
        let owners = self.field_owners(nominal.declaration);
        owners.into_iter().flat_map(|owner| self.fields_of_instance(owner, nominal)).all(|field| matches!(self.state.constants.equality_plan(&field.value_type), EqualityPlan::Structural))
    }
}
