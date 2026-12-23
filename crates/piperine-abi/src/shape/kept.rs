//! The rows a [`ShapeBuilder`](crate::shape::builder::ShapeBuilder) keeps: each specification an author lends it,
//! copied at the call. A specification borrows its name, origin, unit, initial value and layout; the kept row owns
//! a copy of each (the text in its own boxes, a layout in the builder's `ShapeStorage`), and lends them back as a
//! specification borrowed from the builder (`view`). The specification a row keeps beside its text has its
//! borrowed fields empty: `view` always puts the copies in their place.

use crate::layout::NONE;
use crate::raw::ShapeLayout;
use crate::shape::written::ShapeStorage;
use crate::shape::specification::{
    ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification,
    LimitSpecification, OperatingPointVariableSpecification, ReactionSpecification, SmallSignalSourceSpecification, TermSpecification,
    TraceSpecification,
};

/// The name and origin of one row, copied.
#[derive(Debug)]
pub(crate) struct KeptText {
    /// The entry's name.
    name: Box<str>,
    /// Its source position.
    origin: Box<str>,
}

impl KeptText {
    /// A copy of `name` and `origin`.
    fn of(name: &str, origin: &str) -> Self {
        Self { name: name.into(), origin: origin.into() }
    }
}

/// A row of the continuous pin table.
#[derive(Debug)]
pub(crate) struct KeptContinuousPin {
    text: KeptText,
    unit: Box<str>,
    specification: ContinuousPinSpecification<'static>,
}

impl KeptContinuousPin {
    /// A copy of `pin`.
    pub(crate) fn keep(pin: &ContinuousPinSpecification<'_>) -> Self {
        let specification = ContinuousPinSpecification {
            name: "",
            origin: "",
            unit: "",
            linkage: pin.linkage,
            hold_potential: pin.hold_potential,
            potential_tolerance: pin.potential_tolerance,
            flow_tolerance: pin.flow_tolerance,
        };
        Self { text: KeptText::of(pin.name, pin.origin), unit: pin.unit.into(), specification }
    }

    /// The row as the specification it was given.
    pub(crate) fn view(&self) -> ContinuousPinSpecification<'_> {
        ContinuousPinSpecification { name: &self.text.name, origin: &self.text.origin, unit: &self.unit, ..self.specification.clone() }
    }
}

/// A row of the discrete pin table; its layout lives in the builder's `ShapeStorage`.
#[derive(Debug)]
pub(crate) struct KeptDiscretePin {
    text: KeptText,
    unit: Box<str>,
    layout: ShapeLayout<'static>,
    initial_value: Option<Box<[u8]>>,
    specification: DiscretePinSpecification<'static>,
}

impl KeptDiscretePin {
    /// A copy of `pin`, its layout copied into `storage`.
    pub(crate) fn keep(pin: &DiscretePinSpecification<'_>, storage: &mut ShapeStorage) -> Self {
        let specification = DiscretePinSpecification {
            name: "",
            origin: "",
            unit: "",
            layout: &NONE,
            linkage: pin.linkage,
            flags: pin.flags,
            initial_value: None,
            element_count: pin.element_count,
        };
        Self {
            text: KeptText::of(pin.name, pin.origin),
            unit: pin.unit.into(),
            layout: storage.layout(pin.layout),
            initial_value: pin.initial_value.map(Into::into),
            specification,
        }
    }

    /// The row as the specification it was given.
    pub(crate) fn view(&self) -> DiscretePinSpecification<'_> {
        DiscretePinSpecification {
            name: &self.text.name,
            origin: &self.text.origin,
            unit: &self.unit,
            layout: &self.layout,
            initial_value: self.initial_value.as_deref(),
            ..self.specification.clone()
        }
    }
}

/// A row of the event pin table.
#[derive(Debug)]
pub(crate) struct KeptEventPin {
    text: KeptText,
    specification: EventPinSpecification<'static>,
}

impl KeptEventPin {
    /// A copy of `pin`.
    pub(crate) fn keep(pin: &EventPinSpecification<'_>) -> Self {
        Self { text: KeptText::of(pin.name, pin.origin), specification: EventPinSpecification { name: "", origin: "", linkage: pin.linkage } }
    }

    /// The row as the specification it was given.
    pub(crate) fn view(&self) -> EventPinSpecification<'_> {
        EventPinSpecification { name: &self.text.name, origin: &self.text.origin, ..self.specification.clone() }
    }
}

/// A row of the term table.
#[derive(Debug)]
pub(crate) struct KeptTerm {
    text: KeptText,
    specification: TermSpecification<'static>,
}

impl KeptTerm {
    /// A copy of `term`.
    pub(crate) fn keep(term: &TermSpecification<'_>) -> Self {
        let specification = TermSpecification {
            name: "",
            origin: "",
            operator: term.operator,
            positive: term.positive,
            negative: term.negative,
            state_tolerance: term.state_tolerance,
            maximum_delay: term.maximum_delay,
            compaction_relative_tolerance: term.compaction_relative_tolerance,
            compaction_absolute_tolerance: term.compaction_absolute_tolerance,
            interpolation: term.interpolation,
        };
        Self { text: KeptText::of(term.name, term.origin), specification }
    }

    /// The row as the specification it was given.
    pub(crate) fn view(&self) -> TermSpecification<'_> {
        TermSpecification { name: &self.text.name, origin: &self.text.origin, ..self.specification.clone() }
    }
}

/// A row of the limit table.
#[derive(Debug)]
pub(crate) struct KeptLimit {
    text: KeptText,
}

impl KeptLimit {
    /// A copy of `limit`.
    pub(crate) fn keep(limit: &LimitSpecification<'_>) -> Self {
        Self { text: KeptText::of(limit.name, limit.origin) }
    }

    /// The row as the specification it was given.
    pub(crate) fn view(&self) -> LimitSpecification<'_> {
        LimitSpecification { name: &self.text.name, origin: &self.text.origin }
    }
}

/// A row of the small-signal source table.
#[derive(Debug)]
pub(crate) struct KeptSmallSignalSource {
    text: KeptText,
    specification: SmallSignalSourceSpecification<'static>,
}

impl KeptSmallSignalSource {
    /// A copy of `source`.
    pub(crate) fn keep(source: &SmallSignalSourceSpecification<'_>) -> Self {
        let specification = SmallSignalSourceSpecification { name: "", origin: "", kind: source.kind };
        Self { text: KeptText::of(source.name, source.origin), specification }
    }

    /// The row as the specification it was given.
    pub(crate) fn view(&self) -> SmallSignalSourceSpecification<'_> {
        SmallSignalSourceSpecification { name: &self.text.name, origin: &self.text.origin, ..self.specification.clone() }
    }
}

/// A row of the crossing table.
#[derive(Debug)]
pub(crate) struct KeptCrossing {
    text: KeptText,
    specification: CrossingSpecification<'static>,
}

impl KeptCrossing {
    /// A copy of `crossing`.
    pub(crate) fn keep(crossing: &CrossingSpecification<'_>) -> Self {
        let specification = CrossingSpecification {
            name: "",
            origin: "",
            event_pin: crossing.event_pin,
            time_tolerance: crossing.time_tolerance,
            value_tolerance: crossing.value_tolerance,
        };
        Self { text: KeptText::of(crossing.name, crossing.origin), specification }
    }

    /// The row as the specification it was given.
    pub(crate) fn view(&self) -> CrossingSpecification<'_> {
        CrossingSpecification { name: &self.text.name, origin: &self.text.origin, ..self.specification.clone() }
    }
}

/// A row of the operating-point variable table or of the trace table: a name, an origin and a layout in the
/// builder's `ShapeStorage`.
#[derive(Debug)]
pub(crate) struct KeptLayoutRow {
    text: KeptText,
    layout: ShapeLayout<'static>,
}

impl KeptLayoutRow {
    /// A copy of a name, an origin and a layout, the layout copied into `storage`.
    fn keep(name: &str, origin: &str, layout: &ShapeLayout<'_>, storage: &mut ShapeStorage) -> Self {
        Self { text: KeptText::of(name, origin), layout: storage.layout(layout) }
    }

    /// A copy of `variable`.
    pub(crate) fn variable(variable: &OperatingPointVariableSpecification<'_>, storage: &mut ShapeStorage) -> Self {
        Self::keep(variable.name, variable.origin, variable.layout, storage)
    }

    /// A copy of `trace`.
    pub(crate) fn trace(trace: &TraceSpecification<'_>, storage: &mut ShapeStorage) -> Self {
        Self::keep(trace.name, trace.origin, trace.layout, storage)
    }

    /// The row as the operating-point variable it was given.
    pub(crate) fn variable_view(&self) -> OperatingPointVariableSpecification<'_> {
        OperatingPointVariableSpecification { name: &self.text.name, origin: &self.text.origin, layout: &self.layout }
    }

    /// The row as the trace it was given.
    pub(crate) fn trace_view(&self) -> TraceSpecification<'_> {
        TraceSpecification { name: &self.text.name, origin: &self.text.origin, layout: &self.layout }
    }
}

/// A row of the function table.
#[derive(Debug)]
pub(crate) struct KeptFunction {
    text: KeptText,
    specification: FunctionSpecification<'static>,
}

impl KeptFunction {
    /// A copy of `function`.
    pub(crate) fn keep(function: FunctionSpecification<'_>) -> Self {
        let text = KeptText::of(function.name, function.origin);
        let specification = FunctionSpecification {
            name: "",
            origin: "",
            owns_limit_correction: function.owns_limit_correction,
            reads: function.reads,
            writes: function.writes,
            partials: function.partials,
        };
        Self { text, specification }
    }

    /// The row as the specification it was given.
    pub(crate) fn view(&self) -> FunctionSpecification<'_> {
        FunctionSpecification { name: &self.text.name, origin: &self.text.origin, ..self.specification.clone() }
    }
}

/// A row of the reaction table.
#[derive(Debug)]
pub(crate) struct KeptReaction {
    text: KeptText,
    specification: ReactionSpecification<'static>,
}

impl KeptReaction {
    /// A copy of `reaction`.
    pub(crate) fn keep(reaction: ReactionSpecification<'_>) -> Self {
        let text = KeptText::of(reaction.name, reaction.origin);
        let specification = ReactionSpecification {
            name: "",
            origin: "",
            irreversible: reaction.irreversible,
            triggering_events: reaction.triggering_events,
            reads: reaction.reads,
            commit_sites: reaction.commit_sites,
        };
        Self { text, specification }
    }

    /// The row as the specification it was given.
    pub(crate) fn view(&self) -> ReactionSpecification<'_> {
        ReactionSpecification { name: &self.text.name, origin: &self.text.origin, ..self.specification.clone() }
    }
}

/// One row of one of the three pin tables, as the builder records the order of its pin calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TablePin {
    /// A row of the continuous pin table.
    Continuous(usize),
    /// A row of the discrete pin table.
    Discrete(usize),
    /// A row of the event pin table.
    Event(usize),
}
