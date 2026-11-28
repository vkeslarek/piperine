//! Continuity (part III §8.2): an expression is **continuous** when it reads a probe, a function of
//! `std::core::solve` (`now()`, `freq()`, `gmin()`, `source_scale()`, `is_static()`) or `analysis(Static)`, directly or through a `let`, an
//! argument of a function or the result of a placement; any other is **discrete**. A definition,
//! its delay, an expression at an `in` port and the argument of `at` must be discrete.
//!
//! The analysis is syntactic and runs over the POM: a name that stands for a value (`let`,
//! pattern binding) is followed to the expression that gave it its value.

use std::collections::BTreeMap;

use crate::pom::{CallClass, CoreFunctionClass, DeclId, DeclKind, Design, ExprId, ExprKind, LanguageItem, PatId, PatKind, Resolution, StmtKind};

use super::AnalogTyping;

/// What the checker knows of continuity, filled as it goes.
#[derive(Debug, Default)]
pub(super) struct Continuity {
    expressions: BTreeMap<ExprId, bool>,
    functions: BTreeMap<DeclId, bool>,
    /// The expression each binding stands for: a `let`, a pattern of an `if let`, a `match` arm.
    inits: BTreeMap<DeclId, ExprId>,
    /// What is being decided, so a cycle does not recurse for ever.
    open: Vec<ExprId>,
}

impl Continuity {
    pub(in crate::types) fn new(design: &Design) -> Self {
        let mut inits = BTreeMap::new();
        for i in 0..design.decl_count() {
            if let DeclKind::Let(l) = &design.decl_data(DeclId(i as u32)).kind {
                bind_pattern(design, l.pat, l.value, &mut inits);
            }
        }
        for i in 0..design.stmt_count() {
            if let StmtKind::Let { pat, init: Some(init), .. } = &design.stmt_node(crate::pom::StmtId(i as u32)).kind {
                bind_pattern(design, *pat, *init, &mut inits);
            }
        }
        for i in 0..design.expr_count() {
            match &design.expr_node(ExprId(i as u32)).kind {
                ExprKind::Let { pat, expr } => bind_pattern(design, *pat, *expr, &mut inits),
                ExprKind::Match { scrutinee, arms } => arms.iter().for_each(|a| bind_pattern(design, a.pat, *scrutinee, &mut inits)),
                _ => {}
            }
        }
        Continuity { expressions: BTreeMap::new(), functions: BTreeMap::new(), inits, open: Vec::new() }
    }

    /// Every expression decided continuous so far.
    pub(super) fn continuous_set(&self) -> impl Iterator<Item = ExprId> + '_ {
        self.expressions.iter().filter(|(_, c)| **c).map(|(e, _)| *e)
    }
}

/// Every binding of `pat` stands for `init`; the components of a tuple pattern for the matching
/// components of a tuple expression.
fn bind_pattern(design: &Design, pat: PatId, init: ExprId, out: &mut BTreeMap<DeclId, ExprId>) {
    match &design.pat_node(pat).kind {
        PatKind::Ident { binding, sub, .. } => {
            out.insert(*binding, init);
            if let Some(sub) = sub {
                bind_pattern(design, *sub, init, out);
            }
        }
        PatKind::Tuple(items) => match &design.expr_node(init).kind {
            ExprKind::Tuple(values) if values.len() == items.len() => items.iter().zip(values).for_each(|(p, v)| bind_pattern(design, *p, *v, out)),
            _ => items.iter().for_each(|p| bind_pattern(design, *p, init, out)),
        },
        PatKind::TupleStruct { pats: items, .. } | PatKind::Or(items) | PatKind::Array(items) => items.iter().for_each(|p| bind_pattern(design, *p, init, out)),
        PatKind::Wild | PatKind::Rest | PatKind::Lit(_) | PatKind::Path(_) | PatKind::Struct { .. } | PatKind::Range { .. } => {}
    }
}

impl AnalogTyping<'_, '_> {
    /// The expression a `let` or a pattern binding stands for.
    pub(in crate::types) fn binding_init(&self, binding: DeclId) -> Option<ExprId> {
        self.state.analog.continuity.inits.get(&binding).copied()
    }

    /// Whether `expr` is a continuous expression.
    pub(in crate::types) fn continuous(&mut self, expr: ExprId) -> bool {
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

    fn continuous_now(&mut self, expr: ExprId) -> bool {
        let node = self.state.design.expr_node(expr).clone();
        match &node.kind {
            ExprKind::Call { class: CallClass::Probe, .. } => return true,
            // `p.inflow()` is a probe of the ammeter branch (§6 rule 5).
            ExprKind::MethodCall { res: Resolution::Builtin(id), .. } if id.info().name == "inflow" => return true,
            ExprKind::Path(path) => {
                return match self.state.design.path_node(*path).segments.last().map(|s| s.res) {
                    Some(Resolution::Decl(d)) => match self.state.analog.continuity.inits.get(&d).copied() {
                        Some(init) => self.continuous(init),
                        None => false,
                    },
                    _ => false,
                };
            }
            ExprKind::Call { callee, class, args, .. } => {
                if let ExprKind::Path(path) = &self.state.design.expr_node(*callee).kind {
                    match self.state.design.path_node(*path).segments.last().map(|s| s.res) {
                        // a core function of `std::core::solve` reads the solve (§14.4.2); `analysis(Dc)` and the other kinds
                        // are constant during an analysis (§14.4.1), and only `analysis(Static)` is continuous
                        Some(Resolution::Decl(f)) if self.state.design.core_function_class(f).is_some() => {
                            let item = self.state.design.language_items().item(f);
                            let solve = self.state.design.core_function_class(f) == Some(CoreFunctionClass::Solve);
                            if solve || (item == Some(LanguageItem::AnalysisFunction) && self.names_static(args)) {
                                return true;
                            }
                        }
                        Some(Resolution::Decl(f)) if matches!(self.state.design.decl_data(f).kind, DeclKind::Fn(_)) && self.function_continuous(f) => return true,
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

    /// Whether the argument of an `analysis` call may be `Static` (until code-clarity T106 writes it `is_static()`):
    /// anything but a kind of analysis, which is a variant of `Analysis` or a bare variant other than `Static`.
    fn names_static(&self, args: &[crate::pom::Arg]) -> bool {
        let [arg] = args else { return true };
        match &self.state.design.expr_node(arg.value).kind {
            ExprKind::Path(path) => match self.state.design.path_node(*path).segments.last().map(|s| s.res) {
                Some(Resolution::Builtin(id)) => id.info().name == "Static",
                Some(Resolution::Decl(variant)) => {
                    let analysis = self.state.design.language_items().declaration(LanguageItem::Analysis);
                    analysis.is_none() || self.state.design.decl_data(variant).parent != analysis
                }
                _ => true,
            },
            _ => true,
        }
    }

    /// Whether a function reads a continuous value in its own body.
    fn function_continuous(&mut self, function: DeclId) -> bool {
        if let Some(known) = self.state.analog.continuity.functions.get(&function) {
            return *known;
        }
        self.state.analog.continuity.functions.insert(function, false);
        let DeclKind::Fn(f) = &self.state.design.decl_data(function).kind else { return false };
        let Some(body) = f.body.clone() else { return false };
        let result = crate::pom::BodyWalk::new(self.state.design).block_expressions(&body).into_iter().any(|e| self.continuous(e));
        self.state.analog.continuity.functions.insert(function, result);
        result
    }

    /// Whether the result of a module reads a continuous value (`transition` reads `now()`).
    fn result_continuous(&mut self, module: DeclId) -> bool {
        let DeclKind::Module(m) = &self.state.design.decl_data(module).kind else { return false };
        match m.result {
            Some(result) => self.continuous(result),
            None => false,
        }
    }
}
