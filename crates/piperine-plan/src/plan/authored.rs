//! `PlanShape`: the shape builder of one body, with the present index of every pin and watch it adds. The plan
//! calls the builder in the order the present shape lists its entries (parameters, then every other pin with the
//! ports in position order; the crossings, then one step-bound watch per `bound_step` site, then the traces), so
//! the present index of an entry is the count of entries added before it, and the lowering writes the shape the plan
//! wrote before the authoring surface. The present indices stay what `PlanPins` holds and what the
//! printed code number reads by; the typed indices are what the specifications name.

use piperine_abi::function_kind::FunctionKind;
use piperine_abi::raw::{GROUND, SESSION_DEFAULT, aspect};
use piperine_abi::shape::builder::{AuthoredPin, ShapeBuilder};
use piperine_abi::shape::index::{
    ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, LimitIndex, OperatingPointVariableIndex, SmallSignalSourceIndex, TermIndex,
    TraceIndex,
};
use piperine_abi::shape::specification::{
    Aspect, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification, Linkage,
    LimitSpecification, OperatingPointVariableSpecification, Read, ReactionSpecification, SmallSignalSourceSpecification, TermEnd, TermSpecification,
    ToleranceSource, TraceSpecification, Write,
};

/// The row a present pin index names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlanPin {
    /// A continuous pin.
    Continuous(ContinuousPinIndex),
    /// A discrete pin.
    Discrete(DiscretePinIndex),
    /// An event pin.
    Event(EventPinIndex),
}

/// The row a present watch index names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlanWatch {
    /// A crossing.
    Crossing(CrossingIndex),
    /// The watch a step-bound write adds.
    StepBound,
    /// A trace.
    Trace(TraceIndex),
}

/// The shape of one body being built, and the present numbering of its pins and watches.
#[derive(Debug, Default)]
pub(crate) struct PlanShape {
    builder: ShapeBuilder,
    pins: Vec<PlanPin>,
    ports: u32,
    watches: Vec<PlanWatch>,
    limits: u32,
    /// The operating-point variable of each observable the shape carries, by the observable's index in its body.
    variables: Vec<(u32, OperatingPointVariableIndex)>,
    refusals: Vec<String>,
}

impl PlanShape {
    /// An empty shape.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The builder, taken.
    pub(crate) fn into_builder(self) -> ShapeBuilder {
        self.builder
    }

    /// The linkage of the next port: ports are added in position order.
    pub(crate) fn next_port(&mut self) -> Linkage {
        self.ports += 1;
        Linkage::port(self.ports - 1)
    }

    /// The present index the next pin gets.
    pub(crate) fn next_pin(&self) -> u32 {
        self.pins.len() as u32
    }

    /// Adds a continuous pin; returns its present index.
    pub(crate) fn continuous_pin(&mut self, pin: ContinuousPinSpecification<'_>) -> u32 {
        let present = self.next_pin();
        let index = self.builder.continuous_pin(pin);
        self.pins.push(PlanPin::Continuous(index));
        present
    }

    /// Adds a discrete pin; returns its present index.
    pub(crate) fn discrete_pin(&mut self, pin: DiscretePinSpecification<'_>) -> u32 {
        let present = self.next_pin();
        let index = self.builder.discrete_pin(pin);
        self.pins.push(PlanPin::Discrete(index));
        present
    }

    /// Adds an event pin; returns its present index.
    pub(crate) fn event_pin(&mut self, pin: EventPinSpecification<'_>) -> u32 {
        let present = self.next_pin();
        let index = self.builder.event_pin(pin);
        self.pins.push(PlanPin::Event(index));
        present
    }

    /// The row of present pin `present`; `None` past the last pin (a missing pin of the plan, which the caller names).
    pub(crate) fn pin(&self, present: u32) -> Option<PlanPin> {
        self.pins.get(present as usize).copied()
    }

    /// The continuous pin at present index `present`.
    pub(crate) fn continuous(&self, present: u32) -> Option<ContinuousPinIndex> {
        match self.pin(present)? {
            PlanPin::Continuous(index) => Some(index),
            _ => None,
        }
    }

    /// The discrete pin at present index `present`.
    pub(crate) fn discrete(&self, present: u32) -> Option<DiscretePinIndex> {
        match self.pin(present)? {
            PlanPin::Discrete(index) => Some(index),
            _ => None,
        }
    }

    /// The event pin at present index `present`.
    pub(crate) fn event(&self, present: u32) -> Option<EventPinIndex> {
        match self.pin(present)? {
            PlanPin::Event(index) => Some(index),
            _ => None,
        }
    }

    /// Adds a term; its index is its present index.
    pub(crate) fn term(&mut self, term: TermSpecification<'_>) -> TermIndex {
        self.builder.term(term)
    }

    /// Adds a limit; its index is its present input index.
    pub(crate) fn limit(&mut self, limit: LimitSpecification<'_>) -> LimitIndex {
        self.limits += 1;
        self.builder.limit(limit)
    }

    /// Adds a small-signal source; the stimuli come before the noise sources, after the limits.
    pub(crate) fn small_signal_source(&mut self, source: SmallSignalSourceSpecification<'_>) -> SmallSignalSourceIndex {
        self.builder.small_signal_source(source)
    }

    /// Adds a crossing; returns its present watch index.
    pub(crate) fn crossing(&mut self, crossing: CrossingSpecification<'_>) -> u32 {
        let index = self.builder.crossing(crossing);
        self.watches.push(PlanWatch::Crossing(index));
        self.watches.len() as u32 - 1
    }

    /// Counts the step-bound watch the write of a `bound_step` function adds, after the crossings; returns its
    /// present watch index.
    pub(crate) fn step_bound_watch(&mut self) -> u32 {
        self.watches.push(PlanWatch::StepBound);
        self.watches.len() as u32 - 1
    }

    /// Adds a trace, after the step-bound watches; returns its present watch index.
    pub(crate) fn trace(&mut self, trace: TraceSpecification<'_>) -> u32 {
        let index = self.builder.trace(trace);
        self.watches.push(PlanWatch::Trace(index));
        self.watches.len() as u32 - 1
    }

    /// Adds the operating-point variable of observable `observable` of the body.
    pub(crate) fn operating_point_variable(&mut self, observable: u32, variable: OperatingPointVariableSpecification<'_>) {
        let index = self.builder.operating_point_variable(variable);
        self.variables.push((observable, index));
    }

    /// The write of the value of observable `observable`; a variable past the table when the shape carries none for it,
    /// which `freeze` refuses naming the function.
    pub(crate) fn variable_write(&self, observable: u32) -> Write {
        let index = self.variables.iter().find(|(k, _)| *k == observable).map_or(OperatingPointVariableIndex::at(Self::MISSING), |(_, index)| *index);
        Write::operating_point_variable_value(index)
    }

    /// The row of present watch `present`.
    pub(crate) fn watch(&self, present: u32) -> Option<PlanWatch> {
        self.watches.get(present as usize).copied()
    }

    /// The byte length of a read of `read`.
    pub(crate) fn read_length(&self, read: Read) -> u32 {
        self.builder.read_length(read).unwrap_or(0)
    }

    /// The byte length of a write of `write`.
    pub(crate) fn write_length(&self, write: Write) -> u32 {
        self.builder.write_length(write).unwrap_or(0)
    }

    /// Adds a function.
    pub(crate) fn function(&mut self, function: FunctionSpecification<'_>) {
        if FunctionKind::of(&function) == FunctionKind::Analog {
            self.note_array_reads(&function);
        }
        self.builder.function(function);
    }

    /// The first thing the shape was given that the plan refuses, if any: an analog function that reads an array
    /// pin (ABI §7.3 condition 3; the elaborator never emits one, a foreign producer had no guard).
    pub(crate) fn refusal(&self) -> Option<&str> {
        self.refusals.first().map(String::as_str)
    }

    /// Notes each read of the analog function `function` that names a discrete pin that is an array.
    fn note_array_reads(&mut self, function: &FunctionSpecification<'_>) {
        for typed in &function.reads {
            if let Some(pin) = self.array_pin_read(typed.read) {
                self.refusals.push(format!("the analog function {} reads the array pin {pin}; analog code reads no array (ABI 7.3)", function.name));
            }
        }
    }

    /// The name of the array pin a read of a discrete pin aspect names, if it names one.
    fn array_pin_read(&self, read: Read) -> Option<String> {
        if !matches!(read.aspect(), Aspect::DiscretePinValue | Aspect::DiscretePinPrevious | Aspect::DiscretePinChanged) {
            return None;
        }
        self.builder.pins().into_iter().find_map(|pin| match pin {
            AuthoredPin::Discrete(index, specification) if index.position() == read.index() && specification.element_count.is_some() => Some(specification.name.to_string()),
            _ => None,
        })
    }

    /// Adds a reaction.
    pub(crate) fn reaction(&mut self, reaction: ReactionSpecification<'_>) {
        self.builder.reaction(reaction);
    }

    /// A pin past every table: a read or write of it names no row, and `freeze` refuses it naming the function.
    const MISSING: u32 = u32::MAX;

    /// The read of an aspect (`aspect::DISCRETE_PIN_*`) of a present pin: a continuous pin's value, an event pin's
    /// firing, or the aspect of a discrete pin.
    pub(crate) fn pin_read(&self, present: u32, at: u32) -> Read {
        match (self.pin(present), at) {
            (Some(PlanPin::Continuous(index)), _) => Read::continuous_pin_value(index),
            (Some(PlanPin::Event(index)), _) => Read::event_pin_fired(index),
            (Some(PlanPin::Discrete(index)), aspect::DISCRETE_PIN_PREVIOUS) => Read::discrete_pin_previous(index),
            (Some(PlanPin::Discrete(index)), aspect::DISCRETE_PIN_CHANGED) => Read::discrete_pin_changed(index),
            (Some(PlanPin::Discrete(index)), _) => Read::discrete_pin_value(index),
            (None, _) => Read::discrete_pin_value(DiscretePinIndex::at(Self::MISSING)),
        }
    }

    /// The read of an aspect (`aspect::LIMIT_*`) of a present input: the limits, then the small-signal sources.
    pub(crate) fn input_read(&self, index: u32, at: u32) -> Read {
        match at {
            aspect::LIMIT_PREVIOUS => Read::limit_previous(LimitIndex::at(index)),
            aspect::LIMIT_AGE => Read::limit_age(LimitIndex::at(index)),
            _ if index < self.limits => Read::limit_value(LimitIndex::at(index)),
            _ => Read::small_signal_source_value(SmallSignalSourceIndex::at(index - self.limits)),
        }
    }

    /// The write of an aspect of a present pin: an event pin fires through `EVENT_PIN_FIRED`.
    pub(crate) fn pin_write(&self, present: u32, at: u32) -> Write {
        match at {
            aspect::EVENT_PIN_FIRED => Write::event_pin_fired(self.event(present).unwrap_or(EventPinIndex::at(Self::MISSING))),
            _ => Write::discrete_pin_value(self.discrete(present).unwrap_or(DiscretePinIndex::at(Self::MISSING))),
        }
    }

    /// The write of an aspect of a term: its delay for `TERM_DELAY`, else its value.
    pub(crate) fn term_write(&self, index: u32, at: u32) -> Write {
        match at {
            aspect::TERM_DELAY => Write::term_delay(TermIndex::at(index)),
            aspect::TERM_KERNEL_VALUE => Write::term_kernel_value(TermIndex::at(index)),
            aspect::TERM_STEADY_GAIN => Write::term_steady_gain(TermIndex::at(index)),
            aspect::TERM_RESPONSE => Write::term_response(TermIndex::at(index)),
            _ => Write::term_value(TermIndex::at(index)),
        }
    }

    /// The write of an aspect of a present input: a limit's proposed or held value, else the strength of a
    /// small-signal source (one write: a stimulus's real and imaginary parts are its two halves).
    pub(crate) fn input_write(&self, index: u32, at: u32) -> Write {
        match at {
            aspect::LIMIT_PROPOSED => Write::limit_proposed(LimitIndex::at(index)),
            aspect::LIMIT_VALUE => Write::limit_value(LimitIndex::at(index)),
            _ => Write::small_signal_source_strength(SmallSignalSourceIndex::at(index.wrapping_sub(self.limits))),
        }
    }

    /// The write of a present watch: a crossing's value, a trace's record, or a step bound.
    pub(crate) fn watch_write(&self, index: u32) -> Write {
        match self.watch(index) {
            Some(PlanWatch::Crossing(index)) => Write::crossing_value(index),
            Some(PlanWatch::Trace(index)) => Write::trace_record(index),
            _ => Write::step_bound(),
        }
    }

    /// The end of a term at present pin `present`: the reference node for `GROUND`.
    pub(crate) fn term_end(&self, present: u32) -> TermEnd {
        if present == GROUND {
            return TermEnd::Ground;
        }
        TermEnd::Pin(self.continuous(present).unwrap_or(ContinuousPinIndex::at(Self::MISSING)))
    }

    /// The tolerance or bound present pin `present` gives: the session's own for `SESSION_DEFAULT`.
    pub(crate) fn tolerance(&self, present: u32) -> ToleranceSource {
        if present == SESSION_DEFAULT {
            return ToleranceSource::SessionDefault;
        }
        ToleranceSource::Pin(self.discrete(present).unwrap_or(DiscretePinIndex::at(Self::MISSING)))
    }
}
