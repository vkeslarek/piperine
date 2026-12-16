//! Continuity (part III §8.2): an expression is **continuous** when it reads a probe, a function of
//! `std::core::solve` (`now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()`) or `is_static()`, directly or through a `let`, an
//! argument of a function or the result of a placement; any other is **discrete**. A definition,
//! its delay, an expression at an `in` port and the argument of `at` must be discrete.
//!
//! The analysis is syntactic and runs over the POM: a name that stands for a value (`let`,
//! pattern binding) is followed to the expression that gave it its value.

use std::collections::BTreeMap;

use crate::pom::{CallClass, CoreFunctionClass, DeclarationId, DeclarationKind, Design, BodyExpressionId, BodyExpressionKind, PatternId, BodyPatternKind, PomResolution, BodyStatementKind};

use super::AnalogTyping;
use crate::types::Builtin;

/// What the checker knows of continuity, filled as it goes.
#[derive(Debug, Default, Clone)]
pub(super) struct AnalogContinuity {
    expressions: BTreeMap<BodyExpressionId, bool>,
    functions: BTreeMap<DeclarationId, bool>,
    /// The expression each binding stands for: a `let`, a pattern of an `if let`, a `match` arm.
    initializers: BTreeMap<DeclarationId, BodyExpressionId>,
    /// What is being decided, so a cycle does not recurse for ever.
    open: Vec<BodyExpressionId>,
}

impl AnalogContinuity {
    /// Builds the binding initializer map used to follow value reads during continuity analysis.
    pub(in crate::types) fn new(design: &Design) -> Self {
        let mut inits = BTreeMap::new();
        for i in 0..design.declaration_count() {
            if let DeclarationKind::Let(l) = &design.declaration_data(DeclarationId(i as u32)).kind {
                Self::bind_pattern(design, l.pattern, l.value, &mut inits);
            }
        }
        for i in 0..design.statement_count() {
            if let BodyStatementKind::Let { pattern: pat, initial_value: Some(init), .. } = &design.statement_node(crate::pom::BodyStatementId(i as u32)).kind {
                Self::bind_pattern(design, *pat, *init, &mut inits);
            }
        }
        for i in 0..design.expression_count() {
            match &design.expression_node(BodyExpressionId(i as u32)).kind {
                BodyExpressionKind::Let { pattern: pat, expression: expr } => Self::bind_pattern(design, *pat, *expr, &mut inits),
                BodyExpressionKind::Match { scrutinee, arms } => arms.iter().for_each(|a| Self::bind_pattern(design, a.pattern, *scrutinee, &mut inits)),
                _ => {}
            }
        }
        AnalogContinuity { expressions: BTreeMap::new(), functions: BTreeMap::new(), initializers: inits, open: Vec::new() }
    }

    /// Every expression decided continuous so far.
    pub(super) fn continuous_set(&self) -> impl Iterator<Item = BodyExpressionId> + '_ {
        self.expressions.iter().filter(|(_, c)| **c).map(|(e, _)| *e)
    }

    /// Every binding of `pat` stands for `init`; the components of a tuple pattern for the matching
    /// components of a tuple expression.
    fn bind_pattern(design: &Design, pat: PatternId, init: BodyExpressionId, out: &mut BTreeMap<DeclarationId, BodyExpressionId>) {
        match &design.pattern_node(pat).kind {
            BodyPatternKind::Identifier { binding, sub, .. } => {
                out.insert(*binding, init);
                if let Some(sub) = sub {
                    Self::bind_pattern(design, *sub, init, out);
                }
            }
            BodyPatternKind::Tuple(items) => match &design.expression_node(init).kind {
                BodyExpressionKind::Tuple(values) if values.len() == items.len() => items.iter().zip(values).for_each(|(p, v)| Self::bind_pattern(design, *p, *v, out)),
                _ => items.iter().for_each(|p| Self::bind_pattern(design, *p, init, out)),
            },
            BodyPatternKind::TupleStruct { patterns: items, .. } | BodyPatternKind::Or(items) | BodyPatternKind::Array(items) => items.iter().for_each(|p| Self::bind_pattern(design, *p, init, out)),
            BodyPatternKind::Wild | BodyPatternKind::Rest | BodyPatternKind::Literal(_) | BodyPatternKind::Path(_) | BodyPatternKind::Struct { .. } | BodyPatternKind::Range { .. } => {}
        }
    }
}

impl AnalogTyping<'_, '_> {
    /// The expression a `let` or a pattern binding stands for.
    pub(in crate::types) fn binding_initial_value(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        self.state.analog.continuity.initializers.get(&binding).copied()
    }

    /// Whether `expr` is a continuous expression.
    pub(in crate::types) fn continuous(&mut self, expr: BodyExpressionId) -> bool {
        if let Some(known) = self.state.analog.continuity.expressions.get(&expr) {
            return *known;
        }
        if self.state.analog.continuity.open.contains(&expr) {
            return false;
        }
        self.state.analog.continuity.open.push(expr);
        let result = self.continuous_now(expr);
        self.state.analog.continuity.open.pop();
        self.state.analog.continuity.expressions.insert(expr, result);
        result
    }

    /// Determines continuity from the expression's reads, calls and children, without caching it.
    fn continuous_now(&mut self, expr: BodyExpressionId) -> bool {
        let node = self.state.design.expression_node(expr).clone();
        match &node.kind {
            BodyExpressionKind::Call { .. } if self.state.design.call_is_probe(expr) => return true,
            // `p.inflow()` is a probe of the ammeter branch (§6 rule 5).
            BodyExpressionKind::MethodCall { resolution, .. } if Builtin::resolved(self.state.design, *resolution) == Some(Builtin::Inflow) => return true,
            BodyExpressionKind::Path(path) => {
                return match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                    Some(PomResolution::Declaration(d)) => match self.state.analog.continuity.initializers.get(&d).copied() {
                        Some(init) => self.continuous(init),
                        None => false,
                    },
                    _ => false,
                };
            }
            BodyExpressionKind::Call { callee, class, .. } => {
                if let BodyExpressionKind::Path(path) = &self.state.design.expression_node(*callee).kind {
                    match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
                        // an intrinsic whose declaration names the stage of its result (`#[stage(S)]`) has that stage, whatever
                        // its arguments are
                        Some(PomResolution::Declaration(f)) if self.state.design.declared_stage(f).is_some() => {
                            return self.state.design.declared_stage(f).is_some_and(|stage| stage.reads_the_solve());
                        }
                        // a core function of `std::core::solve` reads the solve (§14.4.2); `analysis(Analysis::Dc)` and the
                        // other kinds are constant during an analysis (§14.4.1)
                        Some(PomResolution::Declaration(f)) if self.state.design.core_function_class(f).is_some() => {
                            if self.state.design.core_function_class(f) == Some(CoreFunctionClass::Solve) {
                                return true;
                            }
                        }
                        Some(PomResolution::Declaration(f)) if matches!(self.state.design.declaration_data(f).kind, DeclarationKind::Fn(_)) && self.function_continuous(f) => return true,
                        _ => {}
                    }
                }
                if let CallClass::Instance { module: Some(m), .. } = class
                    && self.result_continuous(*m)
                {
                    return true;
                }
            }
            _ => {}
        }
        crate::pom::BodyWalk::new(self.state.design).expression_children(&node.kind).into_iter().any(|c| self.continuous(c))
    }

    /// Whether a function reads a continuous value in its own body.
    fn function_continuous(&mut self, function: DeclarationId) -> bool {
        if let Some(known) = self.state.analog.continuity.functions.get(&function) {
            return *known;
        }
        self.state.analog.continuity.functions.insert(function, false);
        let DeclarationKind::Fn(f) = &self.state.design.declaration_data(function).kind else { return false };
        let Some(body) = f.body.clone() else { return false };
        let result = crate::pom::BodyWalk::new(self.state.design).block_expressions(&body).into_iter().any(|e| self.continuous(e));
        self.state.analog.continuity.functions.insert(function, result);
        result
    }

    /// Whether the result of a module reads a continuous value (`transition` reads `now()`).
    fn result_continuous(&mut self, module: DeclarationId) -> bool {
        let DeclarationKind::Module(m) = &self.state.design.declaration_data(module).kind else { return false };
        match m.result {
            Some(result) => self.continuous(result),
            None => false,
        }
    }
}
