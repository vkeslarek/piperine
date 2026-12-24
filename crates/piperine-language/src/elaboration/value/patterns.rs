//! Patterns as tests (part I §1.6): one pattern over a subject is a `bool` and the names it
//! binds. The IR has no pattern, so a `match` is an `if` chain (`compound.rs`) whose tests are
//! these, `if let` and `while let` are one arm and `let … else` leaves when the test fails.
//!
//! - a literal or a path (`3`, `Mode::Hold`, a `const`) is `subject == value`;
//! - a range `a..=b`, `a..b`, `a..` is `subject >= a && subject <= b` (`<` for `..b`);
//! - a name binds the subject, `name @ p` binds it when `p` matches, `_` matches everything;
//! - `p | q` is the disjunction, each name taking its value from the first alternative that matches;
//! - over an `Option`, `None` is `!is`, `Some(p)` is `is` and `p` over the payload, `_` matches
//!   every one and a name binds the whole `Option`.
//!
//! A pattern that matches every value has no test.

use crate::elaboration::analog::AnalogLowering;
use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, LevelPart, Local, IrOrigin, Statement, StatementId as LoweredStmt, UnaryOp, ValueType};

use super::compound::EnumLayout;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::analog::selectors::ArmCondition;
use crate::refusal::forms::PatternForm;
use crate::msl::Span;
use crate::pom::{BlockNode, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, FileId, LanguageItem, LiteralKind, PatternId, BodyPatternKind, PomResolution, BodyStatementId, BodyStatementKind};

/// The scrutinee of a `match`, as each test reads it.
pub(in crate::elaboration) enum PatternSubject {
    /// A local, a param or a literal: lowered again for each test.
    Reread(BodyExpressionId),
    /// Bound to this local of this type.
    Local(u32, ValueType),
    /// An `Option`, bound to its flag local and its payload local.
    Pair { is: (u32, ValueType), value: (u32, ValueType) },
    /// An `Option` in code with no local (a drive): its pair lowered again for each test.
    RereadPair(BodyExpressionId),
    /// An `Option` already lowered to its flag and payload expressions, which each test shares: no
    /// local holds it (`if let` over a pair read where it stands).
    Shared { is: LoweredExpr, value: LoweredExpr },
    /// A value already lowered, which each test shares: the payload of a `Shared` pair.
    Value(LoweredExpr),
}

/// What one pattern asks of its subject.
pub(in crate::elaboration) struct PatternTest {
    /// The condition under which the pattern matches; `None` when every value does.
    pub(in crate::elaboration) test: Option<LoweredExpr>,
    /// Each name the pattern binds, with the value it takes.
    pub(in crate::elaboration) bindings: Vec<(DeclarationId, LoweredExpr)>,
}

impl PatternTest {
    /// The pattern that matches every value and binds nothing.
    fn everything() -> PatternTest {
        PatternTest { test: None, bindings: Vec::new() }
    }

    /// The pattern that matches when `test` holds and binds nothing.
    fn when(test: LoweredExpr) -> PatternTest {
        PatternTest { test: Some(test), bindings: Vec::new() }
    }
}

impl ValueLowering<'_, '_, '_> {
    /// The test pattern `pat` makes of `subject`, and the names it binds. `None` after a diagnostic.
    pub(in crate::elaboration) fn test_pattern(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, pat: PatternId) -> Option<PatternTest> {
        let node = self.state.design.pattern_node(pat).clone();
        let origin = self.state.locator.origin(scope.values.file, node.span);
        if let BodyPatternKind::Or(alternatives) = &node.kind {
            return self.test_alternatives(scope, subject, alternatives, origin);
        }
        if let PatternSubject::Pair { .. } | PatternSubject::RereadPair(_) | PatternSubject::Shared { .. } = subject {
            return self.option_test(scope, subject, pat);
        }
        // a variant pattern over an `Option` held packed (the payload of an `Option<Option<T>>`): its two halves
        if matches!(node.kind, BodyPatternKind::TupleStruct { .. } | BodyPatternKind::Path(_) | BodyPatternKind::Identifier { resolution: PomResolution::Declaration(_), sub: None, .. })
            && let Some(halves) = self.packed_option_halves(subject, &origin)
        {
            return self.option_test(scope, &halves, pat);
        }
        match &node.kind {
            BodyPatternKind::Wild | BodyPatternKind::Rest => Some(PatternTest::everything()),
            // A name binds the subject; `name @ p` binds it when `p` matches.
            BodyPatternKind::Identifier { resolution: PomResolution::Unresolved, binding, sub, .. } => {
                let mut found = match sub {
                    Some(inner) => self.test_pattern(scope, subject, *inner)?,
                    None => PatternTest::everything(),
                };
                let value = self.read_subject(scope, subject, origin)?;
                found.bindings.push((*binding, value));
                Some(found)
            }
            BodyPatternKind::Range { low: lo, high: hi, inclusive } => self.test_range(scope, subject, *lo, *hi, *inclusive, origin),
            // A tuple, a tuple struct and a struct: each sub-pattern over its field (`aggregate.rs`).
            BodyPatternKind::Tuple(_) | BodyPatternKind::TupleStruct { .. } | BodyPatternKind::Struct { .. } => {
                let read = self.read_subject(scope, subject, origin.clone())?;
                let base = self.type_of(read);
                match base {
                    ValueType::Enum(_) => self.test_variant_pattern(scope, subject, pat, &base, origin),
                    ValueType::Tuple(_) | ValueType::Struct(_) => self.test_aggregate_pattern(scope, subject, pat, &base, origin),
                    _ => {
                        self.refuse(scope.values.file, node.span, PatternForm::PatternWithFieldsOverValueThatIs);
                        None
                    }
                }
            }
            BodyPatternKind::Array(pats) => {
                let read = self.read_subject(scope, subject, origin.clone())?;
                let base = self.type_of(read);
                self.test_array_pattern(scope, subject, pats, &base, origin)
            }
            BodyPatternKind::Literal(expr) => {
                let read = self.read_subject(scope, subject, origin.clone())?;
                match self.bool_literal(*expr) {
                    // `true` is the subject itself, `false` its negation.
                    Some(true) => Some(PatternTest::when(read)),
                    Some(false) => {
                        Some(PatternTest::when(self.emit(Expression::Unary { operator: UnaryOp::Not, expression: read }, ValueType::Bool, origin)))
                    }
                    None => {
                        let value = self.lower_expression(scope, *expr)?;
                        Some(PatternTest::when(self.compared(BinaryOp::Eq, read, value, origin)))
                    }
                }
            }
            BodyPatternKind::Path(path) => {
                let res = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
                self.test_named_value(scope, subject, res, origin)
            }
            BodyPatternKind::Identifier { resolution: res @ (PomResolution::Declaration(_) | PomResolution::PreludeFamily { .. } | PomResolution::Ground), sub: None, .. } => self.test_named_value(scope, subject, *res, origin),
            _ => {
                self.refuse(scope.values.file, node.span, PatternForm::ThisPattern);
                None
            }
        }
    }

    /// `subject == the value the path names`: a unit variant or a `const`.
    fn test_named_value(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, res: PomResolution, origin: IrOrigin) -> Option<PatternTest> {
        let read = self.read_subject(scope, subject, origin.clone())?;
        let base = self.type_of(read);
        // An enum value is tested for its variant.
        if let (PomResolution::Declaration(variant), ValueType::Enum(_)) = (res, &base) {
            if matches!(self.state.design.declaration_data(variant).kind, DeclarationKind::Variant(_)) {
                let position = EnumLayout::variant_tag(self.state.design, variant)? as u32;
                return Some(PatternTest::when(self.emit(Expression::IsVariant { expression: read, variant: position }, ValueType::Bool, origin)));
            }
        }
        let value = self.path_value(res, &base, origin.clone())?;
        Some(PatternTest::when(self.compared(BinaryOp::Eq, read, value, origin)))
    }

    /// `p | q`: matches when an alternative does, and each name takes its value from the first alternative that matches
    /// (§1.6.8, §1.6.13), read only where that one does. No alternative after one that matches everything is reached.
    fn test_alternatives(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, alternatives: &[PatternId], origin: IrOrigin) -> Option<PatternTest> {
        let mut reached = Vec::with_capacity(alternatives.len());
        for alternative in alternatives {
            let found = self.test_pattern(scope, subject, *alternative)?;
            let everything = found.test.is_none();
            reached.push(found);
            if everything {
                break;
            }
        }
        let bindings = self.first_matching_names(&reached, *alternatives.last()?, &origin)?;
        let mut tests = reached.into_iter().map(|found| found.test);
        let mut whole = tests.next()?;
        for test in tests {
            whole = match (whole, test) {
                (Some(left), Some(right)) => Some(self.emit(Expression::Binary { operator: BinaryOp::Or, left, right }, ValueType::Bool, origin.clone())),
                _ => None,
            };
        }
        Some(PatternTest { test: whole, bindings })
    }

    /// The names of an or-pattern whose alternatives up to the first that matches everything are `reached`, each under the
    /// declaration a read of it resolves to, which is that of the alternative `last` written last: the value of the first
    /// alternative whose test holds, as an `if` chain that reads no other. The last reached is taken when none before it is.
    fn first_matching_names(&mut self, reached: &[PatternTest], last: PatternId, origin: &IrOrigin) -> Option<Vec<(DeclarationId, LoweredExpr)>> {
        let mut names = Vec::new();
        for (name, read) in self.state.design.names_read_from(last) {
            let mut chosen = None;
            for found in reached.iter().rev() {
                let taken = self.value_named(&found.bindings, &name)?;
                chosen = Some(match (chosen, found.test) {
                    (Some(otherwise), Some(condition)) => {
                        let value_type = self.type_of(taken);
                        self.emit(Expression::If { condition, then: taken, otherwise }, value_type, origin.clone())
                    }
                    _ => taken,
                });
            }
            names.push((read, chosen?));
        }
        Some(names)
    }

    /// The value `bindings` gives the name `name`; `None` after the diagnostic of a name they do not bind.
    fn value_named(&mut self, bindings: &[(DeclarationId, LoweredExpr)], name: &str) -> Option<LoweredExpr> {
        let design = self.state.design;
        let named = bindings.iter().find(|(binding, _)| design.declaration_data(*binding).name.as_ref().is_some_and(|written| written.text == name));
        let value = named.map(|(_, value)| *value);
        if value.is_none() {
            self.internal_error("an or-pattern whose alternatives bind different names reached lowering");
        }
        value
    }

    /// `lo..=hi`, `lo..hi`, `lo..` and `..hi` over a scalar subject: the subject read again for
    /// each bound.
    fn test_range(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, lo: Option<BodyExpressionId>, hi: Option<BodyExpressionId>, inclusive: bool, origin: IrOrigin) -> Option<PatternTest> {
        let mut tests = Vec::new();
        if let Some(lo) = lo {
            let (read, bound) = (self.read_subject(scope, subject, origin.clone())?, self.lower_expression(scope, lo)?);
            tests.push(self.compared(BinaryOp::GreaterEqual, read, bound, origin.clone()));
        }
        if let Some(hi) = hi {
            let (read, bound) = (self.read_subject(scope, subject, origin.clone())?, self.lower_expression(scope, hi)?);
            tests.push(self.compared(if inclusive { BinaryOp::LessEqual } else { BinaryOp::LessThan }, read, bound, origin.clone()));
        }
        let mut tests = tests.into_iter();
        let Some(first) = tests.next() else { return Some(PatternTest::everything()) };
        let test = tests.fold(first, |lhs, rhs| self.both(lhs, rhs, origin.clone()));
        Some(PatternTest::when(test))
    }

    /// `lhs op rhs`.
    fn compared(&mut self, op: BinaryOp, lhs: LoweredExpr, rhs: LoweredExpr, origin: IrOrigin) -> LoweredExpr {
        let ty = ValueType::Bool;
        self.emit(Expression::Binary { operator: op, left: lhs, right: rhs }, ty, origin)
    }

    /// `lhs && rhs` of two tests.
    pub(in crate::elaboration) fn both(&mut self, lhs: LoweredExpr, rhs: LoweredExpr, origin: IrOrigin) -> LoweredExpr {
        self.emit(Expression::Binary { operator: BinaryOp::And, left: lhs, right: rhs }, ValueType::Bool, origin)
    }

    /// The two halves of `subject` when it is an `Option` held packed, a local or a value already lowered, each read where the
    /// test stands; `None` for any other subject.
    fn packed_option_halves(&mut self, subject: &PatternSubject, origin: &IrOrigin) -> Option<PatternSubject> {
        let packed = match subject {
            PatternSubject::Local(index, ty @ ValueType::Option(_)) => self.emit(Expression::Local(*index), ty.clone(), origin.clone()),
            PatternSubject::Value(expr) if matches!(self.type_of(*expr), ValueType::Option(_)) => *expr,
            _ => return None,
        };
        let ValueType::Option(payload) = self.type_of(packed) else { return None };
        let is = self.emit(Expression::OptionPart { option: packed, part: LevelPart::Is }, ValueType::Bool, origin.clone());
        let value = self.emit(Expression::OptionPart { option: packed, part: LevelPart::Value }, *payload, origin.clone());
        Some(PatternSubject::Shared { is, value })
    }

    /// A fresh read of the scrutinee.
    pub(super) fn read_subject(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, origin: IrOrigin) -> Option<LoweredExpr> {
        match subject {
            PatternSubject::Reread(expr) => self.lower_expression(scope, *expr),
            PatternSubject::Local(index, ty) => Some(self.emit(Expression::Local(*index), ty.clone(), origin)),
            PatternSubject::Value(expr) => Some(*expr),
            // An `Option` is read through its patterns (`option_test`), never as one value.
            PatternSubject::Pair { .. } | PatternSubject::RereadPair(_) | PatternSubject::Shared { .. } => None,
        }
    }

    /// A fresh read of the flag (`payload` false) or of the payload of an `Option` subject.
    pub(super) fn read_pair(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, payload: bool, origin: IrOrigin) -> Option<LoweredExpr> {
        match subject {
            PatternSubject::Pair { is, value: val } => {
                let (index, ty) = if payload { val } else { is };
                Some(self.emit(Expression::Local(*index), ty.clone(), origin))
            }
            PatternSubject::RereadPair(expr) => {
                let pair = self.lower_option(scope, *expr)?;
                Some(if payload { pair.value } else { pair.is })
            }
            PatternSubject::Shared { is, value: val } => Some(if payload { *val } else { *is }),
            PatternSubject::Reread(_) | PatternSubject::Local(..) | PatternSubject::Value(_) => None,
        }
    }

    /// The test of a pattern over an `Option` subject: `None` is `!is`; `Some(p)` is `is` and `p`
    /// over the payload, whose names it binds.
    fn option_test(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, pat: PatternId) -> Option<PatternTest> {
        let node = self.state.design.pattern_node(pat).clone();
        let origin = self.state.locator.origin(scope.values.file, node.span);
        let present = self.read_pair(scope, subject, false, origin.clone())?;
        let res = match &node.kind {
            BodyPatternKind::Path(path) => self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution),
            BodyPatternKind::Identifier { resolution: res, .. } => *res,
            _ => PomResolution::Unresolved,
        };
        if self.state.design.language_items().names(res, LanguageItem::OptionNone) {
            let ty = ValueType::Bool;
            return Some(PatternTest::when(self.emit(Expression::Unary { operator: UnaryOp::Not, expression: present }, ty, origin)));
        }
        match &node.kind {
            // `_` matches every `Option`; a name binds the whole one (`name @ p` when `p` matches).
            BodyPatternKind::Wild | BodyPatternKind::Rest => return Some(PatternTest::everything()),
            BodyPatternKind::Identifier { resolution: PomResolution::Unresolved, binding, sub, .. } => return self.option_binding(scope, subject, *binding, *sub, present, origin),
            _ => {}
        }
        let BodyPatternKind::TupleStruct { patterns: pats, .. } = &node.kind else {
            self.refuse(scope.values.file, node.span, PatternForm::PatternOfOption);
            return None;
        };
        let [inner] = pats.as_slice() else { return None };
        let payload = match subject {
            PatternSubject::Pair { value: val, .. } => PatternSubject::Local(val.0, val.1.clone()),
            PatternSubject::Shared { value: val, .. } => PatternSubject::Value(*val),
            _ => return self.reread_payload_test(scope, subject, present, *inner),
        };
        let found = self.test_pattern(scope, &payload, *inner)?;
        let test = match found.test {
            Some(inner) => self.both(present, inner, origin),
            None => present,
        };
        Some(PatternTest { test: Some(test), bindings: found.bindings })
    }

    /// A name over an `Option` subject: it takes the whole `Option`, packed from its flag and its
    /// payload (D8), when `sub`, the pattern after `@`, matches.
    fn option_binding(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, binding: DeclarationId, sub: Option<PatternId>, present: LoweredExpr, origin: IrOrigin) -> Option<PatternTest> {
        let mut found = match sub {
            Some(inner) => self.test_pattern(scope, subject, inner)?,
            None => PatternTest::everything(),
        };
        let payload = self.read_pair(scope, subject, true, origin.clone())?;
        let option = ValueType::Option(Box::new(self.type_of(payload)));
        let value = self.emit(Expression::OptionPack { is: present, value: payload }, option, origin);
        found.bindings.push((binding, value));
        Some(found)
    }

    /// `Some(p)` over an `Option` in code with no local (a drive): `_` or a value, tested against
    /// the payload read again; a name has no local to bind.
    fn reread_payload_test(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, present: LoweredExpr, inner: PatternId) -> Option<PatternTest> {
        let node = self.state.design.pattern_node(inner).clone();
        let origin = self.state.locator.origin(scope.values.file, node.span);
        let value = match &node.kind {
            BodyPatternKind::Wild => return Some(PatternTest::when(present)),
            // a value input of an analog operator and the argument of an event (`at(match d { Some(t) => t + 1n, None => 1n })`, whose
            // `match` reads its scrutinee at each test, §13 rule 4) hold no local: a new name takes the payload read again, and
            // `bind_names` makes the name stand for it
            BodyPatternKind::Identifier { binding, resolution: PomResolution::Unresolved, sub: None, .. } if scope.analog.value_input || scope.values.inline_lets => {
                let payload = self.read_pair(scope, subject, true, origin.clone())?;
                let mut found = PatternTest::when(present);
                found.bindings.push((*binding, payload));
                return Some(found);
            }
            BodyPatternKind::Identifier { resolution: PomResolution::Unresolved, sub: None, .. } => {
                self.refuse(scope.values.file, node.span, PatternForm::BindingInsideSomeInDefinition);
                return None;
            }
            BodyPatternKind::Literal(expr) => self.lower_expression(scope, *expr)?,
            BodyPatternKind::Path(path) => {
                let res = self.state.design.path_node(*path).segments.last().map_or(PomResolution::Unresolved, |s| s.resolution);
                let read = self.read_pair(scope, subject, true, origin.clone())?;
                let base = self.type_of(read);
                self.path_value(res, &base, origin.clone())?
            }
            BodyPatternKind::Identifier { resolution: res @ PomResolution::Declaration(_), sub: None, .. } => {
                let read = self.read_pair(scope, subject, true, origin.clone())?;
                let base = self.type_of(read);
                self.path_value(*res, &base, origin.clone())?
            }
            _ => {
                self.refuse(scope.values.file, node.span, PatternForm::PatternInsideSomeInDefinition);
                return None;
            }
        };
        let payload = self.read_pair(scope, subject, true, origin.clone())?;
        let equal = self.compared(BinaryOp::Eq, payload, value, origin.clone());
        Some(PatternTest::when(self.both(present, equal, origin)))
    }

    /// The value a path pattern names: a unit variant or a constant, of the subject's type.
    fn path_value(&mut self, res: PomResolution, base: &ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        match res {
            PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Variant(_)) => {
                let ValueType::Enum(id) = base else { return None };
                let position = EnumLayout::variant_tag(self.state.design, d)? as u32;
                Some(self.emit(Expression::VariantOf { value_type: *id, variant: position, fields: Vec::new() }, base.clone(), origin))
            }
            PomResolution::Declaration(d) if matches!(self.state.design.declaration_data(d).kind, DeclarationKind::Const(_)) => match self.state.constants.constant(d) {
                Ok(value) => Some(self.constant_expression(value, base.clone(), origin)),
                Err(fault) => {
                    self.const_fault(&fault, "a `const` pattern");
                    None
                }
            },
            _ => {
                // the type checker refuses a name that is no binding, constant or variant as a pattern, so this is unreachable
                self.internal_error("a name that names no binding, constant or variant reached lowering as a pattern");
                None
            }
        }
    }

    /// The value of a `bool` literal pattern; `None` for any other literal.
    fn bool_literal(&self, expr: BodyExpressionId) -> Option<bool> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Literal(lit) => match lit.kind {
                LiteralKind::Bool(b) => Some(b),
                _ => None,
            },
            BodyExpressionKind::Parenthesized(inner) => self.bool_literal(*inner),
            _ => None,
        }
    }

    // ---- the names a pattern binds ----------------------------------------------------------

    /// A name a loop's pattern binds that the body assigns (§1.5.12, §1.6.9): `let name = variable;`
    /// into a fresh assignable local at the head of the loop body, which the name then stands
    /// for, so the loop's own variable is never written. `None` when the body does not assign it.
    pub(super) fn assignable_copy(&mut self, scope: &mut ElaboratorScope, binding: Option<DeclarationId>, variable: u32) -> Option<Vec<LoweredStmt>> {
        let binding = binding.filter(|binding| self.state.types.is_assigned(*binding))?;
        let held = scope.values.locals[variable as usize].clone();
        let copy = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: held.name, value_type: held.value_type.clone(), mutable: true });
        scope.values.local_index.insert(binding, copy);
        let origin = self.state.locator.origin(scope.values.file, self.state.design.declaration_data(binding).span);
        let init = self.emit(Expression::Local(variable), held.value_type, origin);
        let span = self.state.design.declaration_data(binding).span;
        let mut bound = Vec::new();
        self.bind_let(scope, &mut bound, copy, init, span);
        Some(bound)
    }

    /// A local for each name of `bindings`, holding the type of its value: the pairs of (local,
    /// value) that `binding_lets` writes where the names are read. `None` after a diagnostic.
    pub(super) fn bind_names(&mut self, scope: &mut ElaboratorScope, bindings: &[(DeclarationId, LoweredExpr)]) -> Option<Vec<(u32, LoweredExpr)>> {
        if scope.digital.no_locals && !bindings.is_empty() {
            // a scope that holds no locals reads each name as the value it is bound to; an `Option` name has two halves and a
            // local for each, so it is refused there
            if let Some((decl, _)) = bindings.iter().find(|(_, value)| matches!(self.type_of(*value), ValueType::Option(_))) {
                let span = self.state.design.declaration_data(*decl).span;
                self.refuse(scope.values.file, span, PatternForm::NameBoundByPatternInDefinition);
                return None;
            }
            scope.analog.values.extend(bindings.iter().copied());
            return Some(Vec::new());
        }
        let mut names = Vec::with_capacity(bindings.len());
        for (decl, value) in bindings {
            if matches!(self.type_of(*value), ValueType::Option(_)) {
                names.extend(self.bind_option_name(scope, *decl, *value)?);
                continue;
            }
            let local = self.bind_local(scope, *decl)?;
            scope.values.locals[local as usize].value_type = self.type_of(*value);
            // where a scope holds no locals (a `ddx` value, a `noise` density) the name is read as its value, which binds again the
            // locals that value reads; once assigned, it reads what the assignments left (`assignments.rs`)
            let span = self.state.design.declaration_data(*decl).span;
            if let Some(standing) = self.analog().standing_value(scope, *value, span) {
                scope.values.pattern_values.insert(*decl, standing);
            }
            names.push((local, *value));
        }
        Some(names)
    }

    /// The name `decl` of an `Option` that `packed` holds: its flag to the local `name.is` and its
    /// payload to `name.val`, as `let` binds one (D8), and the two reads that fill them.
    fn bind_option_name(&mut self, scope: &mut ElaboratorScope, decl: DeclarationId, packed: LoweredExpr) -> Option<Vec<(u32, LoweredExpr)>> {
        let data = self.state.design.declaration_data(decl);
        let (name, span) = (data.name.as_ref().map_or_else(String::new, |n| n.text.clone()), data.span);
        if self.state.types.is_assigned(decl) {
            self.refuse(scope.values.file, span, PatternForm::AssignmentToLocalOfTypeOption);
            return None;
        }
        let ValueType::Option(payload) = self.type_of(packed) else { return None };
        let origin = self.state.locator.origin(scope.values.file, span);
        let is = self.emit(Expression::OptionPart { option: packed, part: LevelPart::Is }, ValueType::Bool, origin.clone());
        let val = self.emit(Expression::OptionPart { option: packed, part: LevelPart::Value }, *payload, origin);
        let first = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("{name}.is"), value_type: ValueType::Bool, mutable: false });
        scope.values.locals.push(Local { name: format!("{name}.val"), value_type: self.type_of(val), mutable: false });
        scope.values.options.insert(decl, (first, first + 1));
        Some(vec![(first, is), (first + 1, val)])
    }

    /// `let name = value;` for each name, each with its tangent twin in a loop that has them (`bind_let`; `span` is where the
    /// pattern stands): a fresh statement each time, so a guard and an arm's body (two blocks) both bind them.
    pub(super) fn binding_lets(&mut self, scope: &mut ElaboratorScope, names: &[(u32, LoweredExpr)], span: Span) -> Vec<LoweredStmt> {
        let mut lets = Vec::with_capacity(names.len());
        for (local, init) in names {
            self.bind_let(scope, &mut lets, *local, *init, span);
        }
        lets
    }

    // ---- refutable patterns in conditions ---------------------------------------------------

    /// `scrutinee` read once, as the subject of patterns, and the statements that bind it: a local,
    /// a param or a literal is read again where a test needs it; anything else is bound to a local
    /// first; an `Option` to its flag and payload locals, or, with `share_option`, kept as the two
    /// expressions of its pair.
    pub(super) fn subject_of(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId, share_option: bool) -> Option<(PatternSubject, Vec<LoweredStmt>)> {
        let option = self.typed(scrutinee).is_some_and(|ty| ty.is_optional(self.state.design));
        if option && scope.digital.no_locals {
            return Some((PatternSubject::RereadPair(scrutinee), Vec::new()));
        }
        if option && share_option {
            let pair = self.lower_option(scope, scrutinee)?;
            return Some((PatternSubject::Shared { is: pair.is, value: pair.value }, Vec::new()));
        }
        if option {
            let pair = self.lower_option(scope, scrutinee)?;
            let k = scope.values.locals.iter().filter(|l| l.name.starts_with("match$") && !l.name.ends_with(".val")).count();
            let (is_ty, val_ty) = (self.type_of(pair.is), self.type_of(pair.value));
            let is = scope.values.locals.len() as u32;
            scope.values.locals.push(Local { name: format!("match${k}.is"), value_type: is_ty.clone(), mutable: false });
            scope.values.locals.push(Local { name: format!("match${k}.val"), value_type: val_ty.clone(), mutable: false });
            let span = self.state.design.expression_node(scrutinee).span;
            let mut bound = Vec::new();
            self.bind_let(scope, &mut bound, is, pair.is, span);
            self.bind_let(scope, &mut bound, is + 1, pair.value, span);
            return Some((PatternSubject::Pair { is: (is, is_ty), value: (is + 1, val_ty) }, bound));
        }
        if scope.digital.no_locals || self.simple_read(scrutinee) {
            return Some((PatternSubject::Reread(scrutinee), Vec::new()));
        }
        let lowered = self.lower_expression(scope, scrutinee)?;
        let ty = self.type_of(lowered);
        let index = scope.values.locals.len() as u32;
        let name = format!("match${}", scope.values.locals.iter().filter(|l| l.name.starts_with("match$")).count());
        scope.values.locals.push(Local { name, value_type: ty.clone(), mutable: false });
        let span = self.state.design.expression_node(scrutinee).span;
        let mut bound = Vec::new();
        self.bind_let(scope, &mut bound, index, lowered, span);
        Some((PatternSubject::Local(index, ty), bound))
    }

    /// The block `stmts` under the `lets` that bind the names of its pattern, as one expression.
    fn bound_block(&mut self, scope: &mut ElaboratorScope, lets: Vec<LoweredStmt>, stmts: &[BodyStatementId], span: Span) -> Option<LoweredExpr> {
        let origin = self.state.locator.origin(scope.values.file, span);
        let (rest, result) = self.lower_statements(scope, stmts)?;
        let mut lowered = lets;
        lowered.extend(rest);
        let ty = result.map_or(ValueType::Unit, |v| self.type_of(v));
        let block = self.emit(Expression::Block { statements: lowered.clone(), value: result }, ty, origin);
        self.note_block(block, &lowered, result);
        Some(block)
    }

    /// The `half` of the pair of the `Option` the single tail expression of `stmts` yields, under
    /// the `lets` that bind the names of its pattern. `None` after a diagnostic, or for a block
    /// that is more than its tail expression.
    fn bound_half(&mut self, scope: &mut ElaboratorScope, lets: Vec<LoweredStmt>, stmts: &[BodyStatementId], span: Span, half: LevelPart) -> Option<LoweredExpr> {
        let [stmt] = stmts else {
            self.refuse(scope.values.file, span, PatternForm::IfLetOfOptionValuesWhoseBlock);
            return None;
        };
        let BodyStatementKind::Expression { expression: expr, semi: false } = self.state.design.statement_node(*stmt).kind.clone() else {
            self.refuse(scope.values.file, span, PatternForm::IfLetOfOptionValuesWhoseBlock);
            return None;
        };
        let origin = self.state.locator.origin(scope.values.file, span);
        let value = self.lower_arm_value(scope, expr, Some(half))?;
        let ty = self.type_of(value);
        let block = self.emit(Expression::Block { statements: lets.clone(), value: Some(value) }, ty, origin);
        self.note_block(block, &lets, Some(value));
        Some(block)
    }

    /// The test of `matched` as a condition: `true` when it matches everything.
    fn condition_of(&mut self, matched: &PatternTest, origin: &IrOrigin) -> LoweredExpr {
        match matched.test {
            Some(test) => test,
            None => self.emit(Expression::Bool(true), ValueType::Bool, origin.clone()),
        }
    }

    /// `if let p = e { A } else { B }`: `{ let s = e; if test(s, p) { let names; A } else { B } }`.
    pub(super) fn lower_if_let(&mut self, scope: &mut ElaboratorScope, cond: BodyExpressionId, then: &BlockNode, else_: Option<BodyExpressionId>, base: ValueType, half: Option<LevelPart>, origin: IrOrigin) -> Option<LoweredExpr> {
        let BodyExpressionKind::Let { pattern: pat, expression: expr } = self.state.design.expression_node(cond).kind.clone() else { return None };
        let (subject, prelude) = self.subject_of(scope, expr, true)?;
        let matched = self.test_pattern(scope, &subject, pat)?;
        let names = self.bind_names(scope, &matched.bindings)?;
        let test = self.condition_of(&matched, &origin);
        // the test is a decision of the run, as the condition of an `if` is
        scope.values.decisions += 1;
        let arm = AnalogLowering::enter_arm(scope, Some(test), true);
        scope.analog.guards.push(ArmCondition::IfLet);
        let span = self.state.design.pattern_node(pat).span;
        let lets = self.binding_lets(scope, &names, span);
        let taken = match half {
            Some(half) => self.bound_half(scope, lets, &then.statements, then.span, half),
            None => self.bound_block(scope, lets, &then.statements, then.span),
        };
        scope.analog.guards.pop();
        AnalogLowering::leave_arm(scope, arm);
        let arm = AnalogLowering::enter_arm(scope, Some(test), false);
        scope.analog.guards.push(ArmCondition::IfLet);
        let otherwise = match else_ {
            Some(else_) => self.lower_arm_value(scope, else_, half),
            None => Some(self.emit(Expression::Unit, ValueType::Unit, origin.clone())),
        };
        scope.analog.guards.pop();
        AnalogLowering::leave_arm(scope, arm);
        scope.values.decisions -= 1;
        let (taken, otherwise) = (taken?, otherwise?);
        let (taken, otherwise) = (self.fit_to(taken, &base), self.fit_to(otherwise, &base));
        let ty = base;
        let whole = self.emit(Expression::If { condition: test, then: taken, otherwise }, ty.clone(), origin.clone());
        if prelude.is_empty() {
            return Some(whole);
        }
        Some(self.emit(Expression::Block { statements: prelude, value: Some(whole) }, ty, origin))
    }

    /// `while let p = e { body }` as `loop { let s = e; if test(s, p) { let names; body } else { break } }`,
    /// `e` read again at each iteration.
    pub(super) fn lower_while_let(&mut self, scope: &mut ElaboratorScope, pat: PatternId, scrutinee: BodyExpressionId, body: &BlockNode, origin: IrOrigin) -> Option<LoweredExpr> {
        let outermost = scope.values.loops.is_empty();
        self.analog().open_loop_tangents(scope, body);
        self.refuse_loop_carried_reads(scope, body);
        scope.values.loops.push(super::control::ValueLoopFrame);
        let looped = self.lower_while_let_body(scope, pat, scrutinee, body, &origin);
        scope.values.loops.pop();
        if outermost {
            self.analog().close_loop_tangents(scope);
        }
        let body = looped?;
        Some(self.emit(Expression::Loop { body }, ValueType::Unit, origin))
    }

    /// The statements of the loop of a `while let`: the subject, then the `if` that runs the body
    /// or leaves.
    fn lower_while_let_body(&mut self, scope: &mut ElaboratorScope, pat: PatternId, scrutinee: BodyExpressionId, body: &BlockNode, origin: &IrOrigin) -> Option<Vec<LoweredStmt>> {
        let (subject, mut stmts) = self.subject_of(scope, scrutinee, true)?;
        let matched = self.test_pattern(scope, &subject, pat)?;
        let names = self.bind_names(scope, &matched.bindings)?;
        let test = self.condition_of(&matched, origin);
        let span = self.state.design.pattern_node(pat).span;
        let lets = self.binding_lets(scope, &names, span);
        let taken = self.bound_block(scope, lets, &body.statements, body.span)?;
        let taken = self.fit_to(taken, &ValueType::Unit);
        let leave = self.emit_exit(Expression::Break(None), origin.clone());
        let ty = ValueType::Unit;
        let step = self.emit(Expression::If { condition: test, then: taken, otherwise: leave }, ty, origin.clone());
        stmts.push(self.statement(Statement::Expression(step)));
        Some(stmts)
    }

    /// `let p = e else { diverge };`: the subject, the `if` that runs the else block when the test
    /// fails, then the names (§1.7.6).
    pub(super) fn lower_let_else(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, pat: PatternId, init: BodyExpressionId, otherwise: &BlockNode, file: FileId) -> bool {
        let Some((subject, prelude)) = self.subject_of(scope, init, false) else { return false };
        let Some(matched) = self.test_pattern(scope, &subject, pat) else { return false };
        let Some(names) = self.bind_names(scope, &matched.bindings) else { return false };
        out.extend(prelude);
        if let Some(test) = matched.test {
            let origin = self.state.locator.origin(file, otherwise.span);
            let failed = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: test }, ValueType::Bool, origin.clone());
            // the `else` block is an arm decided in the run, as that of an `if let` is
            scope.values.decisions += 1;
            let arm = AnalogLowering::enter_arm(scope, Some(failed), true);
            scope.analog.guards.push(ArmCondition::IfLet);
            let leave = self.lower_block(scope, file, &otherwise.statements, otherwise.span);
            scope.analog.guards.pop();
            AnalogLowering::leave_arm(scope, arm);
            scope.values.decisions -= 1;
            let Some(leave) = leave else { return false };
            let leave = self.fit_to(leave, &ValueType::Unit);
            let nothing = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
            let guard = self.emit(Expression::If { condition: failed, then: leave, otherwise: nothing }, ValueType::Unit, origin);
            out.push(self.statement(Statement::Expression(guard)));
        }
        let span = self.state.design.pattern_node(pat).span;
        let lets = self.binding_lets(scope, &names, span);
        out.extend(lets);
        true
    }
}
