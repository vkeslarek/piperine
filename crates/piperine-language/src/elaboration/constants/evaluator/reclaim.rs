//! What a scope of the evaluator leaves behind is reclaimed when the scope ends: the composites and the function values an
//! iteration of a loop or a call of a function made, except those a value that lives on still reaches, so a loop of 2^24
//! iterations holds no more than one iteration does (§1 rule 11).
//!
//! An entry of the arenas is never changed once made (`composite.rs`), and its parts and its captures were made before it,
//! so an entry reaches only entries made before it. What a scope made is therefore the tail of each arena past the mark
//! taken where the scope opened, and nothing made before the mark reaches into it. When the scope ends, the values that
//! live on (the locals of the frame, the value the scope gives) are the roots: the tail entries they reach are kept, in
//! their order, and moved down over the rest, and the roots are rewritten to the places their entries moved to.
//!
//! A scope in which a `const` item was folded and kept, or a named `fn` was first held as a value, keeps its tail: the kept
//! constant and the interned function name entries of it. That happens once per item, so what is kept that way is bounded by
//! the design.

use piperine_ir::{AggregateId, TypeConstant};

use super::composite::Composite;
use super::control::FnValue;
use super::{CompositeKind, ConstEval};

/// The ends of the evaluator's arenas where a scope opened: what the scope makes lies past them.
#[derive(Debug, Clone, Copy)]
pub(super) struct ArenaMark {
    /// The number of composites.
    composites: usize,
    /// The number of function values.
    functions: usize,
    /// The number of `const` items folded and kept.
    constants: usize,
    /// The number of named `fn`s held as values.
    named_functions: usize,
}

/// The tail of the arenas past a mark, with which of its entries the roots reach and where each kept one moves to.
struct ReachedTail {
    /// The mark the tail starts at.
    mark: ArenaMark,
    /// For each composite of the tail, its new index when it is kept.
    composite_places: Vec<Option<u32>>,
    /// For each function value of the tail, its new index when it is kept.
    function_places: Vec<Option<u32>>,
}

impl ReachedTail {
    /// The tail past `mark` with nothing reached yet.
    fn new(mark: ArenaMark, composites: usize, functions: usize) -> ReachedTail {
        ReachedTail { mark, composite_places: vec![None; composites - mark.composites], function_places: vec![None; functions - mark.functions] }
    }

    /// The position in the tail of the composite `value` names, when it names one of the tail.
    fn composite_in_tail(&self, value: TypeConstant) -> Option<usize> {
        match value {
            TypeConstant::Aggregate(id) => id.index().checked_sub(self.mark.composites),
            _ => None,
        }
    }

    /// The position in the tail of the function value at `index`, when it is one of the tail.
    fn function_in_tail(&self, index: u32) -> Option<usize> {
        (index as usize).checked_sub(self.mark.functions)
    }

    /// Numbers the reached entries of each arena in their order, from the mark up.
    fn number(&mut self) {
        for (places, start) in [(&mut self.composite_places, self.mark.composites), (&mut self.function_places, self.mark.functions)] {
            let mut next = start as u32;
            for place in places.iter_mut().filter(|place| place.is_some()) {
                *place = Some(next);
                next += 1;
            }
        }
    }

    /// `value` with the composite it names moved to its new place.
    fn moved(&self, value: TypeConstant) -> TypeConstant {
        match self.composite_in_tail(value).and_then(|at| self.composite_places[at]) {
            Some(place) => TypeConstant::Aggregate(AggregateId(place)),
            None => value,
        }
    }

    /// The kind `kind` with the function value it names moved to its new place.
    fn moved_kind(&self, kind: CompositeKind) -> CompositeKind {
        match kind {
            CompositeKind::Function(index) => match self.function_in_tail(index).and_then(|at| self.function_places[at]) {
                Some(place) => CompositeKind::Function(place),
                None => kind,
            },
            other => other,
        }
    }
}

impl ConstEval<'_, '_> {
    /// The mark of the arenas as they are now, where a scope opens.
    pub(super) fn arena_mark(&self) -> ArenaMark {
        ArenaMark { composites: self.composites.len(), functions: self.functions.len(), constants: self.constants.len(), named_functions: self.named_functions.len() }
    }

    /// Ends the scope opened at `mark`: of what it made, only what the locals and `kept` reach stays, moved down to the
    /// mark; `kept` and the locals are rewritten to where their entries moved.
    pub(super) fn reclaim(&mut self, mark: ArenaMark, kept: &mut [TypeConstant]) {
        if self.composites.len() == mark.composites && self.functions.len() == mark.functions {
            return;
        }
        if self.constants.len() != mark.constants || self.named_functions.len() != mark.named_functions {
            return;
        }
        let mut tail = ReachedTail::new(mark, self.composites.len(), self.functions.len());
        let roots: Vec<TypeConstant> = kept.iter().copied().chain(self.locals.values().copied()).collect();
        self.reach(&mut tail, roots);
        tail.number();
        self.move_tail(&tail);
        for value in kept.iter_mut().chain(self.locals.values_mut()) {
            *value = tail.moved(*value);
        }
    }

    /// Marks in `tail` every entry of it the values `roots` reach, through parts and captures.
    fn reach(&self, tail: &mut ReachedTail, mut roots: Vec<TypeConstant>) {
        while let Some(value) = roots.pop() {
            let Some(at) = tail.composite_in_tail(value) else { continue };
            if tail.composite_places[at].is_some() {
                continue;
            }
            tail.composite_places[at] = Some(0);
            let composite = &self.composites[tail.mark.composites + at];
            roots.extend(composite.parts.iter().copied());
            if let CompositeKind::Function(index) = composite.kind
                && let Some(function_at) = tail.function_in_tail(index)
                && tail.function_places[function_at].is_none()
            {
                tail.function_places[function_at] = Some(0);
                if let FnValue::Closure { captured, .. } = &self.functions[index as usize] {
                    roots.extend(captured.values().copied());
                }
            }
        }
    }

    /// Replaces the tail of each arena by its kept entries, in their order, their parts and captures moved.
    fn move_tail(&mut self, tail: &ReachedTail) {
        let composites = self.composites.split_off(tail.mark.composites);
        for (composite, place) in composites.into_iter().zip(&tail.composite_places) {
            if place.is_some() {
                let parts = composite.parts.iter().map(|part| tail.moved(*part)).collect();
                self.composites.push(Composite { kind: tail.moved_kind(composite.kind), parts });
            }
        }
        let functions = self.functions.split_off(tail.mark.functions);
        for (function, place) in functions.into_iter().zip(&tail.function_places) {
            if place.is_some() {
                self.functions.push(match function {
                    FnValue::Closure { params, body, captured } => FnValue::Closure { params, body, captured: captured.into_iter().map(|(name, value)| (name, tail.moved(value))).collect() },
                    named => named,
                });
            }
        }
    }
}
