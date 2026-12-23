//! [`EventSources`]: which calls give a `cross` or an `at` (Part IV §13 rule 10). One written stands where it is; one in the body of
//! a `fn` whose result is an `Event` stands where that `fn` is called. An `at` is an instance, so a call that gives one places it; a
//! `cross` is a function over a carrier and places nothing (§14 rule 3a). A call through a
//! bound runs the function of the instance: the check asks whether any of them gives one, and the elaborator judges the one it is
//! (`elaboration/functions/call_graph.rs`).

use std::collections::{BTreeMap, BTreeSet};

use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyWalk, DeclarationId, DeclarationKind, Design, LanguageItem, PomResolution};
use crate::types::Callee;

/// A reader of the calls of a design that give an event source.
pub(crate) struct EventSources<'a, 'd> {
    /// The design the calls are read in.
    design: &'d Design,
    /// The callee the check recorded for each call so far.
    callees: &'a BTreeMap<BodyExpressionId, Callee>,
}

/// What a call reaches.
enum ReachedCallee {
    /// A `cross` or an `at`.
    Source(LanguageItem),
    /// A function of the design, by its declaration.
    Function(DeclarationId),
}

impl<'a, 'd> EventSources<'a, 'd> {
    /// A reader over `design` and the callees recorded for its calls.
    pub(in crate::types) fn new(design: &'d Design, callees: &'a BTreeMap<BodyExpressionId, Callee>) -> Self {
        EventSources { design, callees }
    }

    /// Whether the call `call` places an `at` whatever its instance is: it is one, or a function whose body reaches one.
    fn places(&self, call: BodyExpressionId) -> bool {
        self.reaches_source(call, &[LanguageItem::At], false)
    }

    /// Whether the call `call` gives a `cross` or an `at` in some instance: it is one, or a function whose body reaches one, a call the
    /// instance dispatches standing for every function of its name an `impl` or a trait writes.
    pub(crate) fn may_give(&self, call: BodyExpressionId) -> bool {
        self.reaches_source(call, &[LanguageItem::Cross, LanguageItem::At], true)
    }

    /// Whether `call` reaches one of `sources`, following what an instance dispatches when `dispatched`.
    fn reaches_source(&self, call: BodyExpressionId, sources: &[LanguageItem], dispatched: bool) -> bool {
        let mut entered = BTreeSet::new();
        let mut pending = vec![call];
        while let Some(at) = pending.pop() {
            let mut functions = match self.reached(at) {
                Some(ReachedCallee::Source(item)) if sources.contains(&item) => return true,
                Some(ReachedCallee::Function(function)) => vec![function],
                Some(ReachedCallee::Source(_)) | None => Vec::new(),
            };
            if dispatched {
                functions.extend(self.dispatched_name(at).into_iter().flat_map(|name| self.trait_functions_named(name)));
            }
            for function in functions {
                if entered.insert(function)
                    && let DeclarationKind::Fn(data) = &self.design.declaration_data(function).kind
                    && let Some(body) = &data.body
                {
                    let roots = BodyWalk::new(self.design).block_expressions(body);
                    pending.extend(roots.into_iter().flat_map(|root| self.outside_closures(root)));
                }
            }
        }
        false
    }

    /// The name of the function the instance chooses for the call `call`: one through a bound, one of a trait with no body of its own,
    /// or a method call the check has not typed yet. `None` for any other expression.
    fn dispatched_name(&self, call: BodyExpressionId) -> Option<&'d str> {
        let named = match self.callees.get(&call) {
            Some(Callee::Bound { item }) => *item,
            Some(Callee::Function(function)) if matches!(&self.design.declaration_data(*function).kind, DeclarationKind::Fn(data) if data.body.is_none()) => *function,
            None => match &self.design.expression_node(call).kind {
                BodyExpressionKind::MethodCall { method, .. } => return Some(method.text.as_str()),
                _ => return None,
            },
            Some(_) => return None,
        };
        self.design.declaration_data(named).name.as_ref().map(|name| name.text.as_str())
    }

    /// The functions named `name` that the `impl`s and the traits of the design write.
    fn trait_functions_named(&self, name: &str) -> Vec<DeclarationId> {
        (0..self.design.declaration_count() as u32)
            .map(DeclarationId)
            .filter(|function| {
                let data = self.design.declaration_data(*function);
                let owned = data.parent.is_some_and(|owner| matches!(self.design.declaration_data(owner).kind, DeclarationKind::Impl(_) | DeclarationKind::Trait(_)));
                owned && matches!(data.kind, DeclarationKind::Fn(_)) && data.name.as_ref().is_some_and(|own| own.text == name)
            })
            .collect()
    }

    /// The calls written in `root`, itself included, that place an `at`; those in a closure stand in the closure.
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
            Some(Callee::Core(item @ (LanguageItem::Cross | LanguageItem::At))) => return Some(ReachedCallee::Source(*item)),
            Some(Callee::Function(function) | Callee::Method(function)) => return Some(ReachedCallee::Function(*function)),
            Some(Callee::Core(_) | Callee::Module(_) | Callee::Bound { .. }) => return None,
            None => {}
        }
        let BodyExpressionKind::Call { callee, .. } = &self.design.expression_node(call).kind else { return None };
        let BodyExpressionKind::Path(path) = &self.design.expression_node(*callee).kind else { return None };
        let resolution = self.design.path_node(*path).segments.last()?.resolution;
        match (self.design.language_items().core_module(resolution), resolution) {
            (Some(item @ (LanguageItem::Cross | LanguageItem::At)), _) => Some(ReachedCallee::Source(item)),
            (None, PomResolution::Declaration(function)) if matches!(self.design.declaration_data(function).kind, DeclarationKind::Fn(_)) => Some(ReachedCallee::Function(function)),
            _ => None,
        }
    }
}
