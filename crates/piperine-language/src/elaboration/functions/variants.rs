//! Variants: one IR function per `fn` and half of its result.
//!
//! A function is lowered once for each list of generic arguments and, for arguments chosen at run time, each tuple of their
//! leaf sets (P3.3, third class; a value has no flag, §3.3): the
//! whole result, or, for a function returning an `Option`, one IR function for each half of the
//! pair. A function as written keeps its source name; an instance of a generic function is named
//! `item::<arguments>` and records the instance it is (§3.8.10).
//!
//! A variant is lowered when a call first reaches it, so the caller learns its result type, and
//! its id is handed out in that first-reach order; the functions are added to the IR in id order
//! once every body is lowered. A function only a const context reaches is folded there and gets
//! no IR function.

use super::FunctionLowering;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{FunctionId, BuildFunctionSpec, GenericInstance, ValueType};

use super::instances::{ConcreteValue, FunctionInstance};
use crate::evaluation::LeafArguments;
use crate::msl::Diagnostic;
use crate::pom::{DeclarationId, DeclarationKind};

/// Which value of the function's result a variant computes. An `Option` result is no IR value, so
/// the function is two IR functions, one for each half of the pair `(is, val)` (MD-67 item 2): both
/// run the whole body, each returns its half.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::elaboration) enum Half {
    /// The result itself: any function that does not return an `Option`.
    Whole,
    /// Whether the `Option` is `Some`.
    Presence,
    /// The payload of the `Option`, the zero of its type for `None`.
    Payload,
}

impl Half {
    /// What the half adds to the function's name.
    fn suffix(self) -> &'static str {
        match self {
            Half::Whole => "",
            Half::Presence => ".is",
            Half::Payload => ".val",
        }
    }
}

/// The variants requested so far.
#[derive(Default)]
pub(in crate::elaboration) struct Variants {
    ids: BTreeMap<(DeclarationId, Vec<ConcreteValue>, LeafArguments, Half), FunctionId>,
    /// By id: the generic instance the variant is, `None` for a function as written.
    generic: Vec<Option<GenericInstance>>,
    /// By id: the result type once the variant is lowered; `None` while its body is being
    /// lowered (a call met then is a recursion) or after it failed.
    results: Vec<Option<ValueType>>,
    /// By id: the lowered function, added to the IR at the end.
    specs: Vec<Option<BuildFunctionSpec>>,
    /// By id: whether the variant's body reads a continuous value.
    continuous: Vec<bool>,
    /// The variants whose bodies are being lowered.
    open: BTreeSet<FunctionId>,
    /// By id: the result type a call inside the variant's own body (a recursion) is given while
    /// its body is being lowered: the declared result, then the fixed point of the body's.
    assumed: Vec<ValueType>,
    /// The variants a recursive call was met in.
    recursive: BTreeSet<FunctionId>,
    /// How many variants each function has: the specialisations the limit of Appendix C.2 bounds.
    specialisations: BTreeMap<DeclarationId, usize>,
}

impl Variants {
    /// The name of the variant of `name` for `half`: the source name, with the half's suffix.
    pub(in crate::elaboration) fn name(name: &str, half: Half) -> String {
        format!("{name}{}", half.suffix())
    }

    /// Whether the variant `id` reads a continuous value; `false` while it is being lowered.
    pub(in crate::elaboration) fn continuous(&self, id: FunctionId) -> bool {
        self.continuous.get(id.index()).copied().unwrap_or(false)
    }

    /// Adds `spec`, a function no source `fn` stands for (the packing of a decode's two halves), after the
    /// variants requested so far; it takes the next id.
    pub(in crate::elaboration) fn add_synthetic(&mut self, spec: BuildFunctionSpec) -> FunctionId {
        let id = self.reserve_synthetic(spec.return_type.clone());
        self.fill_synthetic(id, spec);
        id
    }

    /// Takes the next id for a function no source `fn` stands for, of result `result`, whose body is lowered after: a call in
    /// that body may name it (the dispatch over the leaves of a recursive environment, `leaf_values.rs`).
    pub(in crate::elaboration) fn reserve_synthetic(&mut self, result: ValueType) -> FunctionId {
        let id = FunctionId(self.results.len() as u32);
        self.generic.push(None);
        self.results.push(None);
        self.assumed.push(result);
        self.continuous.push(false);
        self.specs.push(None);
        id
    }

    /// Gives the function `id` [`Variants::reserve_synthetic`] took its lowered `spec`.
    pub(in crate::elaboration) fn fill_synthetic(&mut self, id: FunctionId, spec: BuildFunctionSpec) {
        self.results[id.index()] = Some(spec.return_type.clone());
        self.specs[id.index()] = Some(spec);
    }

    /// The ids from `from` up to `count` that the builder gave to functions of its own (the tangent functions a derivative
    /// built): each takes a place in every table, so the next variant requested takes the id after them.
    pub(in crate::elaboration) fn skip_to(&mut self, count: usize) {
        while self.results.len() < count {
            self.generic.push(None);
            self.results.push(None);
            self.assumed.push(ValueType::Unit);
            self.continuous.push(false);
            self.specs.push(None);
        }
    }

    /// The lowered functions in id order; `None` for one that failed (its diagnostics are out).
    pub(in crate::elaboration) fn take(&mut self) -> Vec<Option<BuildFunctionSpec>> {
        std::mem::take(&mut self.specs)
    }
}

impl FunctionLowering<'_, '_, '_> {
    /// The variant of `function` for `half` and its result type, lowered the first time it is
    /// reached. `None` after a diagnostic: the variant failed to lower, or the call at `span`
    /// reaches a variant whose body is being lowered (the IR has no recursion).
    pub(in crate::elaboration) fn request(&mut self, function: DeclarationId, half: Half) -> Option<(FunctionId, ValueType)> {
        self.request_instance(function, Vec::new(), half)
    }

    /// [`FunctionLowering::request`] for the instance of a generic function with `arguments`: one IR function
    /// for each distinct list (§3.8.10), named from the function and its arguments, with the substitution
    /// of the arguments set while its body is lowered. The 1 025th specialisation of one function is `E0106`
    /// (Appendix C.2): a recursion whose type or const arguments grow at each level ends there.
    pub(in crate::elaboration) fn request_instance(&mut self, function: DeclarationId, arguments: Vec<ConcreteValue>, half: Half) -> Option<(FunctionId, ValueType)> {
        self.request_specialisation(function, arguments, LeafArguments::default(), half)
    }

    /// [`FunctionLowering::request_instance`] for the specialisation whose carried parameters take the leaf sets `leaves`: one
    /// IR function for each distinct tuple, memoised, the parameters typed by the enum over their leaves. One with leaves is
    /// named from the instance and its id, `apply::<..>$set3`, and records no generic instance, whose name is the instance's.
    pub(in crate::elaboration) fn request_specialisation(&mut self, function: DeclarationId, arguments: Vec<ConcreteValue>, leaves: LeafArguments, half: Half) -> Option<(FunctionId, ValueType)> {
        let key = (function, arguments.clone(), leaves.clone(), half);
        if let Some(id) = self.state.functions.variants.ids.get(&key).copied() {
            return match self.state.functions.variants.results[id.index()].clone() {
                Some(ret) => Some((id, ret)),
                // a recursion: the variant is registered, its result is assumed until its body says
                None if self.state.functions.variants.open.contains(&id) => {
                    self.state.functions.variants.recursive.insert(id);
                    Some((id, self.state.functions.variants.assumed[id.index()].clone()))
                }
                None => None,
            };
        }
        let specialisations = self.state.functions.variants.specialisations.entry(function).or_default();
        *specialisations += 1;
        let (count, limits) = (*specialisations, self.state.constants.limits());
        if limits.passed_by_specialisations(count) {
            let data = self.state.design.declaration_data(function);
            let (file, span, name) = (data.file, data.span, data.name.as_ref().map_or_else(String::new, |n| n.text.clone()));
            let message = format!("specialising `{name}` never ends: it passes the specialisation limit of {} (Appendix C.2)", limits.specialisations);
            self.report(file, Diagnostic::new("E0106", message, span, "a specialisation chain that does not end"));
            return None;
        }
        let id = FunctionId(self.state.functions.variants.results.len() as u32);
        let generic = (!arguments.is_empty() && leaves.is_empty()).then(|| {
            let instance = FunctionInstance { item: function, arguments: arguments.clone() };
            GenericInstance { item: self.impl_qualified_name(function), arguments: instance.argument_names(self) }
        });
        self.state.functions.variants.generic.push(generic);
        self.state.functions.variants.ids.insert(key, id);
        self.state.functions.variants.results.push(None);
        self.state.functions.variants.specs.push(None);
        self.state.functions.variants.continuous.push(false);
        self.elaboration.state.functions.variants.assumed.push(self.declared_result(function, half));
        self.state.functions.variants.open.insert(id);
        let outer = self.state.values.leaf_values.substitute(&leaves);
        let spec = crate::stack::Stack::wide(|| self.lower_variant(id, function, &arguments, half));
        self.state.values.leaf_values.restore(outer);
        self.state.functions.variants.open.remove(&id);
        let mut spec = spec?;
        if !leaves.is_empty() {
            spec.name = format!("{}$set{}", spec.name, id.index());
        }
        let ret = spec.return_type.clone();
        self.state.functions.variants.continuous[id.index()] = self.continuous(spec.body);
        self.state.functions.variants.results[id.index()] = Some(ret.clone());
        self.state.functions.variants.specs[id.index()] = Some(spec);
        Some((id, ret))
    }

    /// The result of `function` as its signature declares it (the half's type for an `Option`):
    /// what a recursive call is first taken to give.
    fn declared_result(&self, function: DeclarationId, half: Half) -> ValueType {
        let declared = match &self.state.design.declaration_data(function).kind {
            DeclarationKind::Fn(f) => f.return_type.and_then(|t| self.typed_written(t)),
            _ => None,
        };
        let payload = declared.as_ref().and_then(|ty| ty.optional_payload(self.state.design));
        match (declared.as_ref(), half) {
            (Some(_), Half::Presence) if payload.is_some() => ValueType::Bool,
            (Some(_), _) if let Some(payload) = payload => self.stored_value_type(payload).unwrap_or(ValueType::Unit),
            (Some(ty), _) => self.computed_value_type(&ty).unwrap_or(ValueType::Unit),
            (None, _) => ValueType::Unit,
        }
    }

    /// The body of the variant `id`, lowered again with the result it came out with while a
    /// recursive call took another: the fixed point of the body.
    /// Each lowering leaves the expressions of the one before unused.
    fn lower_variant(&mut self, id: FunctionId, function: DeclarationId, arguments: &[ConcreteValue], half: Half) -> Option<BuildFunctionSpec> {
        // the body of an instance reads the type table through its own arguments; the caller's come back after
        let outer = self.elaboration.state.constants.set_substitution(self.instance_substitution(function, arguments));
        let lowered = loop {
            let Some(spec) = self.lower_function(function, arguments, half) else { break None };
            if !self.state.functions.variants.recursive.contains(&id) || spec.return_type == self.state.functions.variants.assumed[id.index()] {
                break Some(spec);
            }
            self.state.functions.variants.assumed[id.index()] = spec.return_type.clone();
        };
        self.state.constants.set_substitution(outer);
        lowered
    }

    /// Adds to the IR the variants lowered so far, so that a pass that reads the functions of the builder (the derivative of
    /// a call, `Differentiation`) finds the body of each; the ids already handed out are the ones the builder gives. After
    /// a diagnostic nothing is added. Each added variant leaves its place, so `add_functions` adds the later ones only.
    pub(in crate::elaboration) fn flush_functions(&mut self) {
        if !self.state.diagnostics.is_empty() {
            return;
        }
        for k in 0..self.state.functions.variants.specs.len() {
            let Some(spec) = self.state.functions.variants.specs[k].take() else { continue };
            let id = self.state.builder.function(spec);
            debug_assert_eq!(id, FunctionId(k as u32), "a flush adds the variants in id order, after every function the builder holds");
            if let Some(Some(generic)) = self.state.functions.variants.generic.get(k).cloned() {
                self.state.builder.mark_instance(id, generic);
            }
        }
    }

    /// Gives the functions the builder made on its own since the last variant (the tangent functions of a derivative) their
    /// places among the ids.
    pub(in crate::elaboration) fn skip_builder_functions(&mut self) {
        let count = self.state.builder.function_count();
        self.state.functions.variants.skip_to(count);
    }

    /// Add the lowered variants to the IR, in the order of their ids. After a diagnostic no IR
    /// is built, and a variant that failed after reaching one that lowered leaves a gap in the
    /// ids: nothing is added.
    pub(in crate::elaboration) fn add_functions(&mut self) {
        if !self.state.diagnostics.is_empty() {
            return;
        }
        let generic = std::mem::take(&mut self.state.functions.variants.generic);
        for (k, spec) in self.state.functions.variants.take().into_iter().enumerate() {
            let Some(spec) = spec else { continue };
            let id = self.state.builder.function(spec);
            debug_assert_eq!(id, FunctionId(k as u32), "a failed variant leaves diagnostics, so no Ir is built");
            if let Some(Some(generic)) = generic.get(k) {
                self.state.builder.mark_instance(id, generic.clone());
            }
        }
    }
}
