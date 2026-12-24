//! Patterns as tests (part I §1.6): one pattern over a subject is a `bool` and the names it
//! binds. The IR has no pattern, so a `match` is an `if` chain (`compound.rs`) whose tests are
//! these, `if let` and `while let` are one arm and `let … else` leaves when the test fails.
//!
//! - a literal or a path (`3`, `Mode::Hold`, a `const`) is `subject == value`;
//! - a range `a..=b`, `a..b`, `a..` is `subject >= a && subject <= b` (`<` for `..b`);
//! - a name binds the subject, `name @ p` binds it when `p` matches, `_` matches everything;
//! - `p | q` is the disjunction, each name taking its value from the first alternative that matches;
//! - a variant pattern over an enum (`Some(p)`, `None` of `Option` among them) is `IsVariant` and each sub-pattern over
//!   its field.
//!
//! A pattern that matches every value has no test.

use crate::elaboration::analog::AnalogLowering;
use super::ValueLowering;
use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Statement, StatementId as LoweredStmt, UnaryOp, ValueType};

use super::compound::EnumLayout;
use super::operand_exits::ExitArms;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::msl::{Diagnostic, Span};
use crate::pom::{BlockNode, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LiteralKind, PatternId, BodyPatternKind, BodyWalk, PomResolution, BodyStatementId};

/// The scrutinee of a `match`, as each test reads it.
pub(in crate::elaboration) enum PatternSubject {
    /// A local, a param or a literal: lowered again for each test.
    Reread(BodyExpressionId),
    /// Bound to this local of this type.
    Local(u32, ValueType),
    /// A value already lowered, which each test shares.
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
        if let PatternSubject::Reread(source) = subject && self.holds_optional_node(self.typed(*source).as_ref()) {
            return Some(match self.analog().bind_matched(scope, pat, *source)? {
                true => PatternTest::everything(),
                false => PatternTest::when(self.emit(Expression::Bool(false), ValueType::Bool, origin)),
            });
        }
        if let BodyPatternKind::Or(alternatives) = &node.kind {
            return self.test_alternatives(scope, subject, alternatives, origin);
        }
        match &node.kind {
            BodyPatternKind::Wild | BodyPatternKind::Rest => Some(PatternTest::everything()),
            // `()` has one value
            BodyPatternKind::Tuple(parts) if parts.is_empty() => Some(PatternTest::everything()),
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
                        self.report(scope.values.file, Diagnostic::new("E0180", "mismatched types: a pattern with fields over a value that has none".to_string(), node.span, "not a pattern of this type"));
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
                self.report(scope.values.file, Diagnostic::new("E0180", "mismatched types: a pattern that tests no value of this type".to_string(), node.span, "not a pattern of this type"));
                None
            }
        }
    }

    /// `subject == the value the path names`: a unit variant or a `const`.
    fn test_named_value(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, res: PomResolution, origin: IrOrigin) -> Option<PatternTest> {
        // a unit struct has one value, so its name matches every one
        if let PomResolution::Declaration(declaration) = res && matches!(self.state.design.declaration_data(declaration).kind, DeclarationKind::Struct(_)) {
            return Some(PatternTest::everything());
        }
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
                    (Some(otherwise), Some(test)) => {
                        // the test of the whole pattern reads it too, and a value has one reader: this one computes it again
                        let condition = self.read_again(test);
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

    /// A fresh read of the scrutinee.
    pub(super) fn read_subject(&mut self, scope: &mut ElaboratorScope, subject: &PatternSubject, origin: IrOrigin) -> Option<LoweredExpr> {
        match subject {
            PatternSubject::Reread(expr) => self.lower_expression(scope, *expr),
            PatternSubject::Local(index, ty) => Some(self.emit(Expression::Local(*index), ty.clone(), origin)),
            // code that binds no local computes a value again at each read of it
            PatternSubject::Value(expr) if scope.digital.no_locals => Some(self.own_copy(*expr)),
            PatternSubject::Value(expr) => Some(*expr),
        }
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
        let mut bound = Vec::new();
        self.bind_let(&mut bound, copy, init);
        Some(bound)
    }

    /// A local for each name of `bindings`, holding the type of its value: the pairs of (local,
    /// value) that `binding_lets` writes where the names are read. `None` after a diagnostic.
    pub(in crate::elaboration) fn bind_names(&mut self, scope: &mut ElaboratorScope, bindings: &[(DeclarationId, LoweredExpr)]) -> Option<Vec<(u32, LoweredExpr)>> {
        if scope.digital.no_locals && !bindings.is_empty() {
            // a scope that holds no locals reads each name as the value it is bound to
            scope.analog.values.extend(bindings.iter().copied());
            return Some(Vec::new());
        }
        let mut names = Vec::with_capacity(bindings.len());
        for (decl, value) in bindings {
            let local = self.bind_local(scope, *decl)?;
            scope.values.locals[local as usize].value_type = self.type_of(*value);
            names.push((local, *value));
        }
        Some(names)
    }

    /// `let name = value;` for each name: a fresh statement each time, so a guard and an arm's body (two blocks) both bind them.
    pub(in crate::elaboration) fn binding_lets(&mut self, names: &[(u32, LoweredExpr)]) -> Vec<LoweredStmt> {
        let mut lets = Vec::with_capacity(names.len());
        for (local, init) in names {
            // the name of an or-pattern is a choice, computed again by each block that binds it
            let init = if self.reads_a_place(*init) { *init } else { self.own_copy(*init) };
            self.bind_let(&mut lets, *local, init);
        }
        lets
    }

    // ---- refutable patterns in conditions ---------------------------------------------------

    /// `scrutinee` read once, as the subject of patterns, and the statements that bind it: a local,
    /// a param or a literal is read again where a test needs it; anything else is bound to a local
    /// first.
    pub(super) fn subject_of(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId) -> Option<(PatternSubject, Vec<LoweredStmt>)> {
        // a value with an optional node in a part has no local to hold it: each test finds it known (`analog/optional_nodes.rs`)
        if scope.digital.no_locals || self.simple_read(scrutinee) || self.holds_optional_node(self.typed(scrutinee).as_ref()) {
            return Some((PatternSubject::Reread(scrutinee), Vec::new()));
        }
        self.held_subject(scope, scrutinee)
    }

    /// The value of `scrutinee` held in a local of its own, whatever a guard assigns after, and the `let` that binds it; `None` after a
    /// diagnostic.
    pub(super) fn held_subject(&mut self, scope: &mut ElaboratorScope, scrutinee: BodyExpressionId) -> Option<(PatternSubject, Vec<LoweredStmt>)> {
        let lowered = self.lower_expression(scope, scrutinee)?;
        let ty = self.type_of(lowered);
        let index = scope.values.locals.len() as u32;
        let name = format!("match${}", scope.values.locals.iter().filter(|l| l.name.starts_with("match$")).count());
        scope.values.locals.push(Local { name, value_type: ty.clone(), mutable: false });
        let mut bound = Vec::new();
        self.bind_let(&mut bound, index, lowered);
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

    /// The test of `matched` as a condition: `true` when it matches everything.
    fn condition_of(&mut self, matched: &PatternTest, origin: &IrOrigin) -> LoweredExpr {
        match matched.test {
            Some(test) => test,
            None => self.emit(Expression::Bool(true), ValueType::Bool, origin.clone()),
        }
    }

    /// `if let p = e { A } else { B }`: `{ let s = e; if test(s, p) { let names; A } else { B } }`.
    pub(super) fn lower_if_let(&mut self, scope: &mut ElaboratorScope, cond: BodyExpressionId, then: &BlockNode, else_: Option<BodyExpressionId>, base: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let BodyExpressionKind::Let { pattern: pat, expression: expr } = self.state.design.expression_node(cond).kind.clone() else { return None };
        // an optional node is given or not where the code is lowered: the arm it takes alone is
        if self.holds_optional_node(self.typed(expr).as_ref()) {
            let holds = self.analog().bind_matched(scope, pat, expr)?;
            return self.lower_known_arm(scope, holds.then_some(then), else_, &base, origin);
        }
        let (subject, prelude) = self.subject_of(scope, expr)?;
        let matched = self.test_pattern(scope, &subject, pat)?;
        let names = self.bind_names(scope, &matched.bindings)?;
        let test = self.condition_of(&matched, &origin);
        // the test is a decision of the run, as the condition of an `if` is: a `break` in an arm sets a flag
        scope.values.decisions += 1;
        let arm = AnalogLowering::enter_arm(scope, Some(test), true);
        let lets = self.binding_lets(&names);
        let taken = self.bound_block(scope, lets, &then.statements, then.span);
        AnalogLowering::leave_arm(scope, arm);
        let arm = AnalogLowering::enter_arm(scope, Some(test), false);
        let otherwise = match else_ {
            Some(else_) => self.lower_in_block(scope, |values, scope| values.lower_expression(scope, else_)),
            None => Some(self.emit(Expression::Unit, ValueType::Unit, origin.clone())),
        };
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

    /// The block `then` of an `if let` whose pattern holds, or its `else_` when there is none, of the type `base`.
    fn lower_known_arm(&mut self, scope: &mut ElaboratorScope, then: Option<&BlockNode>, else_: Option<BodyExpressionId>, base: &ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        let lowered = match (then, else_) {
            (Some(then), _) => {
                let file = scope.values.file;
                self.lower_in_block(scope, |values, scope| values.lower_block(scope, file, &then.statements, then.span))?
            }
            (None, Some(else_)) => self.lower_in_block(scope, |values, scope| values.lower_expression(scope, else_))?,
            (None, None) => self.emit(Expression::Unit, ValueType::Unit, origin),
        };
        Some(self.fit_to(lowered, base))
    }

    /// `while let p = e { body }` as `loop { let s = e; if test(s, p) { let names; body } else { break } }`,
    /// `e` read again at each iteration.
    pub(super) fn lower_while_let(&mut self, scope: &mut ElaboratorScope, pat: PatternId, scrutinee: BodyExpressionId, body: &BlockNode, origin: IrOrigin) -> Option<LoweredExpr> {
        if BodyWalk::new(self.state.design).leaves_a_loop(scrutinee) {
            return self.lower_while_let_left(scope, pat, scrutinee, body, origin);
        }
        // over an optional node left out no pass runs; over one given each pass takes it again
        if self.holds_optional_node(self.typed(scrutinee).as_ref()) {
            if !self.analog().bind_matched(scope, pat, scrutinee)? {
                return Some(self.emit(Expression::Unit, ValueType::Unit, origin));
            }
            let body = self.lower_loop_body(scope, body, ValueType::Unit)?;
            return Some(self.emit(Expression::Loop { body }, ValueType::Unit, origin));
        }
        scope.values.loops.push(super::control::ValueLoopFrame { value: ValueType::Unit });
        let looped = self.lower_in_loop(scope, |values, scope| values.lower_while_let_body(scope, pat, scrutinee, body, &origin));
        scope.values.loops.pop();
        let body = looped?;
        Some(self.emit(Expression::Loop { body }, ValueType::Unit, origin))
    }

    /// A `while let` whose subject may leave the loop around it (§1.8.10): the subject runs in the condition, outside its own loop,
    /// `{ let mut s; while { s = e; test(s, p) } { let names; body } }`.
    fn lower_while_let_left(&mut self, scope: &mut ElaboratorScope, pat: PatternId, scrutinee: BodyExpressionId, body: &BlockNode, origin: IrOrigin) -> Option<LoweredExpr> {
        let subject_type = self.typed(scrutinee).and_then(|held| self.computed_value_type(&held))?;
        let zero = self.zero(&subject_type, origin.clone())?;
        let mut statements = Vec::new();
        let local = self.hold_mutable(scope, &mut statements, "subject", zero);
        let mut bindings = Vec::new();
        let condition = self.lower_pass_in_block(scope, |values, scope| {
            let (mut tested, mut arms) = (Vec::new(), ExitArms::opened_in(scope));
            let value = values.lower_expression(scope, scrutinee)?;
            values.place_declared(scope, &mut tested, 0);
            let value = values.fit_to(value, &subject_type);
            tested.push(values.assign_local(local, value));
            values.enter_exit_arms(scope, &mut arms, tested.len());
            let matched = values.test_pattern(scope, &PatternSubject::Local(local, subject_type.clone()), pat)?;
            let test = values.condition_of(&matched, &origin);
            bindings = matched.bindings;
            let test = values.close_exit_arms(scope, &mut tested, arms, Some(test))?;
            Some(values.after_statements(tested, test))
        })?;
        let names = self.bind_names(scope, &bindings)?;
        let lets = self.binding_lets(&names);
        scope.values.loops.push(super::control::ValueLoopFrame { value: ValueType::Unit });
        let taken = self.lower_in_loop(scope, |values, scope| values.bound_block(scope, lets, &body.statements, body.span));
        scope.values.loops.pop();
        let taken = self.fit_to(taken?, &ValueType::Unit);
        let step = self.statement(Statement::Expression(taken));
        let looped = self.emit(Expression::While { condition, body: vec![step] }, ValueType::Unit, origin.clone());
        statements.push(self.statement(Statement::Expression(looped)));
        Some(self.emit(Expression::Block { statements, value: None }, ValueType::Unit, origin))
    }

    /// The statements of the loop of a `while let`: the subject, then the `if` that runs the body
    /// or leaves.
    fn lower_while_let_body(&mut self, scope: &mut ElaboratorScope, pat: PatternId, scrutinee: BodyExpressionId, body: &BlockNode, origin: &IrOrigin) -> Option<Vec<LoweredStmt>> {
        let (subject, mut stmts) = self.subject_of(scope, scrutinee)?;
        let matched = self.test_pattern(scope, &subject, pat)?;
        let names = self.bind_names(scope, &matched.bindings)?;
        let test = self.condition_of(&matched, origin);
        let lets = self.binding_lets(&names);
        let taken = self.bound_block(scope, lets, &body.statements, body.span)?;
        let taken = self.fit_to(taken, &ValueType::Unit);
        let leave = self.emit_exit(Expression::Break(None), origin.clone());
        let ty = ValueType::Unit;
        let step = self.emit(Expression::If { condition: test, then: taken, otherwise: leave }, ty, origin.clone());
        stmts.push(self.statement(Statement::Expression(step)));
        Some(stmts)
    }

    /// `let p = e else { diverge };`: the subject, the `if` that runs the else block when the test
    /// fails, then the names (§1.7.6), bound in the arms of `arms` where the block took no exit of an unrolled loop.
    pub(super) fn lower_let_else(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, arms: &mut ExitArms, (pat, init): (PatternId, BodyExpressionId), otherwise: &BlockNode) -> bool {
        // one an optional node decides holds here: the block of one that does not is the exit it is (`node_exits.rs`)
        if self.holds_optional_node(self.typed(init).as_ref()) {
            return self.analog().bind_matched(scope, pat, init).is_some();
        }
        let Some((subject, prelude)) = self.subject_of(scope, init) else { return false };
        let Some(matched) = self.test_pattern(scope, &subject, pat) else { return false };
        let Some(names) = self.bind_names(scope, &matched.bindings) else { return false };
        out.extend(prelude);
        if let Some(test) = matched.test {
            let file = self.state.design.declaration_data(self.state.design.pattern_node(pat).owner).file;
            let origin = self.state.locator.origin(file, otherwise.span);
            let failed = self.emit(Expression::Unary { operator: UnaryOp::Not, expression: test }, ValueType::Bool, origin.clone());
            scope.values.decisions += 1;
            let arm = AnalogLowering::enter_arm(scope, Some(failed), true);
            let leave = self.lower_block(scope, file, &otherwise.statements, otherwise.span);
            AnalogLowering::leave_arm(scope, arm);
            scope.values.decisions -= 1;
            let Some(leave) = leave else { return false };
            let leave = self.fit_to(leave, &ValueType::Unit);
            let nothing = self.emit(Expression::Unit, ValueType::Unit, origin.clone());
            let guard = self.emit(Expression::If { condition: failed, then: leave, otherwise: nothing }, ValueType::Unit, origin);
            out.push(self.statement(Statement::Expression(guard)));
            self.enter_exit_arms(scope, arms, out.len());
        }
        let lets = self.binding_lets(&names);
        out.extend(lets);
        true
    }
}
