//! `match` and `if let` (§1.6, §1.8): a `match` over an enum, a `bool`, an integer, a float or an
//! `Option`, with path, literal, range, `Some(p)`, `None`, or-, `@` and binding patterns, a guard
//! per arm, arms of one type and every value covered; `if let Some(x) = e`.
//!
//! An identifier pattern that resolves to a unit variant or a constant is a path and binds
//! nothing (§1 rule 14); one that resolves to nothing binds, at any depth (§1.6.2).

use crate::refusal::forms::ValueForm;
use crate::pom::{BodyArm, BodyExpressionId, BodyExpressionKind, LanguageItem, BodyPatternKind};

use super::ExpressionTyping;
use crate::types::pattern::cover::Coverage;
use super::flow::Assigned;
use crate::types::CheckedType;

impl ExpressionTyping<'_, '_> {
    /// `match scrutinee { arms }`: its type is that of its arms, checked against `expected`
    /// when the position gives one.
    pub(super) fn match_expression(&mut self, expr: BodyExpressionId, expected: Option<&CheckedType>) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let BodyExpressionKind::Match { scrutinee, arms } = &node.kind else { return None };
        // each name a pattern binds is a place where the values assigned to it meet (§1.2.11)
        let scrut = self.infer(*scrutinee).map(|found| self.opened(&found));
        if let Some(t) = &scrut
            && !matches!(t, CheckedType::Enum(_) | CheckedType::Bool | CheckedType::UnsignedInteger(_) | CheckedType::Integer(_) | CheckedType::F64 | CheckedType::F32 | CheckedType::F16 | CheckedType::F128 | CheckedType::Option(_) | CheckedType::Tuple(_) | CheckedType::Struct(_) | CheckedType::Array(..))
        {
            let span = self.state.design.expression_node(*scrutinee).span;
            self.checker.refuse_with(file, span, ValueForm::MatchExpressionOver, [t.name(self.checker.state.design).to_string()]);
        }
        let mut covered = Vec::new();
        // A refused pattern is its own diagnostic: the coverage is then not judged.
        let mut patterns_typed = true;
        for arm in arms {
            let Some(t) = &scrut else { continue };
            match self.patterns().pattern(file, arm.pattern, t) {
                Some(matched) => {
                    // §1.8.3: the guard sees the pattern's names; a guarded arm covers nothing (§1.8.6).
                    match arm.guard {
                        Some(guard) => self.check(guard, &CheckedType::Bool),
                        None => covered.extend(matched.covers),
                    }
                }
                None => patterns_typed = false,
            }
        }
        let ty = self.arms(arms, expected);
        let missing = scrut.as_ref().filter(|_| patterns_typed).and_then(|t| Coverage::new(self.state.design, &self.state.result.layouts).missing(t, &covered));
        if let (Some(t), Some(missing)) = (&scrut, missing) {
            let message = format!("a `match` over `{}` is not exhaustive: `{missing}` is not covered (§1.8.6)", t.name(self.state.design));
            self.coded(file, "E0184", node.span, message, "not exhaustive");
        }
        ty
    }

    /// The type of the arms: `expected`, else the first arm that does not wait for another's type.
    /// Each arm starts from the state after the scrutinee; the state after the `match` is where
    /// they meet.
    fn arms(&mut self, arms: &[BodyArm], expected: Option<&CheckedType>) -> Option<CheckedType> {
        let before = self.state.values.flow.assigned.clone();
        let mut after_arms = Vec::new();
        let ty = self.arm_types(arms, expected, &before, &mut after_arms);
        self.state.values.flow.assigned = Assigned::join(after_arms);
        ty
    }

    /// The type of each arm body, checked in order from `before`; the state each leaves goes to
    /// `after_arms`.
    fn arm_types(&mut self, arms: &[BodyArm], expected: Option<&CheckedType>, before: &Assigned, after_arms: &mut Vec<Assigned>) -> Option<CheckedType> {
        let ty = match expected {
            Some(t) => t.clone(),
            None => return self.inferred_arms(arms, before, after_arms),
        };
        for arm in arms {
            self.check(arm.body, &ty);
            after_arms.push(self.state.values.flow.end_branch(before));
        }
        Some(ty)
    }

    /// The type of the arms when the position gives none: the first arm that does not wait for
    /// another's type and does not diverge gives it, and the others are checked against it. All
    /// arms diverging is `!`.
    fn inferred_arms(&mut self, arms: &[BodyArm], before: &Assigned, after_arms: &mut Vec<Assigned>) -> Option<CheckedType> {
        let first = arms.iter().position(|a| !self.integer_literal_waits(a.body) && !self.is_none_literal(a.body)).unwrap_or(0);
        if arms.is_empty() {
            return Some(CheckedType::Unit);
        }
        let order = std::iter::once(first).chain((0..arms.len()).filter(|i| *i != first));
        // `None`: no arm has given a type yet; `Some(None)`: the one that did had a diagnostic.
        let mut typed: Option<Option<CheckedType>> = None;
        for i in order {
            let body = arms[i].body;
            match &typed {
                None => {
                    // the arms meet in the `match`'s type (§1.2.11)
                    let t = self.infer(body).map(|found| self.opened(&found));
                    if t != Some(CheckedType::Never) {
                        typed = Some(t);
                    }
                }
                Some(Some(t)) => self.check(body, &t.clone()),
                Some(None) => {
                    self.infer(body);
                }
            }
            after_arms.push(self.state.values.flow.end_branch(before));
        }
        typed.unwrap_or(Some(CheckedType::Never))
    }

    /// The condition of an `if` or a `while`: a `bool`, or `let pat = e` (§1.8.2) with a pattern of
    /// any form the checker knows, whose names are in scope in the first block.
    pub(super) fn condition(&mut self, cond: BodyExpressionId) {
        let node = self.state.design.expression_node(cond).clone();
        let BodyExpressionKind::Let { pattern: pat, expression: expr } = &node.kind else {
            self.check(cond, &CheckedType::Bool);
            return;
        };
        let file = self.file_of_expression(cond);
        if let Some(found) = self.infer(*expr).map(|found| self.opened(&found)) {
            let pat_node = self.state.design.pattern_node(*pat).clone();
            // `Some(p)` over a value that is no `Option` is a mismatch of the value.
            if self.is_some_pattern(&pat_node.kind) && !matches!(found, CheckedType::Option(_)) {
                let span = self.state.design.expression_node(*expr).span;
                self.checker.mismatch_text(file, span, "an `Option`", &found.name(self.checker.state.design));
            } else {
                self.patterns().pattern(file, *pat, &found);
            }
        }
        self.state.result.expressions[cond.index()] = Some(CheckedType::Bool);
    }

    /// Whether a pattern is `Some(p)`.
    fn is_some_pattern(&self, kind: &BodyPatternKind) -> bool {
        matches!(kind, BodyPatternKind::TupleStruct { path, patterns: pats } if pats.len() == 1 && self.state.design.path_node(*path).segments.last().is_some_and(|segment| self.state.design.language_items().names(segment.resolution, LanguageItem::OptionSome)))
    }
}
