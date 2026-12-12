//! The abstract values of the walk: the sources a value reads and its class on the lattice.

use std::collections::BTreeSet;

use super::Dependencies;
use crate::model::ValueEnvironment;

/// What a value reads: the node potentials, params, environment, sites and carriers it depends on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(super) struct Sources {
    /// Body node indices whose potentials are read.
    pub(super) nodes: BTreeSet<u32>,
    /// Body parameter indices whose values are read.
    pub(super) params: BTreeSet<u32>,
    /// Environment values read by the expression.
    pub(super) environment: BTreeSet<ValueEnvironment>,
    /// Limit site indices whose outputs are read.
    pub(super) limits: BTreeSet<u32>,
    /// Stimulus site indices whose outputs are read.
    pub(super) stimuli: BTreeSet<u32>,
    /// Carrier indices whose current values are read.
    pub(super) carriers: BTreeSet<u32>,
    /// The branches whose flow is read (`Expression::Flow`).
    pub(super) flows: BTreeSet<u32>,
    /// The carriers whose previous value is read (`Expression::Previous`).
    pub(super) previous: BTreeSet<u32>,
    /// The resolved carriers whose `others()` is read (`Expression::Others`).
    pub(super) others: BTreeSet<u32>,
    /// The carriers read as the drives of an `Expression::Resolve`.
    pub(super) resolve_drives: BTreeSet<u32>,
    /// The events whose `CHANGED` byte this microstep is read (`Expression::Fired`).
    pub(super) fired: BTreeSet<u32>,
    /// The derivative sites whose rate is read (`Expression::Derivative`).
    pub(super) derivatives: BTreeSet<u32>,
    /// The delay sites whose output is read (`Expression::Delay`).
    pub(super) delays: BTreeSet<u32>,
    /// The convolution sites whose output is read (`Expression::Convolution`).
    pub(super) convolutions: BTreeSet<u32>,
    /// The last-accepted sites whose output is read (`Expression::LastAccepted`).
    pub(super) last_accepted: BTreeSet<u32>,
    /// The noise sources whose value is read (`Expression::Noise`).
    pub(super) noises: BTreeSet<u32>,
    /// The session parameters whose value is read (`Expression::SessionParameter`).
    pub(super) session_parameters: BTreeSet<u32>,
    /// The params whose previous value is read (`Expression::ParamPrevious`).
    pub(super) param_previous: BTreeSet<u32>,
    /// The constant elements of an array carrier whose value is read (`mem[3]`), as `(carrier, element)`.
    pub(super) elements: BTreeSet<(u32, u64)>,
    /// The constant elements whose previous value is read (`mem[3].prev()`).
    pub(super) element_previous: BTreeSet<(u32, u64)>,
    /// The constant elements whose `changed` byte is read (`mem[3].changed()`).
    pub(super) element_changed: BTreeSet<(u32, u64)>,
    /// The array carriers whose `changed` byte is read at a run-time element (`mem[i].changed()`).
    pub(super) whole_changed: BTreeSet<u32>,
    /// What the statements of the `analog` block that wrote a value this one reads read beyond what flows into it: the device
    /// code runs each of them whole, so the function that computes this value reads it too (`Sources::flattened`), but it is
    /// never a partial. It holds no `ran` of its own.
    pub(super) ran: Option<Box<Sources>>,
}

impl Sources {
    /// Adds everything `other` reads to this set.
    pub(super) fn join(&mut self, other: &Sources) {
        self.nodes.extend(&other.nodes);
        self.params.extend(&other.params);
        self.environment.extend(&other.environment);
        self.limits.extend(&other.limits);
        self.stimuli.extend(&other.stimuli);
        self.carriers.extend(&other.carriers);
        self.flows.extend(&other.flows);
        self.previous.extend(&other.previous);
        self.others.extend(&other.others);
        self.resolve_drives.extend(&other.resolve_drives);
        self.fired.extend(&other.fired);
        self.derivatives.extend(&other.derivatives);
        self.delays.extend(&other.delays);
        self.convolutions.extend(&other.convolutions);
        self.last_accepted.extend(&other.last_accepted);
        self.noises.extend(&other.noises);
        self.session_parameters.extend(&other.session_parameters);
        self.param_previous.extend(&other.param_previous);
        self.elements.extend(&other.elements);
        self.element_previous.extend(&other.element_previous);
        self.element_changed.extend(&other.element_changed);
        self.whole_changed.extend(&other.whole_changed);
        if let Some(ran) = &other.ran {
            self.ran.get_or_insert_with(Box::default).join(ran);
        }
    }

    /// Adds what `reads` reads, all of it, to what only runs with this value (`Sources::ran`).
    pub(super) fn run_with(&mut self, reads: &Sources) {
        let reads = reads.clone().flattened();
        self.ran.get_or_insert_with(Box::default).join(&reads);
    }

    /// This set with what only runs with it joined into what it reads: what the function that computes the value reads.
    pub(super) fn flattened(mut self) -> Sources {
        if let Some(ran) = self.ran.take() {
            self.join(&ran);
        }
        self
    }

    /// This set without what only runs with it: what flows into the value, the reads its partials are taken against.
    pub(super) fn flowing(&self) -> Sources {
        Sources { ran: None, ..self.clone() }
    }

    /// The sorted public form of this set.
    pub(super) fn to_dependencies(&self) -> Dependencies {
        Dependencies {
            nodes: self.nodes.iter().copied().collect(),
            params: self.params.iter().copied().collect(),
            environment: self.environment.iter().copied().collect(),
            limits: self.limits.iter().copied().collect(),
            stimuli: self.stimuli.iter().copied().collect(),
            delays: self.delays.iter().copied().collect(),
            convolutions: self.convolutions.iter().copied().collect(),
            last_accepted: self.last_accepted.iter().copied().collect(),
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
