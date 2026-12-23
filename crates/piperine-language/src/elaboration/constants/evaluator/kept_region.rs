//! What the evaluator keeps for the whole run: the value of each `const` item folded once (§3.9.2) and the entry of each
//! named `fn` held as a value. Both are bounded by the design, never by how long an evaluation runs, so they live in a
//! region of their own, beside the region the scopes mark and release (`arena_marks.rs`): an index of a composite or of a
//! function value with the bit `KeptRegion::BIT` set names an entry of the kept region.
//!
//! A value is copied in when it is kept, the entries it reaches first, so an entry of the kept region reaches only entries
//! of it. An entry of the marked region may reach into the kept region, never the other way round, so a scope releases its
//! tail with no exception: nothing kept is ever in it.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{AggregateId, TypeConstant};

use super::composite::Composite;
use super::control::FnValue;
use super::{CompositeKind, ConstEval};

/// The composites and the function values the evaluator keeps for the whole run.
#[derive(Default)]
pub(super) struct KeptRegion {
    /// The composites kept.
    composites: Vec<Composite>,
    /// The function values kept.
    functions: Vec<FnValue>,
}

impl KeptRegion {
    /// The bit an index carries when it names an entry of the kept region.
    pub(super) const BIT: u32 = 1 << 31;

    /// Whether the index `index` names an entry of the kept region.
    pub(super) fn holds(index: u32) -> bool {
        index & Self::BIT != 0
    }

    /// The kept composite the index `index` names.
    pub(super) fn composite(&self, index: u32) -> Option<&Composite> {
        self.composites.get((index & !Self::BIT) as usize)
    }

    /// The kept function value the index `index` names.
    pub(super) fn function(&self, index: u32) -> Option<&FnValue> {
        self.functions.get((index & !Self::BIT) as usize)
    }

    /// Adds the composite of `kind` and `parts`, which name only kept entries; the value that names it.
    pub(super) fn push_composite(&mut self, kind: CompositeKind, parts: Vec<TypeConstant>) -> TypeConstant {
        self.composites.push(Composite { kind, parts });
        TypeConstant::Aggregate(AggregateId((self.composites.len() - 1) as u32 | Self::BIT))
    }

    /// Adds the function value `function`, whose captures name only kept entries; its index.
    pub(super) fn push_function(&mut self, function: FnValue) -> u32 {
        self.functions.push(function);
        (self.functions.len() - 1) as u32 | Self::BIT
    }
}

/// Where each entry of the marked region a kept value reaches was copied to in the kept region.
#[derive(Default)]
struct KeptPlaces {
    /// The kept value of each marked composite copied, by its index.
    composites: BTreeMap<u32, TypeConstant>,
    /// The kept index of each marked function value copied, by its index.
    functions: BTreeMap<u32, u32>,
}

impl KeptPlaces {
    /// `value` with the marked composite it names replaced by its copy.
    fn moved(&self, value: TypeConstant) -> TypeConstant {
        match value {
            TypeConstant::Aggregate(id) => self.composites.get(&id.0).copied().unwrap_or(value),
            other => other,
        }
    }
}

impl ConstEval<'_, '_> {
    /// `value` kept for the whole run: the entries of the marked region it reaches copied into the kept region, in the order
    /// they were made, so each one's parts and captures are copied before it. A scalar, or a value already kept, is itself.
    pub(super) fn kept_value(&mut self, value: TypeConstant) -> TypeConstant {
        let mut places = KeptPlaces::default();
        for index in self.marked_entries_reached(value) {
            let composite = self.composites[index as usize].clone();
            let parts = composite.parts.iter().map(|part| places.moved(*part)).collect();
            let kind = match composite.kind {
                CompositeKind::Function(function) if !KeptRegion::holds(function) => CompositeKind::Function(self.kept_function(function, &mut places)),
                other => other,
            };
            let kept = self.kept.push_composite(kind, parts);
            places.composites.insert(index, kept);
        }
        places.moved(value)
    }

    /// The kept index of the marked function value at `index`, copied with its captures moved the first time.
    fn kept_function(&mut self, index: u32, places: &mut KeptPlaces) -> u32 {
        if let Some(kept) = places.functions.get(&index) {
            return *kept;
        }
        let function = match self.functions[index as usize].clone() {
            FnValue::Closure { site, params, body, captured, made } => FnValue::Closure { site, params, body, made, captured: captured.into_iter().map(|(name, value)| (name, places.moved(value))).collect() },
            named => named,
        };
        let kept = self.kept.push_function(function);
        places.functions.insert(index, kept);
        kept
    }

    /// The indices of the marked composites `value` reaches, through parts and captures, in ascending order.
    fn marked_entries_reached(&self, value: TypeConstant) -> BTreeSet<u32> {
        let (mut reached, mut pending) = (BTreeSet::new(), vec![value]);
        while let Some(value) = pending.pop() {
            let TypeConstant::Aggregate(id) = value else { continue };
            if KeptRegion::holds(id.0) || !reached.insert(id.0) {
                continue;
            }
            let composite = &self.composites[id.index()];
            pending.extend(composite.parts.iter().copied());
            if let CompositeKind::Function(index) = composite.kind
                && !KeptRegion::holds(index)
                && let FnValue::Closure { captured, .. } = &self.functions[index as usize]
            {
                pending.extend(captured.values().copied());
            }
        }
        reached
    }
}
