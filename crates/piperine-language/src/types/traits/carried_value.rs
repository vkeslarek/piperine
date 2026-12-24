//! The value type an `impl` for a nature that takes one is written for (`impl Bit<[bool; 2]>`, §3.1.8): read from the type
//! as written, once, into a [`CarriedShape`], then compared with the value type of a carrier (does the `impl` apply) and with
//! the one of another `impl` (do the two overlap). One reading serves both questions, so a primitive, a struct, an
//! enum, an `Option`, an array with its length and a tuple with its parts are all told apart by what they are, not by their kind.

use std::collections::BTreeMap;

use crate::pom::{BodyExpressionId, BodyTypeId, BodyTypeKind, DeclarationId, DeclarationKind, Design, GenericArgumentNode, GenericArgumentsNode, PomResolution};
use crate::types::value::lengths::WrittenNumber;
use crate::types::{CheckedType, Length};

/// The length of an array type an `impl` header writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderLength {
    /// The number it is.
    Number(u128),
    /// An expression the check has not evaluated, or one that has no number here (`[T; N]`): it may be any length.
    Written(BodyExpressionId),
}

impl HeaderLength {
    /// The number the length is, when it has one.
    fn number(self) -> Option<u128> {
        match self {
            HeaderLength::Number(number) => Some(number),
            HeaderLength::Written(_) => None,
        }
    }
}

/// A value type as an `impl` header writes it, reduced to what decides whether two of them can be one type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CarriedShape {
    /// A primitive scalar: `bool`, `u8`, `f64`.
    Primitive(CheckedType),
    /// A struct or an enum, by its declaration, with the shapes of the arguments it is written with.
    Nominal(DeclarationId, Vec<CarriedShape>),
    /// `[T; N]`.
    Array(Box<CarriedShape>, HeaderLength),
    /// `(A, B)`.
    Tuple(Vec<CarriedShape>),
    /// A generic parameter or a form the table does not tell apart: it stands for any type.
    Open,
}

impl CarriedShape {
    /// The shape of the type `written` of `design`.
    pub fn of(design: &Design, written: BodyTypeId) -> CarriedShape {
        match &design.type_node(written).kind {
            BodyTypeKind::Optional(inner) => design.language_items().optional_type_declaration().map_or(CarriedShape::Open, |declaration| CarriedShape::Nominal(declaration, vec![Self::of(design, *inner)])),
            BodyTypeKind::Array { element, len } => CarriedShape::Array(Box::new(Self::of(design, *element)), WrittenNumber::of(design, *len).map_or(HeaderLength::Written(*len), HeaderLength::Number)),
            BodyTypeKind::Tuple(items) => CarriedShape::Tuple(items.iter().map(|item| Self::of(design, *item)).collect()),
            BodyTypeKind::Path(path) => Self::of_path(design, *path),
            _ => CarriedShape::Open,
        }
    }

    /// The shape a path names.
    fn of_path(design: &Design, path: crate::pom::PathId) -> CarriedShape {
        let Some(segment) = design.path_node(path).segments.last() else { return CarriedShape::Open };
        let arguments: Vec<BodyTypeId> = match &segment.arguments {
            Some(GenericArgumentsNode::Angle { arguments, .. }) => arguments.iter().filter_map(|argument| match argument {
                // a constant is no part of the shape, a lone name of one as `{ n }` is
                GenericArgumentNode::Type(ty) if design.constant_argument(argument).is_none() => Some(*ty),
                _ => None,
            }).collect(),
            _ => Vec::new(),
        };
        if let Some(primitive) = design.language_items().primitive(segment.resolution) {
            return CheckedType::primitive(primitive).filter(|ty| *ty != CheckedType::Event).map_or(CarriedShape::Open, CarriedShape::Primitive);
        }
        let PomResolution::Declaration(declaration) = segment.resolution else { return CarriedShape::Open };
        match &design.declaration_data(declaration).kind {
            DeclarationKind::Struct(_) | DeclarationKind::Enum(_) => CarriedShape::Nominal(declaration, arguments.iter().map(|argument| Self::of(design, *argument)).collect()),
            _ => CarriedShape::Open,
        }
    }

    /// Adds the array lengths of the shape written as an expression to `lengths`.
    pub(super) fn written_lengths(&self, lengths: &mut Vec<BodyExpressionId>) {
        match self {
            CarriedShape::Array(element, length) => {
                if let HeaderLength::Written(expression) = length {
                    lengths.push(*expression);
                }
                element.written_lengths(lengths);
            }
            CarriedShape::Nominal(_, parts) | CarriedShape::Tuple(parts) => parts.iter().for_each(|part| part.written_lengths(lengths)),
            CarriedShape::Primitive(_) | CarriedShape::Open => {}
        }
    }

    /// Gives each array length written as an expression the number `numbers` has for it.
    pub(super) fn give_lengths(&mut self, numbers: &BTreeMap<BodyExpressionId, u128>) {
        match self {
            CarriedShape::Array(element, length) => {
                if let HeaderLength::Written(expression) = *length
                    && let Some(number) = numbers.get(&expression)
                {
                    *length = HeaderLength::Number(*number);
                }
                element.give_lengths(numbers);
            }
            CarriedShape::Nominal(_, parts) | CarriedShape::Tuple(parts) => parts.iter_mut().for_each(|part| part.give_lengths(numbers)),
            CarriedShape::Primitive(_) | CarriedShape::Open => {}
        }
    }

    /// Whether a carrier that holds `value` is one this shape is written for.
    pub fn holds(&self, value: &CheckedType) -> bool {
        match (self, value) {
            (CarriedShape::Open, _) => true,
            (CarriedShape::Primitive(primitive), other) => primitive == other,
            (CarriedShape::Nominal(declaration, arguments), CheckedType::Struct(nominal) | CheckedType::Enum(nominal)) => nominal.declaration == *declaration && Self::arguments_hold(arguments, &nominal.arguments),
            (CarriedShape::Array(element, length), CheckedType::Array(held, held_length)) => element.holds(held) && Self::length_fits(length.number(), held_length),
            (CarriedShape::Tuple(items), CheckedType::Tuple(held)) => items.len() == held.len() && items.iter().zip(held).all(|(item, held)| item.holds(held)),
            _ => false,
        }
    }

    /// Whether the type arguments a header writes after a struct or an enum (`W<u8>`) hold the type arguments of a value's
    /// nominal type (`W<u16>` does not): a header that writes none is written for every instance.
    fn arguments_hold(written: &[CarriedShape], held: &[crate::types::GenericValue]) -> bool {
        let held: Vec<&CheckedType> = held.iter().filter_map(|value| if let crate::types::GenericValue::Type(ty) = value { Some(ty) } else { None }).collect();
        written.is_empty() || written.len() == held.len() && written.iter().zip(held).all(|(written, held)| written.holds(held))
    }

    /// Whether a written length `written` (a number, or `None` when the header names no number) fits the length `held`.
    fn length_fits(written: Option<u128>, held: &Length) -> bool {
        match (written, held.fixed()) {
            (Some(written), Some(held)) => written == u128::from(held),
            _ => true,
        }
    }

    /// Whether some type is written for by both this shape and `other`: the two overlap.
    pub fn overlaps(&self, other: &CarriedShape) -> bool {
        match (self, other) {
            (CarriedShape::Open, _) | (_, CarriedShape::Open) => true,
            (CarriedShape::Primitive(first), CarriedShape::Primitive(second)) => first == second,
            (CarriedShape::Nominal(first, first_arguments), CarriedShape::Nominal(second, second_arguments)) => {
                first == second && (first_arguments.len() != second_arguments.len() || first_arguments.iter().zip(second_arguments).all(|(first, second)| first.overlaps(second)))
            }
            (CarriedShape::Array(first, first_length), CarriedShape::Array(second, second_length)) => first.overlaps(second) && first_length.number().zip(second_length.number()).is_none_or(|(first, second)| first == second),
            (CarriedShape::Tuple(first), CarriedShape::Tuple(second)) => first.len() == second.len() && first.iter().zip(second).all(|(first, second)| first.overlaps(second)),
            _ => false,
        }
    }
}
