//! The levels of a value in a const expression (§2): the built-in and derived `encode` and `decode` lay a folded value out on
//! levels, and read one back, by the layouts of §2's table, so `encode`, `decode`, `cast` and `same` fold as they run. A type
//! with a hand-written `impl Repr` is laid out by its own `encode` and `decode`, called in its instance.

use std::cmp::Ordering;

use piperine_ir::{IrReal, TypeConstant};
use piperine_numbers::dynamic::DynamicInteger;

use super::composite::CompositeKind;
use super::control::ControlArgument;
use super::{ConstEval, ConstFault};
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, DeclarationKind, LanguageItem};
use crate::types::{CheckedType, GenericSignature, Length, Nominal, Substitution};

/// Where a value is being laid out or read: the expression a fault names.
#[derive(Clone, Copy)]
struct LevelSite(BodyExpressionId);

impl ConstEval<'_, '_> {
    /// The call `expr` of `function`, the `encode` or the `decode` of `Repr` that has no body (a derive, or the intrinsic one
    /// `std` writes for a built-in type), over `arguments`: the levels of the value, or the value the levels give. `None` for any
    /// other function.
    pub(super) fn engine_repr_call(&mut self, expr: BodyExpressionId, function: DeclarationId, arguments: &[ControlArgument]) -> Option<Result<TypeConstant, ConstFault>> {
        let data = self.design.declaration_data(function);
        let DeclarationKind::Fn(f) = &data.kind else { return None };
        let name = data.name.as_ref().map(|name| name.text.clone())?;
        if f.body.is_some() {
            return None;
        }
        let value = arguments.first().map(|argument| argument.value)?;
        if self.design.is_library_name(&name, LanguageItem::ReprEncode) {
            let subject = self.encoded_subject(expr)?;
            return Some(self.encoded(expr, &subject, value));
        }
        if self.design.is_library_name(&name, LanguageItem::ReprDecode) {
            let target = self.typed(expr)?.optional_payload(self.design)?.clone();
            return Some(self.decoded(expr, &target, value));
        }
        None
    }

    /// The type of the value the `encode` call `expr` lays out: its receiver's, or its first argument's for a call by path.
    fn encoded_subject(&self, expr: BodyExpressionId) -> Option<CheckedType> {
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::MethodCall { receiver, .. } => self.typed(*receiver),
            BodyExpressionKind::Call { arguments, .. } => self.typed(arguments.first()?.value),
            _ => None,
        }
    }

    /// The levels of `value`, of type `ty`, as the `[bool; WIDTH]` `encode` gives (§2 rule 8).
    pub(super) fn encoded(&mut self, expr: BodyExpressionId, ty: &CheckedType, value: TypeConstant) -> Result<TypeConstant, ConstFault> {
        let mut levels = Vec::new();
        self.put_levels(LevelSite(expr), ty, value, &mut levels)?;
        let parts = levels.into_iter().map(TypeConstant::Bool).collect();
        Ok(self.make(CompositeKind::Array, parts))
    }

    /// The `Option` of the value of type `ty` the levels `array` give, as `decode` gives it: `None` for a tag that names no
    /// variant (§2 rule 9).
    fn decoded(&mut self, expr: BodyExpressionId, ty: &CheckedType, array: TypeConstant) -> Result<TypeConstant, ConstFault> {
        let (_, parts) = self.parts_of(expr, array, "the levels of a `decode`")?;
        let levels = parts.iter().map(|part| match part {
            TypeConstant::Bool(level) => Ok(*level),
            _ => Err(ConstFault::mistyped(expr, "an `encode` that gives a level that is not a `bool`")),
        }).collect::<Result<Vec<bool>, _>>()?;
        let value = self.take_levels(LevelSite(expr), ty, &levels)?;
        Ok(self.make(CompositeKind::Option, value.into_iter().collect()))
    }

    /// The fault of an `encode` or `decode` over `ty`, which has no row of levels: a `str` or a function in the value is the
    /// program's fault, any other type one the check or this evaluator failed to lay out.
    fn without_layout(site: LevelSite, ty: &CheckedType) -> ConstFault {
        match ty {
            CheckedType::Str | CheckedType::Fn(..) => ConstFault::mistyped(site.0, "an `encode` of a type with no layout"),
            _ => ConstFault::internal(site.0, "an `encode` of a type with no layout"),
        }
    }

    /// The number of levels of `ty` (§2 table); `None` for a type with no layout of its own here.
    fn level_count(&mut self, site: LevelSite, ty: &CheckedType) -> Result<u32, ConstFault> {
        let no_layout = || ConstFault::internal(site.0, "an `encode` of a type with no layout");
        if let Some(entry) = self.impls.hand_written_repr(ty).map(|entry| entry.declaration) {
            let levels = self.hand_written_encode_type(entry, ty).ok_or_else(no_layout)?;
            return Ok(levels);
        }
        Ok(match ty {
            CheckedType::Unit => 0,
            CheckedType::Bool => 1,
            CheckedType::UnsignedInteger(bits) | CheckedType::Integer(bits) => u32::from(*bits),
            CheckedType::F16 => 16,
            CheckedType::F32 => 32,
            CheckedType::F64 => 64,
            CheckedType::F128 => 128,
            CheckedType::Array(element, Length::Fixed(count)) => self.level_count(site, element)? * u32::try_from(*count).map_err(|_| no_layout())?,
            CheckedType::Tuple(items) => items.iter().map(|item| self.level_count(site, item)).sum::<Result<u32, _>>()?,
            CheckedType::Enum(_) if let Some(payload) = ty.optional_payload(self.design) => 1 + self.level_count(site, &payload.clone())?,
            CheckedType::Struct(nominal) => self.field_types(nominal, nominal.declaration).iter().map(|field| self.level_count(site, field)).sum::<Result<u32, _>>()?,
            CheckedType::Enum(nominal) => {
                let tag = self.types.enum_tag(nominal.declaration).map(|tag| tag.tag_levels).ok_or_else(no_layout)?;
                tag + self.widest_payload(site, nominal)?
            }
            _ => return Err(Self::without_layout(site, ty)),
        })
    }

    /// The levels of the widest payload of the variants of the enum `nominal` (§2 rule 6).
    fn widest_payload(&mut self, site: LevelSite, nominal: &Nominal) -> Result<u32, ConstFault> {
        let mut widest = 0;
        for variant in self.variants_of(nominal.declaration) {
            let fields = self.field_types(nominal, variant);
            let width = fields.iter().map(|field| self.level_count(site, field)).sum::<Result<u32, _>>()?;
            widest = widest.max(width);
        }
        Ok(widest)
    }

    /// The types of the fields of `owner` (the struct `nominal` names, or one of its variants), its arguments in the place of its
    /// parameters.
    fn field_types(&self, nominal: &Nominal, owner: DeclarationId) -> Vec<CheckedType> {
        let substitution = Substitution::of(&GenericSignature::of(self.design, nominal.declaration), &nominal.arguments);
        self.types.fields(owner).unwrap_or(&[]).iter().map(|field| self.resolved(&substitution.apply(&field.value_type))).collect()
    }

    /// The level count of the hand-written `impl Repr` `entry` for `ty`: the length of the array its `encode` returns.
    fn hand_written_encode_type(&mut self, entry: DeclarationId, ty: &CheckedType) -> Option<u32> {
        let encode = self.impls.library_item(entry, LanguageItem::ReprEncode)?;
        let DeclarationKind::Fn(f) = &self.design.declaration_data(encode).kind else { return None };
        let written = f.return_type?;
        let outer = self.set_substitution(self.instance_of(entry, ty));
        let levels = match self.typed_written(written) {
            Some(CheckedType::Array(_, Length::Fixed(count))) => u32::try_from(count).ok(),
            _ => None,
        };
        self.set_substitution(outer);
        levels
    }

    /// What the hand-written `impl` `entry` binds its parameters to for `ty`.
    fn instance_of(&self, entry: DeclarationId, ty: &CheckedType) -> Substitution {
        self.self_type_bindings(entry, ty)
    }

    /// Appends the levels of `value`, of type `ty`, to `out`, level 0 first (§2 table).
    fn put_levels(&mut self, site: LevelSite, ty: &CheckedType, value: TypeConstant, out: &mut Vec<bool>) -> Result<(), ConstFault> {
        let no_layout = || ConstFault::internal(site.0, "an `encode` of a type with no layout");
        if let Some(entry) = self.impls.hand_written_repr(ty).map(|entry| entry.declaration) {
            return self.put_hand_written(site, entry, ty, value, out);
        }
        match (ty, value) {
            (CheckedType::Unit, _) => {}
            (CheckedType::Bool, TypeConstant::Bool(level)) => out.push(level),
            (CheckedType::UnsignedInteger(bits) | CheckedType::Integer(bits), value) => {
                let width = u32::from(*bits);
                let integer = self.integer_of(ty, value).ok_or_else(no_layout)?;
                let limbs = integer.canonical_limbs();
                let negative = ty.integer_shape().is_some_and(|(_, signed)| integer.compare(&DynamicInteger::from_i128(width, signed, 0)) == Ordering::Less);
                let fill = if negative { u64::MAX } else { 0 };
                out.extend((0..width).map(|k| (limbs.get(k as usize / 64).copied().unwrap_or(fill) >> (k % 64)) & 1 == 1));
            }
            (CheckedType::F64, TypeConstant::Real(real)) => Self::put_word(u128::from(real.get().to_bits()), 64, out),
            (CheckedType::F16 | CheckedType::F32 | CheckedType::F128, TypeConstant::FloatBits(bits)) => Self::put_word(bits, self.level_count(site, ty)?, out),
            (CheckedType::Array(element, _), value) => {
                let (_, parts) = self.parts_of(site.0, value, "an array to lay out")?;
                for part in parts {
                    self.put_levels(site, element, part, out)?;
                }
            }
            (CheckedType::Tuple(items), value) => {
                let (_, parts) = self.parts_of(site.0, value, "a tuple to lay out")?;
                for (item, part) in items.iter().zip(parts) {
                    self.put_levels(site, item, part, out)?;
                }
            }
            (CheckedType::Struct(nominal), value) => {
                let (_, parts) = self.parts_of(site.0, value, "a struct to lay out")?;
                for (field, part) in self.field_types(nominal, nominal.declaration).iter().zip(parts) {
                    self.put_levels(site, field, part, out)?;
                }
            }
            (CheckedType::Enum(nominal), value) if let Some(payload) = ty.optional_payload(self.design) => {
                let payload = payload.clone();
                let (_, parts) = self.parts_of(site.0, value, "an `Option` to lay out")?;
                out.push(!parts.is_empty());
                let start = out.len();
                if let Some(held) = parts.into_iter().next() {
                    self.put_levels(site, &payload, held, out)?;
                }
                let width = self.level_count(site, &CheckedType::Enum(nominal.clone()))? - 1;
                out.resize(start + width as usize, false);
            }
            (CheckedType::Enum(nominal), value) => self.put_variant(site, nominal, value, out)?,
            (ty, _) => return Err(Self::without_layout(site, ty)),
        }
        Ok(())
    }

    /// Appends the `bits` lowest levels of `word`.
    fn put_word(word: u128, bits: u32, out: &mut Vec<bool>) {
        out.extend((0..bits).map(|k| k < 128 && (word >> k) & 1 == 1));
    }

    /// Appends the levels of `value`, a variant of the enum `nominal`: its tag, then its payload padded to the widest (§2 rules
    /// 5 and 6).
    fn put_variant(&mut self, site: LevelSite, nominal: &Nominal, value: TypeConstant, out: &mut Vec<bool>) -> Result<(), ConstFault> {
        let no_layout = || ConstFault::internal(site.0, "an `encode` of a type with no layout");
        let (position, parts) = match value {
            TypeConstant::Integer(position) => (usize::try_from(position).map_err(|_| no_layout())?, Vec::new()),
            other => match self.parts_of(site.0, other, "a variant to lay out")? {
                (CompositeKind::Variant(position), parts) => (position as usize, parts),
                _ => return Err(no_layout()),
            },
        };
        let tag = self.types.enum_tag(nominal.declaration).cloned().ok_or_else(no_layout)?;
        let discriminant = *tag.discriminants.get(position).ok_or_else(no_layout)?;
        Self::put_word(discriminant as u128, tag.tag_levels, out);
        let start = out.len();
        let variant = *self.variants_of(nominal.declaration).get(position).ok_or_else(no_layout)?;
        for (field, part) in self.field_types(nominal, variant).iter().zip(parts) {
            self.put_levels(site, field, part, out)?;
        }
        let widest = self.widest_payload(site, nominal)?;
        out.resize(start + widest as usize, false);
        Ok(())
    }

    /// Appends the levels the hand-written `encode` of the `impl` `entry` gives for `value` of type `ty`, run in its instance.
    fn put_hand_written(&mut self, site: LevelSite, entry: DeclarationId, ty: &CheckedType, value: TypeConstant, out: &mut Vec<bool>) -> Result<(), ConstFault> {
        let encode = self.impls.library_item(entry, LanguageItem::ReprEncode).ok_or(ConstFault::internal(site.0, "an `encode` of a type with no layout"))?;
        let outer = self.set_substitution(self.instance_of(entry, ty));
        let levels = self.apply_function(site.0, encode, vec![ControlArgument { value: value }]);
        self.set_substitution(outer);
        let (_, parts) = self.parts_of(site.0, levels?, "the levels of an `encode`")?;
        for part in parts {
            let TypeConstant::Bool(level) = part else { return Err(ConstFault::mistyped(site.0, "an `encode` that gives a level that is not a `bool`")) };
            out.push(level);
        }
        Ok(())
    }

    /// The value of type `ty` the levels `levels` give, `None` for a tag that names no variant (§2 rule 9).
    fn take_levels(&mut self, site: LevelSite, ty: &CheckedType, levels: &[bool]) -> Result<Option<TypeConstant>, ConstFault> {
        let no_layout = || ConstFault::internal(site.0, "an `encode` of a type with no layout");
        if let Some(entry) = self.impls.hand_written_repr(ty).map(|entry| entry.declaration) {
            return self.take_hand_written(site, entry, ty, levels);
        }
        let word = |count: u32| (0..count.min(128)).filter(|k| levels.get(*k as usize).copied().unwrap_or(false)).fold(0_u128, |word, k| word | (1 << k));
        Ok(Some(match ty {
            CheckedType::Unit => self.make(CompositeKind::Tuple, Vec::new()),
            CheckedType::Bool => TypeConstant::Bool(levels.first().copied().unwrap_or(false)),
            CheckedType::UnsignedInteger(bits) | CheckedType::Integer(bits) => {
                let width = u32::from(*bits);
                let mut limbs = vec![0_u64; width.div_ceil(64) as usize];
                for (k, level) in levels.iter().take(width as usize).enumerate() {
                    limbs[k / 64] |= u64::from(*level) << (k % 64);
                }
                let signed = matches!(ty, CheckedType::Integer(_));
                self.integer_constant(&DynamicInteger::from_pattern(width, signed, &limbs))
            }
            CheckedType::F64 => TypeConstant::Real(IrReal::new(f64::from_bits(word(64) as u64))),
            CheckedType::F16 | CheckedType::F32 | CheckedType::F128 => TypeConstant::FloatBits(word(self.level_count(site, ty)?)),
            CheckedType::Array(element, Length::Fixed(count)) => {
                let parts = self.take_parts(site, &vec![(**element).clone(); usize::try_from(*count).map_err(|_| no_layout())?], levels)?;
                return Ok(parts.map(|parts| self.make(CompositeKind::Array, parts)));
            }
            CheckedType::Tuple(items) => return Ok(self.take_parts(site, items, levels)?.map(|parts| self.make(CompositeKind::Tuple, parts))),
            CheckedType::Struct(nominal) => {
                let fields = self.field_types(nominal, nominal.declaration);
                return Ok(self.take_parts(site, &fields, levels)?.map(|parts| self.make(CompositeKind::Struct, parts)));
            }
            CheckedType::Enum(_) if let Some(payload) = ty.optional_payload(self.design) => {
                if !levels.first().copied().unwrap_or(false) {
                    return Ok(Some(self.make(CompositeKind::Option, Vec::new())));
                }
                let held = self.take_levels(site, &payload.clone(), levels.get(1..).unwrap_or(&[]))?;
                return Ok(held.map(|held| self.make(CompositeKind::Option, vec![held])));
            }
            CheckedType::Enum(nominal) => return self.take_variant(site, nominal, levels),
            _ => return Err(Self::without_layout(site, ty)),
        }))
    }

    /// The values of `items`, read one after the other from `levels`; `None` when one of them is.
    fn take_parts(&mut self, site: LevelSite, items: &[CheckedType], levels: &[bool]) -> Result<Option<Vec<TypeConstant>>, ConstFault> {
        let mut parts = Vec::with_capacity(items.len());
        let mut at = 0_usize;
        for item in items {
            let count = self.level_count(site, item)? as usize;
            let slice = levels.get(at..at + count).unwrap_or(&[]);
            let Some(part) = self.take_levels(site, item, slice)? else { return Ok(None) };
            parts.push(part);
            at += count;
        }
        Ok(Some(parts))
    }

    /// The variant of the enum `nominal` the levels give: the variant whose discriminant the tag is, its payload read after the
    /// tag; `None` for a tag that names no variant (§2 rule 9).
    fn take_variant(&mut self, site: LevelSite, nominal: &Nominal, levels: &[bool]) -> Result<Option<TypeConstant>, ConstFault> {
        let tag = self.types.enum_tag(nominal.declaration).cloned().ok_or(ConstFault::internal(site.0, "an `encode` of a type with no layout"))?;
        let read = (0..tag.tag_levels.min(127)).filter(|k| levels.get(*k as usize).copied().unwrap_or(false)).fold(0_i128, |word, k| word | (1 << k));
        // a discriminant is the pattern of the tag's levels: a negative one is read modulo `2^N` (§1.3.7)
        let pattern = |discriminant: i128| if tag.tag_levels >= 127 { discriminant } else { discriminant.rem_euclid(1_i128 << tag.tag_levels) };
        let Some(position) = tag.discriminants.iter().position(|discriminant| pattern(*discriminant) == read) else { return Ok(None) };
        let variant = self.variants_of(nominal.declaration)[position];
        let fields = self.field_types(nominal, variant);
        if fields.is_empty() {
            return Ok(Some(TypeConstant::Integer(position as i128)));
        }
        let payload = levels.get(tag.tag_levels as usize..).unwrap_or(&[]);
        Ok(self.take_parts(site, &fields, payload)?.map(|parts| self.make(CompositeKind::Variant(position as u32), parts)))
    }

    /// The value the hand-written `decode` of the `impl` `entry` gives for `levels`, run in its instance for `ty`.
    fn take_hand_written(&mut self, site: LevelSite, entry: DeclarationId, ty: &CheckedType, levels: &[bool]) -> Result<Option<TypeConstant>, ConstFault> {
        let decode = self.impls.library_item(entry, LanguageItem::ReprDecode).ok_or(ConstFault::internal(site.0, "an `encode` of a type with no layout"))?;
        let array = self.make(CompositeKind::Array, levels.iter().copied().map(TypeConstant::Bool).collect());
        let outer = self.set_substitution(self.instance_of(entry, ty));
        let decoded = self.apply_function(site.0, decode, vec![ControlArgument { value: array }]);
        self.set_substitution(outer);
        let (_, parts) = self.parts_of(site.0, decoded?, "the `Option` a `decode` gives")?;
        Ok(parts.into_iter().next())
    }
}
