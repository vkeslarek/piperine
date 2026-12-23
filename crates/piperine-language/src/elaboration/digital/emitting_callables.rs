//! Function values that write records (§19 rule 10, §1.5.14). In a reaction a closure writes a record itself, as the statement it runs
//! in does. In an `analog` block a record is a site of the block, and in a recursion that emits it is a part of what the function gives
//! (`recorded_calls.rs`): neither is anything a closure of the IR can write. There a name bound to such a closure or function stands for
//! it ([`EmittingCallable`]) and holds no value: each call of the name runs the body where the call stands, its parameters bound to
//! locals and the names it captured read as they were where the closure was written.

use std::collections::BTreeMap;
use std::rc::Rc;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, StatementId as LoweredStmt, ValueType};

use super::records::InlinedCall;
use super::references::BoundReference;
use super::DigitalLowering;
use crate::elaboration::analog::expansion::Environment;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::value::environment::BoundEnvironment;
use crate::elaboration::structure::bundle_references::{BoundBundle, BundleName};
use crate::elaboration::structure::callables::CallableBody;
use crate::pom::{BodyClosureParam, BodyExpressionId, BodyExpressionKind, BodyPatternKind, DeclarationId, DeclarationKind, FileId, PatternId, PomResolution};
use crate::refusal::forms::ValueForm;
use crate::types::{CheckedType, Substitution};

/// A function value that writes records, and what a call of it runs.
#[derive(Clone)]
pub(in crate::elaboration) enum EmittingCallable {
    /// A function named as a value.
    Function {
        /// The function.
        function: DeclarationId,
        /// Its generic arguments; `None` for a function that has none.
        under: Option<Substitution>,
    },
    /// A closure.
    Closure {
        /// The closure expression.
        site: BodyExpressionId,
        /// What the names around it stood for where it was written.
        names: Rc<CapturedNames>,
    },
    /// The function value a param holds.
    Param(DeclarationId),
}

/// What the names of some code stand for at one point: what a closure written there captures.
pub(in crate::elaboration) struct CapturedNames {
    /// The file of the code.
    file: FileId,
    /// The local each name is held by.
    locals: BTreeMap<DeclarationId, u32>,
    /// What the parameters of the functions expanded and inlined around it stand for.
    parameters: Environment,
    /// The values the assigned `let`s held.
    held: Rc<BoundEnvironment>,
    /// The names that stand for a function value that emits.
    emitting: BTreeMap<DeclarationId, EmittingCallable>,
    /// The generic arguments the code stands under.
    substitution: Substitution,
}

/// One parameter of an inlined body with its argument, evaluated where the call stands before any parameter is bound; or a `let` of a
/// reference with what it stands for, which binds its name alike.
pub(in crate::elaboration) enum InlinedArgument {
    /// A handle: the caller's node or carrier.
    Handle {
        /// The parameter.
        parameter: DeclarationId,
        /// What it stands for.
        target: BodyExpressionId,
    },
    /// A reference to one of several carriers, which the run chose where the call stands.
    Reference {
        /// The parameter.
        parameter: DeclarationId,
        /// The choice.
        reference: BoundReference,
    },
    /// A bundle.
    Bundle {
        /// The parameter.
        parameter: DeclarationId,
        /// The bundle it stands for.
        bundle: BoundBundle,
    },
    /// A range or an iterator written at the call: the parameter stands for the chain, read where it is used.
    Sequence {
        /// The parameter.
        parameter: DeclarationId,
        /// The chain.
        source: BodyExpressionId,
        /// What the names of the chain stood for.
        environment: Rc<BoundEnvironment>,
    },
    /// A `str` known at elaboration.
    Text {
        /// The parameter.
        parameter: DeclarationId,
        /// Its text.
        text: String,
    },
    /// A function value that emits.
    Callable {
        /// The parameter.
        parameter: DeclarationId,
        /// The function value.
        callable: EmittingCallable,
    },
    /// A value, held by a local.
    Value {
        /// The parameter.
        parameter: DeclarationId,
        /// The local.
        local: u32,
        /// The argument and what its names stood for: code that stands alone (a `ddx` value) holds no local and reads the parameter
        /// as this. `None` for a parameter the call leaves out.
        source: Option<(BodyExpressionId, Rc<BoundEnvironment>)>,
    },
}

impl InlinedArgument {
    /// The parameter.
    pub(in crate::elaboration) fn parameter(&self) -> DeclarationId {
        match self {
            InlinedArgument::Handle { parameter, .. }
            | InlinedArgument::Reference { parameter, .. }
            | InlinedArgument::Bundle { parameter, .. }
            | InlinedArgument::Sequence { parameter, .. }
            | InlinedArgument::Text { parameter, .. }
            | InlinedArgument::Callable { parameter, .. }
            | InlinedArgument::Value { parameter, .. } => *parameter,
        }
    }

    /// This argument read through its local alone.
    pub(in crate::elaboration) fn without_source(self) -> InlinedArgument {
        match self {
            InlinedArgument::Value { parameter, local, .. } => InlinedArgument::Value { parameter, local, source: None },
            other => other,
        }
    }

    /// Binds the parameter in `scope`. What it stood for at a call around this one, or in the iteration before of an unrolled loop, is
    /// gone: one table alone holds it.
    pub(in crate::elaboration) fn bind(self, scope: &mut ElaboratorScope) {
        let parameter = self.parameter();
        scope.digital.handles.remove(&parameter);
        scope.digital.references.remove(&parameter);
        scope.digital.bundles.remove(&BundleName::Declared(parameter));
        scope.digital.texts.remove(&parameter);
        scope.digital.emitting.remove(&parameter);
        scope.values.local_index.remove(&parameter);
        scope.values.let_sources.remove(&parameter);
        scope.values.let_environment.remove(&parameter);
        match self {
            InlinedArgument::Handle { parameter, target } => {
                scope.digital.handles.insert(parameter, target);
            }
            InlinedArgument::Reference { parameter, reference } => {
                scope.digital.references.insert(parameter, reference);
            }
            InlinedArgument::Bundle { parameter, bundle } => {
                scope.digital.bundles.insert(BundleName::Declared(parameter), bundle);
            }
            InlinedArgument::Sequence { parameter, source, environment } => {
                scope.values.let_sources.insert(parameter, source);
                scope.values.let_environment.insert(parameter, environment);
            }
            InlinedArgument::Text { parameter, text } => {
                scope.digital.texts.insert(parameter, text);
            }
            InlinedArgument::Callable { parameter, callable } => {
                scope.digital.emitting.insert(parameter, callable);
            }
            InlinedArgument::Value { parameter, local, source } => {
                scope.values.local_index.insert(parameter, local);
                if let Some((source, environment)) = source {
                    scope.values.let_sources.insert(parameter, source);
                    scope.values.let_environment.insert(parameter, environment);
                }
            }
        }
    }
}

impl EmittingCallable {
    /// This function value as code that stands alone reads it: such code holds no local, so a name a closure captured stands for what
    /// it was bound to.
    pub(in crate::elaboration) fn without_locals(&self) -> EmittingCallable {
        match self {
            EmittingCallable::Closure { site, names } => EmittingCallable::Closure {
                site: *site,
                names: Rc::new(CapturedNames {
                    file: names.file,
                    locals: BTreeMap::new(),
                    parameters: names.parameters.clone(),
                    held: names.held.clone(),
                    emitting: names.emitting.iter().map(|(name, callable)| (*name, callable.without_locals())).collect(),
                    substitution: names.substitution.clone(),
                }),
            },
            other => other.clone(),
        }
    }
}

impl CapturedNames {
    /// What the names of `scope` stand for now, under the generic arguments `substitution`.
    pub(in crate::elaboration) fn of(scope: &ElaboratorScope, substitution: Substitution) -> Self {
        CapturedNames {
            file: scope.values.file,
            locals: scope.values.local_index.clone(),
            parameters: Environment::of(scope),
            held: Rc::new(scope.current_environment()),
            emitting: scope.digital.emitting.clone(),
            substitution,
        }
    }

    /// Makes the names of `scope` stand for these again.
    pub(in crate::elaboration) fn restore(&self, scope: &mut ElaboratorScope) {
        scope.values.file = self.file;
        scope.values.local_index = self.locals.clone();
        self.parameters.clone().restore(scope);
        scope.enter_environment(&self.held);
        scope.digital.emitting = self.emitting.clone();
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// Whether a closure of the code of `scope` writes a record itself: the code of a reaction, outside a recursion that emits.
    pub(in crate::elaboration) fn closures_write_records(scope: &ElaboratorScope) -> bool {
        !scope.analog.in_analog_code && scope.digital.record_log.is_none()
    }

    /// Whether `expression` is a function value that writes records and has no value of its own in `scope`: a call of it is run where
    /// it stands.
    pub(in crate::elaboration) fn is_emitting_callable(&mut self, scope: &ElaboratorScope, expression: BodyExpressionId) -> bool {
        let expression = self.peel_parentheses(expression);
        match &self.state.design.expression_node(expression).kind {
            BodyExpressionKind::Closure { .. } => !Self::closures_write_records(scope) && self.functions().expression_emits(scope, expression),
            BodyExpressionKind::Path(path) => {
                let Some(PomResolution::Declaration(named)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return false };
                if scope.digital.emitting.contains_key(&named) || self.is_emitting_function_name(expression) || self.is_emitting_param(scope, named) {
                    return true;
                }
                // a `let` of the module body stands for its value
                self.body_let_value(named).is_some_and(|value| matches!(self.typed(value), Some(CheckedType::Fn(..))) && self.is_emitting_callable(scope, value))
            }
            _ => false,
        }
    }

    /// Whether one of the arguments `slots` is a function value that writes records and has no value of its own.
    pub(super) fn passes_emission(&mut self, scope: &ElaboratorScope, slots: &[Option<BodyExpressionId>]) -> bool {
        slots.iter().flatten().any(|argument| self.is_emitting_callable(scope, *argument))
    }

    /// Whether `expression` names a function whose body writes records.
    fn is_emitting_function_name(&mut self, expression: BodyExpressionId) -> bool {
        let Some((function, under)) = self.functions().named_instance(expression) else { return false };
        matches!(&self.state.design.declaration_data(function).kind, DeclarationKind::Fn(declared) if declared.body.is_some()) && self.under_instance(Some(&under), |this| this.functions().call_reach(function)).emits
    }

    /// Whether the param `named` holds a function value that writes records and has no value of its own.
    pub(in crate::elaboration) fn is_emitting_param(&mut self, scope: &ElaboratorScope, named: DeclarationId) -> bool {
        let Some(callable) = self.bound_callable(scope, named).cloned() else { return false };
        self.under_instance(Some(&callable.substitution), |this| match callable.body {
            CallableBody::Closure { site, .. } => !Self::closures_write_records(scope) && this.functions().expression_emits(scope, site),
            CallableBody::Function { function, site: Some(site) } => {
                let under = this.functions().named_instance(site).map(|(_, under)| under);
                this.under_instance(under.as_ref(), |this| this.functions().call_reach(function)).emits
            }
            CallableBody::Function { function, site: None } => this.functions().call_reach(function).emits,
        })
    }

    /// The function value `expression` is, when it writes records and has no value of its own in `scope`. The mutable locals a closure
    /// captures are copied by statements of `out`: it reads what they held where it was written (§1.5.14).
    pub(in crate::elaboration) fn emitting_callable(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, expression: BodyExpressionId) -> Option<EmittingCallable> {
        if !self.is_emitting_callable(scope, expression) {
            return None;
        }
        let expression = self.peel_parentheses(expression);
        match self.state.design.expression_node(expression).kind.clone() {
            BodyExpressionKind::Closure { body, .. } => {
                let (copies, lets) = self.values().copy_captured(scope, body);
                out.extend(lets);
                let names = Rc::new(CapturedNames::of(scope, self.state.constants.substitution().clone()));
                for (name, original) in copies {
                    scope.values.local_index.insert(name, original);
                }
                Some(EmittingCallable::Closure { site: expression, names })
            }
            BodyExpressionKind::Path(path) => {
                let PomResolution::Declaration(named) = self.state.design.path_node(path).segments.last()?.resolution else { return None };
                if let Some(held) = scope.digital.emitting.get(&named) {
                    return Some(held.clone());
                }
                if self.bound_callable(scope, named).is_some() {
                    return Some(EmittingCallable::Param(named));
                }
                if let Some(value) = self.body_let_value(named) {
                    return self.emitting_callable(scope, out, value);
                }
                let (function, under) = self.functions().named_instance(expression)?;
                Some(EmittingCallable::Function { function, under: (!under.is_empty()).then_some(under) })
            }
            _ => None,
        }
    }

    /// Binds the `let` of `pattern` to `value` when it is a function value that writes records: the name stands for it. `false` for any
    /// other `let`, one assigned later among them, whose value the run chooses.
    pub(in crate::elaboration) fn holds_emitting_callable(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, pattern: PatternId, value: BodyExpressionId) -> bool {
        let BodyPatternKind::Identifier { binding, sub: None, .. } = self.state.design.pattern_node(pattern).kind else { return false };
        if self.state.types.is_assigned(binding) {
            return false;
        }
        let Some(callable) = self.emitting_callable(scope, out, value) else { return false };
        scope.digital.emitting.insert(binding, callable);
        true
    }

    /// The call `call` of a value, with `arguments`, when the value is a function value that writes records: its body where the call
    /// stands. `None` for any other call; `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn lower_emitting_value_call(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, arguments: &[BodyExpressionId], origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        let BodyExpressionKind::Call { callee, .. } = self.state.design.expression_node(call).kind else { return None };
        if self.state.types.callee(call).is_some() {
            return None;
        }
        let mut out = Vec::new();
        match self.emitting_callable(scope, &mut out, callee)? {
            EmittingCallable::Function { function, under } => {
                let slots: Vec<Option<BodyExpressionId>> = arguments.iter().copied().map(Some).collect();
                Some(self.inline_emitting_value(scope, &InlinedCall { call, slots: &slots, function, under }, origin.clone()))
            }
            EmittingCallable::Param(holder) => Some(self.values().lower_callable_call(scope, call, holder, arguments, origin.clone())),
            EmittingCallable::Closure { site, names } => Some(self.inline_closure(scope, out, (site, names.as_ref()), arguments, origin.clone())),
        }
    }

    /// The body of the closure at `site`, which captured `names`, run where its call with `arguments` stands, after the statements
    /// `out`. `None` after a diagnostic.
    fn inline_closure(&mut self, scope: &mut ElaboratorScope, mut out: Vec<LoweredStmt>, (site, names): (BodyExpressionId, &CapturedNames), arguments: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        // the right operand of `||` or `&&` is the closure `|| rhs` (H.10)
        let (params, body) = match self.state.design.expression_node(site).kind.clone() {
            BodyExpressionKind::Closure { params, body, .. } => (params, body),
            _ => (Vec::new(), site),
        };
        let given = self.closure_arguments(scope, &mut out, site, &params, arguments)?;
        let caller = CapturedNames::of(scope, Substitution::new());
        names.restore(scope);
        for argument in given {
            argument.bind(scope);
        }
        let lowered = self.under_instance(Some(&names.substitution), |this| this.values().lower_inlined_closure(scope, site, body, origin.clone()));
        caller.restore(scope);
        let (statements, value) = lowered?;
        out.extend(statements);
        Some(self.inlined_block(out, value, origin))
    }

    /// The call of the `impl` function `function` of a logical operator with the operands `(left, right)`, at its generic arguments
    /// `under`, when the function writes records, or its right operand does and no closure can: its body where the operator stands, its
    /// second parameter standing for the closure `|| right` (H.10). `None` for any other operator; `Some(None)` after a diagnostic.
    pub(in crate::elaboration) fn inline_logical_call(&mut self, scope: &mut ElaboratorScope, (function, under): (DeclarationId, &Substitution), (left, right): (BodyExpressionId, BodyExpressionId), origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        let writes = self.under_instance(Some(under), |this| this.functions().call_reach(function)).emits;
        if !writes && (Self::closures_write_records(scope) || !self.functions().expression_emits(scope, right)) {
            return None;
        }
        Some(self.logical_call_in_place(scope, (function, under), (left, right), origin))
    }

    /// [`Self::inline_logical_call`] of an operator that is inlined. `None` after a diagnostic.
    fn logical_call_in_place(&mut self, scope: &mut ElaboratorScope, (function, under): (DeclarationId, &Substitution), (left, right): (BodyExpressionId, BodyExpressionId), origin: &IrOrigin) -> Option<LoweredExpr> {
        if self.under_instance(Some(under), |this| this.functions().call_reach(function)).recursive {
            let span = self.state.design.expression_node(right).span;
            self.analog().unfoldable_recursion(scope, function, span, "an operator whose right operand it takes as a closure is not inlined");
            return None;
        }
        let (name, body) = self.inlined_body(scope, function)?;
        let children = self.state.design.declaration_data(function).children.clone();
        let mut parameters = children.into_iter().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_))).collect::<Vec<_>>().into_iter();
        let (receiver, operand) = (parameters.next()?, parameters.next()?);
        let mut out = Vec::new();
        let taken = self.under_instance(Some(under), |this| this.typed_local(receiver));
        let given = self.inlined_argument(scope, &mut out, &name, (receiver, taken), left)?;
        let (copies, lets) = self.values().copy_captured(scope, right);
        out.extend(lets);
        let names = Rc::new(CapturedNames::of(scope, self.state.constants.substitution().clone()));
        for (name, original) in copies {
            scope.values.local_index.insert(name, original);
        }
        let caller = CapturedNames::of(scope, Substitution::new());
        given.bind(scope);
        InlinedArgument::Callable { parameter: operand, callable: EmittingCallable::Closure { site: right, names } }.bind(scope);
        let lowered = self.under_instance(Some(under), |this| this.values().lower_inlined_body_value(scope, &body, function, origin.clone()));
        caller.restore(scope);
        let (statements, value) = lowered?;
        out.extend(statements);
        Some(self.inlined_block(out, value, origin.clone()))
    }

    /// The block that runs `statements` and gives `value`, `()` when there is none.
    pub(in crate::elaboration) fn inlined_block(&mut self, statements: Vec<LoweredStmt>, value: Option<LoweredExpr>, origin: IrOrigin) -> LoweredExpr {
        let value_type = value.map_or(ValueType::Unit, |value| self.type_of(value));
        self.emit(Expression::Block { statements, value }, value_type, origin)
    }

    /// The parameters `parameters` of the closure at `site` with the `arguments` of a call, evaluated where the call stands. `None` after
    /// a diagnostic.
    pub(in crate::elaboration) fn closure_arguments(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, site: BodyExpressionId, parameters: &[BodyClosureParam], arguments: &[BodyExpressionId]) -> Option<Vec<InlinedArgument>> {
        let mut given = Vec::with_capacity(arguments.len());
        for (parameter, argument) in parameters.iter().zip(arguments) {
            match self.state.design.pattern_node(parameter.pattern).kind {
                BodyPatternKind::Identifier { binding, sub: None, .. } => {
                    let taken = self.typed_local(binding);
                    given.push(self.inlined_argument(scope, out, "closure", (binding, taken), *argument)?);
                }
                // a parameter with no name reads nothing, and its argument runs all the same
                BodyPatternKind::Wild if !self.is_emitting_callable(scope, *argument) => {
                    let value = self.values().lower_expression(scope, *argument)?;
                    self.store_local(scope, out, "closure._".to_string(), value);
                }
                BodyPatternKind::Wild => {}
                _ => {
                    let node = self.state.design.expression_node(site);
                    let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
                    self.refuse(file, span, ValueForm::ClosureParameterThatIsNotName);
                    return None;
                }
            }
        }
        Some(given)
    }

    /// The parameter `parameter`, of the type `taken`, of the inlined body named `body_name` with the argument `argument`: a function
    /// value that emits stands for itself, a handle for its target, a `str` for its text, a range or an iterator for the chain written;
    /// any other is held by a local, whose `let` is appended to `out`. `None` after a diagnostic.
    pub(super) fn inlined_argument(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, body_name: &str, (parameter, taken): (DeclarationId, Option<CheckedType>), argument: BodyExpressionId) -> Option<InlinedArgument> {
        if let Some(callable) = self.emitting_callable(scope, out, argument) {
            return Some(InlinedArgument::Callable { parameter, callable });
        }
        if self.state.types.handle(parameter) {
            let target = self.functions().handle_argument_target(scope, argument);
            // a choice or a call gives the reference once, where the call stands (`references.rs`)
            if self.gives_a_reference(target) && matches!(taken, Some(CheckedType::Carrier { .. })) {
                return self.named_reference(scope, out, parameter, target);
            }
            if self.is_bundle(taken.as_ref()) {
                return self.structure().bundle_argument(scope, out, parameter, target);
            }
            return Some(InlinedArgument::Handle { parameter, target });
        }
        // a `str` known here binds the parameter to its text; one chosen at run time is held by a local, as any value is
        if matches!(self.typed(argument), Some(CheckedType::Str)) && self.is_text_known(scope, argument) {
            return Some(InlinedArgument::Text { parameter, text: self.required_text(scope, argument)? });
        }
        let environment = Rc::new(scope.current_environment());
        if !self.is_expanded_again(scope, parameter) && self.values().stands_for_sequence(scope, parameter, argument) {
            return Some(InlinedArgument::Sequence { parameter, source: argument, environment });
        }
        let value = self.values().lower_expression(scope, argument)?;
        let name = format!("{body_name}.{}", self.parameter_name(parameter));
        Some(InlinedArgument::Value { parameter, local: self.store_local(scope, out, name, value), source: Some((argument, environment)) })
    }

    /// Whether the function of `parameter` is one whose recursion is being expanded: a level gives the parameter a value, for a chain
    /// that names the parameter of the level around it would stand for itself.
    fn is_expanded_again(&self, scope: &ElaboratorScope, parameter: DeclarationId) -> bool {
        let owner = self.state.design.declaration_data(parameter).parent;
        scope.analog.expanding.iter().any(|open| Some(open.function) == owner)
    }

    /// The name of `parameter` as written.
    pub(super) fn parameter_name(&self, parameter: DeclarationId) -> String {
        self.state.design.declaration_data(parameter).name.as_ref().map_or_else(String::new, |name| name.text.clone())
    }
}
