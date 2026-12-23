//! The text of a `--param` of a structural param (D24): the elaborator reads it by the param's type, because the
//! value selects the body's variant before any host can write it. An integer literal (decimal, `0x`, `0b`, `_`), a variant name of a
//! unit enum, `None`, `Some(value)` or a plain value of `T` for an `Option<T>`, a number, a flag.

use super::StructureLowering;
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

    /// The constant `text` is as a value of `ty`.
    fn constant_as(&mut self, ty: &CheckedType, text: &str) -> Result<TypeConstant, String> {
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
