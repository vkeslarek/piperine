//! Structs and tuples as IR values (§1.2.4, §1.3.1 to §1.3.4, §1.3.11, §1.6.5): a struct expression, a tuple-struct call, a unit struct, a
//! tuple expression, a field or tuple-index read, an assignment through field projections, and the
//! tests of tuple, tuple-struct and struct patterns. An enum variant with fields is built and
//! matched the same way (`VariantOf`, `IsVariant`, `VariantField`), and an `Option` held as
//! one value (a field) is the pair of value code packed (`OptionPack`) and unpacked (`OptionPart`).
//! A struct or tuple is one IR value (`StructOf`, `Tuple`) whose fields are the parts in declaration
//! order, so assigning, passing or returning it copies it (§1.4.6). The fields of a struct
//! expression are evaluated in the order they are written (§1.3.11): when that is not declaration
//! order and a field is more than a read, each field is bound to a local first, in written order.

use super::ValueLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, LevelPart, Local, IrOrigin, Place, Projection, Statement, IrTypeId, ValueType};

use super::compound::EnumLayout;
use crate::elaboration::digital::elements::ElementLookup;
use crate::elaboration::elaborator::ElaboratorScope;
use super::patterns::{PatternTest, PatternSubject};
use crate::refusal::forms::ValueForm;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyStatementKind, BodyFieldInitializer, FieldPatternNode, PatternId, BodyPatternKind, PomResolution};
use crate::types::{Nominal, CheckedType};

/// What a struct expression or a call builds: a struct of the arena, or one variant of an enum.
#[derive(Clone, Copy)]
enum AggregateBuilt {
    /// A struct.
    Struct(IrTypeId),
    /// The variant at this position of an enum.
    Variant(IrTypeId, u32),
}

impl AggregateBuilt {
    /// The expression building the value from its parts.
    fn expression(self, parts: Vec<LoweredExpr>) -> Expression {
        match self {
            AggregateBuilt::Struct(ty) => Expression::StructOf { value_type: ty, fields: parts },
            AggregateBuilt::Variant(ty, variant) => Expression::VariantOf { value_type: ty, variant, fields: parts },
        }
    }
}

impl ValueLowering<'_, '_, '_> {
    /// The struct or variant declaration `callee` names, when it builds one.
    pub(super) fn constructed_declaration(&self, callee: BodyExpressionId) -> Option<DeclarationId> {
        match &self.state.design.expression_node(callee).kind {
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(d)) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Struct(_) | DeclarationKind::Variant(_)) => Some(d),
                _ => None,
            },
            BodyExpressionKind::Parenthesized(inner) => self.constructed_declaration(*inner),
            _ => None,
        }
    }

    /// What building the struct or variant `owner` as a value of `ty` makes, and the types of its
    /// fields.
    fn built_by(&self, owner: DeclarationId, ty: &ValueType) -> Option<(AggregateBuilt, Vec<ValueType>)> {
        match (&self.state.design.declaration_data(owner).kind, ty) {
            (DeclarationKind::Struct(_), ValueType::Struct(id)) => Some((AggregateBuilt::Struct(*id), self.state.values.type_arena.field_types(*id).to_vec())),
            (DeclarationKind::Variant(_), ValueType::Enum(id)) => {
                let position = EnumLayout::variant_tag(self.state.design, owner)? as u32;
                Some((AggregateBuilt::Variant(*id, position), self.state.values.type_arena.variant_field_types(*id, position).to_vec()))
            }
            _ => None,
        }
    }

    /// `Name { field: value, .. }` of a struct or an enum variant: its fields in declaration order,
    /// evaluated in the order written (§1.3.11). `None` after a diagnostic.
    pub(super) fn lower_struct_expression(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, path: crate::pom::PathId, fields: &[BodyFieldInitializer], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let owner = match self.typed(expr) {
            Some(CheckedType::Struct(Nominal { declaration: decl, .. })) => decl,
            _ => match self.state.design.path_node(path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(variant)) if matches!(self.state.design.declaration_data(variant).kind, DeclarationKind::Variant(_)) => variant,
                _ => {
                    self.elaboration.refuse(scope.values.file, self.state.design.expression_node(expr).span, ValueForm::StructExpressionThatNamesNeitherStructNor);
                    return None;
                }
            },
        };
        let (built, wanted) = self.built_by(owner, &ty)?;
        let layout: Vec<DeclarationId> = self.state.types.fields(owner)?.iter().map(|f| f.declaration).collect();
        let mut written = Vec::with_capacity(fields.len());
        for init in fields {
            let index = match init.resolution {
                PomResolution::Declaration(field) => layout.iter().position(|f| *f == field),
                _ => None,
            };
            written.push((index?, init.value));
        }
        self.assemble(scope, &written, &wanted, &ty, origin, |parts| built.expression(parts))
    }

    /// `Name(a, b)`: a tuple struct or a variant with positional fields built by a call, its arguments
    /// the fields in order.
    pub(super) fn lower_constructor_call(&mut self, scope: &mut ElaboratorScope, args: &[BodyExpressionId], owner: DeclarationId, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let (built, wanted) = self.built_by(owner, &ty)?;
        let written: Vec<(usize, BodyExpressionId)> = args.iter().copied().enumerate().collect();
        self.assemble(scope, &written, &wanted, &ty, origin, |parts| built.expression(parts))
    }

    /// A unit struct named as a value: the one value of its type.
    pub(super) fn lower_unit_struct(&mut self, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let ValueType::Struct(id) = &ty else { return None };
        let id = *id;
        Some(self.emit(Expression::StructOf { value_type: id, fields: Vec::new() }, ty, origin))
    }

    /// `(a, b, ..)`: a tuple of its operands, lowest field first.
    pub(super) fn lower_tuple(&mut self, scope: &mut ElaboratorScope, items: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        // the tuple of no part is `()`, the one value of the type of width 0 (§2 table), not a tuple form that gives no type
        if items.is_empty() {
            return Some(self.emit(Expression::Unit, ValueType::Unit, origin));
        }
        let written: Vec<(usize, BodyExpressionId)> = items.iter().copied().enumerate().collect();
        let mut wanted = self.part_types(&ty);
        // a part that holds a value of a closure group has the group's enum, and the tuple the type of its parts
        let mut ty = ty;
        let mut grouped = false;
        for (part, item) in wanted.iter_mut().zip(items) {
            if let Some(leaves) = self.leaf_type_of_expression(*item) {
                *part = leaves;
                grouped = true;
            }
        }
        if grouped {
            ty = ValueType::Tuple(wanted.clone());
        }
        self.assemble(scope, &written, &wanted, &ty, origin, Expression::Tuple)
    }

    /// The value `make` builds from the `count` parts of `written`, each `(declared index, expression)`
    /// listed in the order they are written and lowered in it. In declaration order, or when no
    /// part is more than a read, the parts are written where they are used; otherwise each is bound
    /// to a local in written order first, so the order they run in is the order they are written in.
    fn assemble(&mut self, scope: &mut ElaboratorScope, written: &[(usize, BodyExpressionId)], wanted: &[ValueType], ty: &ValueType, origin: IrOrigin, make: impl FnOnce(Vec<LoweredExpr>) -> Expression) -> Option<LoweredExpr> {
        let count = wanted.len();
        let mut parts: Vec<Option<LoweredExpr>> = vec![None; count];
        let mut ok = true;
        for (index, value) in written {
            match self.lower_part(scope, *value, wanted.get(*index)) {
                Some(lowered) => parts[*index] = Some(lowered),
                None => ok = false,
            }
        }
        if !ok {
            return None;
        }
        let in_order = written.iter().enumerate().all(|(position, (index, _))| position == *index);
        if in_order || written.iter().all(|(_, value)| self.simple_read(*value)) {
            let parts: Vec<LoweredExpr> = parts.into_iter().collect::<Option<_>>()?;
            return Some(self.emit(make(parts), ty.clone(), origin));
        }
        let mut stmts = Vec::with_capacity(count);
        let mut reads: Vec<Option<LoweredExpr>> = vec![None; count];
        for (index, _) in written {
            let init = parts[*index]?;
            let part_ty = self.type_of(init);
            let local = scope.values.locals.len() as u32;
            scope.values.locals.push(Local { name: format!("field${local}"), value_type: part_ty.clone(), mutable: false });
            stmts.push(self.statement(Statement::Let { local, initial_value: init }));
            reads[*index] = Some(self.emit(Expression::Local(local), part_ty, origin.clone()));
        }
        let reads: Vec<LoweredExpr> = reads.into_iter().collect::<Option<_>>()?;
        let built = self.emit(make(reads), ty.clone(), origin.clone());
        Some(self.emit(Expression::Block { statements: stmts, value: Some(built) }, ty.clone(), origin))
    }

    /// The type of each part of the struct or tuple type `ty`, in order.
    fn part_types(&self, ty: &ValueType) -> Vec<ValueType> {
        match ty {
            ValueType::Tuple(parts) => parts.clone(),
            ValueType::Struct(id) => self.state.values.type_arena.field_types(*id).to_vec(),
            _ => Vec::new(),
        }
    }

    /// `value` lowered as a value of the type `wanted` held as one value (a carrier, a param, a
    /// record field): an `Option` is the pair of value code packed (D8), anything else is the
    /// expression itself.
    pub(in crate::elaboration) fn lower_stored(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId, wanted: &ValueType) -> Option<LoweredExpr> {
        if let ValueType::Option(_) = wanted {
            // a block of statements: they run, then its tail is packed
            if let Some(packed) = self.lower_stored_block(scope, value, wanted) {
                return packed;
            }
            let pair = self.lower_option(scope, value)?;
            let origin = self.expression_origin(value);
            return Some(self.emit(Expression::OptionPack { is: pair.is, value: pair.value }, wanted.clone(), origin));
        }
        self.lower_expression(scope, value)
    }

    /// `value`, a block of statements before its tail, lowered as the `Option` `wanted` packed: the statements, then the tail packed.
    /// `None` for any other expression; `Some(None)` after a diagnostic.
    fn lower_stored_block(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId, wanted: &ValueType) -> Option<Option<LoweredExpr>> {
        let BodyExpressionKind::Block(block) = &self.state.design.expression_node(value).kind else { return None };
        let (last, statements) = block.statements.split_last()?;
        let BodyStatementKind::Expression { expression: tail, semi: false } = self.state.design.statement_node(*last).kind else { return None };
        if statements.is_empty() {
            return None;
        }
        let origin = self.expression_origin(value);
        let Some((mut lowered, after)) = self.lower_statements(scope, statements) else { return Some(None) };
        if let Some(after) = after {
            lowered.push(self.statement(Statement::Expression(after)));
        }
        let Some(packed) = self.lower_stored(scope, tail, wanted) else { return Some(None) };
        let block = self.emit(Expression::Block { statements: lowered.clone(), value: Some(packed) }, wanted.clone(), origin);
        self.note_block(block, &lowered, Some(packed));
        Some(Some(block))
    }

    /// One part lowered.
    fn lower_part(&mut self, scope: &mut ElaboratorScope, value: BodyExpressionId, wanted: Option<&ValueType>) -> Option<LoweredExpr> {
        // An `Option` held as one value is the pair of value code packed (D8).
        if let Some(option @ ValueType::Option(_)) = wanted {
            return self.lower_stored(scope, value, option);
        }
        self.lower_expression(scope, value)
    }

    /// `recv.name`, the field of a struct or the component of a tuple, as a value of type `ty`.
    pub(super) fn lower_field_value(&mut self, scope: &mut ElaboratorScope, recv: BodyExpressionId, name: &str, ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let index = self.field_index(&self.typed(recv)?, name)?;
        let base = self.lower_expression(scope, recv)?;
        Some(self.emit(Expression::Field { expression: base, index }, ty, origin))
    }

    /// The position of the field `name` of the struct or tuple type `ty`: a name for a named field, the
    /// digits for a positional one.
    pub(in crate::elaboration) fn field_index(&self, ty: &CheckedType, name: &str) -> Option<u32> {
        match ty {
            CheckedType::Tuple(_) => name.parse().ok(),
            CheckedType::Struct(Nominal { declaration: decl, .. }) => {
                let fields = self.state.types.fields(*decl)?;
                match name.parse::<u32>() {
                    Ok(position) if fields.iter().all(|f| f.name.is_none()) => Some(position),
                    _ => fields.iter().position(|f| f.name.as_deref() == Some(name)).map(|p| p as u32),
                }
            }
            _ => None,
        }
    }

    /// The place an assignment's target names: a local and the fields and elements below it. `None`
    /// after a diagnostic.
    pub(super) fn place_of(&mut self, scope: &mut ElaboratorScope, target: BodyExpressionId) -> Option<Place> {
        let peeled = self.peel_parentheses(target);
        let node = self.state.design.expression_node(peeled).clone();
        match &node.kind {
            BodyExpressionKind::Field { expression: expr, name, .. } => {
                let index = self.field_index(&self.typed(*expr)?, &name.text);
                let Some(index) = index else {
                    self.refuse(scope.values.file, node.span, ValueForm::AssignmentToFieldOfTypeThatHas);
                    return None;
                };
                let mut place = self.place_of(scope, *expr)?;
                place.path.push(Projection::Field(index));
                Some(place)
            }
            BodyExpressionKind::Index { expression: expr, index } => {
                if matches!(self.state.design.expression_node(*index).kind, BodyExpressionKind::Range { .. }) {
                    self.refuse(scope.values.file, node.span, ValueForm::AssignmentToRangeIndex);
                    return None;
                }
                let mut place = self.place_of(scope, *expr)?;
                let index = self.lower_expression(scope, *index)?;
                place.path.push(Projection::Index(index));
                Some(place)
            }
            _ => self.assigned_local(scope, peeled).map(|local| Place { local, path: Vec::new() }),
        }
    }

    /// The type of the place `place` of the local it starts at: the local's type, then through each
    /// field and element. `None` when a step does not apply.
    pub(in crate::elaboration) fn place_type(&self, scope: &ElaboratorScope, place: &Place) -> Option<ValueType> {
        let mut ty = scope.values.locals.get(place.local as usize)?.value_type.clone();
        for step in &place.path {
            ty = match (ty, step) {
                (ValueType::Array(element, _), Projection::Index(_)) => *element,
                (ValueType::Tuple(parts), Projection::Field(index)) => parts.get(*index as usize)?.clone(),
                (ValueType::Struct(id), Projection::Field(index)) => self.state.values.type_arena.field_types(id).get(*index as usize)?.clone(),
                _ => return None,
            };
        }
        Some(ty)
    }

    /// `[a, b, ..]`: an array of its operands.
    pub(super) fn lower_array(&mut self, scope: &mut ElaboratorScope, items: &[BodyExpressionId], ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let mut parts = Vec::with_capacity(items.len());
        for item in items {
            parts.push(self.lower_element(scope, *item, &ty)?);
        }
        let element = match parts.first() {
            Some(first) => self.type_of(*first),
            None => match &ty {
                ValueType::Array(element, _) => (**element).clone(),
                _ => return None,
            },
        };
        Some(self.emit(Expression::Array(parts), ValueType::Array(Box::new(element), items.len() as u64), origin))
    }

    /// `[x; N]`: `N` copies of `x`, which is evaluated once; `N` is a constant.
    pub(super) fn lower_array_repeat(&mut self, scope: &mut ElaboratorScope, (element, length): (BodyExpressionId, BodyExpressionId), ty: &ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let count = self.const_count(scope, length)?;
        let value = self.lower_element(scope, element, ty)?;
        let element_type = self.type_of(value);
        Some(self.emit(Expression::ArrayRepeat { element: value, count }, ValueType::Array(Box::new(element_type), count), origin))
    }

    /// The element `item` of an array of type `array`: held as one value, so an `Option` element is packed (`lower_stored`).
    fn lower_element(&mut self, scope: &mut ElaboratorScope, item: BodyExpressionId, array: &ValueType) -> Option<LoweredExpr> {
        match array {
            ValueType::Array(element, _) => self.lower_stored(scope, item, element),
            _ => self.lower_expression(scope, item),
        }
    }

    /// The value of the constant `expr` as a count. `None` after a diagnostic.
    fn const_count(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<u64> {
        match self.state.constants.integer(expr).and_then(|count| u64::try_from(count).ok()) {
            Some(count) => Some(count),
            None => {
                self.elaboration.refuse(scope.values.file, self.state.design.expression_node(expr).span, ValueForm::LengthOrBoundThatIsNotInteger);
                None
            }
        }
    }

    /// `base[index]`: the element, or, for a range index with constant bounds, the array of the
    /// elements in range.
    pub(super) fn lower_index(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, base: BodyExpressionId, index: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(expr).span;
        // one element of an array of carriers is read through the element, never through the array (`elements.rs`)
        match self.digital().element_lookup(scope, expr) {
            ElementLookup::Found(element) => return Some(self.digital().carrier_element_read(scope, element, origin)),
            ElementLookup::Failed => return None,
            ElementLookup::No => {}
        }
        let whole = self.lower_expression(scope, base)?;
        let ValueType::Array(element, length) = self.type_of(whole) else {
            self.refuse(scope.values.file, span, ValueForm::IndexOfValueThatIsNotArray);
            return None;
        };
        if let BodyExpressionKind::Range { low: lo, high: hi, inclusive } = self.state.design.expression_node(index).kind.clone() {
            return self.lower_range_index(scope, span, whole, (*element).clone(), length, (lo, hi, inclusive), origin);
        }
        let at = self.lower_expression(scope, index)?;
        Some(self.emit(Expression::Index { expression: whole, index: at }, *element, origin))
    }

    /// `base[lo..hi]` as `[base[lo], .., base[hi - 1]]`: bounds are constants, a missing one is the
    /// array's own end, and a range outside the array is a panic at elaboration (§1 rule 11).
    fn lower_range_index(&mut self, scope: &ElaboratorScope, span: crate::msl::Span, whole: LoweredExpr, element: ValueType, length: u64, range: (Option<BodyExpressionId>, Option<BodyExpressionId>, bool), origin: IrOrigin) -> Option<LoweredExpr> {
        let (lo, hi, inclusive) = range;
        let low = match lo {
            Some(lo) => self.const_count(scope, lo)?,
            None => 0,
        };
        let high = match hi {
            Some(hi) => self.const_count(scope, hi)? + u64::from(inclusive),
            None => length,
        };
        if low > high || high > length {
            let message = format!("the range index {low}..{high} is outside an array of {length} elements");
            let file = scope.values.file;
            self.report(file, crate::msl::Diagnostic::new("E0104", message, span, "range index out of bounds"));
            return None;
        }
        let parts: Vec<LoweredExpr> = (low..high)
            .map(|k| {
                let at = self.emit(Expression::Integer(i128::from(k)), ValueType::UnsignedInteger(64), origin.clone());
                self.emit(Expression::Index { expression: whole, index: at }, element.clone(), origin.clone())
            })
            .collect();
        Some(self.emit(Expression::Array(parts), ValueType::Array(Box::new(element), high - low), origin))
    }

    /// The tests of a tuple, tuple-struct or struct pattern over `subject` of the aggregate type
    /// `base`: each sub-pattern over the field it names, the tests joined and the names kept.
    pub(super) fn test_aggregate_pattern(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, pat: PatternId, base: &ValueType, origin: IrOrigin) -> Option<PatternTest> {
        let node = self.state.design.pattern_node(pat).clone();
        let count = self.part_types(base).len();
        let fields: Vec<(u32, Option<PatternId>, Option<DeclarationId>)> = match &node.kind {
            BodyPatternKind::Tuple(pats) | BodyPatternKind::TupleStruct { patterns: pats, .. } => self.positional(pats, count),
            BodyPatternKind::Struct { fields, .. } => self.named_fields(fields)?,
            _ => return None,
        };
        let mut test: Option<LoweredExpr> = None;
        let mut bindings = Vec::new();
        for (index, inner, binding) in fields {
            let whole = self.read_subject(scope, subject, origin.clone())?;
            let part_ty = self.part_types(base).get(index as usize)?.clone();
            let field = self.emit(Expression::Field { expression: whole, index }, part_ty.clone(), origin.clone());
            if let Some(binding) = binding {
                bindings.push((binding, field));
            }
            if let Some(inner) = inner {
                let field_subject = self.field_subject(field, &part_ty, &origin);
                let found = self.test_pattern(scope, &field_subject, inner)?;
                bindings.extend(found.bindings);
                if let Some(inner_test) = found.test {
                    test = Some(match test {
                        Some(earlier) => self.both(earlier, inner_test, origin.clone()),
                        None => inner_test,
                    });
                }
            }
        }
        Some(PatternTest { test, bindings })
    }

    /// The subject of a pattern over the field `field` of type `ty` of an aggregate: an `Option` field (held packed) is the pair of
    /// its flag and its payload, any other field the value itself.
    fn field_subject(&mut self, field: LoweredExpr, ty: &ValueType, origin: &IrOrigin) -> PatternSubject {
        let ValueType::Option(payload) = ty else { return PatternSubject::Value(field) };
        let is = self.emit(Expression::OptionPart { option: field, part: LevelPart::Is }, ValueType::Bool, origin.clone());
        let val = self.emit(Expression::OptionPart { option: field, part: LevelPart::Value }, (**payload).clone(), origin.clone());
        PatternSubject::Shared { is, value: val }
    }

    /// `Variant(p, ..)` and `Variant { f: p, .. }` over an enum value: the value is that variant and each
    /// sub-pattern holds of the variant's field it names (§1.6.5). The fields are read only where
    /// the variant test holds, as the `&&` that joins them runs them. `None` after a diagnostic.
    pub(super) fn test_variant_pattern(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, pat: PatternId, base: &ValueType, origin: IrOrigin) -> Option<PatternTest> {
        let node = self.state.design.pattern_node(pat).clone();
        let ValueType::Enum(id) = base else { return None };
        let path = match &node.kind {
            BodyPatternKind::TupleStruct { path, .. } | BodyPatternKind::Struct { path, .. } => *path,
            _ => return None,
        };
        let variant = match self.state.design.path_node(path).segments.last().map(|s| s.resolution) {
            Some(PomResolution::Declaration(d)) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Variant(_)) => d,
            _ => {
                self.refuse(scope.values.file, node.span, ValueForm::PatternWithFieldsThatNamesNoVariant);
                return None;
            }
        };
        let position = EnumLayout::variant_tag(self.state.design, variant)? as u32;
        let whole = self.read_subject(scope, subject, origin.clone())?;
        let part_types = self.state.values.type_arena.variant_field_types(*id, position).to_vec();
        let fields = match &node.kind {
            BodyPatternKind::TupleStruct { patterns: pats, .. } => self.positional(pats, part_types.len()),
            BodyPatternKind::Struct { fields, .. } => self.named_fields(fields)?,
            _ => return None,
        };
        let mut test = self.emit(Expression::IsVariant { expression: whole, variant: position }, ValueType::Bool, origin.clone());
        let mut bindings = Vec::new();
        for (index, inner, binding) in fields {
            let again = self.read_subject(scope, subject, origin.clone())?;
            let field = self.emit(Expression::VariantField { expression: again, variant: position, field: index }, part_types.get(index as usize)?.clone(), origin.clone());
            if let Some(binding) = binding {
                bindings.push((binding, field));
            }
            if let Some(inner) = inner {
                let found = self.test_pattern(scope, &PatternSubject::Value(field), inner)?;
                bindings.extend(found.bindings);
                if let Some(inner_test) = found.test {
                    test = self.both(test, inner_test, origin.clone());
                }
            }
        }
        Some(PatternTest { test: Some(test), bindings })
    }

    /// `[a, b]`, `[first, .., last]` and `[head, rest @ ..]` over an array (§1.6.7): each sub-pattern
    /// over the element it names, `..` standing for the elements between and `rest @ ..` binding them
    /// as an array.
    pub(super) fn test_array_pattern(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, pats: &[PatternId], base: &ValueType, origin: IrOrigin) -> Option<PatternTest> {
        let ValueType::Array(element, length) = base else { return None };
        let arity = usize::try_from(*length).ok()?;
        let rest_at = pats.iter().position(|p| self.is_rest(*p));
        let after = rest_at.map_or(0, |at| pats.len() - at - 1);
        let mut test: Option<LoweredExpr> = None;
        let mut bindings = Vec::new();
        for (position, pat) in pats.iter().enumerate() {
            if Some(position) == rest_at {
                let (from, to) = (position, arity - after);
                if let BodyPatternKind::Identifier { binding, .. } = self.state.design.pattern_node(*pat).kind {
                    let whole = self.read_subject(scope, subject, origin.clone())?;
                    let parts: Vec<LoweredExpr> = (from..to).map(|k| self.element_read(whole, k as u64, element, &origin)).collect();
                    let rest = self.emit(Expression::Array(parts), ValueType::Array(element.clone(), (to - from) as u64), origin.clone());
                    bindings.push((binding, rest));
                }
                continue;
            }
            let index = match rest_at {
                Some(rest) if position > rest => arity - (pats.len() - position),
                _ => position,
            };
            let whole = self.read_subject(scope, subject, origin.clone())?;
            let field = self.element_read(whole, index as u64, element, &origin);
            let found = self.test_pattern(scope, &PatternSubject::Value(field), *pat)?;
            bindings.extend(found.bindings);
            if let Some(inner) = found.test {
                test = Some(match test {
                    Some(earlier) => self.both(earlier, inner, origin.clone()),
                    None => inner,
                });
            }
        }
        Some(PatternTest { test, bindings })
    }

    /// Element `index` of the array value `whole`.
    fn element_read(&mut self, whole: LoweredExpr, index: u64, element: &ValueType, origin: &IrOrigin) -> LoweredExpr {
        let at = self.emit(Expression::Integer(i128::from(index)), ValueType::UnsignedInteger(64), origin.clone());
        self.emit(Expression::Index { expression: whole, index: at }, element.clone(), origin.clone())
    }

    /// Whether `pat` is `..` or `name @ ..`.
    fn is_rest(&self, pat: PatternId) -> bool {
        match &self.state.design.pattern_node(pat).kind {
            BodyPatternKind::Rest => true,
            BodyPatternKind::Identifier { sub: Some(sub), .. } => matches!(self.state.design.pattern_node(*sub).kind, BodyPatternKind::Rest),
            _ => false,
        }
    }

    /// `let pat = init;` of a tuple, tuple-struct or struct pattern: the value is bound once, each
    /// name takes its field (§1.7). `false` after a diagnostic.
    pub(super) fn lower_destructuring_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<piperine_ir::StatementId>, pat: PatternId, init: BodyExpressionId) -> bool {
        let Some((subject, prelude)) = self.subject_of(scope, init, false) else { return false };
        let Some(matched) = self.test_pattern(scope, &subject, pat) else { return false };
        let Some(names) = self.bind_names(scope, &matched.bindings) else { return false };
        out.extend(prelude);
        let span = self.state.design.pattern_node(pat).span;
        let lets = self.binding_lets(scope, &names, span);
        out.extend(lets);
        true
    }

    /// The `(field index, sub-pattern, binding)` of the sub-patterns of a positional pattern over
    /// `count` fields: `..` stands for the fields between the ones before and after it (§1.6.5).
    fn positional(&self, pats: &[PatternId], count: usize) -> Vec<(u32, Option<PatternId>, Option<DeclarationId>)> {
        let rest = pats.iter().position(|p| matches!(self.state.design.pattern_node(*p).kind, BodyPatternKind::Rest));
        let mut out = Vec::new();
        for (position, pat) in pats.iter().enumerate() {
            let index = match rest {
                Some(rest) if position > rest => count - (pats.len() - position),
                _ => position,
            };
            if !matches!(self.state.design.pattern_node(*pat).kind, BodyPatternKind::Rest) {
                out.push((index as u32, Some(*pat), None));
            }
        }
        out
    }

    /// The `(field index, sub-pattern, binding)` of the fields a struct pattern names: `x` alone
    /// binds the field `x`, `x: p` tests it with `p`.
    fn named_fields(&self, fields: &[FieldPatternNode]) -> Option<Vec<(u32, Option<PatternId>, Option<DeclarationId>)>> {
        let mut out = Vec::new();
        for field in fields {
            let PomResolution::Declaration(decl) = field.resolution else { return None };
            let owner = self.state.design.declaration_data(decl).parent?;
            let index = self.state.types.fields(owner)?.iter().position(|f| f.declaration == decl)? as u32;
            out.push((index, field.pattern, field.binding));
        }
        Some(out)
    }
}
