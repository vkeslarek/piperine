//! Function values that write records (§19 rule 10, §1.5.14). In a reaction a closure writes a record itself, as the statement it runs
//! in does. In an `analog` block a record is a site of the block, and in a recursion that emits it is a part of what the function gives
//! (`recorded_calls.rs`): neither is anything a closure of the IR can write. There a name bound to such a closure or function stands for
//! it ([`EmittingCallable`]) and holds no value: each call of the name runs the body where the call stands, its parameters bound to
//! locals and the names it captured read as they were where the closure was written.

use std::rc::Rc;

use piperine_ir::{Expression, ExpressionId as LoweredExpr, IrOrigin, StatementId as LoweredStmt, Terminal, ValueType};

use super::records::InlinedCall;
use super::references::{BoundReference, ReferenceName};
use super::DigitalLowering;
use crate::elaboration::analog::expansion::Environment;
use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::constants::ConstTree;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::structure::bundle_references::{BoundBundle, BundleName};
use crate::elaboration::structure::callables::CallableBody;
use crate::elaboration::structure::multipliers::InstanceReceiver;
use crate::pom::{BodyClosureParam, BodyExpressionId, BodyExpressionKind, BodyPatternKind, DeclarationId, DeclarationKind, FileId, PatternId, PomResolution};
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

/// What the names of some code stand for at one point: what a closure written there captures, and what a function value read later than
/// it is bound is read among.
#[derive(Clone)]
pub(in crate::elaboration) struct CapturedNames {
    /// The file of the code.
    file: FileId,
    /// The frame of the code (`StructureTables::frames`).
    frame: usize,
    /// What each name stands for.
    names: Environment,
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
    /// A name of an array pattern: a node of the array the caller named.
    ElementNode {
        /// The name.
        parameter: DeclarationId,
        /// The node.
        node: Terminal,
    },
    /// A node that may be left out, or a value with one in a part (`analog/optional_nodes.rs`).
    HeldNodes {
        /// The parameter.
        parameter: DeclarationId,
        /// What it is.
        value: ConstTree,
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
    /// A function or a closure that reaches an analog intrinsic (`analog/intrinsic_reach.rs`).
    Intrinsic {
        /// The parameter.
        parameter: DeclarationId,
        /// The function or the closure.
        source: BodyExpressionId,
        /// What it is read among.
        environment: Rc<CapturedNames>,
    },
    /// The instance a `count` is of, given to a method of its module: the parameter stands for the same instance.
    Instance {
        /// The parameter.
        parameter: DeclarationId,
        /// The instance.
        instance: InstanceReceiver,
    },
    /// A value, held by a local.
    Value {
        /// The parameter.
        parameter: DeclarationId,
        /// The local.
        local: u32,
    },
}

impl InlinedArgument {
    /// The parameter.
    pub(in crate::elaboration) fn parameter(&self) -> DeclarationId {
        match self {
            InlinedArgument::Handle { parameter, .. }
            | InlinedArgument::ElementNode { parameter, .. }
            | InlinedArgument::HeldNodes { parameter, .. }
            | InlinedArgument::Reference { parameter, .. }
            | InlinedArgument::Bundle { parameter, .. }
            | InlinedArgument::Sequence { parameter, .. }
            | InlinedArgument::Text { parameter, .. }
            | InlinedArgument::Callable { parameter, .. }
            | InlinedArgument::Intrinsic { parameter, .. }
            | InlinedArgument::Instance { parameter, .. }
            | InlinedArgument::Value { parameter, .. } => *parameter,
        }
    }

    /// Binds the parameter in `scope`. What it stood for at a call around this one, or in the iteration before of an unrolled loop, is
    /// gone: one table alone holds it.
    pub(in crate::elaboration) fn bind(self, scope: &mut ElaboratorScope) {
        let parameter = self.parameter();
        scope.digital.handles.remove(&parameter);
        scope.digital.element_nodes.remove(&parameter);
        scope.digital.references.remove(&ReferenceName::Declared(parameter));
        scope.digital.bundles.remove(&BundleName::Declared(parameter));
        scope.digital.texts.remove(&parameter);
        scope.digital.emitting.remove(&parameter);
        scope.values.local_index.remove(&parameter);
        scope.values.let_sources.remove(&parameter);
        scope.values.callable_environments.remove(&parameter);
        scope.analog.values.remove(&parameter);
        scope.values.unrolled.unbind(parameter);
        scope.values.receivers.remove(&parameter);
        match self {
            InlinedArgument::Handle { parameter, target } => {
                scope.digital.handles.insert(parameter, target);
            }
            InlinedArgument::ElementNode { parameter, node } => {
                scope.digital.element_nodes.insert(parameter, node);
            }
            InlinedArgument::HeldNodes { parameter, value } => scope.values.unrolled.bind_nodes(parameter, value),
            InlinedArgument::Reference { parameter, reference } => {
                scope.digital.references.insert(ReferenceName::Declared(parameter), reference);
            }
            InlinedArgument::Bundle { parameter, bundle } => {
                scope.digital.bundles.insert(BundleName::Declared(parameter), bundle);
            }
            InlinedArgument::Sequence { parameter, source } => {
                scope.values.let_sources.insert(parameter, source);
            }
            InlinedArgument::Text { parameter, text } => {
                scope.digital.texts.insert(parameter, text);
            }
            InlinedArgument::Callable { parameter, callable } => {
                scope.digital.emitting.insert(parameter, callable);
            }
            InlinedArgument::Intrinsic { parameter, source, environment } => AnalogLowering::name_callable(scope, parameter, source, environment),
            InlinedArgument::Instance { parameter, instance } => {
                scope.values.receivers.insert(parameter, instance);
            }
            InlinedArgument::Value { parameter, local } => {
                scope.values.local_index.insert(parameter, local);
            }
        }
    }
}

impl CapturedNames {
    /// What the names of `scope` stand for now, under the generic arguments `substitution`.
    pub(in crate::elaboration) fn of(scope: &ElaboratorScope, substitution: Substitution) -> Self {
        CapturedNames { file: scope.values.file, frame: scope.values.frame, names: Environment::of(scope), substitution }
    }

    /// These, each name standing for what it stands for in `scope` now.
    pub(in crate::elaboration) fn renamed(&self, scope: &ElaboratorScope) -> Self {
        CapturedNames { names: Environment::of(scope), ..self.clone() }
    }

    /// The generic arguments the code stands under.
    pub(in crate::elaboration) fn substitution(&self) -> &Substitution {
        &self.substitution
    }

    /// Makes the names of `scope` stand for these again.
    pub(in crate::elaboration) fn restore(&self, scope: &mut ElaboratorScope) {
        scope.values.file = self.file;
        self.names.clone().restore(scope);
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
        let expression = self.state.design.inside_parentheses(expression);
        match &self.state.design.expression_node(expression).kind {
            // a closure of a type held as a number is written out where a name that stands for it is called (`value/numbered_functions.rs`)
            BodyExpressionKind::Closure { .. } => self.is_numbered(expression) || !Self::closures_write_records(scope) && self.functions().expression_emits(scope, expression),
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
        let expression = self.state.design.inside_parentheses(expression);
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
    pub(in crate::elaboration) fn inline_closure(&mut self, scope: &mut ElaboratorScope, mut out: Vec<LoweredStmt>, (site, names): (BodyExpressionId, &CapturedNames), arguments: &[BodyExpressionId], origin: IrOrigin) -> Option<LoweredExpr> {
        let (params, _) = self.closure_parts(site);
        let given = self.closure_arguments(scope, &mut out, site, &params, arguments)?;
        self.run_closure(scope, out, (site, names), given, origin)
    }

    /// The parameters and the body of the closure at `site`: the right operand of `||` or `&&` is the closure `|| rhs` (H.10).
    pub(in crate::elaboration) fn closure_parts(&self, site: BodyExpressionId) -> (Vec<BodyClosureParam>, BodyExpressionId) {
        match self.state.design.expression_node(site).kind.clone() {
            BodyExpressionKind::Closure { params, body, .. } => (params, body),
            _ => (Vec::new(), site),
        }
    }

    /// The body of the closure at `site`, which captured `names`, with its parameters bound as `given`, after the statements `out`, read
    /// in the frame the closure was written in. `None` after a diagnostic.
    pub(in crate::elaboration) fn run_closure(&mut self, scope: &mut ElaboratorScope, mut out: Vec<LoweredStmt>, (site, names): (BodyExpressionId, &CapturedNames), given: Vec<InlinedArgument>, origin: IrOrigin) -> Option<LoweredExpr> {
        let (_, body) = self.closure_parts(site);
        let caller = CapturedNames::of(scope, Substitution::new());
        let entry = (scope.values.frame != names.frame).then(|| self.structure().enter_frame(scope, names.frame));
        names.restore(scope);
        for argument in given {
            argument.bind(scope);
        }
        let lowered = self.under_instance(Some(&names.substitution), |this| this.values().lower_inlined_closure(scope, site, body, origin.clone()));
        if let Some(entry) = entry {
            self.structure().leave_frame(scope, entry);
        }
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
        // an operand that differentiates or holds a site belongs to the code around the operator, and so does one held as a number
        let belongs_here = self.expression_reach(right).any() || self.typed(right).is_some_and(|given| self.numbers_functions_of(&CheckedType::Fn(Vec::new(), Box::new(given), crate::types::Capture::nothing())));
        if !writes && !belongs_here && (Self::closures_write_records(scope) || !self.functions().expression_emits(scope, right)) {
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

    /// The block that runs `statements` and gives `value`, `()` when there is none; `value` itself when it runs none.
    pub(in crate::elaboration) fn inlined_block(&mut self, statements: Vec<LoweredStmt>, value: Option<LoweredExpr>, origin: IrOrigin) -> LoweredExpr {
        if statements.is_empty() && let Some(value) = value {
            return value;
        }
        let value_type = value.map_or(ValueType::Unit, |value| self.type_of(value));
        self.emit(Expression::Block { statements, value }, value_type, origin)
    }

    /// The parameters `parameters` of the closure at `site` with the `arguments` of a call, evaluated where the call stands. `None` after
    /// a diagnostic.
    pub(in crate::elaboration) fn closure_arguments(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, site: BodyExpressionId, parameters: &[BodyClosureParam], arguments: &[BodyExpressionId]) -> Option<Vec<InlinedArgument>> {
        let mut given = Vec::with_capacity(arguments.len());
        for (parameter, argument) in parameters.iter().zip(arguments) {
            self.closure_argument(scope, out, (site, parameter.pattern), *argument, &mut given)?;
        }
        Some(given)
    }

    /// The names of the parameter `pattern` of the closure at `site` with the `argument` it takes, added to `given`: a name, one that takes
    /// none, or an array pattern of nodes over an array of them (`|[a, b]| ddt(v(a, b))`). `None` after a diagnostic.
    fn closure_argument(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (site, pattern): (BodyExpressionId, PatternId), argument: BodyExpressionId, given: &mut Vec<InlinedArgument>) -> Option<()> {
        match self.state.design.pattern_node(pattern).kind.clone() {
            BodyPatternKind::Identifier { binding, sub: None, .. } => {
                let taken = self.typed_local(binding);
                given.push(self.inlined_argument(scope, out, "closure", (binding, taken), argument)?);
            }
            // a parameter with no name reads nothing, and its argument runs all the same
            BodyPatternKind::Wild if self.has_no_value(scope, argument) => {}
            BodyPatternKind::Wild => {
                let value = self.values().lower_expression(scope, argument)?;
                self.store_local(scope, out, "closure._".to_string(), value);
            }
            BodyPatternKind::Array(names) if self.values().stands_for_its_argument(scope, pattern, argument) => {
                let Some(elements) = self.values().written_elements(scope, argument) else {
                    given.extend(self.element_nodes(scope, &names, argument)?);
                    return Some(());
                };
                for (name, element) in names.into_iter().zip(elements) {
                    self.closure_argument(scope, out, (site, name), element, given)?;
                }
            }
            // any other pattern takes the argument apart, and each of its names is a local of its part (§1.6.11)
            _ => {
                let value = self.values().lower_expression(scope, argument)?;
                self.take_parameter_apart(scope, out, (site, pattern), value, given)?;
            }
        }
        Some(())
    }

    /// The names of the array pattern of `names` over the array of nodes `argument` names, each with its node; `_` takes none. `None`
    /// after a diagnostic.
    pub(in crate::elaboration) fn element_nodes(&mut self, scope: &ElaboratorScope, names: &[PatternId], argument: BodyExpressionId) -> Option<Vec<InlinedArgument>> {
        // an array of no node has no run of nodes in the body
        if names.is_empty() {
            return Some(Vec::new());
        }
        let mut array = self.named_place(scope, argument);
        while let Some(named) = self.referenced_array(scope, array).filter(|named| *named != array) {
            array = self.named_place(scope, named);
        }
        let nodes = self.node_array_terminals(scope, array)?;
        let named = names.iter().zip(nodes).filter_map(|(name, node)| match self.state.design.pattern_node(*name).kind {
            BodyPatternKind::Identifier { binding, .. } => Some(InlinedArgument::ElementNode { parameter: binding, node }),
            _ => None,
        });
        Some(named.collect())
    }

    /// The names of the parameter `pattern` of the closure at `site`, each a local of its part of `value`, added to `given`; their
    /// `let`s join `out`. `None` after a diagnostic.
    pub(in crate::elaboration) fn take_parameter_apart(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (site, pattern): (BodyExpressionId, PatternId), value: LoweredExpr, given: &mut Vec<InlinedArgument>) -> Option<()> {
        self.values().bind_pattern(scope, pattern, value, out)?;
        for name in self.state.design.pattern_bindings(pattern) {
            let Some(local) = scope.values.local_index.get(&name).copied() else {
                let node = self.state.design.expression_node(site);
                let (file, span) = (self.state.design.declaration_data(node.owner).file, node.span);
                self.broken_invariant(file, span, "a name of a closure parameter has no local");
                return None;
            };
            given.push(InlinedArgument::Value { parameter: name, local });
        }
        Some(())
    }

    /// Whether `argument` has no value to run: a function value called alone, a node, one that may be left out, an array of them.
    fn has_no_value(&mut self, scope: &ElaboratorScope, argument: BodyExpressionId) -> bool {
        self.is_emitting_callable(scope, argument) || self.analog().holds_site_callable(scope, argument) || self.typed(argument).is_some_and(|ty| self.analog().is_no_value_of_a_run(&ty) || self.values().value_type(&ty).is_none())
    }

    /// The parameter `parameter`, of the type `taken`, of the inlined body named `body_name` with the argument `argument`: a function
    /// value that emits or reaches an analog intrinsic, and the instance of a `count`, stand for themselves, a handle for its target, a `str` for its text, a range or an iterator for the chain written;
    /// any other is held by a local, whose `let` is appended to `out`. `None` after a diagnostic.
    pub(super) fn inlined_argument(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, body_name: &str, (parameter, taken): (DeclarationId, Option<CheckedType>), argument: BodyExpressionId) -> Option<InlinedArgument> {
        if let Some(instance) = self.analog().instance_receiver(scope, argument) {
            return Some(InlinedArgument::Instance { parameter, instance });
        }
        if self.holds_optional_node(taken.as_ref()) {
            return Some(self.analog().optional_argument(scope, parameter, argument));
        }
        // a parameter the body assigns holds a value of the run, never one source
        let is_assigned = self.state.types.is_assigned(parameter);
        if !is_assigned && let Some(callable) = self.emitting_callable(scope, out, argument) {
            return Some(InlinedArgument::Callable { parameter, callable });
        }
        if !is_assigned && self.analog().intrinsic_callable(scope, argument).is_some() {
            let (source, environment) = self.analog().callable_environment(scope, out, argument);
            return Some(InlinedArgument::Intrinsic { parameter, source, environment });
        }
        if self.state.types.handle(parameter) && matches!(taken, Some(CheckedType::Array(..))) {
            let target = self.held_array_reference(scope, out, argument)?;
            return Some(InlinedArgument::Handle { parameter, target });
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
        if !self.is_expanded_again(scope, parameter) && self.values().stands_for_sequence(scope, parameter, argument) {
            return Some(InlinedArgument::Sequence { parameter, source: argument });
        }
        let value = self.values().lower_expression(scope, argument)?;
        let name = format!("{body_name}.{}", self.parameter_name(parameter));
        Some(InlinedArgument::Value { parameter, local: self.store_local(scope, out, name, value) })
    }

    /// Whether the function of `parameter` is one whose recursion is being expanded: a level gives the parameter a value, for a chain
    /// that names the parameter of the level around it would stand for itself.
    fn is_expanded_again(&self, scope: &ElaboratorScope, parameter: DeclarationId) -> bool {
        let owner = self.state.design.declaration_data(parameter).parent;
        owner.is_some_and(|owner| scope.analog.expanding.iter().any(|open| open.is_of(owner)))
    }

    /// The name of `parameter` as written.
    pub(super) fn parameter_name(&self, parameter: DeclarationId) -> String {
        self.state.design.declaration_data(parameter).name.as_ref().map_or_else(String::new, |name| name.text.clone())
    }
}
