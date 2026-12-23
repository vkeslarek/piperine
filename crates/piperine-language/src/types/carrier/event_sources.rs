//! [`EventSources`]: which calls place a `cross` or an `at` (Part IV §13 rule 10). One written stands where it is; one in the body of
//! a `fn` whose result is an `Event` is placed where that `fn` is called, so a call of the `fn` is a placement of it.

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, Design, LanguageItem, PomResolution};
use crate::types::Callee;

/// A reader of the calls of a design that place an event source.
pub(crate) struct EventSources<'a, 'd> {
    /// The design the calls are read in.
    design: &'d Design,
    /// The callee the check recorded for each call so far.
    callees: &'a BTreeMap<BodyExpressionId, Callee>,
}

/// What a call reaches.
enum ReachedCallee {
    /// A `cross` or an `at`.
    Source,
    /// A function of the design, by its declaration.
    Function(DeclarationId),
}

impl<'a, 'd> EventSources<'a, 'd> {
    /// A reader over `design` and the callees recorded for its calls.
    pub(in crate::types) fn new(design: &'d Design, callees: &'a BTreeMap<BodyExpressionId, Callee>) -> Self {
        EventSources { design, callees }
    }

    /// Whether the call `call` places an event source: a `cross` or an `at`, or a function whose body reaches one.
    pub(crate) fn places(&self, call: BodyExpressionId) -> bool {
        let mut entered = BTreeSet::new();
        let mut pending = vec![call];
        while let Some(at) = pending.pop() {
            let function = match self.reached(at) {
                Some(ReachedCallee::Source) => return true,
                Some(ReachedCallee::Function(function)) => function,
                None => continue,
            };
            if entered.insert(function)
                && let DeclarationKind::Fn(data) = &self.design.declaration_data(function).kind
                && let Some(body) = &data.body
            {
                let roots = BodyWalk::new(self.design).block_expressions(body);
                pending.extend(roots.into_iter().flat_map(|root| self.outside_closures(root)));
            }
        }
        false
    }

    /// The calls written in `root`, itself included, that place an event source; those in a closure stand in the closure.
    pub(in crate::types) fn placed_in(&self, root: BodyExpressionId) -> Vec<BodyExpressionId> {
        self.outside_closures(root).into_iter().filter(|call| self.places(*call)).collect()
    }

    /// `root` and every expression under it, without entering a closure.
    fn outside_closures(&self, root: BodyExpressionId) -> Vec<BodyExpressionId> {
        let mut found = Vec::new();
        let mut pending = vec![root];
        while let Some(at) = pending.pop() {
            let kind = &self.design.expression_node(at).kind;
            if !matches!(kind, BodyExpressionKind::Closure { .. }) {
                found.push(at);
                pending.extend(BodyWalk::new(self.design).expression_children(kind));
            }
        }
        found
    }

    /// What the call `call` reaches: the callee the check recorded, or, in a body it has not typed yet, the one its name
    /// resolves to. `None` for any other callee, and for an expression that is no call.
    fn reached(&self, call: BodyExpressionId) -> Option<ReachedCallee> {
        match self.callees.get(&call) {
            Some(Callee::Core(LanguageItem::Cross | LanguageItem::At)) => return Some(ReachedCallee::Source),
            Some(Callee::Function(function) | Callee::Method(function)) => return Some(ReachedCallee::Function(*function)),
            Some(Callee::Core(_) | Callee::Module(_) | Callee::Bound { .. }) => return None,
            None => {}
        }
        let BodyExpressionKind::Call { callee, .. } = &self.design.expression_node(call).kind else { return None };
        let BodyExpressionKind::Path(path) = &self.design.expression_node(*callee).kind else { return None };
        let resolution = self.design.path_node(*path).segments.last()?.resolution;
        match (self.design.language_items().core_module(resolution), resolution) {
            (Some(LanguageItem::Cross | LanguageItem::At), _) => Some(ReachedCallee::Source),
            (None, PomResolution::Declaration(function)) if matches!(self.design.declaration_data(function).kind, DeclarationKind::Fn(_)) => Some(ReachedCallee::Function(function)),
            _ => None,
        }
    }
}
