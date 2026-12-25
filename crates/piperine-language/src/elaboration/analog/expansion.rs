//! The names of a body that runs at elaboration: a `fn` that returns an `Event` (`functions/events.rs`, §13 rule 7), whose
//! parameters and `let`s stand for the expressions they hold, since the argument of an event binds no local. [`Environment`] is what
//! the names stand for at one point, for an event's body and for a function or a closure read later than it is bound
//! (`intrinsic_reach.rs`).

use super::AnalogLowering;
use std::collections::BTreeMap;

use piperine_ir::{ExpressionId as LoweredExpr, Terminal, TypeConstant};

use crate::elaboration::constants::Bindings;
use crate::elaboration::digital::event_values::EventSourceBinding;
use crate::elaboration::digital::references::{BoundReference, ReferenceName};
use crate::elaboration::elaborator::ElaboratorScope;
use crate::elaboration::digital::emitting_callables::{CapturedNames, EmittingCallable, InlinedArgument};
use crate::elaboration::structure::bundle_references::{BoundBundle, BundleName};
use crate::elaboration::value::operand_exits::HeldOperand;
use super::optional_nodes::OptionalNode;
use super::unroll::DEPTH;
use crate::msl::Span;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId};
use crate::types::CheckedType;

/// What the names of a scope stand for at one point.
#[derive(Clone)]
pub(in crate::elaboration) struct Environment {
    /// A parameter or a `let` of the body run at elaboration: the expression it holds.
    values: BTreeMap<DeclarationId, LoweredExpr>,
    /// The local that holds each name.
    locals: BTreeMap<DeclarationId, u32>,
    /// A `str` parameter: its text.
    texts: BTreeMap<DeclarationId, String>,
    /// A handle parameter: the caller's node.
    handles: BTreeMap<DeclarationId, BodyExpressionId>,
    /// A name of an array pattern: the node of the caller's array it stands for.
    element_nodes: BTreeMap<DeclarationId, Terminal>,
    /// A name of a carrier the run chose: the places it chose among.
    references: BTreeMap<ReferenceName, BoundReference>,
    /// The value of each index the run computed on the way to an array of carriers.
    array_indexes: BTreeMap<BodyExpressionId, LoweredExpr>,
    /// A name of a bundle: the place it stands for, or the one the run chose.
    bundles: BTreeMap<BundleName, BoundBundle>,
    /// A name that folds to a constant here: a loop variable, a parameter whose argument folds.
    unrolled: Bindings,
    /// A `let` or a parameter read as its source expression.
    sources: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The names each function or closure among them is read among.
    callable_environments: BTreeMap<DeclarationId, std::rc::Rc<CapturedNames>>,
    /// The number of the function value each name holds that a closure captured.
    callables: BTreeMap<DeclarationId, TypeConstant>,
    /// A name that stands for a function value that writes records.
    emitting: BTreeMap<DeclarationId, EmittingCallable>,
    /// A name that holds an event: its source and the environment of the point it was bound at.
    events: BTreeMap<DeclarationId, EventSourceBinding>,
    /// What each operand that ran already holds.
    held: BTreeMap<BodyExpressionId, HeldOperand>,
}

impl Environment {
    /// The environment `scope` has now.
    pub(in crate::elaboration) fn of(scope: &ElaboratorScope) -> Environment {
        Environment {
            values: scope.analog.values.clone(),
            locals: scope.values.local_index.clone(),
            texts: scope.digital.texts.clone(),
            handles: scope.digital.handles.clone(),
            element_nodes: scope.digital.element_nodes.clone(),
            references: scope.digital.references.clone(),
            array_indexes: scope.digital.array_indexes.clone(),
            bundles: scope.digital.bundles.clone(),
            unrolled: scope.values.unrolled.clone(),
            sources: scope.values.let_sources.clone(),
            callable_environments: scope.values.callable_environments.clone(),
            callables: scope.values.callables.clone(),
            emitting: scope.digital.emitting.clone(),
            events: scope.digital.event_sources.clone(),
            held: scope.values.held.clone(),
        }
    }

    /// Makes each of `names` stand in `scope` for what it stands for here: a value, a node or a function.
    pub(in crate::elaboration) fn carry(&self, names: &[DeclarationId], scope: &mut ElaboratorScope) {
        for name in names {
            if let Some(value) = self.values.get(name) {
                scope.analog.values.insert(*name, *value);
            }
            if let Some(handle) = self.handles.get(name) {
                scope.digital.handles.insert(*name, *handle);
            }
            if let Some(node) = self.element_nodes.get(name) {
                scope.digital.element_nodes.insert(*name, *node);
            }
            if let (Some(source), Some(environment)) = (self.sources.get(name), self.callable_environments.get(name)) {
                AnalogLowering::name_callable(scope, *name, *source, environment.clone());
            }
        }
    }

    /// Puts this environment back in `scope`.
    pub(in crate::elaboration) fn restore(self, scope: &mut ElaboratorScope) {
        scope.analog.values = self.values;
        scope.values.local_index = self.locals;
        scope.digital.texts = self.texts;
        scope.digital.handles = self.handles;
        scope.digital.element_nodes = self.element_nodes;
        scope.digital.references = self.references;
        scope.digital.array_indexes = self.array_indexes;
        scope.digital.bundles = self.bundles;
        scope.values.unrolled = self.unrolled;
        scope.values.let_sources = self.sources;
        scope.values.callable_environments = self.callable_environments;
        scope.values.callables = self.callables;
        scope.digital.emitting = self.emitting;
        scope.digital.event_sources = self.events;
        scope.values.held = self.held;
    }
}

/// One parameter of an expanded `fn`, evaluated where the call stands, before any parameter is rebound.
pub(in crate::elaboration) enum ExpansionArgument {
    /// A value, and the constant it folds to when it does.
    Value { param: DeclarationId, value: LoweredExpr, folded: Option<TypeConstant> },
    /// A `str`: its text.
    Text { param: DeclarationId, text: String },
    /// A handle: the caller's node.
    Handle { param: DeclarationId, target: BodyExpressionId },
    /// A node that may be left out, or a value with one in a part: what it is, or the choice of the run it is.
    HeldNodes(InlinedArgument),
    /// A bundle: what the caller's name of it stands for.
    Bundle { param: DeclarationId, bound: BoundBundle },
    /// A function or a closure that holds a site: the parameter stands for the caller's expression, which each call of it
    /// expands.
    Callable { param: DeclarationId, source: BodyExpressionId, environment: std::rc::Rc<CapturedNames> },
    /// An `Event`, alone or in an aggregate: the parameter stands for the caller's expression, read where the call stands.
    Event { param: DeclarationId, binding: EventSourceBinding },
}

impl ExpansionArgument {
    /// Binds the parameter in `scope`.
    pub(in crate::elaboration) fn bind(self, scope: &mut ElaboratorScope) {
        match self {
            ExpansionArgument::Value { param, value, folded } => {
                scope.analog.values.insert(param, value);
                match folded {
                    Some(constant) => scope.values.unrolled.bind(param, constant),
                    None => {
                        scope.values.unrolled.unbind(param);
                    }
                }
            }
            ExpansionArgument::Text { param, text } => {
                scope.digital.texts.insert(param, text);
            }
            ExpansionArgument::Handle { param, target } => {
                scope.digital.bundles.remove(&BundleName::Declared(param));
                scope.digital.references.remove(&ReferenceName::Declared(param));
                scope.digital.handles.insert(param, target);
            }
            ExpansionArgument::HeldNodes(argument) => argument.bind(scope),
            ExpansionArgument::Bundle { param, bound } => {
                scope.digital.handles.remove(&param);
                scope.digital.bundles.insert(BundleName::Declared(param), bound);
            }
            ExpansionArgument::Callable { param, source, environment } => AnalogLowering::name_callable(scope, param, source, environment),
            ExpansionArgument::Event { param, binding } => {
                scope.digital.event_sources.insert(param, binding);
            }
        }
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// Whether the call of `function` may be expanded one level deeper: a recursion is followed to 1 024 calls and
    /// while the decisions it hangs on fold (`E0126` naming the function otherwise, §3 rule 12).
    pub(in crate::elaboration) fn may_expand(&mut self, scope: &ElaboratorScope, function: DeclarationId, span: Span) -> bool {
        // the depth is the recursion's: a function that is not open is no part of it, however deep the calls around it
        if scope.analog.expanding.len() >= DEPTH && scope.analog.expanding.iter().any(|open| open.is_of(function)) {
            self.unfoldable_recursion(scope, function, span, "it is deeper than 1 024 calls");
            return false;
        }
        if scope.analog.expanding.iter().any(|open| open.hangs_on_unfolded(function, scope.values.decisions)) {
            self.unfoldable_recursion(scope, function, span, "a decision it hangs on does not fold");
            return false;
        }
        true
    }

    /// Each parameter of `parameters`, with the type it has in the instance called, and its argument, evaluated where the call stands and
    /// under the generic arguments there: a name of the callee's `T` is no name of the caller's. `None` after a diagnostic.
    pub(in crate::elaboration) fn expanded_arguments(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, parameters: &[(DeclarationId, Option<CheckedType>)], slots: &[Option<BodyExpressionId>]) -> Option<Vec<ExpansionArgument>> {
        let mut arguments = Vec::new();
        for (index, ((param, local), slot)) in parameters.iter().zip(slots).enumerate() {
            let argument = match (local.as_ref(), *slot) {
                (held, Some(arg)) if self.holds_optional_node(held) => ExpansionArgument::HeldNodes(self.optional_argument(scope, *param, arg)),
                (held, None) if self.is_optional_node(held) => ExpansionArgument::HeldNodes(OptionalNode::left_out(self.state.design, *param)),
                // a parameter left out is `Omittable::omitted()` of its type (§3.2.2)
                (_, None) => ExpansionArgument::Value { param: *param, value: self.values().lower_omitted(scope, call, index)?, folded: None },
                (Some(held), Some(arg)) if self.digital().holds_event(held) => ExpansionArgument::Event { param: *param, binding: self.digital().event_bound_here(scope, arg) },
                (_, Some(arg)) if self.intrinsic_callable(scope, arg).is_some() => {
                    let (source, environment) = self.held_callable(scope, arg);
                    ExpansionArgument::Callable { param: *param, source, environment }
                }
                (Some(CheckedType::Array(..)), Some(arg)) if self.state.types.handle(*param) => ExpansionArgument::Handle { param: *param, target: self.digital().array_reference(scope, arg)? },
                (_, Some(arg)) if self.state.types.handle(*param) => {
                    let target = self.functions().handle_argument_target(scope, arg);
                    match self.structure().bound_bundle(scope, target) {
                        Some(bound) => ExpansionArgument::Bundle { param: *param, bound },
                        None => ExpansionArgument::Handle { param: *param, target },
                    }
                }
                // a `str` chosen at run time is a value like any other: the index of its text
                (Some(CheckedType::Str), Some(arg)) if self.digital().is_text_known(scope, arg) => ExpansionArgument::Text { param: *param, text: self.digital().required_text(scope, arg)? },
                (_, Some(arg)) => {
                    let folded = self.fold_scalar(scope, arg);
                    ExpansionArgument::Value { param: *param, value: self.values().lower_expression(scope, arg)?, folded }
                }
            };
            arguments.push(argument);
        }
        Some(arguments)
    }

    /// The parameters among `children`, those of a function, each with its type under the generic arguments of the instance being lowered.
    pub(in crate::elaboration) fn typed_parameters(&self, children: &[DeclarationId]) -> Vec<(DeclarationId, Option<CheckedType>)> {
        let parameters = children.iter().copied().filter(|child| matches!(self.state.design.declaration_data(*child).kind, DeclarationKind::FnParam(_)));
        parameters.map(|parameter| (parameter, self.typed_local(parameter))).collect()
    }

    /// The constant `expr` folds to over the frame's params and the names an expansion has bound; `None` when it is no
    /// scalar constant here.
    pub(in crate::elaboration) fn fold_scalar(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<TypeConstant> {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        match self.state.constants.value(expr, &bindings) {
            Ok(constant @ (TypeConstant::Integer(_) | TypeConstant::Wide(_) | TypeConstant::Bool(_) | TypeConstant::Real(_))) => Some(constant),
            _ => None,
        }
    }
}
