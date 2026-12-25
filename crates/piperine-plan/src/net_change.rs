//! How the change of a value of an IR type is measured (`docs/spec` part V §15 S3), for a type its ABI layout does not tell: an `f16` is laid
//! out as a `U16`, an `f128` and an integer over 64 bits as `U64` words, and an `enum` as its tag and payloads (ABI §1.6, §1.7). The circuit
//! declares it to the solver, which measures any other net by its layout.

use piperine_ir::{Ir, ModelTypeKind, ValueType};
use piperine_numbers::convert::NumberConversion;
use piperine_numbers::format::BinaryFormat;
use piperine_numbers::half::Float16;
use piperine_numbers::quad::Float128;
use piperine_solver::device_authoring::{ChangeMeasure, MeasuredPart, PartMeasure};

use crate::composite::CompositeLayout;

/// The walk over the parts of a type, each measured at its bytes.
pub struct NetChange<'ir> {
    /// The design the type is of.
    ir: &'ir Ir,
    /// The parts walked so far.
    parts: Vec<MeasuredPart>,
    /// The offset the next part lands on.
    at: usize,
    /// Whether the layout of some part does not tell how it is measured.
    is_untold: bool,
}

impl NetChange<'_> {
    /// The measure of a net of type `ty` in the design `ir`; `None` when the layout of the net tells it, or no pin holds the type.
    pub fn measure(ir: &Ir, ty: &ValueType) -> Option<ChangeMeasure> {
        let mut walk = NetChange { ir, parts: Vec::new(), at: 0, is_untold: false };
        walk.place(ty)?;
        walk.is_untold.then(|| ChangeMeasure::new(walk.parts))
    }

    /// Places the parts of `ty`; `None` for a type no pin holds.
    fn place(&mut self, ty: &ValueType) -> Option<()> {
        match ty {
            // whatever its encoding, an enum is one part
            ValueType::Enum(_) => self.untold(ty, PartMeasure::Distinct),
            // the encoding is the type's: a number of its levels
            _ if self.ir.hand_written_levels(ty).is_some() => self.part(ty, PartMeasure::Unsigned),
            ValueType::Bool | ValueType::Text => self.part(ty, PartMeasure::Distinct),
            ValueType::F64 => self.part(ty, PartMeasure::Double),
            ValueType::F32 => self.part(ty, PartMeasure::Single),
            ValueType::F16 => self.untold(ty, PartMeasure::Difference(Self::half_difference)),
            ValueType::F128 => self.untold(ty, PartMeasure::Difference(Self::quad_difference)),
            ValueType::UnsignedInteger(_) if ty.is_wide_integer() => self.untold(ty, PartMeasure::Unsigned),
            ValueType::Integer(_) if ty.is_wide_integer() => self.untold(ty, PartMeasure::Signed),
            ValueType::UnsignedInteger(_) => self.part(ty, PartMeasure::Unsigned),
            ValueType::Integer(_) => self.part(ty, PartMeasure::Signed),
            ValueType::Tuple(items) => items.iter().try_for_each(|item| self.place(item)),
            ValueType::Array(element, count) => (0..*count).try_for_each(|_| self.place(element)),
            ValueType::Struct(id) => {
                let ModelTypeKind::Struct { fields, .. } = &self.ir.type_data(*id).kind else { return None };
                fields.iter().try_for_each(|(_, field)| self.place(field))
            }
            ValueType::Unit => Some(()),
            ValueType::Fn(..) => None,
        }
    }

    /// One part of type `ty`, whose layout does not tell `measure`.
    fn untold(&mut self, ty: &ValueType, measure: PartMeasure) -> Option<()> {
        self.is_untold = true;
        self.part(ty, measure)
    }

    /// One part of type `ty` at the next offset.
    fn part(&mut self, ty: &ValueType, measure: PartMeasure) -> Option<()> {
        let end = self.at + CompositeLayout::of(self.ir, ty)?.width() as usize;
        self.parts.push(MeasuredPart { bytes: self.at..end, measure });
        self.at = end;
        Some(())
    }

    /// `next - held` of two `f16`: exact, an `f64` holds the difference of any two.
    fn half_difference(held: &[u8], next: &[u8]) -> f64 {
        let value = |bytes: &[u8]| bytes.try_into().map_or(f64::NAN, |bytes| Float16::from_bits(u16::from_le_bytes(bytes)).to_f64());
        value(next) - value(held)
    }

    /// `next - held` of two `f128`, taken as an `f128` and then rounded to an `f64`.
    fn quad_difference(held: &[u8], next: &[u8]) -> f64 {
        let value = |bytes: &[u8]| bytes.try_into().map_or(Float128::NAN, |bytes| Float128::from_bits(u128::from_le_bytes(bytes)));
        let difference = value(next) - value(held);
        f64::from_bits(NumberConversion::float_to_float(BinaryFormat::QUAD, difference.to_bits(), BinaryFormat::DOUBLE) as u64)
    }
}
