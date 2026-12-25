//! `CarrierWrite`: a value a host gives a carrier (a drive, a force, a wait for a value), read as the carrier's type reads it
//! into the bytes its net holds (ABI §4.2). One reader for the three, so the three refuse the same values.

use piperine_ir::{Ir, ValueType};
use piperine_language::types::LogicPattern;
use piperine_plan::CompositeLayout;

use crate::composite::CellShape;
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::leaf_input::{LeafEncoding, LeafInput};
use crate::number_cell::NumberCell;
use crate::param_text::ParamText;

/// A carrier a host gives a value to, as the refusals name it.
pub(crate) struct CarrierWrite<'a> {
    /// The design.
    pub ir: &'a Ir,
    /// The carrier as the host wrote it.
    pub name: &'a str,
    /// What it is: `port`, `carrier`.
    pub role: &'static str,
    /// The type it holds.
    pub value_type: &'a ValueType,
}

impl CarrierWrite<'_> {
    /// The bytes of `value`: `E0802` for one that is not of the carrier's type, naming the carrier and the value, `E0702` for a
    /// pattern with a character outside `0 1 x z` or of another length.
    pub(crate) fn bytes(&self, value: &HostValue) -> Result<Vec<u8>, Failure> {
        let logic = CellShape::of(self.ir, self.value_type).and_then(|shape| shape.logic_planes());
        match (self.value_type, value) {
            (_, HostValue::Pattern(pattern)) => {
                let Some((levels, plane)) = logic else {
                    return Err(self.refused(value, ": a four-state pattern is a value of `Logic<N>`"));
                };
                let read = LogicPattern::parse_with_width(pattern, levels).map_err(|fault| Failure::logic_pattern(fault, pattern, levels, &format!("the {} `{}`", self.role, self.name)))?;
                Ok(read.bytes(plane))
            }
            (ValueType::F64, HostValue::Real(real)) => Ok(real.to_le_bytes().to_vec()),
            (ValueType::Bool, HostValue::Bool(flag)) => Ok(vec![u8::from(*flag)]),
            (ValueType::F16 | ValueType::F32 | ValueType::F128, HostValue::Real(_)) => self.text(value),
            // a whole number is a value of an integer and of a real alike, as the text `3` is
            (ty, HostValue::Integer(_)) if ty.is_integer() || ty.is_float() => self.text(value),
            (_, HostValue::Text(_)) => self.text(value),
            _ => Err(self.refused(value, "")),
        }
    }

    /// The bytes of the text of `value`, read by the type.
    fn text(&self, value: &HostValue) -> Result<Vec<u8>, Failure> {
        let text = value.shown();
        let read = ParamText::read_as(self.ir, self.name.to_string(), self.value_type, &text)?;
        if let ParamText::Exact { bytes } | ParamText::Pattern { bytes } = read {
            return Ok(bytes);
        }
        let width = |ty: &ValueType| if NumberCell::is_number_width(ty) { None } else { CellShape::of(self.ir, ty).map(|shape| shape.width()) };
        let packed = match &read {
            ParamText::Whole(scalar) => width(self.value_type).and_then(|width| scalar.packed(self.value_type, width)),
            ParamText::Option { leaves } => self.leaves(leaves).map_err(|why| self.refused(value, &format!(": {why}")))?,
            _ => None,
        };
        packed.ok_or_else(|| self.refused(value, ""))
    }

    /// The bytes of the composite carrier with `leaves` written and every other leaf zero; `None` for a type with no layout, the
    /// reason for a value a leaf does not hold.
    fn leaves(&self, leaves: &[(String, LeafInput)]) -> Result<Option<Vec<u8>>, String> {
        let (Some(layout), Some(shape)) = (CompositeLayout::of(self.ir, self.value_type), CellShape::of(self.ir, self.value_type)) else { return Ok(None) };
        let mut bytes = vec![0; layout.width() as usize];
        for (name, input) in leaves {
            let leaf = layout.leaves().iter().find(|leaf| leaf.name == *name).ok_or_else(|| format!("the type has no leaf `{name}`"))?;
            let encoded = LeafEncoding { leaf, value_type: shape.leaf_type(name) }.bytes(input)?;
            let at = leaf.offset as usize;
            bytes[at..at + encoded.len()].copy_from_slice(&encoded);
        }
        Ok(Some(bytes))
    }

    /// `E0802` naming the carrier, its type and the value; `why` is added when the type alone does not say it.
    fn refused(&self, value: &HostValue, why: &str) -> Failure {
        let (name, role, ty) = (self.name, self.role, self.value_type);
        Failure::Host { code: "E0802", message: format!("`{name}` is a {role} of type {ty}: the value {value:?} is not of that type{why}") }
    }
}
