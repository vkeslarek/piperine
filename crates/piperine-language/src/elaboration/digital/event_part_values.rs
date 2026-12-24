//! The value of a name, a part or an operand that stands for a source that holds events (`event_values.rs`), where a value is read: the
//! source read where it was bound, each `Event` in it as whether it fired (part IV §13 rule 2), and each part assigned since as what it
//! holds now.

use super::DigitalLowering;
use super::event_values::{EventPart, EventSourceBinding};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::DeclarationId;
use crate::types::CheckedType;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, ValueType};

/// A value and its type.
struct TypedPart {
    /// The lowered value.
    value: LoweredExpr,
    /// The type the check gave it.
    checked: CheckedType,
}

impl DigitalLowering<'_, '_, '_> {
    /// The value of the name `declaration` when it stands for a source that holds an event. `None` for any other name; `Some(None)`
    /// after a diagnostic.
    pub(in crate::elaboration) fn event_source_value(&mut self, scope: &mut ElaboratorScope, declaration: DeclarationId) -> Option<Option<LoweredExpr>> {
        let binding = scope.digital.event_sources.get(&declaration).cloned()?;
        Some(self.bound_event_value(scope, &binding))
    }

    /// The value of what `binding` holds now. `None` after a diagnostic.
    pub(in crate::elaboration) fn bound_event_value(&mut self, scope: &mut ElaboratorScope, binding: &EventSourceBinding) -> Option<LoweredExpr> {
        self.bound_part(scope, binding).map(|part| part.value)
    }

    /// What `binding` holds now, with its type. `None` after a diagnostic.
    fn bound_part(&mut self, scope: &mut ElaboratorScope, binding: &EventSourceBinding) -> Option<TypedPart> {
        let mut held = self.in_environment_of(scope, binding, |digital, scope, source| {
            let Some(checked) = digital.typed(source) else {
                digital.internal_error("the source of a name that holds an event has no type");
                return None;
            };
            let value = match binding.compound() {
                Some(assignment) => digital.values().compound_value(scope, assignment),
                None => digital.values().lower_expression(scope, source),
            }?;
            Some(TypedPart { value, checked })
        })?;
        for part in binding.path() {
            held = self.part_of(held, part)?;
        }
        let assigned: Vec<(&[EventPart], &EventSourceBinding)> = binding.assigned().iter().map(|(path, held)| (path.as_slice(), held)).collect();
        self.with_assigned(scope, held, &assigned)
    }

    /// `whole` with each part of `assigned` as what was assigned to it, the last assignment last. `None` after a diagnostic.
    fn with_assigned(&mut self, scope: &mut ElaboratorScope, whole: TypedPart, assigned: &[(&[EventPart], &EventSourceBinding)]) -> Option<TypedPart> {
        // an assignment of the whole takes the place of every one before it
        if let Some(at) = assigned.iter().rposition(|(path, _)| path.is_empty()) {
            let held = self.bound_part(scope, assigned[at].1)?;
            return self.with_assigned(scope, held, &assigned[at + 1..]);
        }
        if assigned.is_empty() {
            return Some(whole);
        }
        let origin = self.state.values.expression_origins[whole.value.index()].clone();
        let mut parts = Vec::new();
        for part in self.parts_of(&whole.checked) {
            let within: Vec<(&[EventPart], &EventSourceBinding)> = assigned.iter().filter_map(|(path, held)| path.split_first().filter(|(first, _)| **first == part).map(|(_, rest)| (rest, *held))).collect();
            let copy = TypedPart { value: self.own_copy(whole.value), checked: whole.checked.clone() };
            let read = self.part_of(copy, &part)?;
            parts.push(self.with_assigned(scope, read, &within)?.value);
        }
        let value_type = self.type_of(whole.value);
        let built = match &value_type {
            ValueType::Tuple(_) => Expression::Tuple(parts),
            ValueType::Array(..) => Expression::Array(parts),
            ValueType::Struct(id) => Expression::StructOf { value_type: *id, fields: parts },
            _ => {
                self.internal_error("a part was assigned of a value that is no aggregate");
                return None;
            }
        };
        Some(TypedPart { value: self.emit(built, value_type, origin), checked: whole.checked })
    }

    /// The parts of a value of type `whole`, in the order the IR holds them: none of an enum, no part of which is assigned.
    fn parts_of(&self, whole: &CheckedType) -> Vec<EventPart> {
        match whole {
            CheckedType::Tuple(items) => (0..items.len()).map(|place| EventPart::Field(place.to_string())).collect(),
            CheckedType::Array(_, length) => (0..length.fixed().unwrap_or(0)).filter_map(|place| usize::try_from(place).ok()).map(EventPart::Element).collect(),
            CheckedType::Struct(nominal) => self.state.types.instance_fields(nominal.declaration, nominal).into_iter().enumerate().map(|(place, field)| EventPart::Field(field.name.unwrap_or_else(|| place.to_string()))).collect(),
            _ => Vec::new(),
        }
    }

    /// The part `part` of `whole`. `None` after a diagnostic.
    fn part_of(&mut self, whole: TypedPart, part: &EventPart) -> Option<TypedPart> {
        let origin = self.state.values.expression_origins[whole.value.index()].clone();
        let expression = whole.value;
        let found = match (&whole.checked, part) {
            (CheckedType::Array(element, _), EventPart::Element(place)) => {
                let index = self.emit(Expression::Integer(*place as i128), ValueType::UnsignedInteger(64), origin.clone());
                Some((Expression::Index { expression, index }, element.as_ref().clone()))
            }
            (CheckedType::Tuple(items), EventPart::Field(name)) => name.parse::<usize>().ok().and_then(|place| items.get(place).map(|item| (Expression::Field { expression, index: place as u32 }, item.clone()))),
            (CheckedType::Struct(nominal), EventPart::Field(_)) => {
                let place = self.parts_of(&whole.checked).iter().position(|field| field == part);
                let fields = self.state.types.instance_fields(nominal.declaration, nominal);
                place.and_then(|place| fields.into_iter().nth(place).map(|field| (Expression::Field { expression, index: place as u32 }, field.value_type)))
            }
            (CheckedType::Enum(nominal), EventPart::Payload { variant, name }) => {
                let position = self.state.constants.variants_of(nominal.declaration).iter().position(|declared| declared == variant);
                let fields = self.state.types.instance_fields(*variant, nominal);
                let field = fields.into_iter().enumerate().find(|(place, field)| field.name.as_ref().map_or_else(|| place.to_string() == *name, |written| written == name));
                position.zip(field).map(|(position, (place, field))| (Expression::VariantField { expression, variant: position as u32, field: place as u32 }, field.value_type))
            }
            _ => None,
        };
        let Some((form, checked)) = found else {
            self.internal_error("a part of an aggregate that holds an event is none of its type");
            return None;
        };
        if let Some(value) = self.part_written(&form) {
            return Some(TypedPart { value, checked });
        }
        let value_type = self.computed_value_type(&checked)?;
        Some(TypedPart { value: self.emit(form, value_type, origin), checked })
    }

    /// The part the read `form` takes out of an aggregate written in place, itself: a part that was replaced is read by nothing then,
    /// and neither is the event it held. `None` when the aggregate is no such one, or when a part beside the one read may fault, since
    /// the whole is evaluated where it was bound.
    fn part_written(&mut self, form: &Expression) -> Option<LoweredExpr> {
        let (Expression::Field { expression: whole, .. } | Expression::Index { expression: whole, .. } | Expression::VariantField { expression: whole, .. }) = form else { return None };
        let position = match form {
            Expression::Field { index, .. } | Expression::VariantField { field: index, .. } => *index as usize,
            Expression::Index { index, .. } => match self.state.builder.expression_kind(*index)? {
                Expression::Integer(place) => usize::try_from(*place).ok()?,
                _ => return None,
            },
            _ => return None,
        };
        let parts = match (self.state.builder.expression_kind(*whole)?, form) {
            (Expression::Tuple(parts) | Expression::StructOf { fields: parts, .. }, Expression::Field { .. }) | (Expression::Array(parts), Expression::Index { .. }) => parts.clone(),
            (Expression::VariantOf { variant: written, fields, .. }, Expression::VariantField { variant, .. }) if written == variant => fields.clone(),
            _ => return None,
        };
        let part = *parts.get(position)?;
        if parts.iter().enumerate().any(|(place, beside)| place != position && self.can_fault(*beside)) {
            return None;
        }
        Some(self.own_copy(part))
    }
}
