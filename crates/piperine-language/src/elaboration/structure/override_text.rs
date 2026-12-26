//! The text of a `--param` of a structural param (D24): the elaborator reads it by the param's type, because the
//! value selects the body's variant before any host can write it. An integer literal (decimal, `0x`, `0b`, `_`), a variant name of a
//! unit enum, `None`, `Some(value)` or a plain value of `T` for an `Option<T>`, a number, a flag.

use crate::msl::lexer::NumberLiteral;
use super::StructureLowering;
use super::structural::StructuralGiven;
use crate::msl::words::LiteralWord;
use piperine_ir::{AggregateData, TypeConstant, IrReal};

use crate::pom::{DeclarationId, DeclarationKind, LanguageItem};
use crate::elaboration::value::compound::EnumLayout;
use crate::types::CheckedType;

/// The integer literals of the language a text may be (Appendix A): the one reading both the elaborator and the host share.
pub struct LiteralText;

impl LiteralText {
    /// The integer a literal is, exactly: decimal, `0x` or `0b`, `_` between digits, a `-` in front; `None` for any other text
    /// (a point, an exponent, a letter).
    pub fn integer(text: &str) -> Option<i128> {
        let (negative, unsigned) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (radix, digits) = LiteralWord::radix_prefix(unsigned);
        if digits.is_empty() || digits.starts_with('_') || digits.ends_with('_') {
            return None;
        }
        let magnitude = i128::from_str_radix(&digits.replace('_', ""), radix).ok()?;
        Some(if negative { -magnitude } else { magnitude })
    }

    /// Whether the text of a float read as `bits` of `format` is out of the format's range: it rounded to an infinity and the text
    /// does not spell one (`inf`, `infinity`, signed or not). The one rule the elaborator and the host both apply.
    pub fn is_out_of_range(format: piperine_numbers::format::BinaryFormat, bits: u128, text: &str) -> bool {
        let spelled_infinite = LiteralWord::is_infinity(text);
        format.classify(bits) == piperine_numbers::format::FloatClass::Infinite && !spelled_infinite
    }
}

impl StructureLowering<'_, '_, '_> {
    /// The constant the text `text` is for the param `param`, read by the param's type; the reason it is none otherwise.
    pub(super) fn constant_of_text(&mut self, param: DeclarationId, text: &str) -> Result<TypeConstant, String> {
        let DeclarationKind::Param(declared) = &self.state.design.declaration_data(param).kind else { return Err("it is no param".to_string()) };
        let ty = self.typed_written(declared.value_type).ok_or_else(|| "its type has no text".to_string())?;
        self.constant_as(&ty, text.trim())
    }

    /// The value `value` of the param `param` with its leaf `leaf` (`.x`, `[2]`, `.law.k`) as the host gave it; the reason there is none
    /// otherwise.
    pub(super) fn constant_with_leaf(&mut self, param: DeclarationId, value: TypeConstant, leaf: &str, given: &StructuralGiven) -> Result<TypeConstant, String> {
        let DeclarationKind::Param(declared) = &self.state.design.declaration_data(param).kind else { return Err("it is no param".to_string()) };
        let ty = self.typed_written(declared.value_type).ok_or_else(|| "its type has no leaves".to_string())?;
        self.constant_with_part(&ty, value, &Self::leaf_steps(leaf), given)
    }

    /// The names of the parts the leaf path `leaf` (`.law.k`, `[2]`) goes through.
    fn leaf_steps(leaf: &str) -> Vec<&str> {
        leaf.split(['.', '[']).map(|step| step.trim_end_matches(']')).filter(|step| !step.is_empty()).collect()
    }

    /// Whether the param `param`, which holds `value`, has the leaf `leaf`. What follows an enum is a leaf of the variant it holds, which
    /// its type does not say: it counts as one.
    pub(super) fn has_leaf(&self, param: DeclarationId, value: TypeConstant, leaf: &str) -> bool {
        let DeclarationKind::Param(declared) = &self.state.design.declaration_data(param).kind else { return false };
        let Some(mut ty) = self.typed_written(declared.value_type) else { return false };
        let mut held = value;
        for step in Self::leaf_steps(leaf) {
            if matches!(ty, CheckedType::Enum(_)) {
                return true;
            }
            let (Some((index, part)), TypeConstant::Aggregate(id)) = (self.part_named(&ty, step), held) else { return false };
            let Some(inner) = self.state.builder.aggregate_at(id).parts.get(index).copied() else { return false };
            (ty, held) = (part, inner);
        }
        true
    }

    /// The value `value` of `ty` with the part `steps` lead to as the host gave it.
    fn constant_with_part(&mut self, ty: &CheckedType, value: TypeConstant, steps: &[&str], given: &StructuralGiven) -> Result<TypeConstant, String> {
        let Some((step, rest)) = steps.split_first() else {
            return match given {
                StructuralGiven::Number(number) if *ty == CheckedType::Bool => Ok(TypeConstant::Bool(*number != 0.0)),
                StructuralGiven::Number(number) => self.constant_as(ty, &number.to_string()),
                StructuralGiven::Text(text) => self.constant_as(ty, text.trim()),
            };
        };
        let missing = || format!("`{step}` names no field or element of it whose value is known while the design is elaborated: give the param in the source");
        let (index, part) = self.part_named(ty, step).ok_or_else(missing)?;
        let TypeConstant::Aggregate(id) = value else { return Err(missing()) };
        let mut data = self.state.builder.aggregate_at(id).clone();
        let held = *data.parts.get(index).ok_or_else(missing)?;
        data.parts[index] = self.constant_with_part(&part, held, rest, given)?;
        Ok(TypeConstant::Aggregate(self.state.builder.aggregate(data)))
    }

    /// The position and the type of the field or the element `step` of `ty`; `None` for a type with no such part, an enum included,
    /// whose parts are those of the variant it holds.
    fn part_named(&self, ty: &CheckedType, step: &str) -> Option<(usize, CheckedType)> {
        match ty {
            CheckedType::Struct(nominal) => {
                let fields = self.state.types.instance_fields(nominal.declaration, nominal);
                let index = fields.iter().position(|field| field.name.as_deref() == Some(step)).or_else(|| step.parse().ok())?;
                fields.get(index).map(|field| (index, field.value_type.clone()))
            }
            CheckedType::Tuple(parts) => step.parse().ok().and_then(|index: usize| parts.get(index).map(|part| (index, part.clone()))),
            CheckedType::Array(element, _) => step.parse().ok().map(|index| (index, element.as_ref().clone())),
            _ => None,
        }
    }

    /// The constant `text` is as a value of `ty`.
    fn constant_as(&mut self, ty: &CheckedType, text: &str) -> Result<TypeConstant, String> {
        let plain = NumberLiteral::plain_host_text(text, &ty.name(self.state.design));
        let text = plain.as_deref().unwrap_or(text);
        match ty {
            CheckedType::F64 => text.parse::<f64>().map(|value| TypeConstant::Real(IrReal::new(value))).map_err(|_| "it is not a number".to_string()),
            CheckedType::Bool => LiteralWord::boolean(text).map(TypeConstant::Bool).ok_or_else(|| "a `bool` is `true` or `false`".to_string()),
            // A.8 rule 8: the nearest value of the type's own format, never through an `f64`; one past its range is refused
            CheckedType::F32 | CheckedType::F16 | CheckedType::F128 => {
                let format = match ty {
                    CheckedType::F16 => piperine_numbers::format::BinaryFormat::HALF,
                    CheckedType::F32 => piperine_numbers::format::BinaryFormat::SINGLE,
                    _ => piperine_numbers::format::BinaryFormat::QUAD,
                };
                let bits = piperine_numbers::decimal::DecimalText::nearest(&text.replace('_', ""), format).ok_or_else(|| "it is not a number".to_string())?;
                if LiteralText::is_out_of_range(format, bits, text) {
                    return Err(format!("it is outside the range of {}", ty.name(self.state.design)));
                }
                Ok(TypeConstant::FloatBits(bits))
            }
            // an integer wider than 64 bits: decimal, `0x`, `0o` or `0b`, exact (a handle the elaborator copies into the IR)
            CheckedType::UnsignedInteger(width) | CheckedType::Integer(width) if *width > 64 => {
                let signed = matches!(ty, CheckedType::Integer(_));
                let limbs = piperine_numbers::decimal::DecimalText::integer(text, *width, signed).ok_or_else(|| format!("it is not an integer literal of {} in its range", ty.name(self.state.design)))?;
                Ok(self.state.constants.wide_constant(&piperine_numbers::dynamic::DynamicInteger::from_pattern(*width, signed, &limbs)))
            }
            CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) => {
                let (low, high) = Self::integer_range(ty);
                let value = LiteralText::integer(text).ok_or_else(|| format!("it is not an integer literal of {}, from {low} to {high}", ty.name(self.state.design)))?;
                if (low..=high).contains(&value) { Ok(TypeConstant::Integer(value)) } else { Err(format!("it is outside the range of {}, from {low} to {high}", ty.name(self.state.design))) }
            }
            CheckedType::Enum(_) if let Some(inner) = ty.optional_payload(self.state.design) => {
                let stored = self.values().value_type(ty).ok_or_else(|| "its type has no value in the IR".to_string())?;
                let parts = match LiteralWord::some_payload(text) {
                    _ if LiteralWord::is_none(text) => Vec::new(),
                    Some(payload) => vec![self.constant_as(inner, payload.trim())?],
                    None => vec![self.constant_as(inner, text)?],
                };
                if matches!(inner, CheckedType::Tuple(_) | CheckedType::Array(..) | CheckedType::Struct(_)) || inner.is_optional(self.state.design) {
                    return Err("the payload is a composite: set its leaves".to_string());
                }
                let item = if parts.is_empty() { LanguageItem::OptionNone } else { LanguageItem::OptionSome };
                let variant = EnumLayout::item_tag(self.state.design, item).ok_or_else(|| "the prelude declares no such variant".to_string())?;
                Ok(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: stored, variant: Some(variant), parts })))
            }
            CheckedType::Enum(nominal) => self.variant_constant(ty, nominal.declaration, text),
            _ => Err("a composite param is set by its leaves".to_string()),
        }
    }

    /// The range of the integer type `ty`.
    fn integer_range(ty: &CheckedType) -> (i128, i128) {
        match ty {
            CheckedType::UnsignedInteger(bits) => (0, (1i128 << bits) - 1),
            CheckedType::Integer(bits) => (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1),
            _ => (0, 0),
        }
    }

    /// The unit variant of the enum `decl` the text names, bare or as `Enum::Variant`; the variants listed when it names none.
    fn variant_constant(&mut self, ty: &CheckedType, decl: DeclarationId, text: &str) -> Result<TypeConstant, String> {
        let variants: Vec<(String, bool)> = self
            .state.design
            .declaration_data(decl)
            .children
            .iter()
            .filter_map(|child| match &self.state.design.declaration_data(*child).kind {
                DeclarationKind::Variant(variant) => Some((self.state.design.declaration_data(*child).name.as_ref().map_or_else(String::new, |name| name.text.clone()), variant.form == crate::pom::DeclaredFieldsForm::Unit)),
                _ => None,
            })
            .collect();
        let enum_name = self.state.design.declaration_data(decl).name.as_ref().map_or("", |name| name.text.as_str()).to_string();
        let wanted = text.strip_prefix(&format!("{enum_name}::")).unwrap_or(text);
        match variants.iter().position(|(name, unit)| name == wanted && *unit) {
            Some(position) => {
                let stored = self.values().value_type(ty).ok_or_else(|| "its type has no value in the IR".to_string())?;
                Ok(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: stored, variant: Some(position as u32), parts: Vec::new() })))
            }
            None => {
                let names: Vec<String> = variants.iter().filter(|(_, unit)| *unit).map(|(name, _)| format!("`{name}`")).collect();
                Err(format!("`{enum_name}` has no such variant: the variants are {}", names.join(", ")))
            }
        }
    }
}
