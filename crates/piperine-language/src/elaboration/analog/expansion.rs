//! The names of a body that runs at elaboration: a `fn` that returns an `Event` (`functions/events.rs`, §13 rule 7), whose
//! parameters and `let`s stand for the expressions they hold, since the argument of an event binds no local. [`Environment`] is what
//! the names stand for at one point, for an event's body and for a function or a closure read later than it is bound
//! (`intrinsic_reach.rs`).

use super::AnalogLowering;
use std::collections::BTreeMap;

use piperine_ir::{TypeConstant, ExpressionId as LoweredExpr};

use crate::elaboration::constants::Bindings;
use crate::elaboration::elaborator::ElaboratorScope;
use super::unroll::DEPTH;
use crate::refusal::forms::StructureForm;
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
    /// A name that folds to a constant here: a loop variable, a parameter whose argument folds.
    unrolled: Bindings,
    /// A `let` or a parameter read as its source expression.
    sources: BTreeMap<DeclarationId, BodyExpressionId>,
    /// The names each function or closure among them is read among.
    callables: BTreeMap<DeclarationId, std::rc::Rc<Environment>>,
}

impl Environment {
    /// The environment `scope` has now.
    pub(in crate::elaboration) fn of(scope: &ElaboratorScope) -> Environment {
        Environment {
            values: scope.analog.values.clone(),
            locals: scope.values.local_index.clone(),
            texts: scope.digital.texts.clone(),
            handles: scope.digital.handles.clone(),
            unrolled: scope.values.unrolled.clone(),
            sources: scope.values.let_sources.clone(),
            callables: scope.values.callables.clone(),
        }
    }

    /// Puts this environment back in `scope`.
    pub(in crate::elaboration) fn restore(self, scope: &mut ElaboratorScope) {
        scope.analog.values = self.values;
        scope.values.local_index = self.locals;
        scope.digital.texts = self.texts;
        scope.digital.handles = self.handles;
        scope.values.unrolled = self.unrolled;
        scope.values.let_sources = self.sources;
        scope.values.callables = self.callables;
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
    /// A function or a closure that holds a site: the parameter stands for the caller's expression, which each call of it
    /// expands.
    Callable { param: DeclarationId, source: BodyExpressionId, environment: std::rc::Rc<Environment> },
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
                scope.digital.handles.insert(param, target);
            }
            ExpansionArgument::Callable { param, source, environment } => AnalogLowering::name_callable(scope, param, source, environment),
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

    /// Each parameter of `function` with its argument evaluated where the call stands. `None` after a diagnostic.
    pub(in crate::elaboration) fn expanded_arguments(&mut self, scope: &mut ElaboratorScope, call: BodyExpressionId, children: &[DeclarationId], slots: &[Option<BodyExpressionId>]) -> Option<Vec<ExpansionArgument>> {
        let params: Vec<DeclarationId> = children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::FnParam(_))).collect();
        let mut arguments = Vec::new();
        for (index, (param, slot)) in params.iter().zip(slots).enumerate() {
            let local = self.typed_local(*param);
            let argument = match (local.as_ref(), *slot) {
                // a parameter left out is `Omittable::omitted()` of its type (§3.2.2)
                (_, None) => ExpansionArgument::Value { param: *param, value: self.values().lower_omitted(scope, call, index)?, folded: None },
                (_, Some(arg)) if self.intrinsic_callable(scope, arg).is_some() => ExpansionArgument::Callable { param: *param, source: arg, environment: std::rc::Rc::new(Environment::of(scope)) },
                (_, Some(arg)) if self.state.types.handle(*param) => ExpansionArgument::Handle { param: *param, target: self.functions().handle_argument_target(scope, arg) },
                (Some(CheckedType::Str), Some(arg)) => match self.digital().text_of(scope, arg) {
                    Some(text) => ExpansionArgument::Text { param: *param, text },
                    None => {
                        self.elaboration.refuse(scope.values.file, self.state.design.expression_node(arg).span, StructureForm::StrThatIsNotTextAfterExpansion);
                        return None;
                    }
                },
                (_, Some(arg)) => {
                    let folded = self.fold_scalar(scope, arg);
                    ExpansionArgument::Value { param: *param, value: self.values().lower_expression(scope, arg)?, folded }
                }
            };
            arguments.push(argument);
        }
        Some(arguments)
    }

    /// The constant `expr` folds to over the frame's params and the names an expansion has bound; `None` when it is no
    /// scalar constant here.
    pub(super) fn fold_scalar(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<TypeConstant> {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        match self.state.constants.value(expr, &bindings) {
            Ok(constant @ (TypeConstant::Integer(_) | TypeConstant::Bool(_) | TypeConstant::Real(_))) => Some(constant),
            _ => None,
        }
    }
}
