//! The integers the checker reads of a const expression: the length of an array (§1.2.5), the discriminant of an enum variant
//! (§1.3.7), a const argument, a width, the bound of a range index. The expression is typed, what it reaches is checked, and the
//! one evaluator gives its value; only a plain literal is read as it is written.

use crate::msl::lexer::NumberLiteral;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementKind, LiteralKind};

use super::widths::FloatText;
use crate::elaboration::ConstFault;
use crate::evaluation::{ConstPosition, DemandChain, EvaluationEnvironment, Evaluator};
use super::ExpressionTyping;
use crate::types::generics::constant_reads::ConstantReads;
use crate::types::{ConstTerm, Length, CheckedType, Substitution};

/// The width a computation over open literals alone is read at: it holds every value of 128 bits, signed or not.
const EXACT_LITERAL_WIDTH: u32 = 129;

impl ExpressionTyping<'_, '_> {
    /// `base[range]` over an array (§1.5.9): `e[a..b]`, `e[a..=b]`, `e[..b]`, `e[a..]` and `e[..]`
    /// are the array of the elements `a` to `b - 1`, of type `[T; b - a]`. A bound that is no
    /// const expression is `E0188` naming it; a range that ends beyond the array or starts after
    /// its end is `E0104` (§1.5.25). A bound over a const parameter or a param of the module, as a length over one, is judged
    /// where the item is instantiated.
    pub(super) fn range_index(&mut self, expr: BodyExpressionId, base: BodyExpressionId, range: BodyExpressionId) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let found = self.infer(base)?;
        let CheckedType::Array(element, length) = &found else {
            let base_span = self.state.design.expression_node(base).span;
            self.checker.mismatch_text(file, base_span, "an array", &found.name(self.checker.state.design));
            return None;
        };
        // the elements of an array of nodes are nodes, which have no value (§6)
        if matches!(element.innermost(), CheckedType::Node(_)) {
            let base_span = self.state.design.expression_node(base).span;
            self.checker.mismatch_text(file, base_span, "an array of values", &found.name(self.checker.state.design));
            return None;
        }
        let BodyExpressionKind::Range { low, high, inclusive } = self.state.design.expression_node(range).kind else { return None };
        let low = low.map_or(Some(RangeBound::Known(0)), |low| self.range_bound(file, low))?;
        let high = match high {
            None => RangeBound::End,
            Some(high) => self.range_bound(file, high)?.reaching(inclusive),
        };
        Some(CheckedType::Array(element.clone(), self.range_length(expr, range, length, (low, high))?))
    }

    /// The length of the range `expr`, written `range`, of an array of `whole` elements: a number where the bounds are numbers, else a
    /// length the elaborator folds. `None` after `E0104`.
    fn range_length(&mut self, expr: BodyExpressionId, range: BodyExpressionId, whole: &Length, (low, high): (RangeBound, RangeBound)) -> Option<Length> {
        match (low, high) {
            (RangeBound::Known(0), RangeBound::End) => Some(whole.clone()),
            (RangeBound::Known(low), RangeBound::Known(high)) => self.known_range(expr, whole, (low, high)),
            (RangeBound::Known(low), RangeBound::End) if let Length::Fixed(length) = whole => self.known_range(expr, whole, (low, u128::from(*length))),
            // `e[..n]` has `n` elements: the length a type writes `[T; n]`
            (RangeBound::Known(0), RangeBound::Deferred(high)) => Some(Length::Generic(match self.generics().generic_parameter_of(high) {
                Some(parameter) => ConstTerm::Param(parameter),
                None => ConstTerm::Expression(self.generics().canonical_length(high)),
            })),
            _ => Some(self.deferred_range(expr, range)),
        }
    }

    /// The length of the range `expr` from `low` to before `high`, two numbers, of an array of `whole` elements; `None` after `E0104`.
    /// The end of an array whose length is generic is judged where the item is instantiated.
    fn known_range(&mut self, expr: BodyExpressionId, whole: &Length, (low, high): (u128, u128)) -> Option<Length> {
        let ends_beyond = whole.fixed().is_some_and(|length| high > u128::from(length));
        if !ends_beyond && let Some(count) = high.checked_sub(low).and_then(|count| u64::try_from(count).ok()) {
            return Some(Length::Fixed(count));
        }
        let array = match whole.fixed() {
            Some(length) => format!("an array of {length} elements"),
            None => "its array".to_string(),
        };
        let (file, span) = (self.file_of_expression(expr), self.state.design.expression_node(expr).span);
        self.coded(file, "E0104", span, format!("the range `{low}..{high}` is outside {array}, or starts after its end (§1.5.25)"), "range out of the array");
        None
    }

    /// The length of the range `expr`, written `range`, that the elaborator folds ([`RangeLength`]).
    fn deferred_range(&mut self, expr: BodyExpressionId, range: BodyExpressionId) -> Length {
        if ConstantReads::of(self.state.design, range).reads_a_generic_parameter() {
            self.generics().defer_constant(expr);
        }
        Length::Generic(ConstTerm::Expression(self.generics().canonical_range_length(expr, range)))
    }

    /// The bound `bound` of a range index: folded, evaluated in demand order, or left to the elaborator when it reads a const
    /// parameter or a param of the module, which is then structural (Appendix B.2.1, row 1 †); `E0188` naming a bound that is no const
    /// expression.
    fn range_bound(&mut self, file: crate::pom::FileId, bound: BodyExpressionId) -> Option<RangeBound> {
        self.state.positions.note(bound, 1, "the bound of a range index");
        if let Some(value) = WrittenNumber::of(self.state.design, bound) {
            return Some(RangeBound::Known(value));
        }
        if ConstantReads::of(self.state.design, bound).waits_for_the_elaborator() {
            return self.deferred_bound(file, bound);
        }
        match self.evaluated_integer(file, bound, ConstPosition::RangeIndexBound) {
            EvaluatedInteger::Value(value) => Some(RangeBound::Known(value)),
            EvaluatedInteger::Reported => None,
            EvaluatedInteger::NotOne | EvaluatedInteger::Truth(_) | EvaluatedInteger::Beyond | EvaluatedInteger::Negative(_) => {
                let name = self.expression_name(bound);
                self.checker.does_not_fold(file, "E0188", bound, format!("the bound {name} of a range index is not a const expression (§1.5.9)"), "not a const expression");
                None
            }
        }
    }

    /// The bound `bound`, which the elaborator folds, typed: an integer. `None` after a diagnostic.
    fn deferred_bound(&mut self, file: crate::pom::FileId, bound: BodyExpressionId) -> Option<RangeBound> {
        self.type_deferred(file, bound);
        self.state.positions.note_structural_read(bound);
        let typed = self.state.result.value_type(bound).cloned();
        if let Some(other) = typed.as_ref().filter(|ty| !ty.is_integer()) {
            let span = self.state.design.expression_node(bound).span;
            self.checker.mismatch_text(file, span, "an integer type", &other.name(self.checker.state.design));
            return None;
        }
        // an item of an instance placed through a template has the type its module gives it (§8.4.8)
        let counted = self.state.design.same_value(bound);
        if typed.is_none() && self.modules().template_read_of(counted).is_none() {
            return None;
        }
        if ConstantReads::of(self.state.design, bound).reads_a_generic_parameter() {
            self.generics().defer_constant(bound);
        }
        Some(RangeBound::Deferred(bound))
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
        self.state.modules.counts.push(expr);
        self.state.result.settled_literals = self.state.literals.settled();
    }

    /// The non-negative integer the const expression `expr` standing at the const `position` evaluates to in
    /// demand order (P3.2): `expr` is typed, every function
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
    /// so far are read as it settled them, and one nothing fixed as its default (§1.4.2), as the end of the check reads them. A
    /// value computed from open literals alone is computed exactly, as wide as any value a position holds: what does not fit the
    /// position is refused there.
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
        let literals = self.literals_read_at(expr, typed.as_ref(), position);
        let design = self.state.design;
        let mut engine = Evaluator::engine(design, &self.checker.state.result);
        // an open literal is read at the type it was met with, here and in the evaluation
        let settled = typed.as_ref().map(|ty| literals.apply(ty));
        let environment = EvaluationEnvironment::new().substituted(literals);
        match position.evaluate(&mut Evaluator::over(&mut engine), expr, &environment) {
            Ok(known) => match known.scalar() {
                Some(piperine_ir::TypeConstant::Integer(value)) => u128::try_from(value).map_or(EvaluatedInteger::Negative(value), EvaluatedInteger::Value),
                // an integer of a type wider than 64 bits is a wide constant: read at its type, of up to 128 bits it is one of these
                Some(wide @ piperine_ir::TypeConstant::Wide(_)) => match settled.and_then(|ty| engine.wide_value(&ty, wide)) {
                    Some(Ok(value)) => EvaluatedInteger::Value(value),
                    Some(Err(value)) => EvaluatedInteger::Negative(value),
                    None => EvaluatedInteger::Beyond,
                },
                Some(piperine_ir::TypeConstant::Bool(flag)) => EvaluatedInteger::Truth(flag),
                _ => EvaluatedInteger::NotOne,
            },
            Err(fault) if self.report_failed_evaluation(expr, &fault) => EvaluatedInteger::Reported,
            Err(_) => EvaluatedInteger::NotOne,
        }
    }

    /// Reports the `fault` of the evaluation of the const expression `expr` when it is one of the evaluation itself: a value that depends
    /// on itself (`E0188`), a panic (`E0104`) or a refusal with a code of its own. `false` for any other: `expr` is then no const
    /// expression, which its position words.
    pub(super) fn report_failed_evaluation(&mut self, expr: BodyExpressionId, fault: &ConstFault) -> bool {
        let design = self.state.design;
        let place = |expression: BodyExpressionId| {
            let node = design.expression_node(expression);
            (design.declaration_data(node.owner).file, node.span)
        };
        match fault {
            ConstFault::Cyclic { chain, .. } => self.depends_on_itself(place(expr).0, expr, chain),
            ConstFault::Panic { expression, what } => {
                let (file, span) = place(*expression);
                self.coded(file, "E0104", span, format!("a const expression panics while it is evaluated: {what}"), "panics");
            }
            ConstFault::Coded { expression, code, message, label } => {
                let (file, span) = place(*expression);
                self.coded(file, *code, span, message.clone(), label);
            }
            _ => return false,
        }
        true
    }

    /// What the literals are read as while `expr`, of the type `typed`, is evaluated at `position`: open literals that give the value
    /// are exact. A length, an argument, a width and a discriminant are their expression's only reader, so they fix its type; the
    /// bound of a range is typed by the code around it, which is left to fix it.
    fn literals_read_at(&mut self, expr: BodyExpressionId, typed: Option<&CheckedType>, position: ConstPosition) -> Substitution {
        let open = typed.filter(|ty| matches!(ty, CheckedType::OpenInteger(_) | CheckedType::GenericInteger { signed: true, width: ConstTerm::Inferred(_) }));
        let Some(open) = open else { return self.state.literals.settled() };
        let exact = CheckedType::Integer(EXACT_LITERAL_WIDTH);
        if position == ConstPosition::RangeIndexBound {
            return self.state.literals.settled_with(open, &exact);
        }
        self.meet_literals(expr, open, &exact);
        self.state.literals.settled()
    }

    /// `E0188` at `expr`: its value depends on itself through `chain` (§1.2.3, §3.9.5).
    fn depends_on_itself(&mut self, file: crate::pom::FileId, expr: BodyExpressionId, chain: &DemandChain) {
        let span = self.state.design.expression_node(expr).span;
        let message = format!("{} depends on itself: {} (§1.2.3, §3.9.5)", self.expression_name(expr), chain.spelled(self.state.design));
        self.coded(file, "E0188", span, message, "depends on itself");
    }

    /// The length an array type or an array repeat gives, when `expr` folds to one.
    pub(in crate::types) fn fold_length(&mut self, expr: BodyExpressionId) -> Option<u64> {
        u64::try_from(self.fold_integer(expr, ConstPosition::ArrayLength)?).ok()
    }

    /// The value of the const expression `expr`, standing at `position`, when it is a non-negative integer that reads no generic
    /// parameter, no param of a module and no name of a body; `None` for anything else. A plain literal is its number; any other
    /// is typed and evaluated, so it wraps at the type it is written with (§1 rule 6).
    pub(in crate::types) fn fold_integer(&mut self, expr: BodyExpressionId, position: ConstPosition) -> Option<u128> {
        if let Some(number) = WrittenNumber::of(self.state.design, expr) {
            return Some(number);
        }
        let reads = ConstantReads::of(self.state.design, expr);
        if reads.reads_a_generic_parameter() || reads.is_known_in_a_body() || reads.names_a_value_of_a_body() {
            return None;
        }
        let file = self.file_of_expression(expr);
        match self.evaluated_integer(file, expr, position) {
            EvaluatedInteger::Value(value) => Some(value),
            _ => None,
        }
    }
}

/// A bound of a range index as the checker knows it.
#[derive(Clone, Copy)]
enum RangeBound {
    /// A number.
    Known(u128),
    /// An expression the elaborator folds.
    Deferred(BodyExpressionId),
    /// An expression the elaborator folds, whose element is in the range.
    DeferredLast,
    /// None is written: the end of the array.
    End,
}

impl RangeBound {
    /// The end of a range whose last bound is this one, `inclusive` when its element is in the range.
    fn reaching(self, inclusive: bool) -> RangeBound {
        match self {
            RangeBound::Known(last) if inclusive => RangeBound::Known(last.saturating_add(1)),
            RangeBound::Deferred(_) if inclusive => RangeBound::DeferredLast,
            other => other,
        }
    }
}

/// The range `e[a..b]` read as a length: what the elaborator counts where the checker cannot.
pub(crate) struct RangeLength {
    /// The array, whose own length ends a range with no last bound.
    pub(crate) array: BodyExpressionId,
    /// The first element, 0 when none is written.
    pub(crate) low: Option<BodyExpressionId>,
    /// The bound after the last element, or the last element.
    pub(crate) high: Option<BodyExpressionId>,
    /// Whether `high` is in the range.
    pub(crate) inclusive: bool,
}

impl RangeLength {
    /// The range `expr` is, when it is an index by one.
    pub(crate) fn of(design: &crate::pom::Design, expr: BodyExpressionId) -> Option<RangeLength> {
        let BodyExpressionKind::Index { expression: array, index } = design.expression_node(expr).kind else { return None };
        let BodyExpressionKind::Range { low, high, inclusive } = design.expression_node(index).kind else { return None };
        Some(RangeLength { array, low, high, inclusive })
    }

    /// The bounds written.
    pub(crate) fn bounds(&self) -> impl Iterator<Item = BodyExpressionId> {
        self.low.into_iter().chain(self.high)
    }
}

/// What the checker learns when it demands the value of a const expression it cannot fold (`evaluated_integer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum EvaluatedInteger {
    /// The non-negative integer it evaluates to.
    Value(u128),
    /// The negative integer it evaluates to: no length is one, an argument of a signed parameter and a discriminant under `#[repr(uN)]` may be.
    Negative(i128),
    /// The `bool` it evaluates to, which only a const argument may be (§3.8.3).
    Truth(bool),
    /// It has no such value: the caller's own code says so.
    NotOne,
    /// A wide integer outside `-2^127` to `2^128 - 1`: a value no length, argument or tag holds.
    Beyond,
    /// A diagnostic already said why it has none.
    Reported,
}

/// The number a plain integer literal is.
pub(crate) struct WrittenNumber;

impl WrittenNumber {
    /// The number `expr` is when it is an integer literal with no suffix, in parentheses or a block of its own or not: a length, an
    /// argument or a discriminant written so has no type to be read at. `None` for any other expression.
    pub(crate) fn of(design: &crate::pom::Design, expr: BodyExpressionId) -> Option<u128> {
        match &design.expression_node(expr).kind {
            BodyExpressionKind::Literal(literal) => match &literal.kind {
                LiteralKind::Integer(text) if !FloatText::is(text) && NumberLiteral::new(text).integer_suffix_text().is_empty() => NumberLiteral::new(text).integer_value(),
                _ => None,
            },
            BodyExpressionKind::Parenthesized(inner) => Self::of(design, *inner),
            // `{ 3 }`: a block of one expression is that expression (§3.8.5)
            BodyExpressionKind::Block(block) if let [only] = block.statements.as_slice() && let BodyStatementKind::Expression { expression: inner, semi: false } = &design.statement_node(*only).kind => Self::of(design, *inner),
            _ => None,
        }
    }
}
