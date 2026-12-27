//! The tangent of a value by its shape (§14.2.3).
//!
//! The tangent of a value against the leaf of a `ddx` has the shape of the value over its float parts. A float has a
//! tangent of its own width. A struct, a tuple, an array and an enum that hold a float have a tangent of their own
//! type: each float part is the tangent of the value's part there, and every other part is the value's own, so the
//! tangent of an enum is in the value's variant. A type with
//! no float part (an integer, a `bool`, a text) is constant: it has no tangent. A function value
//! whose result holds a float has the tangent of its environment (§14.2.3), a function of its own type: called with the
//! same arguments, it gives the tangent of the call with the arguments held, so a named `fn`, which captures nothing, has
//! the zero tangent, and a closure the tangent of its body through what it captured.
//!
//! [`TangentShape`] answers which types carry a tangent and what type each part has; the methods of
//! [`Differentiation`] here rebuild a value part by part ([`Differentiation::rebuild_by_parts`]), which gives the zero
//! tangent of a value, the sum and the scaling of tangents, and the tangent rules of the composite forms.

use crate::build::{BuildFunctionSpec, IrBuilder};
use crate::ids::{ExpressionId, IrTypeId};
use crate::model::{DispatchArm, Expression, IrOrigin, Local, ModelTypeKind, ValueType};

use super::statements::TangentFrame;
use super::{Differentiation, NotDifferentiable};

/// The tangent of a value against the leaf of a `ddx`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tangent {
    /// Identically zero: the value does not move with the leaf, or its type carries no float.
    Zero,
    /// An expression of the value's own type: its float parts are the tangents, its other parts the value's own.
    Of(ExpressionId),
}

/// One step from a composite value to one of its parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    /// Field `n` of a struct or a tuple.
    Field(u32),
    /// Element `n` of an array.
    Element(u64),
    /// Field `field` of variant `variant` of an enum.
    VariantField {
        /// The variant's index in the enum.
        variant: u32,
        /// The field's index in the variant.
        field: u32,
    },
}

/// What a rebuild part by part writes at a float part, given the parts of the rebuilt values at that place.
pub(crate) type LeafRule<'r> = &'r mut dyn FnMut(&mut Differentiation<'_>, &[ExpressionId], &IrOrigin) -> ExpressionId;

/// The tangent shape of the types of one builder.
pub(crate) struct TangentShape;

impl TangentShape {
    /// Whether a value of `value_type` has a float part, and so a tangent.
    pub(crate) fn carries(builder: &IrBuilder, value_type: &ValueType) -> bool {
        Self::carries_within(builder, value_type, &mut Vec::new())
    }

    /// [`TangentShape::carries`], with the nominal types `inside` already being asked about: an enum of leaves may hold a
    /// value of itself (a closure that captures a local of its own group), which adds no part.
    fn carries_within(builder: &IrBuilder, value_type: &ValueType, inside: &mut Vec<IrTypeId>) -> bool {
        match value_type {
            ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 => true,
            ValueType::Tuple(parts) => parts.iter().any(|part| Self::carries_within(builder, part, inside)),
            ValueType::Array(element, length) => *length > 0 && Self::carries_within(builder, element, inside),
            ValueType::Struct(id) | ValueType::Enum(id) => {
                if inside.contains(id) {
                    return false;
                }
                inside.push(*id);
                let carries = builder.type_entry(*id).is_some_and(|data| Self::field_types(&data.kind).iter().any(|field| Self::carries_within(builder, field, inside)));
                inside.pop();
                carries
            }
            // a function value whose result holds a float has the tangent of its environment: a function of its own type
            ValueType::Fn(_, result) => Self::carries_within(builder, result, inside),
            _ => false,
        }
    }

    /// Whether a value of `value_type` is a function value or has one in it.
    pub(crate) fn holds_function(builder: &IrBuilder, value_type: &ValueType) -> bool {
        Self::holds_function_within(builder, value_type, &mut Vec::new())
    }

    /// [`TangentShape::holds_function`], with the nominal types `inside` already being asked about.
    fn holds_function_within(builder: &IrBuilder, value_type: &ValueType, inside: &mut Vec<IrTypeId>) -> bool {
        match value_type {
            ValueType::Fn(..) => true,
            ValueType::Tuple(parts) => parts.iter().any(|part| Self::holds_function_within(builder, part, inside)),
            ValueType::Array(element, _) => Self::holds_function_within(builder, element, inside),
            ValueType::Struct(id) | ValueType::Enum(id) if !inside.contains(id) => {
                inside.push(*id);
                let holds = builder.type_entry(*id).is_some_and(|data| Self::field_types(&data.kind).iter().any(|field| Self::holds_function_within(builder, field, inside)));
                inside.pop();
                holds
            }
            _ => false,
        }
    }

    /// Whether a value of `value_type` may hold a value of a type it is part of, whose tangent would be rebuilt without end.
    pub(crate) fn is_recursive(builder: &IrBuilder, value_type: &ValueType) -> bool {
        Self::recurs(builder, value_type, &mut Vec::new())
    }

    /// Whether `value_type` reaches one of the nominal types `inside`, or one it passes through twice.
    fn recurs(builder: &IrBuilder, value_type: &ValueType, inside: &mut Vec<IrTypeId>) -> bool {
        match value_type {
            ValueType::Tuple(parts) => parts.iter().any(|part| Self::recurs(builder, part, inside)),
            ValueType::Array(element, _) => Self::recurs(builder, element, inside),
            ValueType::Struct(id) | ValueType::Enum(id) => {
                if inside.contains(id) {
                    return true;
                }
                inside.push(*id);
                let recurs = builder.type_entry(*id).is_some_and(|data| Self::field_types(&data.kind).iter().any(|field| Self::recurs(builder, field, inside)));
                inside.pop();
                recurs
            }
            _ => false,
        }
    }

    /// The type of the part `part` of a value of `value_type`; `None` where the type has no such part.
    pub(crate) fn part_type(builder: &IrBuilder, value_type: &ValueType, part: Part) -> Option<ValueType> {
        match (value_type, part) {
            (ValueType::Tuple(parts), Part::Field(index)) => parts.get(index as usize).cloned(),
            (ValueType::Array(element, _), Part::Element(_)) => Some((**element).clone()),
            (ValueType::Struct(id), Part::Field(index)) => match &builder.type_entry(*id)?.kind {
                ModelTypeKind::Struct { fields, .. } => fields.get(index as usize).map(|(_, field)| field.clone()),
                ModelTypeKind::Enum { .. } => None,
            },
            (ValueType::Enum(id), Part::VariantField { variant, field }) => match &builder.type_entry(*id)?.kind {
                ModelTypeKind::Enum { variants, .. } => variants.get(variant as usize)?.fields.get(field as usize).map(|(_, field)| field.clone()),
                ModelTypeKind::Struct { .. } => None,
            },
            _ => None,
        }
    }

    /// The types of the fields of a struct, or of every variant of an enum.
    fn field_types(kind: &ModelTypeKind) -> Vec<&ValueType> {
        match kind {
            ModelTypeKind::Struct { fields, .. } => fields.iter().map(|(_, field)| field).collect(),
            ModelTypeKind::Enum { variants, .. } => variants.iter().flat_map(|variant| variant.fields.iter().map(|(_, field)| field)).collect(),
        }
    }

    /// The parts of a value of `value_type`, each with its type, in order: the fields of a struct or a tuple, the
    /// elements of an array. An enum's parts depend on its variant (`variant_parts`).
    fn parts(builder: &IrBuilder, value_type: &ValueType) -> Vec<(Part, ValueType)> {
        let count = match value_type {
            ValueType::Tuple(parts) => parts.len() as u64,
            ValueType::Array(_, length) => *length,
            ValueType::Struct(id) => builder.type_entry(*id).map_or(0, |data| Self::field_types(&data.kind).len() as u64),
            _ => 0,
        };
        let part = |index: u64| match value_type {
            ValueType::Array(..) => Part::Element(index),
            _ => Part::Field(index as u32),
        };
        (0..count).filter_map(|index| Some((part(index), Self::part_type(builder, value_type, part(index))?))).collect()
    }

    /// The fields of variant `variant` of the enum `value_type`, each with its type.
    fn variant_parts(builder: &IrBuilder, value_type: &ValueType, variant: u32) -> Vec<(Part, ValueType)> {
        let ValueType::Enum(id) = value_type else { return Vec::new() };
        let Some(ModelTypeKind::Enum { variants, .. }) = builder.type_entry(*id).map(|data| &data.kind) else { return Vec::new() };
        let Some(fields) = variants.get(variant as usize).map(|v| v.fields.len() as u32) else { return Vec::new() };
        (0..fields).filter_map(|field| {
            let part = Part::VariantField { variant, field };
            Some((part, Self::part_type(builder, value_type, part)?))
        }).collect()
    }

    /// The number of variants of the enum `value_type`.
    fn variant_count(builder: &IrBuilder, value_type: &ValueType) -> u32 {
        match value_type {
            ValueType::Enum(id) => match builder.type_entry(*id).map(|data| &data.kind) {
                Some(ModelTypeKind::Enum { variants, .. }) => variants.len() as u32,
                _ => 0,
            },
            _ => 0,
        }
    }
}

impl Differentiation<'_> {
    /// The type of expression `id`; `Unit` for an id the builder never handed out (`Ir::check` names it).
    pub(crate) fn type_of(&self, id: ExpressionId) -> ValueType {
        self.builder.expression_type(id).cloned().unwrap_or(ValueType::Unit)
    }

    /// Whether a value of `value_type` has a tangent.
    pub(crate) fn carries(&self, value_type: &ValueType) -> bool {
        TangentShape::carries(self.builder, value_type)
    }

    /// The tangent `tangent` of `value` as an expression: the zero tangent is `value` with every float part `0.0`.
    pub(crate) fn written_tangent(&mut self, tangent: Tangent, value: ExpressionId, origin: &IrOrigin) -> ExpressionId {
        match tangent {
            Tangent::Of(expression) => expression,
            Tangent::Zero => {
                let value_type = self.type_of(value);
                // a zero that reads nothing of the value makes no read of it
                let value = if value_type.is_float() { value } else { self.again(value) };
                self.rebuild_by_parts(&[value], &value_type, origin, &mut |this, parts, origin| {
                    let width = this.type_of(parts[0]);
                    this.zero_of(&width, origin)
                })
            }
        }
    }

    /// The tangent the expression `expression` stands for: `Zero` for the literal `0.0`.
    pub(crate) fn tangent_expression(&self, expression: ExpressionId) -> Tangent {
        if self.is_zero(expression) { Tangent::Zero } else { Tangent::Of(expression) }
    }

    /// `values[0]` rebuilt part by part over `value_type`: each float part is `leaf` of the parts of every value at that
    /// place, every other part is `values[0]`'s own, and an enum is rebuilt in the variant `values[0]` is. The values are
    /// reads made for it.
    pub(crate) fn rebuild_by_parts(&mut self, values: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin, leaf: LeafRule<'_>) -> ExpressionId {
        if !self.carries(value_type) {
            return values[0];
        }
        // an enum that holds a value of itself is rebuilt by a function that calls itself. Only the zero tangent is written,
        // over one value: two values are the operands of arithmetic, which no value of such a type is, so that arm only keeps
        // the rebuilding from never ending (`written` reports it)
        if let ValueType::Enum(id) = value_type
            && TangentShape::is_recursive(self.builder, value_type)
        {
            if values.len() == 1 {
                return self.zero_by_function(values[0], *id, origin, leaf);
            }
            self.unwritable = Some(origin.clone());
            return values[0];
        }
        match value_type {
            ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 => leaf(self, values, origin),
            ValueType::Enum(_) => self.rebuild_enum(values, value_type, origin, leaf),
            ValueType::Fn(params, result) => self.rebuild_function(values, (params, result), origin, leaf),
            _ => {
                let parts = self.rebuild_parts(values, &TangentShape::parts(self.builder, value_type), origin, leaf);
                let kind = match value_type {
                    ValueType::Tuple(_) => Expression::Tuple(parts),
                    ValueType::Array(..) => Expression::Array(parts),
                    ValueType::Struct(id) => Expression::StructOf { value_type: *id, fields: parts },
                    _ => return values[0],
                };
                self.add_expression(kind, value_type.clone(), origin)
            }
        }
    }

    /// The zero tangent of `value`, of the enum `id` that holds a value of itself: the call of the function that rebuilds
    /// it in its variant, each field rebuilt as any part is, the value of itself by the same call. The function is made once
    /// and reserved before its body is written.
    fn zero_by_function(&mut self, value: ExpressionId, id: IrTypeId, origin: &IrOrigin, leaf: LeafRule<'_>) -> ExpressionId {
        let value_type = ValueType::Enum(id);
        if let Some(function) = self.builder.zero_tangent(id) {
            return self.add_expression(Expression::Call { function, arguments: vec![value] }, value_type, origin);
        }
        let param = Local { name: "value".into(), value_type: value_type.clone(), mutable: false };
        let placeholder = self.add_expression(Expression::Unit, ValueType::Unit, origin);
        let spec = BuildFunctionSpec { name: format!("zero$tangent{}", id.index()), origin: origin.clone(), params: vec![param.clone()], return_type: value_type.clone(), locals: vec![param.clone()], body: placeholder };
        let function = self.builder.begin_zero_tangent(id, spec);
        // the function has a frame of its own, so a function value it holds binds its arguments there
        let frame = TangentFrame::of_function(self.builder, vec![param], placeholder);
        let mut inner = Differentiation { builder: &mut *self.builder, variable: self.variable, frame: Some(frame), unwritable: None, signals: Default::default(), width: ValueType::F64, shared_below: 0 };
        let (locals, body) = inner.zero_body(id, &value_type, origin, leaf);
        let unwritable = inner.unwritable.take();
        self.unwritable = unwritable.or_else(|| self.unwritable.take());
        self.builder.define_tangent(function, locals, body);
        self.add_expression(Expression::Call { function, arguments: vec![value] }, value_type, origin)
    }

    /// The locals and the body of the zero-tangent function of the enum `id`, written in its frame: a dispatch over the
    /// variants that rebuilds each with the zero tangent of every field.
    fn zero_body(&mut self, id: IrTypeId, value_type: &ValueType, origin: &IrOrigin, leaf: LeafRule<'_>) -> (Vec<Local>, ExpressionId) {
        let mut arms = Vec::new();
        for variant in 0..TangentShape::variant_count(self.builder, value_type) {
            let mut environment = Vec::new();
            let mut fields = Vec::new();
            for (_, part_type) in TangentShape::variant_parts(self.builder, value_type, variant) {
                let Some(frame) = self.frame.as_mut() else { break };
                let slot = frame.locals.len() as u32;
                frame.locals.push(Local { name: "held".into(), value_type: part_type.clone(), mutable: false });
                environment.push(slot);
                let held = self.add_expression(Expression::Local(slot), part_type.clone(), origin);
                fields.push(self.rebuild_by_parts(&[held], &part_type, origin, leaf));
            }
            let body = self.add_expression(Expression::VariantOf { value_type: id, variant, fields }, value_type.clone(), origin);
            arms.push(DispatchArm { environment, body });
        }
        let read = self.add_expression(Expression::Local(0), value_type.clone(), origin);
        let body = self.add_expression(Expression::Dispatch { value: read, arms }, value_type.clone(), origin);
        (self.frame.take().map(|frame| frame.locals).unwrap_or_default(), body)
    }

    /// The function values `values` of the type `(params, result)` rebuilt as one function of that type: a closure whose
    /// params are new locals and whose body is the result of each value called with them, rebuilt part by part (the zero
    /// tangent of a function value is the function that gives the zero tangent of its result). Outside a frame, which has no
    /// local to bind a param to, `values[0]`.
    fn rebuild_function(&mut self, values: &[ExpressionId], (params, result): (&[ValueType], &ValueType), origin: &IrOrigin, leaf: LeafRule<'_>) -> ExpressionId {
        let Some(frame) = self.frame.as_mut() else { return values[0] };
        let mut bound = Vec::with_capacity(params.len());
        for param in params {
            frame.locals.push(crate::model::Local { name: "argument".into(), value_type: param.clone(), mutable: false });
            bound.push(frame.locals.len() as u32 - 1);
        }
        let mut called = Vec::with_capacity(values.len());
        for value in values {
            let arguments = bound.iter().zip(params).map(|(local, param)| self.add_expression(Expression::Local(*local), param.clone(), origin)).collect();
            let callee = self.again(*value);
            called.push(self.add_expression(Expression::CallValue { callee, arguments }, result.clone(), origin));
        }
        let body = self.rebuild_by_parts(&called, result, origin, leaf);
        self.add_expression(Expression::Closure { params: bound, body }, ValueType::Fn(params.to_vec(), Box::new(result.clone())), origin)
    }

    /// Each part of `parts` of the values rebuilt, in order.
    fn rebuild_parts(&mut self, values: &[ExpressionId], parts: &[(Part, ValueType)], origin: &IrOrigin, leaf: LeafRule<'_>) -> Vec<ExpressionId> {
        let mut rebuilt = Vec::with_capacity(parts.len());
        for (part, part_type) in parts {
            let mut projected = Vec::with_capacity(values.len());
            for value in values {
                let value = self.again(*value);
                projected.push(self.part_of(value, *part, part_type, origin));
            }
            rebuilt.push(self.rebuild_by_parts(&projected, part_type, origin, leaf));
        }
        rebuilt
    }

    /// An enum rebuilt in the variant `values[0]` is: the one variant of a variant written out, else a choice over the
    /// variants that hold a float, `values[0]` itself for the others.
    fn rebuild_enum(&mut self, values: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin, leaf: LeafRule<'_>) -> ExpressionId {
        let ValueType::Enum(id) = value_type else { return values[0] };
        if let Some(Expression::VariantOf { variant, .. }) = self.builder.expression_kind(values[0]).cloned() {
            return self.rebuild_variant(values, value_type, variant, origin, leaf);
        }
        let mut otherwise = values[0];
        for variant in (0..TangentShape::variant_count(self.builder, value_type)).rev() {
            let parts = TangentShape::variant_parts(self.builder, value_type, variant);
            if !parts.iter().any(|(_, part_type)| self.carries(part_type)) {
                continue;
            }
            let rebuilt = self.rebuild_variant(values, value_type, variant, origin, leaf);
            let read = self.again(values[0]);
            let condition = self.add_expression(Expression::IsVariant { expression: read, variant }, ValueType::Bool, origin);
            otherwise = self.add_expression(Expression::If { condition, then: rebuilt, otherwise }, ValueType::Enum(*id), origin);
        }
        otherwise
    }

    /// Variant `variant` of the enum `value_type`, its fields rebuilt from those of the values.
    fn rebuild_variant(&mut self, values: &[ExpressionId], value_type: &ValueType, variant: u32, origin: &IrOrigin, leaf: LeafRule<'_>) -> ExpressionId {
        let ValueType::Enum(id) = value_type else { return values[0] };
        let fields = self.rebuild_parts(values, &TangentShape::variant_parts(self.builder, value_type, variant), origin, leaf);
        self.add_expression(Expression::VariantOf { value_type: *id, variant, fields }, value_type.clone(), origin)
    }

    /// The part `part` of `value`, of type `part_type`: the operand of a value written out, else its read.
    pub(crate) fn part_of(&mut self, value: ExpressionId, part: Part, part_type: &ValueType, origin: &IrOrigin) -> ExpressionId {
        let written = match (self.builder.expression_kind(value), part) {
            (Some(Expression::Tuple(parts) | Expression::StructOf { fields: parts, .. }), Part::Field(index)) => parts.get(index as usize).copied(),
            (Some(Expression::Array(parts)), Part::Element(index)) => parts.get(index as usize).copied(),
            (Some(Expression::ArrayRepeat { element, .. }), Part::Element(_)) => Some(*element),
            (Some(Expression::VariantOf { variant: written, fields, .. }), Part::VariantField { variant, field }) if *written == variant => fields.get(field as usize).copied(),
            _ => None,
        };
        if let Some(written) = written {
            return written;
        }
        let kind = match part {
            Part::Field(index) => Expression::Field { expression: value, index },
            Part::Element(index) => {
                let at = self.add_expression(Expression::Integer(i128::from(index)), ValueType::UnsignedInteger(64), origin);
                Expression::Index { expression: value, index: at }
            }
            Part::VariantField { variant, field } => Expression::VariantField { expression: value, variant, field },
        };
        self.add_expression(kind, part_type.clone(), origin)
    }

    /// The tangent of a composite form: a value written out from its parts, a part read from a composite, a variant's
    /// field unwrapped. `None` for a form that is not one of them.
    pub(crate) fn composite(&mut self, expression: ExpressionId, kind: &Expression, origin: &IrOrigin) -> Option<Result<Tangent, NotDifferentiable>> {
        let value_type = self.type_of(expression);
        Some(match kind {
            Expression::Tuple(parts) | Expression::Array(parts) | Expression::StructOf { fields: parts, .. } | Expression::VariantOf { fields: parts, .. } => self.written_out(kind, parts, &value_type, origin),
            Expression::ArrayRepeat { element, count } => self.tangent(*element).map(|tangent| match tangent {
                Tangent::Zero => Tangent::Zero,
                Tangent::Of(element) => Tangent::Of(self.add_expression(Expression::ArrayRepeat { element, count: *count }, value_type.clone(), origin)),
            }),
            Expression::Field { expression: base, index } => match self.pair_part_tangent(*base, *index, &value_type, origin) {
                Some(tangent) => Ok(tangent),
                None => self.part_tangent(*base, Part::Field(*index), &value_type, origin),
            },
            Expression::VariantField { expression: base, variant, field } => self.part_tangent(*base, Part::VariantField { variant: *variant, field: *field }, &value_type, origin),
            Expression::Index { expression: base, index } => self.element_tangent(*base, *index, &value_type, origin),
            // the tangent of the field is that field of the tangent of the value, which is in the value's variant
            Expression::Unwrap { expression: base, variant, field, message } => self.tangent(*base).map(|tangent| match tangent {
                Tangent::Zero => Tangent::Zero,
                Tangent::Of(base) => Tangent::Of(self.add_expression(Expression::Unwrap { expression: base, variant: *variant, field: *field, message: message.clone() }, value_type.clone(), origin)),
            }),
            _ => return None,
        })
    }

    /// The tangent of a value written out from `parts`: the same form over the tangents of the parts that carry one and
    /// the parts themselves for the others; `Zero` when every part's tangent is.
    fn written_out(&mut self, kind: &Expression, parts: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        let mut tangents = Vec::with_capacity(parts.len());
        for part in parts {
            tangents.push(self.tangent(*part)?);
        }
        if tangents.iter().all(|tangent| *tangent == Tangent::Zero) {
            return Ok(Tangent::Zero);
        }
        let parts: Vec<ExpressionId> = parts.iter().zip(tangents).map(|(part, tangent)| if self.carries(&self.type_of(*part)) { self.written_tangent(tangent, *part, origin) } else { self.again(*part) }).collect();
        let kind = match kind {
            Expression::Tuple(_) => Expression::Tuple(parts),
            Expression::Array(_) => Expression::Array(parts),
            Expression::StructOf { value_type: id, .. } => Expression::StructOf { value_type: *id, fields: parts },
            Expression::VariantOf { value_type: id, variant, .. } => Expression::VariantOf { value_type: *id, variant: *variant, fields: parts },
            _ => return Ok(Tangent::Zero),
        };
        Ok(Tangent::Of(self.add_expression(kind, value_type.clone(), origin)))
    }

    /// The tangent of the part `part` of `base`: that part of the tangent of `base`.
    fn part_tangent(&mut self, base: ExpressionId, part: Part, part_type: &ValueType, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        Ok(match self.tangent(base)? {
            Tangent::Zero => Tangent::Zero,
            Tangent::Of(tangent) => {
                let projected = self.part_of(tangent, part, part_type, origin);
                self.tangent_expression(projected)
            }
        })
    }

    /// The tangent of the element of `base` at `index`: the element of the tangent of `base` at the same index.
    fn element_tangent(&mut self, base: ExpressionId, index: ExpressionId, element_type: &ValueType, origin: &IrOrigin) -> Result<Tangent, NotDifferentiable> {
        if let Some(Expression::Integer(at)) = self.builder.expression_kind(index).cloned()
            && let Ok(at) = u64::try_from(at)
        {
            return self.part_tangent(base, Part::Element(at), element_type, origin);
        }
        Ok(match self.tangent(base)? {
            Tangent::Zero => Tangent::Zero,
            Tangent::Of(tangent) => {
                let index = self.again(index);
                Tangent::Of(self.add_expression(Expression::Index { expression: tangent, index }, element_type.clone(), origin))
            }
        })
    }
}
