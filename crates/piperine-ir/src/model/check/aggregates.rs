//! The type arena's invariants: every field type is well formed, no
//! type contains itself (§1.3.8), the shape of a struct agrees with its form, an enum's tag holds
//! its discriminants (§1.3.7, §2 rule 5) and its derives imply each other as Appendix H.8 says.

use std::collections::BTreeSet;

use super::traits::CheckTrait;
use super::walk::{CodeWalk, ExpressionVisit, WalkStep};
use super::{IrReader, TypeCheck};
use crate::ids::ExpressionId;
use crate::model::{AggregateData, BinaryOp, TypeConstant, Derives, Expression, TypeFieldsForm, LevelPart, IrOrigin, Place, Projection, TypeData, ModelTypeKind, ValueType};

impl TypeCheck<'_> {
    /// Checks each entry of the type arena, then the arena's containment as a whole.
    pub(super) fn type_arena(&mut self) {
        let ir = self.reader.ir;
        let mut paths: BTreeSet<&str> = BTreeSet::new();
        for (index, data) in ir.types.iter().enumerate() {
            let item = format!("type t{index} {}", data.name);
            if !paths.insert(data.path.as_str()) {
                self.findings.report(item.clone(), data.origin.clone(), format!("two types have the path {}", data.path));
            }
            self.derive_rules(&item, data);
            match &data.kind {
                ModelTypeKind::Struct { form, fields } => self.fields(&item, data, *form, fields),
                ModelTypeKind::Enum { tag_levels, variants } => {
                    self.tag_holds_discriminants(&item, data, *tag_levels, variants.len(), variants.iter().map(|v| (v.name.as_str(), v.discriminant)));
                    for variant in variants {
                        self.fields(&format!("{item} variant {}", variant.name), data, variant.form, &variant.fields);
                    }
                }
            }
        }
        for index in 0..ir.types.len() {
            if self.contains_itself(index) {
                let data = &ir.types[index];
                self.findings.report(format!("type t{index} {}", data.name), data.origin.clone(), format!("type {} contains itself (§1.3.8)", data.name));
            }
        }
    }

    /// The field types are well formed and the form agrees with the field list.
    fn fields(&mut self, item: &str, data: &TypeData, form: TypeFieldsForm, fields: &[(String, ValueType)]) {
        match form {
            TypeFieldsForm::Unit if !fields.is_empty() => self.findings.report(item.to_string(), data.origin.clone(), "a unit form has no fields".to_string()),
            TypeFieldsForm::Tuple if fields.iter().enumerate().any(|(i, (name, _))| *name != i.to_string()) => {
                self.findings.report(item.to_string(), data.origin.clone(), "the fields of a tuple form are named 0, 1, ... in order".to_string());
            }
            TypeFieldsForm::Named | TypeFieldsForm::Tuple | TypeFieldsForm::Unit => {}
        }
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for (name, value_type) in fields {
            if !names.insert(name.as_str()) {
                self.findings.report(item.to_string(), data.origin.clone(), format!("two fields are named {name}"));
            }
            if let Some(what) = self.malformed(value_type) {
                self.findings.report(item.to_string(), data.origin.clone(), format!("field {name}: {what}"));
            }
        }
    }

    /// The tag has up to 64 levels (none only for an enum of one variant, §2 rule 5) and holds each
    /// discriminant, and no two variants share one.
    fn tag_holds_discriminants<'v>(&mut self, item: &str, data: &TypeData, tag_levels: u32, count: usize, variants: impl Iterator<Item = (&'v str, i128)>) {
        if tag_levels > 64 || (tag_levels == 0 && count > 1) {
            self.findings.report(item.to_string(), data.origin.clone(), format!("a tag of {tag_levels} levels is outside 1..=64 for {count} variants (none only for one variant)"));
            return;
        }
        let mut seen: BTreeSet<i128> = BTreeSet::new();
        for (name, discriminant) in variants {
            // a negative discriminant is the pattern of its levels, its low `tag_levels` bits (§1.3.7)
            let lowest = if tag_levels == 0 { 0 } else { -(1i128 << (tag_levels - 1)) };
            if !(lowest..(1i128 << tag_levels)).contains(&discriminant) {
                self.findings.report(item.to_string(), data.origin.clone(), format!("the discriminant {discriminant} of {name} does not fit a {tag_levels}-level tag"));
            }
            if !seen.insert(discriminant.rem_euclid(1i128 << tag_levels)) {
                self.findings.report(item.to_string(), data.origin.clone(), format!("two variants have the discriminant {discriminant}"));
            }
        }
    }

    /// H.8 rules 1 to 4: what a derive requires, and that an enum does not derive `Default`.
    fn derive_rules(&mut self, item: &str, data: &TypeData) {
        let Derives { clone, copy, partial_eq, eq, partial_ord, ord, default, .. } = data.derives;
        let needs = [("Copy", copy, "Clone", clone), ("Eq", eq, "PartialEq", partial_eq), ("PartialOrd", partial_ord, "PartialEq", partial_eq), ("Ord", ord, "Eq", eq), ("Ord", ord, "PartialOrd", partial_ord)];
        for (derived, on, required, present) in needs {
            if on && !present {
                self.findings.report(item.to_string(), data.origin.clone(), format!("derive {derived} requires {required} (H.8)"));
            }
        }
        for which in CheckTrait::ALL {
            if which.derived(&data.derives) && !self.fields_implement(data, which) {
                self.findings.report(item.to_string(), data.origin.clone(), format!("derive {} requires every field to implement it (H.8 rule 6)", which.name()));
            }
        }
        if default && matches!(data.kind, ModelTypeKind::Enum { .. }) {
            self.findings.report(item.to_string(), data.origin.clone(), "an enum does not derive Default (H.8 rule 4)".to_string());
        }
    }

    /// Whether every field of `data` implements `which` on its own (H.8 rule 6); `Repr` is checked by the elaborator.
    fn fields_implement(&self, data: &TypeData, which: CheckTrait) -> bool {
        let fields: Vec<&ValueType> = match &data.kind {
            ModelTypeKind::Struct { fields, .. } => fields.iter().map(|(_, value_type)| value_type).collect(),
            ModelTypeKind::Enum { variants, .. } => variants.iter().flat_map(|v| v.fields.iter().map(|(_, value_type)| value_type)).collect(),
        };
        fields.into_iter().all(|value_type| self.implements(value_type, which))
    }

    /// Whether the type `start` reaches itself through the fields of structs, variants, tuples,
    /// arrays and options.
    fn contains_itself(&self, start: usize) -> bool {
        let mut visited: BTreeSet<usize> = BTreeSet::new();
        let mut stack = self.parts_of_type(start);
        while let Some(value_type) = stack.pop() {
            match value_type {
                ValueType::Struct(id) | ValueType::Enum(id) => {
                    let index = id.index();
                    if index == start {
                        return true;
                    }
                    if index < self.reader.ir.types.len() && visited.insert(index) {
                        stack.extend(self.parts_of_type(index));
                    }
                }
                ValueType::Tuple(parts) => stack.extend(parts.clone()),
                ValueType::Array(element, _) | ValueType::Option(element) => stack.push(*element.clone()),
                ValueType::F64 | ValueType::F32 | ValueType::F16 | ValueType::F128 | ValueType::Bool | ValueType::Unit | ValueType::Text | ValueType::Fn(..) | ValueType::UnsignedInteger(_) | ValueType::Integer(_) => {}
            }
        }
        false
    }

    /// The field types of the type at `index` that it holds directly, all variants included: a field of a variant held
    /// indirectly (`TypeReach`, R-4) holds no value in place, so no type contains itself through one.
    fn parts_of_type(&self, index: usize) -> Vec<ValueType> {
        let reach = crate::model::TypeReach::new(&self.reader.ir.types);
        let owner = crate::ids::IrTypeId(index as u32);
        self.reader.ir.types[index].kind.field_types().into_iter().filter(|field| !reach.is_indirect(owner, field)).collect()
    }
}

impl TypeCheck<'_> {
    /// The field types and the tag-independent shape of struct `value_type`, `None` when it is not a struct.
    fn struct_fields(&self, value_type: crate::ids::IrTypeId) -> Option<Vec<ValueType>> {
        match &self.reader.ir.types.get(value_type.index())?.kind {
            ModelTypeKind::Struct { fields, .. } => Some(fields.iter().map(|(_, value_type)| value_type.clone()).collect()),
            ModelTypeKind::Enum { .. } => None,
        }
    }

    /// Each of `parts` is a `want`-typed value (a field, an element); names `what` otherwise.
    fn parts_have_types(&mut self, walk: &CodeWalk, parts: &[ExpressionId], want: &[ValueType], what: &str) {
        if parts.len() != want.len() {
            let origin = parts.first().map_or_else(IrReader::unknown_origin, |p| self.reader.expression_origin(*p));
            self.wrong(walk, origin, format!("{what} takes {} parts, found {}", want.len(), parts.len()));
            return;
        }
        for (part, value_type) in parts.iter().zip(want) {
            self.want(walk, *part, value_type, what);
        }
    }

    /// The checks of one aggregate expression (on its first visit), then the walk of its operands.
    pub(super) fn aggregate_form(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit) {
        let kind = &self.reader.ir.expressions[visit.id.index()].kind;
        let (value_type, origin) = (visit.recorded_type, &visit.origin);
        if visit.first {
            match kind {
                Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } => self.construction_form(walk, kind, value_type, origin),
                Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) => self.access_form(walk, kind, value_type, origin),
                Expression::IsVariant { .. } | Expression::VariantField { .. } => self.variant_form(walk, kind, value_type, origin),
                Expression::OptionPack { .. } | Expression::OptionPart { .. } => self.option_form(walk, kind, value_type, origin),
                Expression::Default(wanted) => self.default_form(walk, wanted, value_type, origin),
                _ => {}
            }
        }
        walk.pending.extend(kind.operands().into_iter().map(|operand| WalkStep::Expression(operand, visit.position)));
    }

    /// A tuple, an array, a repeated array, a struct expression or a variant expression: the type it
    /// is, and each part the type its place wants.
    fn construction_form(&mut self, walk: &CodeWalk, kind: &Expression, value_type: &ValueType, origin: &IrOrigin) {
        match kind {
            Expression::Tuple(parts) => {
                let types: Option<Vec<ValueType>> = parts.iter().map(|p| self.reader.type_of(*p).cloned()).collect();
                if let Some(types) = types {
                    self.own(walk, origin, value_type, &ValueType::Tuple(types));
                }
            }
            Expression::Array(parts) => self.array_literal_form(walk, parts, value_type, origin),
            Expression::ArrayRepeat { element, count } => {
                if let Some(element_ty) = self.reader.type_of(*element) {
                    self.own(walk, origin, value_type, &ValueType::Array(Box::new(element_ty.clone()), *count));
                }
            }
            Expression::StructOf { value_type: id, fields } => match self.struct_fields(*id) {
                Some(wanted) => {
                    self.own(walk, origin, value_type, &ValueType::Struct(*id));
                    self.parts_have_types(walk, fields, &wanted, "a field of a struct expression");
                }
                None => self.wrong(walk, origin.clone(), format!("struct expression names type t{}, which is not a struct of the arena", id.0)),
            },
            Expression::VariantOf { value_type: id, variant, fields } => self.variant_expression_form(walk, *id, *variant, fields, value_type, origin),
            _ => {}
        }
    }

    /// `[a, b, c]`: typed as an array of as many elements, each of the element type.
    fn array_literal_form(&mut self, walk: &CodeWalk, parts: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin) {
        match value_type {
            ValueType::Array(element, length) => {
                if *length != parts.len() as u64 {
                    self.wrong(walk, origin.clone(), format!("an array of {length} elements is written with {}", parts.len()));
                }
                let wanted = vec![(**element).clone(); parts.len()];
                self.parts_have_types(walk, parts, &wanted, "an element of an array");
            }
            other => self.wrong(walk, origin.clone(), format!("an array expression is typed {other}, an array type is required")),
        }
    }

    /// `Enum::Variant(..)` of the enum `id`: variant `variant` exists and each field has its type.
    fn variant_expression_form(&mut self, walk: &CodeWalk, id: crate::ids::IrTypeId, variant: u32, fields: &[ExpressionId], value_type: &ValueType, origin: &IrOrigin) {
        match self.reader.ir.types.get(id.index()).map(|t| &t.kind) {
            Some(ModelTypeKind::Enum { variants, .. }) => match variants.get(variant as usize) {
                Some(v) => {
                    let wanted: Vec<ValueType> = v.fields.iter().map(|(_, value_type)| value_type.clone()).collect();
                    self.own(walk, origin, value_type, &ValueType::Enum(id));
                    self.parts_have_types(walk, fields, &wanted, "a field of a variant");
                }
                None => self.wrong(walk, origin.clone(), format!("variant {variant} out of range of enum t{}", id.0)),
            },
            _ => self.wrong(walk, origin.clone(), format!("variant expression names type t{}, which is not an enum of the arena", id.0)),
        }
    }

    /// A field read, an element read or `len`: the type of the part read.
    fn access_form(&mut self, walk: &CodeWalk, kind: &Expression, value_type: &ValueType, origin: &IrOrigin) {
        match kind {
            Expression::Field { expression, index } => {
                if let Some(base) = self.reader.type_of(*expression) {
                    match self.field_type(base, *index) {
                        Some(field) => self.own(walk, origin, value_type, &field),
                        None => self.wrong(walk, origin.clone(), format!("field {index} of a value of type {base}, which has no such field")),
                    }
                }
            }
            Expression::Index { expression, index } => {
                self.integer_index(walk, *index, "an index");
                if let Some(base) = self.reader.type_of(*expression) {
                    match TypeCheck::element_type(base) {
                        Some(element) => self.own(walk, origin, value_type, element),
                        None => self.wrong(walk, origin.clone(), format!("an index applied to a value of type {base}, which is not an array")),
                    }
                }
            }
            Expression::Length(expression) => {
                if let Some(base) = self.reader.type_of(*expression) {
                    if TypeCheck::element_type(base).is_none() {
                        self.wrong(walk, origin.clone(), format!("`len` of a value of type {base}, which is not an array"));
                    }
                }
                self.own(walk, origin, value_type, &ValueType::UnsignedInteger(64));
            }
            _ => {}
        }
    }

    /// A variant test or a variant field read.
    fn variant_form(&mut self, walk: &CodeWalk, kind: &Expression, value_type: &ValueType, origin: &IrOrigin) {
        match kind {
            Expression::IsVariant { expression, variant } => {
                self.own(walk, origin, value_type, &ValueType::Bool);
                self.variant_of(walk, origin, *expression, *variant);
            }
            Expression::VariantField { expression, variant, field } => {
                if let Some(fields) = self.variant_of(walk, origin, *expression, *variant) {
                    match fields.get(*field as usize) {
                        Some(field_ty) => self.own(walk, origin, value_type, field_ty),
                        None => self.wrong(walk, origin.clone(), format!("field {field} of variant {variant}, which has {} fields", fields.len())),
                    }
                }
            }
            _ => {}
        }
    }

    /// An `Option` packed from its two halves or one half read out.
    fn option_form(&mut self, walk: &CodeWalk, kind: &Expression, value_type: &ValueType, origin: &IrOrigin) {
        match kind {
            Expression::OptionPack { is, value } => {
                self.want(walk, *is, &ValueType::Bool, "the `is` half of an option");
                if let Some(inner) = self.reader.type_of(*value) {
                    self.own(walk, origin, value_type, &ValueType::Option(Box::new(inner.clone())));
                }
            }
            Expression::OptionPart { option, part } => match self.reader.type_of(*option) {
                Some(ValueType::Option(inner)) => self.own(walk, origin, value_type, if *part == LevelPart::Is { &ValueType::Bool } else { inner }),
                Some(other) => self.wrong(walk, origin.clone(), format!("an option part of a value of type {other}, which is not an Option")),
                None => {}
            },
            _ => {}
        }
    }

    /// `default` of type `wanted`: the type it is, and that it implements `Default`.
    fn default_form(&mut self, walk: &CodeWalk, wanted: &ValueType, value_type: &ValueType, origin: &IrOrigin) {
        self.own(walk, origin, value_type, wanted);
        if !self.implements(wanted, CheckTrait::Default) {
            self.wrong(walk, origin.clone(), format!("`default` of type {wanted}, which does not implement Default (H.8 rule 4)"));
        }
    }

    /// The field types of variant `variant` of the enum value `expression`; names the mistake otherwise.
    fn variant_of(&mut self, walk: &CodeWalk, origin: &crate::model::IrOrigin, expression: ExpressionId, variant: u32) -> Option<Vec<ValueType>> {
        let ValueType::Enum(id) = self.reader.type_of(expression)? else {
            self.wrong(walk, origin.clone(), format!("a variant of a value of type {}, which is not an enum", self.reader.type_of(expression)?));
            return None;
        };
        let Some(ModelTypeKind::Enum { variants, .. }) = self.reader.ir.types.get(id.index()).map(|t| &t.kind) else { return None };
        match variants.get(variant as usize) {
            Some(v) => Some(v.fields.iter().map(|(_, value_type)| value_type.clone()).collect()),
            None => {
                self.wrong(walk, origin.clone(), format!("variant {variant} out of range of enum t{}", id.0));
                None
            }
        }
    }

    /// Whether `value_type` is an aggregate: a tuple, an array, a struct, an enum or an `Option`.
    pub(super) fn is_aggregate(value_type: &ValueType) -> bool {
        matches!(value_type, ValueType::Tuple(_) | ValueType::Array(..) | ValueType::Struct(_) | ValueType::Enum(_) | ValueType::Option(_))
    }

    /// Whether `kind` is an operator with an aggregate operand.
    pub(super) fn operates_on_aggregates(&self, kind: &Expression) -> bool {
        matches!(kind, Expression::Binary { left: lhs, right: rhs, .. } if [lhs, rhs].iter().any(|e| self.reader.type_of(**e).is_some_and(|t| TypeCheck::is_aggregate(t))))
    }

    /// A comparison of aggregates (§1.3.10): `==` and `!=` need `PartialEq`, `<`, `<=`, `>` and `>=`
    /// need `PartialOrd`, both operands one type; the result is a `bool`. Anything else is refused.
    pub(super) fn aggregate_comparison(&mut self, walk: &mut CodeWalk, visit: &ExpressionVisit) {
        let data = &self.reader.ir.expressions[visit.id.index()];
        let Expression::Binary { operator: op, left: lhs, right: rhs } = &data.kind else { return };
        let origin = data.origin.clone();
        if visit.first {
            self.own(walk, &origin, &data.value_type, &ValueType::Bool);
            if let (Some(l), Some(r)) = (self.reader.type_of(*lhs), self.reader.type_of(*rhs)) {
                let needed = match op {
                    BinaryOp::Eq | BinaryOp::Ne => Some(CheckTrait::PartialEq),
                    BinaryOp::LessThan | BinaryOp::LessEqual | BinaryOp::GreaterThan | BinaryOp::GreaterEqual => Some(CheckTrait::PartialOrd),
                    _ => None,
                };
                match needed {
                    None => self.wrong(walk, origin.clone(), format!("`{}` does not apply to aggregates", op.diagnostic_name())),
                    Some(_) if l != r => self.wrong(walk, origin.clone(), format!("compares {l} with {r}")),
                    Some(needed) if !self.implements(l, needed) => self.wrong(walk, origin.clone(), format!("`{}` on {l}, which does not implement {} (§1.3.10)", op.diagnostic_name(), needed.name())),
                    Some(_) => {}
                }
            }
        }
        walk.pending.push(WalkStep::Expression(*lhs, visit.position));
        walk.pending.push(WalkStep::Expression(*rhs, visit.position));
    }

    /// The element type of an array.
    fn element_type(value_type: &ValueType) -> Option<&ValueType> {
        match value_type {
            ValueType::Array(element, _) => Some(element),
            _ => None,
        }
    }

    /// An index has an integer type.
    fn integer_index(&mut self, walk: &CodeWalk, index: ExpressionId, what: &str) {
        if let Some(value_type) = self.reader.type_of(index) {
            if !value_type.is_integer() {
                let origin = self.reader.expression_origin(index);
                self.wrong(walk, origin, format!("{what} must have an integer type, found {value_type}"));
            }
        }
    }

    /// The type of field `index` of a struct or a tuple.
    fn field_type(&self, base: &ValueType, index: u32) -> Option<ValueType> {
        match base {
            ValueType::Tuple(parts) => parts.get(index as usize).cloned(),
            ValueType::Struct(id) => self.struct_fields(*id)?.get(index as usize).cloned(),
            _ => None,
        }
    }

    /// The type `place` reaches inside a local of type `target`: a field of a struct or a tuple, an
    /// element of an array (an index of an integer type). A step that does not fit is named.
    pub(super) fn place_type(&mut self, walk: &CodeWalk, origin: &crate::model::IrOrigin, place: &Place, target: ValueType) -> Option<ValueType> {
        let mut current = target;
        for step in &place.path {
            let reached = match step {
                Projection::Field(k) => self.field_type(&current, *k),
                Projection::Index(index) => {
                    self.integer_index(walk, *index, "an index");
                    match &current {
                        ValueType::Array(element, _) => Some((**element).clone()),
                        _ => None,
                    }
                }
            };
            match reached {
                Some(next) => current = next,
                None => {
                    self.wrong(walk, origin.clone(), format!("a projection of local {} reaches into a value of type {current}, which has no such part", place.local));
                    return None;
                }
            }
        }
        Some(current)
    }

}


impl TypeCheck<'_> {
    /// Each composite constant agrees with its own type (§1.5.25), and none holds itself.
    pub(super) fn aggregate_constants(&mut self) {
        let ir = self.reader.ir;
        for (index, data) in ir.aggregates.iter().enumerate() {
            let item = format!("aggregate agg{index}");
            let origin = IrReader::unknown_origin();
            if let Some(what) = self.malformed(&data.value_type) {
                self.findings.report(item.clone(), origin.clone(), what);
                continue;
            }
            if let Some(what) = self.aggregate_mismatch(data) {
                self.findings.report(item.clone(), origin.clone(), what);
            }
            if self.constant_holds_itself(index) {
                self.findings.report(item, origin, "a composite constant contains itself".to_string());
            }
        }
    }

    /// What is wrong with the parts of `data` against its type, `None` when they fit.
    fn aggregate_mismatch(&self, data: &AggregateData) -> Option<String> {
        let (wanted, variant): (Vec<ValueType>, Option<u32>) = match &data.value_type {
            ValueType::Tuple(parts) => (parts.clone(), None),
            // `()` is the constant of no parts
            ValueType::Unit => (Vec::new(), None),
            ValueType::Array(element, length) => (vec![(**element).clone(); *length as usize], None),
            ValueType::Struct(id) => (self.struct_fields(*id)?, None),
            ValueType::Enum(id) => {
                let Some(ModelTypeKind::Enum { variants, .. }) = self.reader.ir.types.get(id.index()).map(|t| &t.kind) else { return Some("an enum constant of a non-enum type".to_string()) };
                let chosen = data.variant?;
                match variants.get(chosen as usize) {
                    Some(v) => (v.fields.iter().map(|(_, value_type)| value_type.clone()).collect(), Some(chosen)),
                    None => return Some(format!("variant {chosen} out of range of enum t{}", id.0)),
                }
            }
            ValueType::Option(inner) if data.parts.len() <= 1 => (vec![(**inner).clone(); data.parts.len()], None),
            ValueType::Option(_) => return Some("an Option constant holds at most one part".to_string()),
            other => return Some(format!("a composite constant of type {other}, which is not an aggregate type")),
        };
        if matches!(data.value_type, ValueType::Enum(_)) && variant.is_none() {
            return Some("an enum constant names its variant".to_string());
        }
        if !matches!(data.value_type, ValueType::Enum(_)) && data.variant.is_some() {
            return Some("only an enum constant names a variant".to_string());
        }
        if wanted.len() != data.parts.len() {
            return Some(format!("the constant of type {} has {} parts, found {}", data.value_type, wanted.len(), data.parts.len()));
        }
        wanted.iter().zip(&data.parts).enumerate().find(|(_, (value_type, part))| !self.reader.holds(value_type, **part)).map(|(i, (value_type, part))| format!("part {i} of a composite constant is {part}, not a value of {value_type}"))
    }

    /// Whether the constant at `start` reaches itself through its parts.
    fn constant_holds_itself(&self, start: usize) -> bool {
        let mut visited: BTreeSet<usize> = BTreeSet::new();
        let mut stack: Vec<usize> = vec![start];
        while let Some(index) = stack.pop() {
            for part in &self.reader.ir.aggregates[index].parts {
                if let TypeConstant::Aggregate(id) = part {
                    if id.index() == start {
                        return true;
                    }
                    if id.index() < self.reader.ir.aggregates.len() && visited.insert(id.index()) {
                        stack.push(id.index());
                    }
                }
            }
        }
        false
    }
}

impl TypeCheck<'_> {
    /// A param default or an instance's param value that is a composite, or of a composite type, is a
    /// value of the param's type (scalar params keep the checks they always had).
    pub(super) fn composite_params(&mut self) {
        let ir = self.reader.ir;
        let composite = |value_type: &ValueType, value: &TypeConstant| TypeCheck::is_aggregate(value_type) || matches!(value, TypeConstant::Aggregate(_));
        for body in &ir.bodies {
            let item = format!("body {}", body.name);
            for param in &body.params {
                if let Some(default) = &param.default {
                    if composite(&param.value_type, default) && !self.reader.holds(&param.value_type, *default) {
                        self.findings.report(item.clone(), param.origin.clone(), format!("the default of param {} is {default}, not a value of {}", param.name, param.value_type));
                    }
                }
            }
        }
        for instance in &ir.instances {
            let Some(body) = ir.bodies.get(instance.body.index()) else { continue };
            for (param, value) in body.params.iter().zip(&instance.params) {
                if composite(&param.value_type, value) && !self.reader.holds(&param.value_type, *value) {
                    self.findings.report(format!("instance {}", instance.path), instance.origin.clone(), format!("param {} is bound to {value}, not a value of {}", param.name, param.value_type));
                }
            }
        }
    }
}
