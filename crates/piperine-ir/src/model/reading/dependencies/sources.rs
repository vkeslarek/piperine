//! The abstract values of the walk: the sources a value reads and its class on the lattice.

use super::sorted_set::SortedSet;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

use super::Dependencies;
use crate::model::{HistorySiteId, ValueEnvironment};

/// What a value reads, shared: a clone is a reference, and a join or a write copies the sets only when another value
/// holds them and the join adds something. The walk clones a value into its memo, its value stack and its locals at
/// every expression, so a value that adds nothing to its operand costs no copy of what the operand reads.
#[derive(Debug, Clone, Default)]
pub(super) struct Sources {
    /// The sets, shared with every value that reads the same.
    sets: Arc<SourceSets>,
}

impl Deref for Sources {
    type Target = SourceSets;

    /// The sets, to read.
    fn deref(&self) -> &SourceSets {
        &self.sets
    }
}

impl DerefMut for Sources {
    /// The sets, to write: copied first when another value shares them.
    fn deref_mut(&mut self) -> &mut SourceSets {
        Arc::make_mut(&mut self.sets)
    }
}

impl PartialEq for Sources {
    /// Two values read the same when they share their sets or their sets are equal.
    fn eq(&self, other: &Sources) -> bool {
        Arc::ptr_eq(&self.sets, &other.sets) || self.sets == other.sets
    }
}

impl Eq for Sources {}

impl std::hash::Hash for Sources {
    /// The hash of the sets.
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.sets.hash(state);
    }
}

/// What a value reads: the node potentials, params, environment, sites and carriers it depends on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(super) struct SourceSets {
    /// Body node indices whose potentials are read.
    pub(super) nodes: SortedSet<u32>,
    /// Body parameter indices whose values are read.
    pub(super) params: SortedSet<u32>,
    /// Environment values read by the expression.
    pub(super) environment: SortedSet<ValueEnvironment>,
    /// Limit site indices whose outputs are read.
    pub(super) limits: SortedSet<u32>,
    /// Stimulus site indices whose outputs are read.
    pub(super) stimuli: SortedSet<u32>,
    /// Carrier indices whose current values are read.
    pub(super) carriers: SortedSet<u32>,
    /// The branches whose flow is read (`Expression::Flow`).
    pub(super) flows: SortedSet<u32>,
    /// The carriers whose previous value is read (`Expression::Previous`).
    pub(super) previous: SortedSet<u32>,
    /// The resolved carriers whose `others()` is read (`Expression::Others`).
    pub(super) others: SortedSet<u32>,
    /// The carriers read as the drives of an `Expression::Resolve`.
    pub(super) resolve_drives: SortedSet<u32>,
    /// The events whose `CHANGED` byte this microstep is read (`Expression::Fired`).
    pub(super) fired: SortedSet<u32>,
    /// The history sites whose output is read (`Expression::History`).
    pub(super) histories: SortedSet<HistorySiteId>,
    /// The noise sources whose value is read (`Expression::Noise`).
    pub(super) noises: SortedSet<u32>,
    /// The session parameters whose value is read (`Expression::SessionParameter`).
    pub(super) session_parameters: SortedSet<u32>,
    /// The params whose previous value is read (`Expression::ParamPrevious`).
    pub(super) param_previous: SortedSet<u32>,
    /// The constant elements of an array carrier whose value is read (`mem[3]`), as `(carrier, element)`.
    pub(super) elements: SortedSet<(u32, u64)>,
    /// The constant elements whose previous value is read (`mem[3].prev()`).
    pub(super) element_previous: SortedSet<(u32, u64)>,
    /// The constant elements whose `changed` byte is read (`mem[3].changed()`).
    pub(super) element_changed: SortedSet<(u32, u64)>,
    /// The array carriers whose `changed` byte is read at a run-time element (`mem[i].changed()`).
    pub(super) whole_changed: SortedSet<u32>,
    /// What the statements of the `analog` block that wrote a value this one reads read beyond what flows into it: the device
    /// code runs each of them whole, so the function that computes this value reads it too (`Sources::flattened`), but it is
    /// never a partial. It holds no `ran` of its own.
    pub(super) ran: Option<Box<Sources>>,
}

impl Sources {
    /// Adds everything `other` reads to this value. Nothing is copied when the two share their sets, when `other`
    /// reads nothing this one does not, or when this one reads nothing (it then shares `other`'s sets).
    pub(super) fn join(&mut self, other: &Sources) {
        if Arc::ptr_eq(&self.sets, &other.sets) || other.sets.is_within(&self.sets) {
            return;
        }
        if self.sets.is_within(&SourceSets::EMPTY) {
            self.sets = Arc::clone(&other.sets);
            return;
        }
        Arc::make_mut(&mut self.sets).extend(&other.sets);
    }

    /// Adds what `reads` reads, all of it, to what only runs with this value (`SourceSets::ran`).
    pub(super) fn run_with(&mut self, reads: &Sources) {
        let reads = reads.clone().flattened();
        Arc::make_mut(&mut self.sets).ran.get_or_insert_with(Box::default).join(&reads);
    }

    /// This value with what only runs with it joined into what it reads: what the function that computes the value reads.
    pub(super) fn flattened(mut self) -> Sources {
        if self.sets.ran.is_none() {
            return self;
        }
        if let Some(ran) = Arc::make_mut(&mut self.sets).ran.take() {
            self.join(&ran);
        }
        self
    }

    /// This value without what only runs with it: what flows into the value, the reads its partials are taken against.
    pub(super) fn flowing(&self) -> Sources {
        if self.sets.ran.is_none() {
            return self.clone();
        }
        Sources { sets: Arc::new(SourceSets { ran: None, ..(*self.sets).clone() }) }
    }

    /// The sorted public form of this value.
    pub(super) fn to_dependencies(&self) -> Dependencies {
        self.sets.to_dependencies()
    }
}

impl SourceSets {
    /// The sets of a value that reads nothing.
    const EMPTY: SourceSets = SourceSets {
        nodes: SortedSet::new(),
        params: SortedSet::new(),
        environment: SortedSet::new(),
        limits: SortedSet::new(),
        stimuli: SortedSet::new(),
        carriers: SortedSet::new(),
        flows: SortedSet::new(),
        previous: SortedSet::new(),
        others: SortedSet::new(),
        resolve_drives: SortedSet::new(),
        fired: SortedSet::new(),
        histories: SortedSet::new(),
        noises: SortedSet::new(),
        session_parameters: SortedSet::new(),
        param_previous: SortedSet::new(),
        elements: SortedSet::new(),
        element_previous: SortedSet::new(),
        element_changed: SortedSet::new(),
        whole_changed: SortedSet::new(),
        ran: None,
    };

    /// Whether everything these sets read, `other` reads too.
    fn is_within(&self, other: &SourceSets) -> bool {
        self.nodes.is_subset(&other.nodes)
            && self.params.is_subset(&other.params)
            && self.environment.is_subset(&other.environment)
            && self.limits.is_subset(&other.limits)
            && self.stimuli.is_subset(&other.stimuli)
            && self.carriers.is_subset(&other.carriers)
            && self.flows.is_subset(&other.flows)
            && self.previous.is_subset(&other.previous)
            && self.others.is_subset(&other.others)
            && self.resolve_drives.is_subset(&other.resolve_drives)
            && self.fired.is_subset(&other.fired)
            && self.histories.is_subset(&other.histories)
            && self.noises.is_subset(&other.noises)
            && self.session_parameters.is_subset(&other.session_parameters)
            && self.param_previous.is_subset(&other.param_previous)
            && self.elements.is_subset(&other.elements)
            && self.element_previous.is_subset(&other.element_previous)
            && self.element_changed.is_subset(&other.element_changed)
            && self.whole_changed.is_subset(&other.whole_changed)
            && match (&self.ran, &other.ran) {
                (None, _) => true,
                (Some(ran), Some(other_ran)) => ran.sets.is_within(&other_ran.sets),
                (Some(_), None) => false,
            }
    }

    /// Adds everything `other` reads to these sets.
    fn extend(&mut self, other: &SourceSets) {
        self.nodes.unite_with(&other.nodes);
        self.params.unite_with(&other.params);
        self.environment.unite_with(&other.environment);
        self.limits.unite_with(&other.limits);
        self.stimuli.unite_with(&other.stimuli);
        self.carriers.unite_with(&other.carriers);
        self.flows.unite_with(&other.flows);
        self.previous.unite_with(&other.previous);
        self.others.unite_with(&other.others);
        self.resolve_drives.unite_with(&other.resolve_drives);
        self.fired.unite_with(&other.fired);
        self.histories.unite_with(&other.histories);
        self.noises.unite_with(&other.noises);
        self.session_parameters.unite_with(&other.session_parameters);
        self.param_previous.unite_with(&other.param_previous);
        self.elements.unite_with(&other.elements);
        self.element_previous.unite_with(&other.element_previous);
        self.element_changed.unite_with(&other.element_changed);
        self.whole_changed.unite_with(&other.whole_changed);
        if let Some(ran) = &other.ran {
            self.ran.get_or_insert_with(Box::default).join(ran);
        }
    }

    /// The sorted public form of this set.
    pub(super) fn to_dependencies(&self) -> Dependencies {
        Dependencies {
            nodes: self.nodes.iter().copied().collect(),
            params: self.params.iter().copied().collect(),
            environment: self.environment.iter().copied().collect(),
            limits: self.limits.iter().copied().collect(),
            stimuli: self.stimuli.iter().copied().collect(),
            histories: self.histories.iter().copied().collect(),
            noise_sources: self.noises.iter().copied().collect(),
            session_parameters: self.session_parameters.iter().copied().collect(),
        }
    }
}

/// How a value depends on the node potentials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Class {
    /// Independent of node potentials.
    Constant,
    /// Affine in node potentials.
    Affine,
    /// Not known to be affine in node potentials.
    Nonlinear,
}

/// The abstract value of an expression.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct SourceValue {
    pub(super) sources: Sources,
    pub(super) class: Class,
}

impl SourceValue {
    /// A value that reads nothing and is `Constant`.
    pub(super) fn constant() -> Self {
        SourceValue { sources: Sources::default(), class: Class::Constant }
    }

    /// A value that reads `sources`, of class `class`.
    pub(super) fn of(sources: Sources, class: Class) -> Self {
        SourceValue { sources, class }
    }

    /// The sources of every value; the class is `Constant` when every class is, `Nonlinear`
    /// otherwise: the rule of every operator that is not linear.
    pub(super) fn nonlinear<'v>(values: impl IntoIterator<Item = &'v SourceValue>) -> Self {
        let mut out = SourceValue::constant();
        for v in values {
            out.sources.join(&v.sources);
            if v.class != Class::Constant {
                out.class = Class::Nonlinear;
            }
        }
        out
    }
}

impl SourceValue {
    /// The least value above `self` and `other`: the sources of both, the larger class.
    pub(super) fn join(&mut self, other: &SourceValue) {
        self.sources.join(&other.sources);
        self.class = self.class.max(other.class);
    }

    /// `self`, read under `conditions`: it also reads what they read, and is no longer affine
    /// when one is not `Constant`, as a contribution under an `if` is not (a switch).
    pub(super) fn under(&mut self, conditions: &[SourceValue]) {
        for condition in conditions {
            self.sources.join(&condition.sources);
            if condition.class != Class::Constant {
                self.class = Class::Nonlinear;
            }
        }
    }
}
