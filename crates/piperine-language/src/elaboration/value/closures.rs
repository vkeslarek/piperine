//! Closures and function values (part I §1.5.14, §3 rules 1 and 3).
//!
//! A closure lowers to `Expr::Closure`; the mutable locals it reads are copied where it is written
//! (`let name$copy = name;` before it), so a later assignment does not reach it: a closure captures
//! by value. A function's name used as a value is `Expr::FunctionRef`; a call of a local of
//! function type is `Expr::CallValue`. The IR types a call through a value by its function type.

use super::ValueLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::refusal::forms::ValueForm;
use crate::pom::{BodyClosureParam, DeclarationId, BodyExpressionId, BodyExpressionKind, BodyPatternKind, PomResolution};

impl ValueLowering<'_, '_, '_> {
    /// `|params| body`, its captured mutable locals copied first.
    pub(super) fn lower_closure(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, params: &[BodyClosureParam], body: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        if self.leaf_type_of_expression(scope, closure).is_some() {
            return self.lower_leaf(scope, closure, origin);
        }
        let span = self.state.design.expression_node(closure).span;
        let (copies, lets) = self.copy_captured(scope, body);
        let captured = if closure == body { Vec::new() } else { self.capture_limited_lets(scope, body)? };
        let mut locals = Vec::new();
        for param in params {
            match self.state.design.pattern_node(param.pattern).kind.clone() {
                BodyPatternKind::Identifier { binding, sub: None, .. } => locals.push(self.bind_local(scope, binding)?),
                _ => {
                    self.refuse(scope.values.file, span, ValueForm::ClosureParameterThatIsNotName);
                    return None;
                }
            }
        }
        scope.analog.nesting += 1;
        let lowered = self.analog().lower_closure_root(scope, span, &locals, |values, scope| values.lower_closure_body(scope, closure, body));
        scope.analog.nesting -= 1;
        for decl in captured {
            scope.analog.values.remove(&decl);
        }
        for (decl, original) in copies {
            scope.values.local_index.insert(decl, original);
        }
        let lowered = lowered?;
        let parameters: Vec<ValueType> = locals.iter().map(|l| scope.values.locals[*l as usize].value_type.clone()).collect();
        let ty = ValueType::Fn(parameters, Box::new(self.type_of(lowered)));
        let made = self.emit(Expression::Closure { params: locals, body: lowered }, ty.clone(), origin.clone());
        if lets.is_empty() {
            return Some(made);
        }
        Some(self.emit(Expression::Block { statements: lets, value: Some(made) }, ty, origin))
    }

    /// The right operand `rhs` of `||` or `&&` as the closure `|| rhs` it is (H.10), called where it stands: a `return` and a `?` in
    /// it leave that closure (§1.5.15). `None` after a diagnostic.
    pub(super) fn lower_operand_call(&mut self, scope: &mut ElaboratorScope, rhs: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let closure = self.lower_closure(scope, rhs, &[], rhs, origin.clone())?;
        let ValueType::Fn(_, result) = self.type_of(closure) else {
            self.internal_error("the closure of a right operand has no function type");
            return None;
        };
        Some(self.emit(Expression::CallValue { callee: closure, arguments: Vec::new() }, *result, origin))
    }

    /// The body of the closure `closure`, lowered as a function of its own (§1.5.15): a `return` and a `?` in it leave the closure with
    /// a value of its result type, never the function or the loop around it. `None` after a diagnostic.
    pub(super) fn lower_closure_body(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, body: BodyExpressionId) -> Option<LoweredExpr> {
        // the right operand of `||` and `&&` is the closure `|| rhs` (H.10), whose result is the operand's type
        let result = match self.typed(closure) {
            Some(crate::types::CheckedType::Fn(_, result, _)) => Some(*result),
            _ => self.typed(body),
        };
        let result = result.and_then(|result| self.value_type(&result));
        let Some(result) = result else { return self.lower_expression(scope, body) };
        let exit = super::returns::FunctionResult { value_type: result.clone() };
        let outer = (scope.values.result.replace(exit), std::mem::take(&mut scope.values.inline_exits), std::mem::take(&mut scope.values.loops));
        let lowered = self.lower_expression(scope, body);
        (scope.values.result, scope.values.inline_exits, scope.values.loops) = outer;
        Some(self.fit_to(lowered?, &result))
    }

    /// The module-body `let`s that the closure body `body` reads and whose value holds a `limit`: each is bound where the closure is
    /// made (§1.5.14), since a closure holds no site, and its name stands for that local in the body. Gives the names; `None`
    /// after a diagnostic.
    fn capture_limited_lets(&mut self, scope: &mut ElaboratorScope, body: BodyExpressionId) -> Option<Vec<DeclarationId>> {
        let mut captured = Vec::new();
        if !scope.analog.in_analog_block {
            return Some(captured);
        }
        for decl in self.read_bindings(body) {
            if captured.contains(&decl) || scope.analog.values.contains_key(&decl) || !self.reaches_limit(decl) {
                continue;
            }
            let origin = self.expression_origin(body);
            let read = self.lower_body_binding(scope, decl, origin)?;
            scope.analog.values.insert(decl, read);
            captured.push(decl);
        }
        Some(captured)
    }

    /// Whether the value of the module-body `let` name `binding` holds a `limit`, in itself or in another such `let` it reads.
    fn reaches_limit(&self, binding: DeclarationId) -> bool {
        let (mut seen, mut pending) = (std::collections::BTreeSet::new(), vec![binding]);
        while let Some(next) = pending.pop() {
            let Some(source) = self.body_let_source(next).filter(|_| seen.insert(next)) else { continue };
            let mut inside = vec![source];
            crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(source, &mut inside);
            if inside.iter().any(|expression| self.state.types.core_item(*expression) == Some(crate::pom::LanguageItem::Limit)) {
                return true;
            }
            pending.extend(self.read_bindings(source));
        }
        false
    }

    /// The mutable locals `body` reads that were declared outside it: each gets a copy, the name
    /// now stands for the copy while the body is lowered. Gives the (name, original local) pairs to
    /// restore and the statements that make the copies.
    pub(in crate::elaboration) fn copy_captured(&mut self, scope: &mut ElaboratorScope, body: BodyExpressionId) -> (Vec<(DeclarationId, u32)>, Vec<LoweredStmt>) {
        let mut inside = Vec::new();
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(body, &mut inside);
        let (mut copies, mut lets) = (Vec::new(), Vec::new());
        for expr in inside {
            let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { continue };
            let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { continue };
            let Some(original) = scope.values.local_index.get(&decl).copied() else { continue };
            if !scope.values.locals[original as usize].mutable || copies.iter().any(|(d, _)| *d == decl) {
                continue;
            }
            let held = scope.values.locals[original as usize].clone();
            let copy = scope.values.locals.len() as u32;
            scope.values.locals.push(Local { name: format!("{}$copy{copy}", held.name), value_type: held.value_type.clone(), mutable: false });
            let origin = self.expression_origin(expr);
            let read = self.emit(Expression::Local(original), held.value_type, origin);
            lets.push(self.statement(Statement::Let { local: copy, initial_value: read }));
            scope.values.local_index.insert(decl, copy);
            copies.push((decl, original));
        }
        (copies, lets)
    }

    /// A function's name used as a value: `Expr::FunctionRef` of its function.
    pub(super) fn lower_function_value(&mut self, scope: &mut ElaboratorScope, (expr, function): (BodyExpressionId, DeclarationId), ty: ValueType, origin: IrOrigin) -> Option<LoweredExpr> {
        if self.function_reach(function).holds_site() {
            let span = self.state.design.expression_node(expr).span;
            return self.refuse_site_value(scope, span);
        }
        // a generic function is held at the instance the check recorded where its name is written
        let (id, ret) = match self.state.types.instantiation(expr) {
            Some(_) => {
                let instance = self.functions().concrete_instance(expr)?;
                self.functions().request_instance(instance.item, instance.arguments)?
            }
            None => self.functions().request(function)?,
        };
        let ValueType::Fn(types, _) = ty else { return None };
        Some(self.emit(Expression::FunctionRef(id), ValueType::Fn(types, Box::new(ret)), origin))
    }

    /// The local a call `callee(args)` names when it is a local of function type.
    pub(super) fn called_local(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(expr).kind else { return None };
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.peel_parentheses(*callee)).kind else { return None };
        match self.state.design.path_node(*path).segments.last().map(|s| s.resolution) {
            Some(PomResolution::Declaration(decl)) if scope.values.local_index.contains_key(&decl) => Some(decl),
            _ => None,
        }
    }

    /// `f(args)` where the local `decl` holds a function value.
    pub(super) fn lower_value_call(&mut self, scope: &mut ElaboratorScope, expr: BodyExpressionId, decl: DeclarationId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        if let Some(group) = self.leaf_group_of_local(scope, decl) {
            return self.lower_leaf_call(scope, decl, group, args, origin);
        }
        let span = self.state.design.expression_node(expr).span;
        let mut lowered = Vec::new();
        for arg in args {
            lowered.push(self.lower_expression(scope, *arg)?);
        }
        let index = scope.values.local_index[&decl];
        let callee_ty = scope.values.locals[index as usize].value_type.clone();
        let ValueType::Fn(_, ret) = &callee_ty else {
            self.refuse(scope.values.file, span, ValueForm::CallOfValueThatIsNotFunction);
            return None;
        };
        let ret = (**ret).clone();
        let callee = self.emit(Expression::Local(index), callee_ty, origin.clone());
        Some(self.emit(Expression::CallValue { callee, arguments: lowered }, ret, origin))
    }

    /// `f(args)` where `f` is a closure literal or a name a `let` bound to one, in a scope that holds no locals (a `noise` density, a
    /// `convolve` input): the closure's body lowered where the call stands, its parameters standing for the lowered arguments.
    /// `None` for a call that is no such call; `Some(None)` after a diagnostic.
    pub(super) fn expand_closure_call(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, args: &[BodyExpressionId]) -> Option<Option<LoweredExpr>> {
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(call).kind else { return None };
        let callee = self.peel_parentheses(*callee);
        // the closure is written where it is called, or the `let` the name stands for bound it
        let mut bound_as = None;
        let source = match &self.state.design.expression_node(callee).kind {
            BodyExpressionKind::Closure { .. } => callee,
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { return None };
                bound_as = Some(decl);
                scope.values.let_sources.get(&decl).copied()?
            }
            _ => return None,
        };
        self.expand_closure_body(scope, (source, bound_as), args)
    }

    /// The body of the closure `source`, bound as `bound_as`, lowered where its call with `args` stands, its
    /// parameters standing for the lowered arguments. `None` for an expression that is no closure, one that leaves early or
    /// takes another number of parameters; `Some(None)` after a diagnostic.
    fn expand_closure_body(&mut self, scope: &mut ElaboratorScope, (source, bound_as): (BodyExpressionId, Option<DeclarationId>), args: &[BodyExpressionId]) -> Option<Option<LoweredExpr>> {
        let BodyExpressionKind::Closure { params, body, .. } = self.state.design.expression_node(self.peel_parentheses(source)).kind.clone() else { return None };
        // a closure that leaves early is called, its `return` and `?` leaving it alone (§1.5.15)
        if self.leaves_early(body) {
            return None;
        }
        let names: Option<Vec<DeclarationId>> = params.iter().map(|param| match self.state.design.pattern_node(param.pattern).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => Some(binding),
            _ => None,
        }).collect();
        let names = names.filter(|names| names.len() == args.len())?;
        let mut values = Vec::with_capacity(args.len());
        for (name, arg) in names.into_iter().zip(args) {
            let Some(value) = self.lower_expression(scope, *arg) else { return Some(None) };
            values.push((name, value));
        }
        let before = scope.analog.values.clone();
        let lowered = self.analog().in_callable_environment(scope, bound_as, |analog, scope| {
            scope.analog.values.extend(values);
            analog.values().lower_expression(scope, body)
        });
        scope.analog.values = before;
        Some(lowered)
    }

    /// Whether the callee `callee` has a function type: typed so, or a name of a local whose type is one (a module-body `let` of a
    /// closure, `let q = |y: f64| y * 2.0;`).
    pub(super) fn is_function_valued(&self, callee: BodyExpressionId) -> bool {
        if matches!(self.typed(callee), Some(crate::types::CheckedType::Fn(..))) {
            return true;
        }
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.peel_parentheses(callee)).kind else { return false };
        matches!(self.state.design.path_node(*path).segments.last().map(|s| s.resolution), Some(PomResolution::Declaration(decl)) if matches!(self.typed_local(decl), Some(crate::types::CheckedType::Fn(..))))
    }

    /// `(callee)(args)` where `callee` is an expression whose value is a function: the value lowered, then called.
    pub(super) fn lower_expression_call(&mut self, scope: &mut ElaboratorScope, callee: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        let mut lowered = Vec::new();
        for arg in args {
            lowered.push(self.lower_expression(scope, *arg)?);
        }
        self.call_function_value(scope, callee, &lowered, origin)
    }

    /// The function value `callee` (a closure variable, a function's name, any expression of function type) called with the
    /// lowered `values`: how a row of Appendix H that takes an `Fn` runs an argument that is not a closure literal.
    pub(in crate::elaboration) fn call_function_value(&mut self, scope: &mut ElaboratorScope, callee: BodyExpressionId, values: &[LoweredExpr], origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(callee).span;
        let function = self.lower_expression(scope, callee)?;
        let callee_ty = self.state.values.expression_types[function.index()].clone();
        let ValueType::Fn(_, ret) = &callee_ty else {
            self.refuse(scope.values.file, span, ValueForm::CalleeWhoseFunctionValueHasNoFunction);
            return None;
        };
        let ret = (**ret).clone();
        Some(self.emit(Expression::CallValue { callee: function, arguments: values.to_vec() }, ret, origin))
    }

}
