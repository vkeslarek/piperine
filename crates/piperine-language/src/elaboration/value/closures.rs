//! Closures and function values (part I §1.5.14, §3 rules 1 and 3).
//!
//! A closure lowers to `Expr::Closure`; the mutable locals it reads are copied where it is written
//! (`let name$copy = name;` before it), so a later assignment does not reach it: a closure captures
//! by value. A function's name used as a value is `Expr::FunctionRef`; a call of a local of
//! function type is `Expr::CallValue`. The IR types a call through a value by its function type.

use super::numbered_functions::GivenValues;
use super::ValueLowering;
use super::patterns::PatternSubject;
use crate::elaboration::analog::expansion::Environment;
use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::digital::DigitalLowering;
use piperine_ir::{Expression, ExpressionId as LoweredExpr, Local, IrOrigin, Statement, StatementId as LoweredStmt, ValueType};

use crate::elaboration::elaborator::ElaboratorScope;
use crate::types::CheckedType;
use crate::pom::{BodyClosureParam, DeclarationId, BodyExpressionId, BodyExpressionKind, BodyPatternKind, LanguageItem, PatternId, PomResolution};

impl ValueLowering<'_, '_, '_> {
    /// `|params| body`, its captured mutable locals copied first.
    pub(super) fn lower_closure(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, params: &[BodyClosureParam], body: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        // one of a type held as a number is the number of the closure it is (`numbered_functions.rs`)
        if self.is_numbered(closure) {
            return self.lower_numbered_closure(scope, closure, origin);
        }
        if self.leaf_type_of_expression(scope, closure).is_some() {
            return self.lower_leaf(scope, closure, origin);
        }
        // a record is no part of a closure of `analog` or of a recursion that emits: a call of one runs where it stands
        // (`digital/emitting_callables.rs`), and one that is a value of the run is held as a number
        if !DigitalLowering::closures_write_records(scope) && self.functions().expression_emits(scope, body) {
            return self.site_value_without_a_number();
        }
        let (copies, lets) = self.copy_captured(scope, body);
        let captured = if closure == body { Vec::new() } else { self.capture_site_lets(scope, body)? };
        let mut locals = Vec::new();
        let mut patterns = Vec::new();
        for (position, param) in params.iter().enumerate() {
            match self.state.design.pattern_node(param.pattern).kind.clone() {
                BodyPatternKind::Identifier { binding, sub: None, .. } => locals.push(self.bind_local(scope, binding)?),
                _ => {
                    let local = self.unnamed_closure_parameter(scope, closure, position)?;
                    locals.push(local);
                    patterns.push((param.pattern, local));
                }
            }
        }
        let lowered = self.analog().lower_closure_root(scope, &locals, |values, scope| values.lower_closure_over_patterns(scope, (closure, body), &patterns));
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
    pub(in crate::elaboration) fn lower_operand_call(&mut self, scope: &mut ElaboratorScope, rhs: BodyExpressionId, origin: IrOrigin) -> Option<LoweredExpr> {
        let writes = !DigitalLowering::closures_write_records(scope) && self.functions().expression_emits(scope, rhs);
        // one that differentiates or holds a site belongs to the code around it (`analog/intrinsic_reach.rs`)
        if writes || self.expression_reach(rhs).any() {
            let (statements, value) = self.lower_inlined_closure(scope, rhs, rhs, origin.clone())?;
            return Some(self.digital().inlined_block(statements, value, origin));
        }
        let closure = self.lower_closure(scope, rhs, &[], rhs, origin.clone())?;
        let ValueType::Fn(_, result) = self.type_of(closure) else {
            self.internal_error("the closure of a right operand has no function type");
            return None;
        };
        Some(self.emit(Expression::CallValue { callee: closure, arguments: Vec::new() }, *result, origin))
    }

    /// The local of the parameter `position` of the closure `closure`, whose pattern is more than a name: it holds the whole
    /// argument, and the body takes it apart (§1.5.14). `None` after a diagnostic.
    fn unnamed_closure_parameter(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, position: usize) -> Option<u32> {
        let taken = match self.typed(closure) {
            Some(CheckedType::Fn(parameters, ..)) => parameters.get(position).cloned(),
            _ => None,
        };
        if let Some(taken) = &taken {
            self.register_instances(taken);
        }
        let Some(value_type) = taken.as_ref().and_then(|taken| self.computed_value_type(taken)) else {
            let span = self.state.design.expression_node(closure).span;
            self.refuse_type_with_no_value(scope.values.file, span, taken.as_ref());
            return None;
        };
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: format!("closure${position}"), value_type, mutable: false });
        Some(local)
    }

    /// The body `body` of the closure `closure` after the names of its `patterns`, each bound to its part of the parameter the
    /// local beside it holds (§1.5.14, §1.6.11). `None` after a diagnostic.
    pub(super) fn lower_closure_over_patterns(&mut self, scope: &mut ElaboratorScope, (closure, body): (BodyExpressionId, BodyExpressionId), patterns: &[(PatternId, u32)]) -> Option<LoweredExpr> {
        let origin = self.expression_origin(closure);
        let mut names = Vec::new();
        for (pattern, local) in patterns {
            let whole = self.read(scope, *local, &origin);
            self.bind_pattern(scope, *pattern, whole, &mut names)?;
        }
        let lowered = self.lower_closure_body(scope, closure, body)?;
        Some(self.after(names, lowered, &origin))
    }

    /// The body of the closure `closure`, lowered as a function of its own (§1.5.15): a `return` and a `?` in it leave the closure with
    /// a value of its result type, never the function or the loop around it. `None` after a diagnostic.
    pub(super) fn lower_closure_body(&mut self, scope: &mut ElaboratorScope, closure: BodyExpressionId, body: BodyExpressionId) -> Option<LoweredExpr> {
        let Some(result) = self.closure_result(closure, body) else { return self.lower_expression(scope, body) };
        let exit = super::returns::FunctionResult { value_type: result.clone() };
        let outer = (scope.values.result.replace(exit), std::mem::take(&mut scope.values.inline_exits), std::mem::take(&mut scope.values.loops));
        let lowered = self.lower_expression(scope, body);
        (scope.values.result, scope.values.inline_exits, scope.values.loops) = outer;
        Some(self.fit_to(lowered?, &result))
    }

    /// The type of what the closure `closure`, whose body is `body`, gives. The right operand of `||` and `&&` is the closure `|| rhs`
    /// (H.10), which gives the operand's.
    pub(super) fn closure_result(&self, closure: BodyExpressionId, body: BodyExpressionId) -> Option<ValueType> {
        let result = match self.typed(closure) {
            Some(CheckedType::Fn(_, result, _)) => Some(*result),
            _ => self.typed(body),
        };
        result.and_then(|result| self.value_type(&result))
    }

    /// The module-body `let`s that the closure body `body` reads and whose value holds a site: each is bound where the closure is
    /// made (§1.5.14), since a closure holds no site, and its name stands for that local in the body. Gives the names; `None`
    /// after a diagnostic.
    fn capture_site_lets(&mut self, scope: &mut ElaboratorScope, body: BodyExpressionId) -> Option<Vec<DeclarationId>> {
        let mut captured = Vec::new();
        if !scope.analog.in_analog_block {
            return Some(captured);
        }
        for decl in self.state.design.bindings_read_in(body) {
            if captured.contains(&decl) || scope.analog.values.contains_key(&decl) || !self.reaches_site(decl) {
                continue;
            }
            let origin = self.expression_origin(body);
            let read = self.lower_body_binding(scope, decl, origin)?;
            scope.analog.values.insert(decl, read);
            captured.push(decl);
        }
        Some(captured)
    }

    /// Whether the value of the module-body `let` name `binding` holds a site, in itself, in a function it calls or in another such
    /// `let` it reads.
    fn reaches_site(&self, binding: DeclarationId) -> bool {
        let (mut seen, mut pending) = (std::collections::BTreeSet::new(), vec![binding]);
        while let Some(next) = pending.pop() {
            let Some(source) = self.body_let_source(next).filter(|_| seen.insert(next)) else { continue };
            // a closure is called where the name is read: its sites are of that code
            if matches!(self.typed(source), Some(CheckedType::Fn(..))) {
                continue;
            }
            if self.value_makes_a_site(source) {
                return true;
            }
            pending.extend(self.state.design.bindings_read_in(source));
        }
        false
    }

    /// Whether the expression `source` calls what makes a site, itself or in a function it calls.
    pub(super) fn value_makes_a_site(&self, source: BodyExpressionId) -> bool {
        let mut inside = vec![source];
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(source, &mut inside);
        self.with_called_code(&inside).into_iter().any(|expression| Self::makes_a_site(self.state.types.core_item(expression)))
    }

    /// Whether a call of the core item `item` makes a site the block hoists (`analog/site_shadow.rs`). A `ddt` and a `last_accepted`
    /// read a state of their branch where they stand.
    fn makes_a_site(item: Option<LanguageItem>) -> bool {
        matches!(item, Some(LanguageItem::Limit | LanguageItem::Delay | LanguageItem::Convolve | LanguageItem::AcStim | LanguageItem::Noise))
    }

    /// The mutable locals `body` reads that were declared outside it: each gets a copy, the name
    /// now stands for the copy while the body is lowered. Gives the (name, original local) pairs to
    /// restore and the statements that make the copies.
    pub(in crate::elaboration) fn copy_captured(&mut self, scope: &mut ElaboratorScope, body: BodyExpressionId) -> (Vec<(DeclarationId, u32)>, Vec<LoweredStmt>) {
        let mut inside = Vec::new();
        crate::pom::BodyWalk::new(self.state.design).descendants_depth_first(body, &mut inside);
        let written = self.state.design.expression_node(body).span;
        let (mut copies, mut lets) = (Vec::new(), Vec::new());
        for expr in inside {
            let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { continue };
            let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|s| s.resolution) else { continue };
            // one declared inside the body is the closure's own: a body lowered a second time, as that of a signal read in its
            // place is, still has the local of the first
            let declared = self.state.design.declaration_data(decl);
            if declared.file == scope.values.file && written.start <= declared.span.start && declared.span.end <= written.end {
                continue;
            }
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
        if self.is_numbered(expr) {
            return self.lower_numbered_name(scope, (expr, function), origin);
        }
        let emits = self.functions().named_instance(expr).is_some_and(|(named, under)| self.digital().under_instance(Some(&under), |digital| digital.functions().call_reach(named)).emits);
        if emits || self.function_reach(function).holds_site() {
            return self.site_value_without_a_number();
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
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.state.design.inside_parentheses(*callee)).kind else { return None };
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
        let node = self.state.design.expression_node(expr);
        let span = node.span;
        if let BodyExpressionKind::Call { callee, .. } = node.kind && self.is_numbered(callee) {
            return self.call_numbered_function(scope, callee, GivenValues::Written(args), origin);
        }
        let mut lowered = Vec::new();
        for arg in args {
            lowered.push(self.lower_expression(scope, *arg)?);
        }
        let index = scope.values.local_index[&decl];
        let callee_ty = scope.values.locals[index as usize].value_type.clone();
        let ValueType::Fn(_, ret) = &callee_ty else {
            self.broken_invariant(scope.values.file, span, "a call of a value that is not a function reached lowering");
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
        let callee = self.state.design.inside_parentheses(*callee);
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
    pub(in crate::elaboration) fn expand_closure_body(&mut self, scope: &mut ElaboratorScope, (source, bound_as): (BodyExpressionId, Option<DeclarationId>), args: &[BodyExpressionId]) -> Option<Option<LoweredExpr>> {
        let BodyExpressionKind::Closure { params, body, .. } = self.state.design.expression_node(self.state.design.inside_parentheses(source)).kind.clone() else { return None };
        // a closure that leaves early is called, its `return` and `?` leaving it alone (§1.5.15)
        if self.leaves_early(body) {
            return None;
        }
        let patterns: Vec<PatternId> = params.iter().map(|param| param.pattern).collect();
        if patterns.len() != args.len() || !patterns.iter().zip(args).all(|(pattern, arg)| self.stands_for_its_argument(scope, *pattern, *arg)) {
            return None;
        }
        let before = Environment::of(scope);
        let names: Vec<DeclarationId> = patterns.iter().flat_map(|pattern| self.state.design.pattern_bindings(*pattern)).collect();
        // each parameter stands for its lowered argument, one that takes a node or a carrier for the one the caller names
        for (pattern, arg) in patterns.into_iter().zip(args) {
            if !self.bind_closure_parameter(scope, pattern, *arg) {
                return Some(None);
            }
        }
        // a closure captures by value where it is made (§1.5.14): its body reads what the `let` that bound it read, and one a param
        // holds the environment its placement bound it with (`callable_params.rs`)
        let held = bound_as.and_then(|decl| Some((decl, self.bound_callable(scope, decl)?.clone())));
        let lowered = match &held {
            Some((holder, callable)) => self.lower_callable_body(scope, (*holder, callable), body),
            None => {
                let given = Environment::of(scope);
                self.analog().in_callable_environment(scope, bound_as, |analog, scope| {
                    given.carry(&names, scope);
                    analog.values().lower_expression(scope, body)
                })
            }
        };
        before.restore(scope);
        Some(lowered)
    }

    /// Whether the closure parameter `pattern` is one an expansion binds to the argument `arg`: a name, or an array pattern of names
    /// of nodes (`|[a, b]| ddt(a, b)`) over an array written in place or an array of nodes the caller names.
    pub(in crate::elaboration) fn stands_for_its_argument(&self, scope: &ElaboratorScope, pattern: PatternId, arg: BodyExpressionId) -> bool {
        match &self.state.design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { sub: None, .. } | BodyPatternKind::Wild => true,
            BodyPatternKind::Array(names) if names.iter().all(|name| self.names_a_handle(*name)) => match self.written_elements(scope, arg) {
                Some(elements) => elements.len() == names.len(),
                // the check matched the length of the array with the names
                None => matches!(self.typed(arg), Some(CheckedType::Array(element, _)) if matches!(*element, CheckedType::Node(_) | CheckedType::AnyNode)),
            },
            _ => false,
        }
    }

    /// The elements of the array `arg` names, when it is written as a list of them, itself or through a handle.
    pub(in crate::elaboration) fn written_elements(&self, scope: &ElaboratorScope, arg: BodyExpressionId) -> Option<Vec<BodyExpressionId>> {
        let arg = self.named_place(scope, arg);
        match &self.state.design.expression_node(arg).kind {
            BodyExpressionKind::Array(elements) => Some(elements.clone()),
            BodyExpressionKind::Path(path) => {
                let PomResolution::Declaration(named) = self.state.design.path_node(*path).segments.last()?.resolution else { return None };
                let bound = self.named_hardware(scope, named).filter(|bound| *bound != arg)?;
                self.written_elements(scope, bound)
            }
            _ => None,
        }
    }

    /// Whether `pattern` is a name of a node or a carrier, or takes none.
    fn names_a_handle(&self, pattern: PatternId) -> bool {
        match self.state.design.pattern_node(pattern).kind {
            BodyPatternKind::Identifier { binding, sub: None, .. } => self.state.types.handle(binding),
            BodyPatternKind::Wild => true,
            _ => false,
        }
    }

    /// Binds the closure parameter `pattern` to the argument `arg` for one expansion. `false` after a diagnostic.
    fn bind_closure_parameter(&mut self, scope: &mut ElaboratorScope, pattern: PatternId, arg: BodyExpressionId) -> bool {
        match self.state.design.pattern_node(pattern).kind.clone() {
            BodyPatternKind::Array(names) => {
                let Some(elements) = self.written_elements(scope, arg) else {
                    let Some(nodes) = self.digital().element_nodes(scope, &names, arg) else { return false };
                    nodes.into_iter().for_each(|node| node.bind(scope));
                    return true;
                };
                names.into_iter().zip(elements).all(|(name, element)| self.bind_closure_parameter(scope, name, element))
            }
            BodyPatternKind::Identifier { .. } if self.names_a_handle(pattern) => {
                let BodyPatternKind::Identifier { binding, .. } = self.state.design.pattern_node(pattern).kind else { return false };
                if matches!(self.typed_local(binding), Some(CheckedType::Array(..))) {
                    return self.digital().lower_array_reference(scope, binding, arg);
                }
                let target = self.functions().handle_argument_target(scope, arg);
                scope.digital.handles.insert(binding, target);
                true
            }
            BodyPatternKind::Identifier { binding, sub: None, .. } if self.holds_optional_node(self.typed_local(binding).as_ref()) => {
                self.analog().optional_argument(scope, binding, arg).bind(scope);
                true
            }
            BodyPatternKind::Identifier { binding, sub: None, .. } if self.analog().intrinsic_callable(scope, arg).is_some() => {
                let (source, environment) = self.analog().held_callable(scope, arg);
                AnalogLowering::name_callable(scope, binding, source, environment);
                true
            }
            // a parameter that takes no name reads nothing
            BodyPatternKind::Wild => true,
            BodyPatternKind::Identifier { binding, sub: None, .. } => {
                let Some(value) = self.lower_expression(scope, arg) else { return false };
                scope.analog.values.insert(binding, value);
                true
            }
            // any other pattern takes the argument apart, each of its names the value of its part (§1.5.14)
            _ => {
                let Some(value) = self.lower_expression(scope, arg) else { return false };
                let Some(matched) = self.test_pattern(scope, &PatternSubject::Value(value), pattern) else { return false };
                scope.analog.values.extend(matched.bindings);
                true
            }
        }
    }

    /// Whether the callee `callee` has a function type: typed so, or a name of a local whose type is one (a module-body `let` of a
    /// closure, `let q = |y: f64| y * 2.0;`).
    pub(super) fn is_function_valued(&self, callee: BodyExpressionId) -> bool {
        if matches!(self.typed(callee), Some(crate::types::CheckedType::Fn(..))) {
            return true;
        }
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(self.state.design.inside_parentheses(callee)).kind else { return false };
        matches!(self.state.design.path_node(*path).segments.last().map(|s| s.resolution), Some(PomResolution::Declaration(decl)) if matches!(self.typed_local(decl), Some(crate::types::CheckedType::Fn(..))))
    }

    /// `(callee)(args)` where `callee` is an expression whose value is a function: the value lowered, then called.
    pub(super) fn lower_expression_call(&mut self, scope: &mut ElaboratorScope, callee: BodyExpressionId, args: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        if self.is_numbered(callee) {
            return self.call_numbered_function(scope, callee, GivenValues::Written(args), origin);
        }
        let mut lowered = Vec::new();
        for arg in args {
            lowered.push(self.lower_expression(scope, *arg)?);
        }
        self.call_function_value(scope, callee, &lowered, origin)
    }

    /// The function value `callee` (a closure variable, a function's name, any expression of function type) called with the
    /// lowered `values`: how a row of Appendix H that takes an `Fn` runs an argument that is not a closure literal.
    pub(in crate::elaboration) fn call_function_value(&mut self, scope: &mut ElaboratorScope, callee: BodyExpressionId, values: &[LoweredExpr], origin: IrOrigin) -> Option<LoweredExpr> {
        if self.is_numbered(callee) {
            return self.call_numbered_function(scope, callee, GivenValues::Computed(values), origin);
        }
        let span = self.state.design.expression_node(callee).span;
        let function = self.lower_expression(scope, callee)?;
        let callee_ty = self.state.values.expression_types[function.index()].clone();
        let ValueType::Fn(_, ret) = &callee_ty else {
            self.broken_invariant(scope.values.file, span, "a callee whose function value has no function type once lowered reached lowering");
            return None;
        };
        let ret = (**ret).clone();
        Some(self.emit(Expression::CallValue { callee: function, arguments: values.to_vec() }, ret, origin))
    }

}
