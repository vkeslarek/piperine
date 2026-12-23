//! Closures and function values (part I §1.5.14, §3 rules 1 and 3).
//!
//! A closure lowers to `Expr::Closure`; the mutable locals it reads are copied where it is written
//! (`let name$copy = name;` before it), so a later assignment does not reach it: a closure captures
//! by value. A function's name used as a value is `Expr::FunctionRef`; a call of a local of
//! function type is `Expr::CallValue`. The IR types a call through a value by its function type.

use super::ValueLowering;
use crate::elaboration::analog::AnalogLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, LevelPart, Local, IrOrigin, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::functions::variants::Half;
use crate::refusal::forms::ValueForm;
use crate::msl::Span;
use crate::pom::{BodyClosureParam, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyPatternKind, PomResolution};

impl ValueLowering<'_, '_, '_> {
    /// `|params| body`, its captured mutable locals copied first.
    pub(super) fn lower_closure(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, params: &[BodyClosureParam], body: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(closure).span;
        let (copies, lets) = self.copy_captured(scope, body);
        let mut locals = Vec::new();
        let mut halves = Vec::new();
        let mut options = Vec::new();
        for param in params {
            match self.state.design.pattern_node(param.pattern).kind.clone() {
                BodyPatternKind::Identifier { binding, sub: None, .. } if let Some(ValueType::Option(payload)) = self.typed_local(binding).filter(|ty| ty.is_optional(self.state.design)).and_then(|ty| self.stored_value_type(&ty)) => {
                    let (local, unpacked) = self.bind_option_parameter(scope, binding, *payload, &origin);
                    locals.push(local);
                    halves.extend(unpacked);
                    options.push(binding);
                }
                BodyPatternKind::Identifier { binding, sub: None, .. } => locals.push(self.bind_local(scope, binding)?),
                _ => {
                    self.refuse(scope.values.file, span, ValueForm::ClosureParameterThatIsNotName);
                    return None;
                }
            }
        }
        scope.analog.nesting += 1;
        let lowered = self.lower_closure_body(scope, closure, body);
        scope.analog.nesting -= 1;
        for (decl, original) in copies {
            scope.values.local_index.insert(decl, original);
        }
        for binding in options {
            scope.values.options.remove(&binding);
        }
        let lowered = lowered?;
        // an `Option` parameter is unpacked into its two halves where the body starts: the body reads the pair, as it reads any
        // `Option` of value code
        let lowered = if halves.is_empty() {
            lowered
        } else {
            let ty = self.type_of(lowered);
            self.emit(Expression::Block { statements: halves, value: Some(lowered) }, ty, origin.clone())
        };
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
    /// a value of its result type, never the function or the loop around it, and an `Option` result is the pair packed. `None` after a
    /// diagnostic.
    fn lower_closure_body(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, body: BodyExpressionId) -> Option<LoweredExpr> {
        // the right operand of `||` and `&&` is the closure `|| rhs` (H.10), whose result is the operand's type
        let result = match self.typed(closure) {
            Some(crate::types::CheckedType::Fn(_, result, _)) => Some(*result),
            _ => self.typed(body),
        };
        let result = result.and_then(|result| self.value_type(&result).or_else(|| self.stored_value_type(&result)));
        let Some(result) = result else { return self.lower_expression(scope, body) };
        let exit = super::returns::FunctionResult { value_type: result.clone(), half: Half::Whole, payload: None };
        let outer = (scope.values.result.replace(exit), std::mem::take(&mut scope.values.inline_exits), std::mem::take(&mut scope.values.loops));
        let lowered = self.lower_stored(scope, body, &result);
        (scope.values.result, scope.values.inline_exits, scope.values.loops) = outer;
        Some(self.fit_to(lowered?, &result))
    }

    /// The `Option` parameter `binding` of a closure, of payload `payload`: a local of the packed type the call passes, and the two
    /// locals of its halves (`name.is`, `name.val`) the body reads it through, each `let` from the packed value. Gives the
    /// parameter's local and the two `let`s.
    fn bind_option_parameter(&mut self, scope: &mut ElaboratorScope, binding: DeclarationId, payload: ValueType, origin: &IrOrigin) -> (u32, Vec<LoweredStmt>) {
        let name = self.state.design.declaration_data(binding).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let packed = ValueType::Option(Box::new(payload.clone()));
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: name.clone(), value_type: packed.clone(), mutable: false });
        let is = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("{name}.is"), value_type: ValueType::Bool, mutable: false });
        scope.values.locals.push(Local { name: format!("{name}.val"), value_type: payload.clone(), mutable: false });
        let mut lets = Vec::new();
        for (half, part, ty) in [(is, LevelPart::Is, ValueType::Bool), (is + 1, LevelPart::Value, payload)] {
            let read = self.emit(Expression::Local(local), packed.clone(), origin.clone());
            let unpacked = self.emit(Expression::OptionPart { option: read, part }, ty, origin.clone());
            lets.push(self.statement(Statement::Let { local: half, initial_value: unpacked }));
        }
        scope.values.options.insert(binding, (is, is + 1));
        (local, lets)
    }

    /// An argument of a call of a function value: an `Option` is the pair of value code packed, as the closure's parameter holds it;
    /// any other value is the expression itself.
    fn lower_value_argument(&mut self, scope: &mut ElaboratorScope, argument: BodyExpressionId) -> Option<LoweredExpr> {
        match self.typed(argument).filter(|ty| ty.is_optional(self.state.design)).and_then(|ty| self.stored_value_type(&ty)) {
            Some(packed) => self.lower_stored(scope, argument, &packed),
            None => self.lower_expression(scope, argument),
        }
    }

    /// The mutable locals `body` reads that were declared outside it: each gets a copy, the name
    /// now stands for the copy while the body is lowered. Gives the (name, original local) pairs to
    /// restore and the statements that make the copies.
    fn copy_captured(&mut self, scope: &mut ElaboratorScope, body: BodyExpressionId) -> (Vec<(DeclarationId, u32)>, Vec<LoweredStmt>) {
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
    pub(super) fn lower_function_value(&mut self, scope: &mut ElaboratorScope, function: DeclarationId, ty: ValueType, span: Span, origin: IrOrigin) -> Option<LoweredExpr> {
        let parameters = self.state.design.declaration_data(function).children.iter().filter(|c| matches!(self.state.design.declaration_data(**c).kind, DeclarationKind::FnParam(_))).count();
        let ValueType::Fn(types, _) = &ty else { return None };
        if self.function_reach(function).holds_site() {
            return self.refuse_site_value(scope, span);
        }
        if types.len() != parameters || self.calls_option_function_declaration(function) {
            self.refuse(scope.values.file, span, ValueForm::FunctionWithOptionParameterOrResultUsed);
            return None;
        }
        let (id, ret) = self.functions().request(function, Half::Whole)?;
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
        let span = self.state.design.expression_node(expr).span;
        let mut lowered = Vec::new();
        for arg in args {
            lowered.push(self.lower_value_argument(scope, *arg)?);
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
                // a `let` assigned since it was bound no longer holds its source: the call reads the value it holds (§14.2.3, the
                // value last assigned), as any read of it does
                if scope.values.assigned_values.contains_key(&decl) || scope.values.unreadable.contains_key(&decl) || scope.values.replay_held.contains_key(&decl) {
                    return None;
                }
                bound_as = Some(decl);
                scope.values.let_sources.get(&decl).copied()?
            }
            _ => return None,
        };
        self.expand_closure_body(scope, (source, bound_as), args)
    }

    /// The body of the closure `source`, read through the name `bound_as`, lowered where its call with `args` stands, its
    /// parameters standing for the lowered arguments. `None` for an expression that is no closure, one that leaves early or
    /// takes another number of parameters; `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn expand_closure_body(&mut self, scope: &mut ElaboratorScope, (source, bound_as): (BodyExpressionId, Option<DeclarationId>), args: &[BodyExpressionId]) -> Option<Option<LoweredExpr>> {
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
        let (before, options_before) = (scope.analog.values.clone(), scope.analog.option_values.clone());
        // each parameter stands for its lowered argument: an `Option` for the pair of its halves
        for (name, arg) in names.into_iter().zip(args) {
            if self.analog().holds_site_callable(scope, *arg) {
                let environment = std::rc::Rc::new(scope.current_environment());
                scope.values.let_sources.insert(name, *arg);
                scope.values.let_environment.insert(name, environment);
                continue;
            }
            if self.typed(*arg).is_some_and(|ty| ty.is_optional(self.state.design)) {
                let Some(pair) = self.lower_option(scope, *arg) else { return Some(None) };
                scope.analog.option_values.insert(name, (pair.is, pair.value));
                continue;
            }
            let Some(value) = self.lower_expression(scope, *arg) else { return Some(None) };
            scope.analog.values.insert(name, value);
        }
        // a closure captures by value where it is made (§1.5.14): its body reads what the `let` that bound it read
        let captured_before_loop = bound_as.is_some_and(|decl| scope.values.loop_tangents.iter().any(|tangents| tangents.outer_lets.contains(&decl)));
        let lowered = if captured_before_loop && !scope.digital.no_locals {
            self.expand_captured_before_loop(scope, bound_as, body)
        } else {
            let entered = bound_as.and_then(|decl| scope.enter_environment_of(decl));
            let lowered = self.lower_expression(scope, body);
            scope.restore_environment(entered);
            lowered
        };
        scope.analog.values = before;
        scope.analog.option_values = options_before;
        Some(lowered)
    }

    /// The body of a closure bound before the loop being lowered, read where it is called in the loop: what it captured is what the
    /// `let`s held where it was bound, so the body is read where no local of the loop is readable, in the environment of its `let`.
    fn expand_captured_before_loop(&mut self, scope: &mut ElaboratorScope, bound_as: Option<DeclarationId>, body: BodyExpressionId) -> Option<LoweredExpr> {
        let mut standalone = AnalogLowering::standalone_scope(scope);
        let entered = bound_as.and_then(|decl| standalone.enter_environment_of(decl));
        let lowered = self.lower_expression(&mut standalone, body);
        standalone.restore_environment(entered);
        scope.adopt_standalone(&mut standalone);
        if standalone.values.locals.is_empty() { lowered } else { None }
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
            lowered.push(self.lower_value_argument(scope, *arg)?);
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

    /// Whether the function `decl` takes or returns an `Option`: its IR function holds the pair of each, which a function value's
    /// packed `Option` does not meet (GAPS L86).
    fn calls_option_function_declaration(&self, decl: DeclarationId) -> bool {
        let data = self.state.design.declaration_data(decl);
        let DeclarationKind::Fn(f) = &data.kind else { return false };
        let optional = |ty: Option<crate::types::CheckedType>| ty.is_some_and(|ty| ty.is_optional(self.state.design));
        optional(f.return_type.and_then(|t| self.typed_written(t))) || data.children.iter().any(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_)) && optional(self.typed_local(*child)))
    }
}
