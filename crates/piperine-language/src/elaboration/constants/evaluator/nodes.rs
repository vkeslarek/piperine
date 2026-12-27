//! Nodes in a fold (§3.1.5, §3.2.8): a run holds no node, so what names one, and whether an optional one is given, is known at
//! elaboration alone. Where the caller asks for it ([`ConstEval::naming_nodes`]), a name of hardware (a node, a carrier, a bundle, an
//! array of them) is the constant [`CompositeKind::Node`] that holds the expression naming it, and what chooses one folds by the rules
//! any value folds by: `if` and `match`, blocks, `let`s and `return`s, the functions called, the patterns and methods of `Option`, `?`.
//!
//! What such a fold does not know (a probe, a param nothing binds) it carries as the presence probe does (`presence.rs`): a `let` or an
//! argument that has no value is a fault where it is read, and nowhere else. A choice that reads one does not fold.

use piperine_ir::{AggregateId, TypeConstant};

use super::composite::{CompositeKind, ConstTree};
use super::{Bindings, ConstEval, ConstFault};
use super::presence::PresenceProbe;
use crate::pom::{BodyExpressionId, BodyExpressionKind, CallClass, DeclarationId};
use crate::types::{Callee, CheckedType};

impl ConstTree {
    /// The node `expression` names.
    pub(in crate::elaboration) fn node(expression: BodyExpressionId) -> ConstTree {
        ConstTree::Composite { kind: CompositeKind::Node(expression), parts: Vec::new() }
    }

    /// The expression that names the node this is; `None` for any other value, and for a node read of a bundle a function names, which
    /// no expression names outside it.
    pub(in crate::elaboration) fn as_node(&self) -> Option<BodyExpressionId> {
        match self {
            ConstTree::Composite { kind: CompositeKind::Node(expression), parts } if parts.is_empty() => Some(*expression),
            _ => None,
        }
    }

    /// What a value of the library's enum `Option` holds: the payload of `Some`, or nothing. `None` for a value of another form.
    pub(in crate::elaboration) fn as_optional(&self) -> Option<Option<&ConstTree>> {
        match self {
            ConstTree::Composite { kind: CompositeKind::Variant(_), parts } => Some(parts.first()),
            _ => None,
        }
    }
}

impl Bindings {
    /// The handle a value with a node in a part is bound under: it is no entry of the IR's arena, which holds no node, and every read
    /// takes the value from its tree.
    const NODE_VALUE: TypeConstant = TypeConstant::Aggregate(AggregateId(u32::MAX));

    /// Binds `name` to `tree`, a value with a node in a part.
    pub(in crate::elaboration) fn bind_nodes(&mut self, name: DeclarationId, tree: ConstTree) {
        self.bind_composite(name, Self::NODE_VALUE, tree);
    }

    /// Whether `name` is bound to a value with a node in a part.
    pub(in crate::elaboration) fn holds_nodes(&self, name: DeclarationId) -> bool {
        self.get(name) == Some(Self::NODE_VALUE)
    }
}

impl ConstEval<'_, '_> {
    /// What `evaluate` gives where a name of hardware is the constant of it.
    pub(in crate::elaboration) fn naming_nodes<T>(&mut self, evaluate: impl FnOnce(&mut Self) -> T) -> T {
        self.probed(PresenceProbe::naming_nodes(), evaluate)
    }

    /// What `evaluate` gives where a param nothing binds is an unknown that only a read of it as a value refuses, and a local of a body
    /// is what its `let` gives it.
    pub(in crate::elaboration) fn past_unbound<T>(&mut self, evaluate: impl FnOnce(&mut Self) -> T) -> T {
        self.probed(PresenceProbe::default(), evaluate)
    }

    /// What `evaluate` gives while `probe` runs.
    fn probed<T>(&mut self, probe: PresenceProbe, evaluate: impl FnOnce(&mut Self) -> T) -> T {
        let outer = self.probe.replace(probe);
        let found = evaluate(self);
        self.probe = outer;
        found
    }

    /// The value of `expr` over `bindings`, the nodes in it named, with the locals its own.
    pub(in crate::elaboration) fn value_with_nodes(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<ConstTree, ConstFault> {
        let outer = std::mem::take(&mut self.locals);
        let value = self.naming_nodes(|this| {
            let asked = this.typed(expr).filter(|ty| matches!(ty, CheckedType::Array(..)));
            this.probe.iter_mut().for_each(|probe| probe.reference = asked.clone());
            this.hold_what_it_writes(expr, bindings);
            let tree = this.tree(expr, bindings)?;
            this.all_known(&tree).map(|()| tree)
        });
        self.locals = outer;
        self.leaving = None;
        value
    }

    /// The fault of the first unknown part of `tree`, when it has one.
    pub(super) fn all_known(&self, tree: &ConstTree) -> Result<(), ConstFault> {
        match tree {
            ConstTree::Scalar(value) => self.unknown_of(*value).map_or(Ok(()), |fault| Err(fault.clone())),
            ConstTree::Composite { parts, .. } => parts.iter().try_for_each(|part| self.all_known(part)),
        }
    }

    /// The hardware `expr` names, where the evaluation names it. A field or an element of what a local or a choice stands for keeps that
    /// as its one part. `None` for a value, and for what gives hardware once it is run: a choice, a block, a call, a local.
    pub(super) fn named_node(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        if !self.names_nodes() || !self.typed(expr).is_some_and(|ty| self.is_hardware(&ty) || self.is_asked_as_a_reference(expr, &ty)) {
            return None;
        }
        let bundle = match &self.design.expression_node(expr).kind {
            BodyExpressionKind::Path(_) if self.held_name(expr, bindings) => return None,
            BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. } => match self.chain_bundle(expr, bindings)? {
                Ok(bundle) => bundle,
                Err(fault) => return Some(Err(fault)),
            },
            BodyExpressionKind::Call { class: CallClass::Instance { .. }, .. } => None,
            BodyExpressionKind::Call { .. } if !matches!(self.types.callee(expr), Some(Callee::Module(_))) => return None,
            BodyExpressionKind::Parenthesized(_) | BodyExpressionKind::If { .. } | BodyExpressionKind::Match { .. } | BodyExpressionKind::Block(_) | BodyExpressionKind::Loop { .. } | BodyExpressionKind::Try(_) | BodyExpressionKind::MethodCall { .. } => return None,
            _ => None,
        };
        Some(Ok(self.make(CompositeKind::Node(expr), bundle.into_iter().collect())))
    }

    /// What the chain of fields and indexes `expr` starts at, when a local or an expression that is run gives it, else nothing: the whole
    /// chain names the hardware. `None` when it starts at a local that is no hardware (a tuple of nodes), a part of which is read.
    fn chain_bundle(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<Result<Option<TypeConstant>, ConstFault>> {
        let start = self.design.bundle_chain_start(expr);
        if self.held_name(start, bindings) {
            let held = self.fold(start, bindings);
            let is_node = |held: &TypeConstant| self.composite_of(*held).is_some_and(|composite| matches!(composite.kind, CompositeKind::Node(_)));
            return held.as_ref().map_or(true, is_node).then_some(held.map(Some));
        }
        let is_run = !matches!(self.design.expression_node(start).kind, BodyExpressionKind::Path(_)) && self.typed(start).is_some_and(|ty| self.is_bundle(&ty));
        Some(if is_run { self.fold(start, bindings).map(Some) } else { Ok(None) })
    }

    /// Whether `expr` is a name the evaluation holds a value of.
    fn held_name(&self, expr: BodyExpressionId, bindings: &Bindings) -> bool {
        self.design.path_declaration(expr).is_some_and(|name| self.locals.contains_key(&name) || bindings.get(name).is_some())
    }

    /// Whether `expr`, whose type is `ty`, names the array of carriers the evaluation is asked for: the check gives it the type a read of
    /// it has, for whoever takes a reference keeps the reference.
    fn is_asked_as_a_reference(&self, expr: BodyExpressionId, ty: &CheckedType) -> bool {
        let names = matches!(self.design.expression_node(expr).kind, BodyExpressionKind::Path(_) | BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. });
        names && self.probe.as_ref().is_some_and(|probe| probe.reference.as_ref() == Some(ty))
    }

    /// Whether a value of type `ty` is hardware: a node, a carrier, a bundle, or an array of one.
    fn is_hardware(&self, ty: &CheckedType) -> bool {
        match ty {
            CheckedType::Node(_) | CheckedType::AnyNode | CheckedType::Carrier { .. } => true,
            CheckedType::Array(element, _) => self.is_hardware(element),
            _ => self.is_bundle(ty),
        }
    }

    /// Whether `ty` is a bundle.
    fn is_bundle(&self, ty: &CheckedType) -> bool {
        matches!(ty, CheckedType::Struct(nominal) if self.design.is_bundle_struct(nominal.declaration))
    }
}
