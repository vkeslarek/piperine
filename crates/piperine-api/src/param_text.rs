//! `ParamText`: a param value a host gives as text, read by the param's type (design D24). `--param Top.db.n=6` and `Session::set` carry the text; the type of the param decides
//! what it means: an integer literal of the type and range (decimal, `0x`, `0b`, `_` between
//! digits), the bare name of a variant of a unit enum, `None` or a value of `T` for an `Option<T>`, the
//! four-state pattern of §22.1.4 (`10xz`) for a `Logic<N>`.
//! Anything else is `E0802` naming the param and the value, and for an enum listing its variants.

use std::borrow::Cow;

use piperine_language::msl::lexer::NumberLiteral;
use piperine_ir::{Ir, ModelTypeKind, TypeVariantData, ValueType};
use piperine_language::elaboration::LiteralText;
use piperine_language::types::LogicPattern;

use crate::composite::{CellShape, OptionType};
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::number_cell::NumberCell;
use crate::session::ParamPath;

/// One value a text gives: a real, or an integer held exactly (never through an `f64`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamTextScalar {
    /// A real, a flag as 0 or 1.
    Real(f64),
    /// An integer of the param's type, or the tag of a unit enum's variant.
    Integer(i128),
}

impl ParamTextScalar {
    /// The value as an `f64` when it is exact in one: a real, or an integer of at most 2^53.
    pub fn exact_real(&self) -> Option<f64> {
        match *self {
            ParamTextScalar::Real(value) => Some(value),
            ParamTextScalar::Integer(value) if value.unsigned_abs() <= 1 << 53 => Some(value as f64),
            ParamTextScalar::Integer(_) => None,
        }
    }

    /// The `width` bytes a pin or a net of the one-valued type `ty` holds for it, little-endian; `None` when `ty` is no type of
    /// one value.
    pub(crate) fn packed(&self, ty: &ValueType, width: usize) -> Option<Vec<u8>> {
        match (*self, ty) {
            (ParamTextScalar::Real(value), ValueType::F64) => Some(value.to_le_bytes().to_vec()),
            (ParamTextScalar::Real(value), ValueType::Bool) => Some(vec![u8::from(value != 0.0)]),
            (ParamTextScalar::Integer(value), _) => value.to_le_bytes().get(..width).map(<[u8]>::to_vec),
            _ => None,
        }
    }
}

/// What a text reads as for the param it is given to.
#[derive(Debug, Clone, PartialEq)]
pub enum ParamText {
    /// A param of one value: a number, an integer, a flag as 0 or 1, or an enum's tag.
    Whole(ParamTextScalar),
    /// A param of a number width (`f32`, `f16`, `f128`, an integer wider than 64 bits): the exact bytes of its pin.
    Exact {
        /// The pin's bytes, the value read from the text in its own format.
        bytes: Vec<u8>,
    },
    /// A param written by leaves: an `Option`, `None` or `Some` of the payload, nested `Option`s included, each tag down to
    /// the payload, by the names of `piperine_plan::CompositeLayout` (`tag`, `Some.0.tag`, `Some.0.Some.0`); or a unit enum
    /// of more than 64 bits, its `tag`.
    Leaves {
        /// The leaves and what each takes.
        leaves: Vec<(String, HostValue)>,
    },
    /// A `Logic<N>` param: the exact bytes of its pin, the planes `binary` and `value` its pattern lays out (ABI §4.2), at any
    /// `N`.
    Pattern {
        /// The pin's bytes: the plane `binary` (1 where a level is 0 or 1), then the plane `value` (the level where binary, else
        /// X as 0 and Z as 1).
        bytes: Vec<u8>,
    },
}

/// The reading of one text, with the names the refusal uses.
struct ParamTextReading<'a> {
    /// The design, whose arena names the variants of an enum.
    ir: &'a Ir,
    /// The param as the refusal names it, `<instance>.<param>`.
    label: String,
    /// The text, trimmed.
    text: &'a str,
}

impl ParamText {
    /// `text` as a value of the param `path` of `ir`: `E0801` when the design has no such param, `E0802`
    /// when the text is no value of its type.
    pub fn read(ir: &Ir, path: &ParamPath, text: &str) -> Result<ParamText, Failure> {
        let ty = ir
            .instance_at(&path.instance)
            .and_then(|instance| instance.body().params().iter().find(|param| param.name == path.param).map(|param| param.value_type.clone()))
            .ok_or_else(|| Failure::Host { code: "E0801", message: format!("`{}` names no param of the design", path.label()) })?;
        ParamText::read_as(ir, path.label(), &ty, text)
    }

    /// `text` as a value of the type `ty`; `label` names in a refusal what the value is given to.
    pub(crate) fn read_as(ir: &Ir, label: String, ty: &ValueType, text: &str) -> Result<ParamText, Failure> {
        let reading = ParamTextReading { ir, label, text: text.trim() };
        match ty {
            number if NumberCell::is_number_width(number) => reading.exact(number).map(|bytes| ParamText::Exact { bytes }),
            ValueType::Text => Err(crate::params::Params::fixed_text(&reading.label)),
            option if OptionType::variants(ir, option).is_some() => reading.option(option, "").map(|leaves| ParamText::Leaves { leaves }),
            other if ir.hand_written_levels(other).is_some() => Err(reading.refused(CellShape::HAND_WRITTEN.to_string())),
            other if CellShape::of(ir, other).and_then(|shape| shape.logic_planes()).is_some() => reading.pattern(other),
            other if ir.is_composite_value(other) && reading.unit_tag_levels(other).is_some() => reading.wide_variant(other).map(|leaves| ParamText::Leaves { leaves }),
            other if ir.is_composite_value(other) => Err(reading.refused("a composite param, an enum with fields included, is set by its leaves, `<param>.<leaf>`".to_string())),
            other => reading.scalar(other).map(ParamText::Whole),
        }
    }

    /// What this text writes to the leaves of a param's pin, each tag then the payload, each exactly (an integer as its
    /// digits, never through an `f64`); `None` for a text that is not written by leaves.
    pub fn leaf_inputs(&self) -> Option<&[(String, HostValue)]> {
        let ParamText::Leaves { leaves } = self else { return None };
        Some(leaves)
    }
}

impl ParamTextReading<'_> {
    /// The text as the four-state pattern of a `Logic<N>` param `ty` (§22.1.4): `E0702` for a character outside `0 1 x z` or a
    /// length other than `N`.
    fn pattern(&self, ty: &ValueType) -> Result<ParamText, Failure> {
        let shape = CellShape::of(self.ir, ty).and_then(|shape| shape.logic_planes());
        let Some((width, plane)) = shape else { return Err(self.refused(format!("{ty} is no `Logic<N>`"))) };
        let pattern = LogicPattern::parse_with_width(self.text, width).map_err(|fault| Failure::logic_pattern(fault, self.text, width, &format!("`{}`", self.label)))?;
        Ok(ParamText::Pattern { bytes: pattern.bytes(plane) })
    }

    /// The pin bytes of the text as a value of the number-width type `ty` ([`NumberCell::bytes_of_text`]).
    fn exact(&self, ty: &ValueType) -> Result<Vec<u8>, Failure> {
        NumberCell::bytes_of_text(ty, self.text).map_err(|why| self.refused(why))
    }

    /// The refusal of this text, `E0802` naming the param and the value.
    fn refused(&self, why: String) -> Failure {
        Failure::Host { code: "E0802", message: format!("`{}` refuses the value `{}`: {why}", self.label, self.text) }
    }

    /// The text as a value of the one-valued type `ty`.
    fn scalar(&self, ty: &ValueType) -> Result<ParamTextScalar, Failure> {
        match ty {
            ValueType::F64 => self.plain("f64").parse::<f64>().map(ParamTextScalar::Real).map_err(|_| self.refused("it is not a number".to_string())),
            ValueType::Bool => match self.text {
                "true" => Ok(ParamTextScalar::Real(1.0)),
                "false" => Ok(ParamTextScalar::Real(0.0)),
                _ => Err(self.refused("a `bool` is `true` or `false`".to_string())),
            },
            integer if integer.is_integer() => self.integer(integer).map(ParamTextScalar::Integer),
            // the payload of an `Option`
            other if self.ir.hand_written_levels(other).is_some() => Err(self.refused(CellShape::HAND_WRITTEN.to_string())),
            ValueType::Enum(_) => self.variant(ty).map(ParamTextScalar::Integer),
            other => Err(self.refused(format!("a value of type {other} cannot be given as text"))),
        }
    }

    /// The text as plain digits where it is a number literal of the type named `ty`, else as it is.
    fn plain(&self, ty: &str) -> Cow<'_, str> {
        NumberLiteral::plain_host_text(self.text, ty).map_or(Cow::Borrowed(self.text), Cow::Owned)
    }

    /// An integer literal of `ty`: decimal, `0x` or `0b`, `_` between digits, a `-` for a signed type.
    fn integer(&self, ty: &ValueType) -> Result<i128, Failure> {
        let (low, high) = ty.integer_range().ok_or_else(|| self.refused(format!("{ty} is no integer type")))?;
        let value = LiteralText::integer(&self.plain(&ty.to_string())).ok_or_else(|| self.refused(format!("it is not an integer literal of {ty}, from {low} to {high}")))?;
        if !(low..=high).contains(&value) {
            return Err(self.refused(format!("it is outside the range of {ty}, from {low} to {high}")));
        }
        Ok(value)
    }

    /// The tag of the variant of the unit enum `ty` the text names, bare or as `Enum::Variant`.
    fn variant(&self, ty: &ValueType) -> Result<i128, Failure> {
        let Some(CellShape::Enum { name, variants, .. }) = CellShape::of(self.ir, ty) else {
            return Err(self.refused("it is no enum".to_string()));
        };
        let wanted = self.text.strip_prefix(&format!("{name}::")).unwrap_or(self.text);
        match variants.iter().find(|variant| variant.name == wanted) {
            Some(variant) if variant.fields.is_empty() => Ok(variant.discriminant),
            _ => {
                let names: Vec<String> = variants.iter().filter(|variant| variant.fields.is_empty()).map(|variant| format!("`{}`", variant.name)).collect();
                Err(self.refused(format!("`{name}` has no such variant: the variants are {}", names.join(", "))))
            }
        }
    }

    /// The bits of the tag of the enum `ty` when no variant of it has fields; `None` for any other type.
    fn unit_tag_levels(&self, ty: &ValueType) -> Option<u32> {
        let ValueType::Enum(id) = ty else { return None };
        match &self.ir.types().get(id.index())?.kind {
            ModelTypeKind::Enum { tag_levels, variants } if variants.iter().all(|variant| variant.fields.is_empty()) => Some(*tag_levels),
            _ => None,
        }
    }

    /// The one leaf a variant of the unit enum `ty`, too wide for one value, writes: its `tag`, the pattern of its
    /// discriminant (§1.3.7).
    fn wide_variant(&self, ty: &ValueType) -> Result<Vec<(String, HostValue)>, Failure> {
        let discriminant = self.variant(ty)?;
        let levels = self.unit_tag_levels(ty).ok_or_else(|| self.refused("it is no enum".to_string()))?;
        let pattern = TypeVariantData::pattern_of(discriminant, levels) as u128;
        Ok(vec![("tag".to_string(), HostValue::Text(pattern.to_string()))])
    }

    /// The leaves of the `Option` `ty`, whose leaf names start with `prefix`, for the text `None`, or a value of the payload
    /// type bare or as `Some(value)` (§3.2.3), read again for a payload that is an `Option` itself.
    fn option(&self, ty: &ValueType, prefix: &str) -> Result<Vec<(String, HostValue)>, Failure> {
        let Some(variants) = OptionType::variants(self.ir, ty) else { return Err(self.refused(format!("{ty} is no `Option`"))) };
        let tag = format!("{prefix}tag");
        if self.text == "None" {
            return Ok(vec![(tag, HostValue::Real(variants.none as f64))]);
        }
        let inner = self.text.strip_prefix("Some(").and_then(|rest| rest.strip_suffix(')')).unwrap_or(self.text);
        let reading = ParamTextReading { ir: self.ir, label: self.label.clone(), text: inner.trim() };
        let leaf = format!("{prefix}{}", variants.payload_leaf);
        let mut leaves = vec![(tag, HostValue::Real(variants.some as f64))];
        if OptionType::variants(self.ir, &variants.payload).is_some() {
            leaves.extend(reading.option(&variants.payload, &format!("{leaf}."))?);
            return Ok(leaves);
        }
        if self.ir.hand_written_levels(&variants.payload).is_none() && self.ir.is_composite_value(&variants.payload) {
            return Err(self.refused(format!("the payload is a composite: set `{prefix}tag` and the leaves of `{leaf}`")));
        }
        if NumberCell::is_number_width(&variants.payload) {
            reading.exact(&variants.payload)?;
            leaves.push((leaf, HostValue::Text(reading.text.to_string())));
            return Ok(leaves);
        }
        let payload = match reading.scalar(&variants.payload)? {
            ParamTextScalar::Real(real) => HostValue::Real(real),
            ParamTextScalar::Integer(integer) => HostValue::Text(integer.to_string()),
        };
        leaves.push((leaf, payload));
        Ok(leaves)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_ir::{BodySpec, TypeConstant, InstanceSpec, IrBuilder, IrOrigin, BodyParam, IrReal};

    /// The readings of a text for a one-param design: the owner of the helpers the tests share.
    struct Texts;

    impl Texts {
        /// A design of `Top` with one param `p` of type `ty`.
        fn design(ty: ValueType) -> Ir {
            let mut builder = IrBuilder::new();
            let origin = IrOrigin { file: "t.msl".into(), line: 1, column: 1 };
            let param = BodyParam { name: "p".into(), value_type: ty, default: Some(TypeConstant::Real(IrReal::new(0.0))), check: None, check_label: None, structure: Default::default(), source: Default::default(), origin: origin.clone() };
            let body = builder.body(BodySpec { name: "Top".into(), origin: origin.clone(), params: vec![param], nodes: vec![], branches: vec![], limits: vec![], stimuli: vec![], locals: vec![], analog: None, children: vec![] });
            let top = builder.instance(InstanceSpec { path: "Top".into(), name: "Top".into(), body, parent: None, nodes: vec![], params: vec![TypeConstant::Integer(0)], origin });
            builder.finish(top)
        }

        /// `text` read as a value of the param `p` of type `ty`.
        fn read(ty: ValueType, text: &str) -> Result<ParamText, Failure> {
            ParamText::read(&Texts::design(ty), &ParamPath { instance: "Top".into(), param: "p".into() }, text)
        }
    }

    #[test]
    fn an_integer_literal_is_read_in_its_radix_and_range() {
        // D24: decimal, `0x`, `0b` and `_` read; the range of the type decides.
        assert!(Texts::read(ValueType::UnsignedInteger(8), "0x_ff").is_err(), "a `_` first among the digits is no literal");
        for (text, wanted) in [("6", 6), ("0x1F", 31), ("0b101", 5), ("1_000", 1000)] {
            assert_eq!(Texts::read(ValueType::UnsignedInteger(16), text).expect(text), ParamText::Whole(ParamTextScalar::Integer(wanted)), "{text}");
        }
        assert_eq!(Texts::read(ValueType::Integer(8), "-128").expect("the lowest i8"), ParamText::Whole(ParamTextScalar::Integer(-128)));
        for refused in ["256", "1.5", "1e1", "-1", "six"] {
            assert!(matches!(Texts::read(ValueType::UnsignedInteger(8), refused), Err(Failure::Host { code: "E0802", .. })), "{refused}");
        }
    }

    #[test]
    fn an_integer_above_2_pow_53_is_read_exactly() {
        // PI-01 AC 4, D24: the literal is the value; no `f64` round trip rounds it.
        let wanted = 9_007_199_254_740_993_i128;
        assert_eq!(Texts::read(ValueType::UnsignedInteger(64), "9007199254740993").expect("in range"), ParamText::Whole(ParamTextScalar::Integer(wanted)));
        assert_eq!(ParamTextScalar::Integer(wanted).exact_real(), None, "an `f64` cannot hold it");
        assert_eq!(Texts::read(ValueType::UnsignedInteger(64), "18446744073709551615").expect("the highest u64"), ParamText::Whole(ParamTextScalar::Integer(i128::from(u64::MAX))));
    }
}
