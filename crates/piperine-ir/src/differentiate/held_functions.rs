//! The function values the locals of a frame hold (§14.2.3): a function value itself, or a struct, a tuple, an array or an enum with one
//! in it, as an expression whose leaves `dispatch` can name wherever the local is read.

use crate::ids::ExpressionId;
use crate::model::{Expression, Place, Projection, ValueType};

use super::Differentiation;
use super::shape::TangentShape;
use super::statements::OperandWalk;

impl Differentiation<'_> {
    /// The function value `value` holds, or the composite with one in it, as an expression that names its leaves whatever is written
    /// after it: `value` itself when it reads no held local that has a function value, what a held local holds here when it is a read of
    /// one or of a part of one (`point.rs`), and `None` when the leaves are not named or a held function value it reads may change before
    /// the call.
    pub(crate) fn frozen_function(&self, value: ExpressionId) -> Option<ExpressionId> {
        let value_type = self.builder.expression_type(value)?;
        if matches!(value_type, ValueType::Fn(..)) {
            self.dispatch_of(value)?;
        } else if !TangentShape::holds_function(self.builder, value_type) {
            return None;
        }
        let frame = self.frame.as_ref()?;
        if let Some((local, path)) = self.field_read(value)
            && frame.holds(local)
        {
            return path.iter().rev().try_fold(frame.point.function_value(local)?, |held, field| self.held_part(held, *field));
        }
        // a closure's body runs where it is called, over its params and the copies of what it captured
        let held_function = |local: u32| frame.holds(local) && TangentShape::holds_function(self.builder, &frame.local_type(local));
        let mut walk = OperandWalk::from(value);
        while let Some(at) = walk.next() {
            match self.builder.expression_kind(at) {
                Some(Expression::Local(local)) if held_function(*local) => return None,
                Some(Expression::Closure { .. }) | None => {}
                Some(kind) => walk.follow(kind.operands()),
            }
        }
        Some(value)
    }

    /// The local `value` reads a field of, and the fields, outermost first; no field for a read of the local itself.
    fn field_read(&self, value: ExpressionId) -> Option<(u32, Vec<u32>)> {
        let (mut at, mut path) = (value, Vec::new());
        loop {
            match self.builder.expression_kind(at)? {
                Expression::Local(local) => return Some((*local, path)),
                Expression::Field { expression, index } => {
                    path.push(*index);
                    at = *expression;
                }
                _ => return None,
            }
        }
    }

    /// The field `field` of the struct or the tuple `held` makes.
    fn held_part(&self, held: ExpressionId, field: u32) -> Option<ExpressionId> {
        match self.builder.expression_kind(held)? {
            Expression::Tuple(parts) | Expression::StructOf { fields: parts, .. } => parts.get(field as usize).copied(),
            _ => None,
        }
    }

    /// What the local of `place` holds once `value` is written there, when the function values in it are known.
    pub(crate) fn function_after(&mut self, place: &Place, value: ExpressionId) -> Option<ExpressionId> {
        if place.path.is_empty() {
            return self.frozen_function(value);
        }
        let held = self.frame.as_ref()?.point.function_value(place.local)?;
        self.with_part(held, &place.path, value)
    }

    /// The value `held` makes with the part at `path` made `value`.
    fn with_part(&mut self, held: ExpressionId, path: &[Projection], value: ExpressionId) -> Option<ExpressionId> {
        let Some((step, inner)) = path.split_first() else {
            let holds = self.builder.expression_type(value).is_some_and(|value_type| TangentShape::holds_function(self.builder, value_type));
            return if holds { self.frozen_function(value) } else { Some(value) };
        };
        let kind = self.builder.expression_kind(held)?.clone();
        let (mut parts, position) = match (&kind, step) {
            (Expression::Tuple(parts) | Expression::StructOf { fields: parts, .. }, Projection::Field(field)) => (parts.clone(), *field as usize),
            (Expression::Array(parts), Projection::Index(index)) => match self.builder.expression_kind(*index)? {
                Expression::Integer(position) => (parts.clone(), usize::try_from(*position).ok()?),
                _ => return None,
            },
            _ => return None,
        };
        let part = *parts.get(position)?;
        parts[position] = self.with_part(part, inner, value)?;
        // a value the walk reads and no statement holds
        let (value_type, origin) = (self.type_of(held), self.origin_of(held));
        Some(self.add_expression(kind.with_operands(&parts)?, value_type, &origin))
    }
}
