//! The integers the checker folds from a const expression before any value exists: the length of
//! an array (§1.2.5) and the discriminant of an enum variant (§1.3.7). The elaborator's
//! `ConstEval` reads the finished type table, so it cannot decide these; this folder takes what a
//! literal, a parenthesis, an `as` cast, integer arithmetic and the name of a `const` give.

use crate::msl::lexer::NumberLiteral;
use crate::pom::{BinaryOperator, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LiteralKind, PomResolution};

use super::widths::FloatText;
use crate::elaboration::ConstFault;
use crate::evaluation::{ConstPosition, DemandChain, EvaluationEnvironment, Evaluator};
use super::ExpressionTyping;
use crate::types::{Length, CheckedType};

/// The deepest chain of `const` names the folder follows.
const NESTING: u8 = 16;

impl ExpressionTyping<'_, '_> {
    /// `base[range]` over an array (§1.5.9): `e[a..b]`, `e[a..=b]`, `e[..b]`, `e[a..]` and `e[..]`
    /// are the array of the elements `a` to `b - 1`, of type `[T; b - a]`. A bound that is no
    /// const expression is `E0188` naming it; a range that ends beyond the array or starts after
    /// its end is `E0104` (§1.5.25).
    pub(super) fn range_index(&mut self, expr: BodyExpressionId, base: BodyExpressionId, range: BodyExpressionId) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let found = self.infer(base)?;
        let CheckedType::Array(element, Length::Fixed(length)) = &found else {
            let base_span = self.state.design.expression_node(base).span;
            self.checker.mismatch_text(file, base_span, "an array", &found.name(self.checker.state.design));
            return None;
        };
        let BodyExpressionKind::Range { low: lo, high: hi, inclusive } = self.state.design.expression_node(range).kind.clone() else { return None };
        let low = self.range_bound(file, lo, 0)?;
        let high = match hi {
            None => u128::from(*length),
            Some(hi) => self.range_bound(file, Some(hi), 0)? + u128::from(inclusive),
        };
        if low > high || high > u128::from(*length) {
            let message = format!("the range `{low}..{high}` is outside an array of {length} elements, or starts after its end (§1.5.25)");
            self.coded(file, "E0104", span, message, "range out of the array");
            return None;
        }
        Some(CheckedType::array((**element).clone(), (high - low) as u64))
    }

    /// The bound of a range index, folded or evaluated in demand order, `absent` when it is not written; `E0188` naming a
    /// bound that is no const expression.
    fn range_bound(&mut self, file: crate::pom::FileId, bound: Option<BodyExpressionId>, absent: u128) -> Option<u128> {
        let Some(bound) = bound else { return Some(absent) };
        self.state.positions.note(bound, 1, "the bound of a range index");
        if let Some(value) = self.fold_integer(bound, NESTING) {
            return Some(value);
        }
        match self.evaluated_integer(file, bound, ConstPosition::RangeIndexBound) {
            EvaluatedInteger::Value(value) => Some(value),
            EvaluatedInteger::Reported => None,
            EvaluatedInteger::NotOne | EvaluatedInteger::Beyond | EvaluatedInteger::Negative(_) => {
                let span = self.state.design.expression_node(bound).span;
                let name = self.expression_name(bound);
                self.coded(file, "E0188", span, format!("the bound {name} of a range index is not a const expression (§1.5.9)"), "not a const expression");
                None
            }
        }
    }

    /// Types a const expression the check keeps for the elaborator, which evaluates it per set of generic arguments
    /// (`{two() * N + 1}`): the evaluator reads every node at the type the check gave it. An expression already typed is
    /// left as it is, so that its faults are said once.
    pub(in crate::types) fn type_deferred(&mut self, file: crate::pom::FileId, expr: BodyExpressionId) {
        if self.state.result.value_type(expr).is_some() {
            return;
        }
        let (_, reached) = self.checker.reaching(|checker| ExpressionTyping::new(checker).infer(expr));
        // the functions it calls are checked too: an instantiation the check folds evaluates them
        if let Some(chain) = reached.into_iter().find_map(|decl| self.checker.demand(decl).err()) {
            self.depends_on_itself(file, expr, &chain);
        }
    }

    /// The non-negative integer the const expression `expr` standing at the const `position` evaluates to when the folder
    /// cannot read it off the expression (a call, a block, an `if`), in demand order (P3.2): `expr` is typed, every function
    /// and constant it reaches is checked, then the one evaluator gives its value, building no IR. The caller keeps the value
    /// in the type it builds.
    pub(in crate::types) fn evaluated_integer(&mut self, file: crate::pom::FileId, expr: BodyExpressionId, position: ConstPosition) -> EvaluatedInteger {
        if let Some(known) = self.state.values.evaluated_integers.get(&expr) {
            return *known;
        }
        let evaluated = self.evaluate_on_demand(file, expr, position);
        self.state.values.evaluated_integers.insert(expr, evaluated);
        evaluated
    }

    /// The one demand of `evaluated_integer`: typed, the callees checked, then evaluated. The literals the check has typed
    /// so far are read as it settled them, and one nothing fixed as its default (§1.4.2), as the end of the check reads them.
    fn evaluate_on_demand(&mut self, file: crate::pom::FileId, expr: BodyExpressionId, position: ConstPosition) -> EvaluatedInteger {
        let mark = self.checker.state.diagnostics.count();
        let (typed, reached) = self.checker.reaching(|checker| ExpressionTyping::new(checker).infer(expr));
        // typed first: a fault of its type is said, and the value of an expression that has none is not asked
        if typed.is_none() || self.checker.state.diagnostics.count() > mark {
            return EvaluatedInteger::Reported;
        }
        if let Some(chain) = reached.into_iter().find_map(|decl| self.checker.demand(decl).err()) {
            self.depends_on_itself(file, expr, &chain);
            return EvaluatedInteger::Reported;
        }
        let design = self.state.design;
        let mut engine = Evaluator::engine(design, &self.checker.state.result);
        let environment = EvaluationEnvironment::new().substituted(self.state.literals.settled());
        match position.evaluate(&mut Evaluator::over(&mut engine), expr, &environment) {
            Ok(known) => match known.scalar() {
                Some(piperine_ir::TypeConstant::Integer(value)) => u128::try_from(value).map_or(EvaluatedInteger::Negative(value), EvaluatedInteger::Value),
                // an integer of a type wider than 64 bits is a wide constant: read at its type, of up to 128 bits it is one of these
                Some(wide @ piperine_ir::TypeConstant::Wide(_)) => match engine.wide_value(expr, wide) {
                    Some(Ok(value)) => EvaluatedInteger::Value(value),
                    Some(Err(value)) => EvaluatedInteger::Negative(value),
                    None => EvaluatedInteger::Beyond,
                },
                _ => EvaluatedInteger::NotOne,
            },
            Err(ConstFault::Cyclic { chain, .. }) => {
                self.depends_on_itself(file, expr, &chain);
                EvaluatedInteger::Reported
            }
            Err(ConstFault::Panic { expression, what }) => {
                let node = self.state.design.expression_node(expression);
                let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
                self.coded(file, "E0104", span, format!("a const expression panics while it is evaluated: {what}"), "panics");
                EvaluatedInteger::Reported
            }
            Err(ConstFault::Coded { expression, code, message, label }) => {
                let node = self.state.design.expression_node(expression);
                let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
                self.coded(file, code, span, message, label);
                EvaluatedInteger::Reported
            }
            Err(ConstFault::Refused { expression, refusal }) => {
                let node = self.state.design.expression_node(expression);
                let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
                self.state.diagnostics.report(file, refusal.diagnostic(span));
                EvaluatedInteger::Reported
            }
            Err(_) => EvaluatedInteger::NotOne,
        }
    }

    /// `E0188` at `expr`: its value depends on itself through `chain` (§1.2.3, §3.9.5).
    fn depends_on_itself(&mut self, file: crate::pom::FileId, expr: BodyExpressionId, chain: &DemandChain) {
        let span = self.state.design.expression_node(expr).span;
        let message = format!("{} depends on itself: {} (§1.2.3, §3.9.5)", self.expression_name(expr), chain.spelled(self.state.design));
        self.coded(file, "E0188", span, message, "depends on itself");
    }

    /// The length an array type or an array repeat gives, when `expr` folds to one.
    pub(in crate::types) fn fold_length(&mut self, expr: BodyExpressionId) -> Option<u64> {
        u64::try_from(self.fold_integer(expr, NESTING)?).ok()
    }

    /// The value of the const expression `expr` when it is a non-negative integer read with no name of a generic
    /// parameter; `None` for anything else. One that computes (an operator or a cast) on an operand of a written type (a
    /// suffix, a `const`, a cast) is the evaluator's value, which wraps at that type (§1 rule 6); the folder only says
    /// that it reads constants alone. One over plain literals is exact as the folder reads it.
    pub(in crate::types) fn fold_integer(&mut self, expr: BodyExpressionId, nesting: u8) -> Option<u128> {
        let read = IntegerFolder::of(self.state.design).fold(expr, nesting);
        if read.is_none() || !self.computes_at_a_written_type(expr, nesting) {
            return read;
        }
        let file = self.file_of_expression(expr);
        match self.evaluated_integer(file, expr, ConstPosition::ArrayLength) {
            EvaluatedInteger::Value(value) => Some(value),
            _ => None,
        }
    }

    /// Whether `expr`, or a `const` it names, applies a cast, or an operator one of whose operands has a written type.
    fn computes_at_a_written_type(&self, expr: BodyExpressionId, nesting: u8) -> bool {
        let Some(nesting) = nesting.checked_sub(1) else { return false };
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Cast { .. } => true,
            BodyExpressionKind::Binary { left, right, .. } => self.has_a_written_type(*left, nesting) || self.has_a_written_type(*right, nesting),
            BodyExpressionKind::Parenthesized(inner) => self.computes_at_a_written_type(*inner, nesting),
            BodyExpressionKind::Block(block) if let [only] = block.statements.as_slice() && let crate::pom::BodyStatementKind::Expression { expression: inner, semi: false } = &self.state.design.statement_node(*only).kind => self.computes_at_a_written_type(*inner, nesting),
            BodyExpressionKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) if let DeclarationKind::Const(data) = &self.state.design.declaration_data(decl).kind => data.value.is_some_and(|value| self.computes_at_a_written_type(value, nesting)),
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether the operand `expr` says its type: a suffixed literal, a `const` or a cast, or an operator over one.
    fn has_a_written_type(&self, expr: BodyExpressionId, nesting: u8) -> bool {
        let Some(nesting) = nesting.checked_sub(1) else { return false };
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Literal(lit) => matches!(&lit.kind, LiteralKind::Integer(text) if !NumberLiteral::new(text).integer_suffix_text().is_empty()),
            BodyExpressionKind::Cast { .. } => true,
            BodyExpressionKind::Binary { left, right, .. } => self.has_a_written_type(*left, nesting) || self.has_a_written_type(*right, nesting),
            BodyExpressionKind::Parenthesized(inner) => self.has_a_written_type(*inner, nesting),
            BodyExpressionKind::Path(path) => matches!(self.state.design.path_node(*path).segments.last().map(|s| s.resolution), Some(PomResolution::Declaration(decl)) if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Const(_))),
            _ => false,
        }
    }
}

/// What the checker learns when it demands the value of a const expression it cannot fold (`evaluated_integer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum EvaluatedInteger {
    /// The non-negative integer it evaluates to.
    Value(u128),
    /// The negative integer it evaluates to: no length or argument is one, a discriminant under `#[repr(uN)]` may be.
    Negative(i128),
    /// It has no such value: the caller's own code says so.
    NotOne,
    /// A wide integer outside `-2^127` to `2^128 - 1`: a value no length, argument or tag holds.
    Beyond,
    /// A diagnostic already said why it has none.
    Reported,
}

/// Folds a const expression to a non-negative integer from the POM alone (no type table).
pub(in crate::types) struct IntegerFolder<'d> {
    /// The design the expression is read from.
    pub(super) design: &'d crate::pom::Design,
    /// The value of each const parameter the expression may name (an instantiation's arguments), and the level count
    /// of each type parameter whose `T::WIDTH` it may name.
    values: std::collections::BTreeMap<DeclarationId, u128>,
}

impl<'d> IntegerFolder<'d> {
    /// A folder that knows no const parameter.
    pub(in crate::types) fn of(design: &'d crate::pom::Design) -> Self {
        IntegerFolder { design, values: std::collections::BTreeMap::new() }
    }

    /// A folder that reads each const parameter in `values` as its value.
    pub(in crate::types) fn with_values(design: &'d crate::pom::Design, values: std::collections::BTreeMap<DeclarationId, u128>) -> Self {
        IntegerFolder { design, values }
    }
}

impl IntegerFolder<'_> {
    /// The value of the const expression `expr` when it is a non-negative integer, following at
    /// most `nesting` names of `const`s; `None` for anything else, an overflow or a division by
    /// zero included.
    pub(in crate::types) fn fold(&self, expr: BodyExpressionId, nesting: u8) -> Option<u128> {
        let nesting = nesting.checked_sub(1)?;
        match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Literal(lit) => match &lit.kind {
                LiteralKind::Integer(text) if !FloatText::is(text) => NumberLiteral::new(text).integer_value(),
                _ => None,
            },
            BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Cast { expression: inner, .. } => self.fold(*inner, nesting),
            // `{ N + 1 }`: a block of one expression is that expression (§3.8.5)
            BodyExpressionKind::Block(block) if let [only] = block.statements.as_slice() && let crate::pom::BodyStatementKind::Expression { expression: inner, semi: false } = &self.design.statement_node(*only).kind => self.fold(*inner, nesting),
            BodyExpressionKind::Binary { op, left: lhs, right: rhs } => {
                let (lhs, rhs) = (self.fold(*lhs, nesting)?, self.fold(*rhs, nesting)?);
                match op {
                    BinaryOperator::Add => lhs.checked_add(rhs),
                    BinaryOperator::Sub => lhs.checked_sub(rhs),
                    BinaryOperator::Mul => lhs.checked_mul(rhs),
                    BinaryOperator::Div => lhs.checked_div(rhs),
                    BinaryOperator::Rem => lhs.checked_rem(rhs),
                    BinaryOperator::Shl => u32::try_from(rhs).ok().and_then(|by| lhs.checked_shl(by)).filter(|shifted| shifted >> rhs == lhs),
                    BinaryOperator::Shr => u32::try_from(rhs).ok().map(|by| lhs.checked_shr(by).unwrap_or(0)),
                    _ => None,
                }
            }
            // `T::WIDTH` of a type parameter whose level count the folder was given (a hand-written `Repr` on a generic type)
            BodyExpressionKind::Path(path) if let [owner, member] = self.design.path_node(*path).segments.as_slice() && self.design.language_items().names(member.resolution, crate::pom::LanguageItem::ReprWidth) && let PomResolution::Declaration(parameter) = owner.resolution => self.values.get(&parameter).copied(),
            BodyExpressionKind::Path(path) => match self.design.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) => match &self.design.declaration_data(decl).kind {
                    DeclarationKind::Const(data) => self.fold(data.value?, nesting),
                    DeclarationKind::GenericParam(_) | DeclarationKind::Param(_) => self.values.get(&decl).copied(),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }
}
