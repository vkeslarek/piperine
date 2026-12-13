//! Closures as values (§1.5.14, §3 rule 3): bound by `let`, called, returned in a block, passed to
//! a row of Appendix H, to `limit` or to a parameter of function type. A closure's parameters take
//! their types from annotations, from the type its position expects, or from the first call in the
//! same body (D17); one never called with a parameter left open is `E0181`. The checker keeps each
//! closure's captures and function class beside its type: a call where the class is not allowed is
//! `E0122`, and a closure that captures something is no function pointer.

use std::collections::BTreeSet;

use crate::refusal::forms::ValueForm;
use crate::pom::{BodyArgument, CoreFunctionClass, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, LanguageItem, PomResolution};

use super::ExpressionTyping;
use super::class::FunctionClass;
use crate::types::CheckedType;

/// What the checker knows of one closure beyond its type.
#[derive(Debug, Clone)]
pub(super) struct ClosureInfo {
    /// The locals, params and ports of the enclosing body that the closure reads: it captures them
    /// by value where it is written (§1.5.14).
    pub(super) captures: BTreeSet<DeclarationId>,
    /// The function class of its body.
    pub(super) class: FunctionClass,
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

    /// Whether the closure `expr` stands for has a parameter with no written type.
    pub(super) fn has_open_parameter(&self, expr: BodyExpressionId) -> bool {
        matches!(&self.state.design.expression_node(expr).kind, BodyExpressionKind::Closure { params, .. } if params.iter().any(|p| p.value_type.is_none()))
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

    /// `E0181` for each closure bound by `let` whose parameters were never given a type by a call.
    pub(in crate::types) fn report_uncalled_closures(&mut self) {
        for closure in std::mem::take(&mut self.state.values.pending_closures).into_values() {
            let file = self.file_of_expression(closure);
            let span = self.state.design.expression_node(closure).span;
            let message = "a closure parameter has no written type and the closure is never called: its type cannot be inferred (§1.4.4)".to_string();
            self.coded(file, "E0181", span, message, "parameter type unknown");
        }
    }

    /// The closure bound to the local `binding`, once its first call has typed it.
    pub(super) fn settle_pending(&mut self, binding: DeclarationId, args: &[BodyArgument]) {
        let Some(closure) = self.state.values.pending_closures.remove(&binding) else { return };
        let declared: Option<Vec<CheckedType>> = args.iter().map(|a| self.infer(a.value)).collect();
        let Some(declared) = declared else {
            self.state.values.poisoned.insert(binding);
            return;
        };
        if let Some(found) = self.closure_typed(closure, &declared, None) {
            self.state.result.locals.insert(binding, CheckedType::Fn(declared, Box::new(found)));
        } else {
            self.state.values.poisoned.insert(binding);
        }
    }

    /// Records the captures and the class of the closure `expr`, typed just now.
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
        let class = self.class_of_expressions(&inside, &mut BTreeSet::new());
        self.state.values.closures.insert(expr, ClosureInfo { captures, class });
    }

    /// The class of a body made of `exprs` (preorder): `emit` and `emit`, the environment functions, and the
    /// classes of the functions and the closures it calls. `visited` ends a recursion: the class
    /// of a recursive function is the union over the functions reachable from it, which is the
    /// fixed point of its body's classes (§3, rule 12).
    fn class_of_expressions(&mut self, exprs: &[BodyExpressionId], visited: &mut BTreeSet<DeclarationId>) -> FunctionClass {
        let mut class = FunctionClass::default();
        for e in exprs {
            match &self.state.design.expression_node(*e).kind {
                // a probe reads the solve: through a handle a function may write one (§3 rule 7, GN-12)
                BodyExpressionKind::Call { class: crate::pom::CallClass::Probe, .. } => class.solve_reading = true,
                BodyExpressionKind::Call { callee, .. } => match self.callee_resolution(*callee) {
                    // a core function reads the solve when `std::core::solve` declares it (§3 table, §14.4); `analysis` and
                    // `temperature()` are constant during an analysis, so a function that reads only them is pure
                    Some(PomResolution::Declaration(decl)) if let Some(core) = self.state.design.core_function_class(decl) => {
                        class.solve_reading |= core == CoreFunctionClass::Solve;
                    }
                    // a call of `emit`, `finish` or `check` writes a record (§19 rule 10)
                    Some(PomResolution::Declaration(decl)) if self.state.design.language_items().item(decl).is_some_and(LanguageItem::writes_record) => class.emitting = true,
                    Some(PomResolution::Declaration(decl)) => match self.state.design.declaration_data(decl).kind {
                        DeclarationKind::Fn(_) => class = class.union(self.function_class(decl, visited)),
                        DeclarationKind::Binding(_) | DeclarationKind::FnParam(_) => {
                            if let Some(info) = self.state.values.closure_locals.get(&decl).and_then(|c| self.state.values.closures.get(c)) {
                                class = class.union(info.class);
                            }
                        }
                        _ => {}
                    },
                    _ => {}
                },
                _ => {}
            }
        }
        class
    }

    /// The class of the function `decl`, read off its source so that one not checked yet answers
    /// too; the union of its body's class and that of every function it reaches.
    pub(in crate::types) fn function_class(&mut self, decl: DeclarationId, visited: &mut BTreeSet<DeclarationId>) -> FunctionClass {
        if let Some(known) = self.state.values.classes.get(&decl) {
            return *known;
        }
        if !visited.insert(decl) {
            return FunctionClass::default();
        }
        let DeclarationKind::Fn(f) = &self.state.design.declaration_data(decl).kind else { return FunctionClass::default() };
        let Some(body) = f.body.clone() else { return FunctionClass::default() };
        let mut inside = Vec::new();
        for e in crate::pom::BodyWalk::new(self.state.design).block_expressions(&body) {
            crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(e, &mut inside);
        }
        let class = self.class_of_expressions(&inside, visited);
        // memoized only for the function asked about first: inside a cycle the others are partial
        if visited.len() == 1 {
            self.state.values.classes.insert(decl, class);
        }
        class
    }

    /// A call of the named function `function` where its class is not allowed (§3 table): a
    /// solve-reading function in a const context, an emitting one in a const context or a module body, is
    /// `E0122` naming the function and the class. `emit` written directly stays `E0601`.
    pub(super) fn refuse_outside_class(&mut self, expr: BodyExpressionId, function: DeclarationId) {
        let Some(class) = self.function_class(function, &mut BTreeSet::new()).refused_in(self.state.values.context) else { return };
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        let name = self.state.design.declaration_data(function).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
        let message = format!("the function `{name}` is {class} and is called where that class is not allowed (§3)");
        self.coded(file, "E0122", span, message, "a call out of its class");
    }

    /// A call of the local `decl` whose type is `fn(..) -> R`, a closure or a function pointer:
    /// the arguments against its parameters, and, for a closure, `E0122` where its class is not
    /// allowed. There is no named function to record as the callee.
    pub(in crate::types) fn local_call(&mut self, expr: BodyExpressionId, decl: DeclarationId, args: &[BodyArgument]) -> Option<CheckedType> {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        // a body `let` written after the call is typed first, so a closure it holds is settled by this call as in text order
        self.modules().binding_type(decl);
        self.settle_pending(decl, args);
        // a value of a type parameter bound by `Fn(A) -> R` is called through the bound (§3.8.6)
        let local = match self.modules().binding_type(decl) {
            Some(CheckedType::Param(param)) => self.generics().callable_of(param).or(Some(CheckedType::Param(param))),
            other => other,
        };
        let Some(CheckedType::Fn(params, result)) = local else {
            match local {
                // the name of an instance without a result is only the head of `inst.name` (§8.2.14)
                Some(CheckedType::Module(module)) if self.modules().binds_an_instance(decl) => {
                    self.modules().instance_as_value(file, span, decl, module.declaration);
                }
                // a template's type is placed through (§8.4.4): a `let` of one the classifier did not name has its own
                // diagnostic where its value is written
                Some(CheckedType::Module(_)) => {}
                // the callee's position requires a function (or a template, which places): any other type is a mismatch (§1.5)
                Some(found) => {
                    let name = self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
                    let message = format!("`{name}` is called, but its type `{}` is no function and no template (§1.5)", found.name(self.state.design));
                    self.coded(file, "E0180", span, message, "a call of a value that is not a function");
                }
                None if !self.state.values.poisoned.contains(&decl) => self.refuse(file, span, ValueForm::CallOfValueWhoseTypeIsUnknown),
                None => {}
            }
            for arg in args {
                self.infer(arg.value);
            }
            return None;
        };
        if let Some(info) = self.state.values.closure_locals.get(&decl).and_then(|c| self.state.values.closures.get(c)).cloned()
            && let Some(class) = info.class.refused_in(self.state.values.context)
        {
            let name = self.state.design.declaration_data(decl).name.as_ref().map_or("", |n| n.text.as_str()).to_string();
            let message = format!("the closure `{name}` is {class} and is called where that class is not allowed (§3)");
            self.coded(file, "E0122", span, message, "a call out of its class");
        }
        // the callee is a read of the local: it has the local's function type, which the elaborator lowers and calls
        if let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(expr).kind {
            self.state.result.expressions[callee.index()] = Some(CheckedType::Fn(params.clone(), result.clone()));
        }
        self.apply(expr, &params, args)?;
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

    /// Whether `expr` is a closure that captures something: no function pointer (§1.2.10).
    pub(super) fn is_capturing_closure(&self, expr: BodyExpressionId) -> bool {
        let closure = match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Path(_) => match self.callee_resolution(expr) {
                Some(PomResolution::Declaration(decl)) => self.state.values.closure_locals.get(&decl).copied(),
                _ => None,
            },
            _ => self.closure_expression(expr),
        };
        closure.and_then(|c| self.state.values.closures.get(&c)).is_some_and(|info| !info.captures.is_empty())
    }

    /// Whether `expr` may be a closure that captures: a closure written there, the value of a block, an arm of an `if` or of
    /// a `match` that is one, or a `let` bound to one.
    pub(super) fn may_be_capturing_closure(&self, expr: BodyExpressionId) -> bool {
        self.captures_through(expr, &mut Vec::new())
    }

    /// `P0001` where a value that may be a closure that captures is stored in a field whose declared type is a function
    /// pointer (§1.2.10, §1.2.11): only a closure that captures nothing is one, and the field holds whichever the value is.
    pub(super) fn refuse_capturing_field_value(&mut self, expr: BodyExpressionId) {
        if self.may_be_capturing_closure(expr) {
            let file = self.file_of_expression(expr);
            let span = self.state.design.expression_node(expr).span;
            self.refuse(file, span, ValueForm::ClosureThatCapturesWhereFunctionPointerFn);
        }
    }

    /// Whether `expr` may be a closure that captures; `followed` holds the `let`s already read, so each is read once.
    fn captures_through(&self, expr: BodyExpressionId, followed: &mut Vec<DeclarationId>) -> bool {
        if let Some(closure) = self.closure_expression(expr) {
            return self.state.values.closures.get(&closure).is_some_and(|info| !info.captures.is_empty());
        }
        match &self.state.design.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.captures_through(*inner, followed),
            BodyExpressionKind::Block(block) => self.block_captures(block, followed),
            BodyExpressionKind::If { then, else_, .. } => self.block_captures(then, followed) || else_.is_some_and(|other| self.captures_through(other, followed)),
            BodyExpressionKind::Match { arms, .. } => arms.iter().any(|arm| self.captures_through(arm.body, followed)),
            BodyExpressionKind::Path(_) => match self.callee_resolution(expr) {
                Some(PomResolution::Declaration(decl)) if !followed.contains(&decl) => {
                    followed.push(decl);
                    let bound = self.state.values.closure_locals.get(&decl).or_else(|| self.state.values.let_values.get(&decl)).copied();
                    bound.is_some_and(|value| self.captures_through(value, followed))
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether the value of `block`, its last expression, may be a closure that captures.
    fn block_captures(&self, block: &crate::pom::BlockNode, followed: &mut Vec<DeclarationId>) -> bool {
        let Some(last) = block.statements.last() else { return false };
        match &self.state.design.statement_node(*last).kind {
            crate::pom::BodyStatementKind::Expression { expression, semi: false } => self.captures_through(*expression, followed),
            _ => false,
        }
    }

    /// `P0001` where a closure that captures is written where a function pointer is required: a
    /// parameter of a user `fn`, or an annotated `let`. Only a closure that captures nothing is
    /// a function pointer.
    pub(super) fn refuse_capturing_pointer(&mut self, expr: BodyExpressionId) {
        if self.is_capturing_closure(expr) {
            let file = self.file_of_expression(expr);
            let span = self.state.design.expression_node(expr).span;
            self.refuse(file, span, ValueForm::ClosureThatCapturesWhereFunctionPointerFn);
        }
    }
}
