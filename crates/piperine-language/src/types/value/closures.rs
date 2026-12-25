//! Closures as values (§1.5.14, §3 rule 3): bound by `let`, called, returned in a block, passed to
//! a row of Appendix H, to `limit` or to a parameter of function type. A closure's parameters take
//! their types from annotations, from the type its position expects, or from the first call in the
//! same body (D17); one never called with a parameter left open is `E0181`. The checker keeps each
//! closure's captures beside its type; where a call of one may stand is the judge of its position's
//! (`types/stage/judge.rs`), and a closure that captures something is no function pointer.

use std::collections::BTreeSet;

use crate::pom::{BodyArgument, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, PomResolution};

use super::ExpressionTyping;
use crate::types::{Capture, CheckedType};

/// What the checker knows of one closure beyond its type.
#[derive(Debug, Clone)]
pub(super) struct ClosureInfo {
    /// The locals, params and ports of the enclosing body that the closure reads: it captures them
    /// by value where it is written (§1.5.14).
    pub(super) captures: BTreeSet<DeclarationId>,
}

impl ExpressionTyping<'_, '_> {
    /// The closure expression `expr` stands for, through parentheses and the value of a block.
    pub(in crate::types) fn closure_expression(&self, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Closure { .. } => Some(expr),
            BodyExpressionKind::Parenthesized(inner) => self.closure_expression(*inner),
            BodyExpressionKind::Block(block) => {
                let last = self.state.design.statement_node(*block.statements.last()?);
                match &last.kind {
                    crate::pom::BodyStatementKind::Expression { expression: expr, semi: false } => self.closure_expression(*expr),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Types the closure `expr` stands for, its parameters of the types `declared`, where it stands: after the statements of the
    /// blocks around it, whose names it reads, and `expr` takes its type. What [`Self::closure_typed`] gives of the closure;
    /// `None`, with nothing done, for an `expr` that stands for none.
    pub(in crate::types) fn closure_typed_in_place(&mut self, expr: BodyExpressionId, declared: &[CheckedType], result: Option<&CheckedType>) -> Option<CheckedType> {
        let typed = match self.state.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Closure { .. } => return self.closure_typed(expr, declared, result),
            BodyExpressionKind::Parenthesized(inner) => self.closure_typed_in_place(inner, declared, result),
            BodyExpressionKind::Block(block) => {
                let (last, before) = block.statements.split_last()?;
                self.statements(before, None);
                let crate::pom::BodyStatementKind::Expression { expression: inner, semi: false } = self.state.design.statement_node(*last).kind else { return None };
                self.closure_typed_in_place(inner, declared, result)
            }
            _ => None,
        };
        if let Some(closure) = self.closure_expression(expr) {
            self.state.result.expressions[expr.index()] = self.state.result.expressions[closure.index()].clone();
        }
        typed
    }

    /// Whether the closure `expr` stands for has a parameter whose type is not all written: none written, or one that holds a
    /// `_`, which inference fills as it fills a `let`'s (§1.2.12, §1.4.4).
    pub(super) fn has_open_parameter(&self, expr: BodyExpressionId) -> bool {
        matches!(&self.state.design.expression_node(expr).kind, BodyExpressionKind::Closure { params, .. } if params.iter().any(|p| p.value_type.is_none_or(|t| self.has_placeholder(t))))
    }

    /// Types the argument `expr` of a call already refused, so its own mistakes are still reported: a closure whose parameters
    /// wait for the type the refused parameter would give has none to take, and is left untyped rather than refused again.
    pub(in crate::types) fn infer_refused_argument(&mut self, expr: BodyExpressionId) {
        if self.closure_expression(expr).is_some_and(|closure| self.has_open_parameter(closure)) {
            return;
        }
        self.infer(expr);
    }

    /// A closure written where its position expects no type: every parameter must be written. Its
    /// parameters take the annotations; one left open is `E0181`, since only a `let` that is
    /// followed by a call can find it (`defer_closure`).
    pub(super) fn closure_value(&mut self, expr: BodyExpressionId) -> Option<CheckedType> {
        let node = self.state.design.expression_node(expr).clone();
        let file = self.file_of_expression(expr);
        let BodyExpressionKind::Closure { params, .. } = &node.kind else { return None };
        if self.has_open_parameter(expr) {
            let message = "the type of a closure parameter cannot be inferred here: write it, or call the closure after binding it with `let` (§1.4.4)".to_string();
            self.coded(file, "E0181", node.span, message, "parameter type unknown");
            return None;
        }
        let declared: Vec<CheckedType> = params.iter().filter_map(|p| p.value_type.and_then(|t| self.lower_type(t))).collect();
        if declared.len() != params.len() {
            return None;
        }
        self.closure_typed(expr, &declared, None)?;
        self.state.result.expressions[expr.index()].clone()
    }

    /// `let f = |x| ..;`: the closure waits for its first call to give `x` a type.
    pub(super) fn defer_closure(&mut self, binding: DeclarationId, closure: BodyExpressionId) {
        self.state.values.pending_closures.insert(binding, closure);
        self.state.values.closure_locals.insert(binding, closure);
    }

    /// `E0181` for each closure bound by `let` whose parameters were never given a type by a call, and for each generic
    /// function held by one that no call instantiated.
    pub(in crate::types) fn report_uncalled_closures(&mut self) {
        for init in std::mem::take(&mut self.state.values.pending_functions).into_values().flatten() {
            // the function is named, so its body is checked and an error of its own is not hidden by this one
            if let Some(function) = self.generic_function_named(init) {
                self.reach(function);
            }
            let file = self.file_of_expression(init);
            let span = self.state.design.expression_node(init).span;
            let message = "a generic function is held by a `let` and never called: nothing gives its arguments (§1.4.4)".to_string();
            self.coded(file, "E0181", span, message, "generic arguments unknown");
        }
        for closure in std::mem::take(&mut self.state.values.pending_closures).into_values() {
            let file = self.file_of_expression(closure);
            let span = self.state.design.expression_node(closure).span;
            let message = "a closure parameter has no written type and the closure is never called: its type cannot be inferred (§1.4.4)".to_string();
            self.coded(file, "E0181", span, message, "parameter type unknown");
        }
    }

    /// The closure bound to the local `binding`, once its first call has typed it.
    pub(super) fn settle_pending(&mut self, binding: DeclarationId, args: &[BodyArgument]) {
        self.settle_pending_function(binding, args);
        let Some(closure) = self.state.values.pending_closures.remove(&binding) else { return };
        let declared: Option<Vec<CheckedType>> = args.iter().map(|a| self.infer(a.value)).collect();
        let Some(declared) = declared else {
            self.state.values.poisoned.insert(binding);
            return;
        };
        if let Some(found) = self.closure_typed(closure, &declared, None) {
            let captures = self.state.values.closures.get(&closure).is_some_and(|info| !info.captures.is_empty());
            // the local is a place where the values assigned to it meet the closure (§1.2.11)
            let local = self.opened(&CheckedType::Fn(declared, Box::new(found), Capture::of_closure(captures)));
            self.state.result.locals.insert(binding, local);
        } else {
            self.state.values.poisoned.insert(binding);
        }
    }

    /// The generic function bound to the local `binding`, instantiated at the arguments of its first call.
    fn settle_pending_function(&mut self, binding: DeclarationId, args: &[BodyArgument]) {
        let Some(inits) = self.state.values.pending_functions.remove(&binding) else { return };
        let declared: Option<Vec<CheckedType>> = args.iter().map(|a| self.infer(a.value).map(|found| self.opened(&found))).collect();
        let Some(declared) = declared else {
            self.state.values.poisoned.insert(binding);
            return;
        };
        // one instance per name the local was given, each at the arguments of this call
        for init in inits {
            let Some(function) = self.generic_function_named(init) else { continue };
            match self.generic_function_for(init, function, &declared, None) {
                Some(found) => {
                    self.state.result.expressions[init.index()] = Some(found.clone());
                    self.state.result.locals.insert(binding, found);
                }
                None => {
                    self.state.values.poisoned.insert(binding);
                }
            }
        }
    }

    /// Records the captures of the closure `expr`, typed just now.
    pub(super) fn record_closure(&mut self, expr: BodyExpressionId) {
        let node = self.state.design.expression_node(expr).clone();
        let BodyExpressionKind::Closure { body, .. } = &node.kind else { return };
        let mut inside = Vec::new();
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(*body, &mut inside);
        let mut captures = BTreeSet::new();
        for e in &inside {
            let BodyExpressionKind::Path(path) = &self.state.design.expression_node(*e).kind else { continue };
            let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { continue };
            let data = self.state.design.declaration_data(decl);
            let local = matches!(data.kind, DeclarationKind::Binding(_) | DeclarationKind::FnParam(_) | DeclarationKind::Param(_) | DeclarationKind::Port(_) | DeclarationKind::Signal(_));
            let declared_inside = data.span.start >= node.span.start && data.span.end <= node.span.end;
            if local && !declared_inside {
                captures.insert(decl);
            }
        }
        self.state.result.closure_captures.insert(expr, captures.clone());
        self.state.values.closures.insert(expr, ClosureInfo { captures });
    }

    /// A call of the local `decl` whose type is `fn(..) -> R`, a closure or a function pointer:
    /// the arguments against its parameters; where it may be called is the judge of its position's (`types/stage/judge.rs`).
    /// There is no named function to record as the callee.
    pub(in crate::types) fn local_call(&mut self, expr: BodyExpressionId, decl: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        // a body `let` written after the call is typed first, so a closure it holds is settled by this call as in text order
        self.modules().binding_type(decl);
        self.settle_pending(decl, args);
        // a call reads the local: one declared without a value is assigned on every path to the call, else `E0183` (§1.7.5)
        if self.read_before_assignment(file, span, decl) {
            for arg in args {
                self.infer(arg.value);
            }
            return None;
        }
        // a value of a type parameter bound by `Fn(A) -> R` is called through the bound (§3.8.6)
        let local = match self.modules().binding_type(decl) {
            Some(CheckedType::Param(param)) => self.generics().callable_of(param).or(Some(CheckedType::Param(param))),
            other => other,
        };
        let Some(CheckedType::Fn(params, result, capture)) = local else {
            match local {
                // the name of an instance without a result is only the head of `inst.name` (§8.2.14)
                Some(CheckedType::Module(module)) if self.modules().binds_an_instance(decl) => {
                    self.modules().instance_as_value(file, span, decl, module.declaration);
                }
                // a template's type is placed through (§8.4.4): the module of a `let` that holds one is read from its text, and what
                // hides it has its own diagnostic
                Some(CheckedType::Module(_)) if self.state.diagnostics.count() > 0 => {}
                Some(CheckedType::Module(_)) => {
                    let name = self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
                    let message = format!("`{name}` is a template whose module its text does not name, so nothing is placed: a template is written in place, or read from a name, a field or a function of module type (§8.4.4)");
                    self.coded(file, "E0180", span, message, "a template of no known module");
                }
                // the callee's position requires a function (or a template, which places): any other type is a mismatch (§1.5)
                Some(found) => {
                    let name = self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
                    let message = format!("`{name}` is called, but its type `{}` is no function and no template (§1.5)", found.name(self.state.design));
                    self.coded(file, "E0180", span, message, "a call of a value that is not a function");
                }
                None if !self.state.values.poisoned.contains(&decl) => self.broken_invariant(file, span, "the checker gave no type to a value that is called"),
                None => {}
            }
            for arg in args {
                self.infer(arg.value);
            }
            return None;
        };
        // the callee is a read of the local: it has the local's function type, which the elaborator lowers and calls
        if let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(expr).kind {
            self.state.result.expressions[callee.index()] = Some(CheckedType::Fn(params.clone(), result.clone(), capture));
        }
        let name = self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        self.apply_function_value(expr, name, &params, args)?;
        Some(*result)
    }

    /// Whether `expr` is written as a function value: a closure, the name of a function, or a local
    /// bound to a closure (§1.2.10).
    pub(in crate::types) fn is_function_value(&self, expr: BodyExpressionId) -> bool {
        if self.closure_expression(expr).is_some() {
            return true;
        }
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.is_function_value(*inner),
            BodyExpressionKind::Path(_) => match self.callee_resolution(expr) {
                Some(PomResolution::Declaration(decl)) => matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Fn(_)) || self.state.values.closure_locals.contains_key(&decl),
                _ => false,
            },
            _ => false,
        }
    }
}
