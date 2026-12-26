//! A node a function may be left without (§3.2.8): a parameter, a `let` or a part of type `H?`. A run holds no node, so whether
//! one is given is known where the code is lowered. A name of one stands for its value in the bindings every fold reads
//! ([`Bindings::bind_nodes`](crate::elaboration::constants::Bindings::bind_nodes)); a pattern over it is decided here, so only the
//! arm it takes is lowered, and a name a pattern binds to the node is a handle of it. A probe of one left out is the probe against
//! ground, as that of a second node not written is (§14.1). One only the run chooses (`if k > 0.5 { b } else { None }`) stands for the
//! choice, which a probe dispatches on (`node_choice.rs`) and everything else refuses (`E0133`).

use piperine_ir::Terminal;

use super::AnalogLowering;
use crate::elaboration::constants::{ArmValue, CompositeKind, ConstFault, ConstTree};
use crate::elaboration::digital::emitting_callables::InlinedArgument;
use crate::elaboration::elaborator::{Elaboration, ElaboratorScope};
use crate::elaboration::value::ValueLowering;
use crate::msl::Diagnostic;
use crate::pom::{BodyArm, BodyExpressionId, BodyExpressionKind, DeclarationId, Design, PatternId, PomResolution};
use crate::types::{CheckedType, GenericValue};

/// What an optional node is where it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum OptionalNode {
    /// The node this expression names.
    Given(BodyExpressionId),
    /// None.
    LeftOut,
}

impl OptionalNode {
    /// The optional node the folded value `tree` is; `None` for a value of another form.
    fn of(tree: &ConstTree) -> Option<OptionalNode> {
        match tree.as_optional()? {
            Some(payload) => payload.as_node().map(OptionalNode::Given),
            None => Some(OptionalNode::LeftOut),
        }
    }

    /// The parameter `parameter` of a call that leaves it out.
    pub(in crate::elaboration) fn left_out(design: &Design, parameter: DeclarationId) -> InlinedArgument {
        InlinedArgument::HeldNodes { parameter, value: ConstTree::optional(design, None) }
    }
}

impl Elaboration<'_, '_> {
    /// Whether `ty` is the type of a node, or of a reference to a carrier, that may be left out.
    pub(in crate::elaboration) fn is_optional_node(&self, ty: Option<&CheckedType>) -> bool {
        ty.and_then(|ty| ty.optional_payload(self.state.design)).is_some_and(|payload| matches!(payload, CheckedType::Carrier { .. } | CheckedType::Node(_) | CheckedType::AnyNode))
    }

    /// Whether a value of type `ty` is an enum that holds a node (`Electrical?`, a `Result` of one), or has one in a part.
    pub(in crate::elaboration) fn holds_optional_node(&self, ty: Option<&CheckedType>) -> bool {
        match ty {
            Some(CheckedType::Tuple(parts)) => parts.iter().any(|part| self.holds_optional_node(Some(part))),
            Some(CheckedType::Array(element, _)) => self.holds_optional_node(Some(element)),
            Some(CheckedType::Struct(nominal)) => nominal.arguments.iter().any(|argument| matches!(argument, GenericValue::Type(held) if self.holds_optional_node(Some(held)))),
            Some(CheckedType::Enum(nominal)) => self.is_optional_node(ty) || nominal.arguments.iter().any(|argument| matches!(argument, GenericValue::Type(held) if matches!(held, CheckedType::Node(_) | CheckedType::AnyNode) || self.holds_optional_node(Some(held)))),
            _ => false,
        }
    }
}

impl ValueLowering<'_, '_, '_> {
    /// Whether `expr` is a name bound to a value with a node in a part.
    pub(in crate::elaboration) fn names_held_nodes(&self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(expr).kind else { return false };
        matches!(self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Declaration(name)) if scope.values.unrolled.holds_nodes(name))
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// The optional node `expr` is in `scope`, or why no fold gives it.
    pub(in crate::elaboration) fn optional_node(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Result<OptionalNode, ConstFault> {
        let expr = self.named_place(scope, expr);
        // the name stands for a choice of the run
        if let Some(bound) = self.bound_node(scope, expr) {
            return self.optional_node(scope, bound);
        }
        let tree = self.held_nodes(scope, expr)?;
        OptionalNode::of(&tree).ok_or_else(|| ConstFault::internal(expr, "an optional node folded to a value that is none"))
    }

    /// The value of `expr`, one with a node in a part, each node of it the one its name stands for in `scope`; or why it does not fold.
    fn held_nodes(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Result<ConstTree, ConstFault> {
        let bindings = self.scope_bindings(scope);
        let tree = self.state.constants.value_with_nodes(expr, &bindings)?;
        self.with_targets(scope, tree).ok_or_else(|| ConstFault::Dynamic { expression: expr, what: "a field of a bundle a function names".to_string() })
    }

    /// `tree` with each node of it the one its name stands for in `scope`: the name may be bound again before the value is read.
    /// `None` when no expression names one of them.
    fn with_targets(&mut self, scope: &ElaboratorScope, tree: ConstTree) -> Option<ConstTree> {
        match tree {
            ConstTree::Composite { kind: CompositeKind::Node(_), .. } => {
                let node = self.node_of_value(scope, &tree).filter(|node| node.place.is_none())?;
                Some(ConstTree::node(self.functions().handle_argument_target(scope, node.expression)))
            }
            ConstTree::Composite { kind, parts } => Some(ConstTree::Composite { kind, parts: parts.into_iter().map(|part| self.with_targets(scope, part)).collect::<Option<_>>()? }),
            scalar => Some(scalar),
        }
    }

    /// `name`, whose type holds an optional node, with `source`: the value it folds to, or `source` itself where the run chooses it,
    /// which every read of the name but a probe refuses. A fold that panics is reported here (`E0104`).
    pub(in crate::elaboration) fn optional_argument(&mut self, scope: &ElaboratorScope, name: DeclarationId, source: BodyExpressionId) -> InlinedArgument {
        let source = self.named_place(scope, source);
        // a node written for the parameter is given (§3.2.8)
        if !self.holds_optional_node(self.typed(source).as_ref()) {
            let node = self.functions().handle_argument_target(scope, source);
            return InlinedArgument::HeldNodes { parameter: name, value: ConstTree::optional(self.state.design, Some(ConstTree::node(node))) };
        }
        if let Some(bound) = self.bound_node(scope, source) {
            return self.optional_argument(scope, name, bound);
        }
        match self.held_nodes(scope, source) {
            Ok(value) => return InlinedArgument::HeldNodes { parameter: name, value },
            Err(fault @ ConstFault::Panic { .. }) => self.refuse_unknown_node(source, &fault),
            Err(_) => {}
        }
        InlinedArgument::Handle { parameter: name, target: source }
    }

    /// The terminal the optional node `expr` is: that of the node given, ground for one left out. `None` after a diagnostic.
    pub(super) fn optional_terminal(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<Terminal> {
        match self.optional_node(scope, expr) {
            Ok(OptionalNode::Given(node)) => self.lower_terminal(scope, node),
            Ok(OptionalNode::LeftOut) => Some(Terminal::Ground),
            Err(fault) => {
                self.refuse_unknown_node(expr, &fault);
                None
            }
        }
    }

    /// Refuses the read of `expr`, a value with an optional node in a part, that `fault` keeps from folding: what panics is `E0104`,
    /// an optional node the run chooses `E0133`, and a value of the run beside the node `E0112`.
    pub(in crate::elaboration) fn refuse_unknown_node(&mut self, expr: BodyExpressionId, fault: &ConstFault) {
        if matches!(fault, ConstFault::Panic { .. } | ConstFault::Internal { .. }) {
            self.const_fault(fault, "a node that may be left out");
            return;
        }
        let (held, span) = (self.typed(expr), self.state.design.expression_node(expr).span);
        // the file of the expression, not of the body that reads it: a method of `std` reads the value the author wrote
        let file = self.state.design.declaration_data(self.state.design.expression_node(expr).owner).file;
        if !self.is_optional_node(held.as_ref()) {
            self.refuse_type_with_no_value(file, span, held.as_ref());
            return;
        }
        let message = "whether this node is given does not fold at elaboration: a node is hardware, chosen at elaboration or named (§1.4.7)".to_string();
        self.report(file, Diagnostic::new("E0133", message, span, "a node chosen at run time"));
    }

    /// What the names of `pattern` hold when it matches `source`, a value with an optional node in a part: `Some(None)` when it does
    /// not match, `None` after a diagnostic.
    fn matched_nodes(&mut self, scope: &ElaboratorScope, pattern: PatternId, source: BodyExpressionId) -> Option<Option<Vec<(DeclarationId, ArmValue)>>> {
        let source = self.named_place(scope, source);
        if let Some(bound) = self.bound_node(scope, source) {
            return self.matched_nodes(scope, pattern, bound);
        }
        let bindings = self.scope_bindings(scope);
        // what is matched is known, or refused, before the pattern reads it
        if let Err(fault) = self.state.constants.value_with_nodes(source, &bindings) {
            self.refuse_unknown_node(source, &fault);
            return None;
        }
        match self.state.constants.naming_nodes(|constants| constants.taken_let(pattern, source, &bindings)) {
            Some(taken) => Some((taken.position == 0).then_some(taken.names)),
            None => {
                self.internal_error("a pattern over a value that folds did not");
                None
            }
        }
    }

    /// Whether `pattern` holds for `source`, a value with an optional node in a part; `None` for one that does not fold, which is refused
    /// where it is matched.
    pub(in crate::elaboration) fn holds_for(&mut self, scope: &ElaboratorScope, pattern: PatternId, source: BodyExpressionId) -> Option<bool> {
        let source = self.named_place(scope, source);
        let bindings = self.scope_bindings(scope);
        self.state.constants.naming_nodes(|constants| constants.taken_let(pattern, source, &bindings)).map(|taken| taken.position == 0)
    }

    /// Whether `pattern` holds for `source`, a value with an optional node in a part, its names bound in `scope` when it does.
    /// `None` after a diagnostic.
    pub(in crate::elaboration) fn bind_matched(&mut self, scope: &mut ElaboratorScope, pattern: PatternId, source: BodyExpressionId) -> Option<bool> {
        let Some(names) = self.matched_nodes(scope, pattern, source)? else { return Some(false) };
        let mut values = Vec::new();
        for (name, value) in names {
            let node = match &value {
                ArmValue::Constant(tree) => self.node_argument(scope, name, tree),
                ArmValue::Text(_) => None,
            };
            match node {
                Some(argument) => argument.bind(scope),
                None => values.push((name, value)),
            }
        }
        if !values.is_empty() {
            self.structure().arm_with_names(source, 0, values).enter(scope);
        }
        Some(true)
    }

    /// `name` with the folded value `tree`, when it is a node or holds one.
    fn node_argument(&mut self, scope: &ElaboratorScope, name: DeclarationId, tree: &ConstTree) -> Option<InlinedArgument> {
        if let Some(node) = tree.as_node() {
            return Some(InlinedArgument::Handle { parameter: name, target: self.functions().handle_argument_target(scope, node) });
        }
        if !self.holds_optional_node(self.typed_local(name).as_ref()) {
            return None;
        }
        self.with_targets(scope, tree.clone()).map(|value| InlinedArgument::HeldNodes { parameter: name, value })
    }

    /// Of the `arms` of a `match` over `scrutinee`, those the run may take: over a value with an optional node in a part, the arms
    /// whose pattern holds, up to the first with no guard; else all of them. `None` after a diagnostic.
    pub(in crate::elaboration) fn reachable_arms(&mut self, scope: &ElaboratorScope, scrutinee: BodyExpressionId, arms: &[BodyArm]) -> Option<Vec<BodyArm>> {
        if !self.holds_optional_node(self.typed(scrutinee).as_ref()) {
            return Some(arms.to_vec());
        }
        let mut reachable = Vec::new();
        for arm in arms {
            if self.matched_nodes(scope, arm.pattern, scrutinee)?.is_none() {
                continue;
            }
            reachable.push(arm.clone());
            if arm.guard.is_none() {
                break;
            }
        }
        Some(reachable)
    }

    /// Whether an optional node decides what `expr` gives: `unwrap` and the methods that give a node of one, `?` of one, and a choice by
    /// a pattern over one.
    pub(super) fn reads_an_optional(&self, expr: BodyExpressionId) -> bool {
        let design = self.state.design;
        let read = match &design.expression_node(expr).kind {
            BodyExpressionKind::MethodCall { receiver, .. } => *receiver,
            BodyExpressionKind::Try(operand) => *operand,
            BodyExpressionKind::Match { scrutinee, .. } => *scrutinee,
            BodyExpressionKind::If { condition, .. } => match &design.expression_node(self.state.design.inside_parentheses(*condition)).kind {
                BodyExpressionKind::Let { expression, .. } => *expression,
                _ => return false,
            },
            _ => return false,
        };
        self.holds_optional_node(self.typed(read).as_ref())
    }

    /// What the name of a `let` of a node given `source` stands for: the node `source` names, found now where an optional one decides
    /// it, for its name may be bound again where the node is read. `None` after a diagnostic.
    pub(in crate::elaboration) fn node_bound_to(&mut self, scope: &ElaboratorScope, source: BodyExpressionId) -> Option<BodyExpressionId> {
        let named = self.state.design.inside_parentheses(source);
        if self.reads_an_optional(named) {
            match self.folded_node(scope, named) {
                Some(Some(node)) if node.place.is_none() => return Some(self.functions().handle_argument_target(scope, node.expression)),
                Some(None) if self.refuse_panic(scope, named) => return None,
                _ => {}
            }
        }
        Some(self.digital().returned_argument(source).unwrap_or(source))
    }

    /// The node the optional one `expr` holds, for its `unwrap`. `None` after a diagnostic, `E0104` for one left out.
    pub(in crate::elaboration) fn unwrapped_node(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> Option<BodyExpressionId> {
        let fault = match self.optional_node(scope, expr) {
            Ok(OptionalNode::Given(node)) => return Some(node),
            Ok(OptionalNode::LeftOut) => ConstFault::Panic { expression: expr, what: ConstFault::UNWRAPPED_NONE.to_string() },
            Err(fault) => fault,
        };
        self.refuse_unknown_node(expr, &fault);
        None
    }

    /// Reports `E0104` when the node `expr` gives is that of an optional one left out (`unwrap`): whether it does.
    pub(super) fn refuse_panic(&mut self, scope: &ElaboratorScope, expr: BodyExpressionId) -> bool {
        let bindings = self.scope_bindings(scope);
        match self.state.constants.value_with_nodes(expr, &bindings) {
            Err(fault @ ConstFault::Panic { .. }) => {
                self.const_fault(&fault, "a node");
                true
            }
            _ => false,
        }
    }
}
