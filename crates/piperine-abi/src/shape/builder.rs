//! The shape builder (ABI §3 to §7): an author adds one specification per row
//! of a table and gets back the typed index of the row; `freeze` checks the
//! shape and shares it. Until the raw layout flips (step D of the migration),
//! a frozen shape is the present raw `Shape`, written by [`Lowering`].

use std::fmt;
use std::sync::Arc;

use crate::raw::{ArrayView, RawShape};
use crate::shape::index::{
    ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, FunctionIndex, LimitIndex, OperatingPointVariableIndex, ReactionIndex,
    SmallSignalSourceIndex, TermIndex, TraceIndex,
};
use crate::shape::kept::{
    KeptContinuousPin, KeptCrossing, KeptDiscretePin, KeptEventPin, KeptFunction, KeptLayoutRow, KeptLimit, KeptReaction, KeptSmallSignalSource,
    KeptTerm,
};
use crate::shape::lowering::{LoweredPins, Lowering, TablePin};
use crate::shape::ShapeBuffer;
use crate::shape::specification::{
    Aspect, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification, FunctionSpecification,
    LimitSpecification, OperatingPointVariableSpecification, Read, ReactionSpecification, ShapeTables, SmallSignalSourceKind, SmallSignalSourceSpecification, TermSpecification,
    TraceSpecification, TypedRead, TypedWrite, Write,
};
use crate::shape::ShapeRef;
use crate::validate::{ShapeError, Validator};

/// The rows of every table of a shape, each copied from the specification the author lent at the call. The
/// layouts live in `storage`, the owned buffer of the present layout; the typed indices are the only thing new.
#[derive(Debug, Default)]
pub struct ShapeBuilder {
    pub(super) continuous_pins: Vec<KeptContinuousPin>,
    pub(super) discrete_pins: Vec<KeptDiscretePin>,
    pub(super) event_pins: Vec<KeptEventPin>,
    pub(super) terms: Vec<KeptTerm>,
    pub(super) limits: Vec<KeptLimit>,
    pub(super) small_signal_sources: Vec<KeptSmallSignalSource>,
    pub(super) crossings: Vec<KeptCrossing>,
    pub(super) operating_point_variables: Vec<KeptLayoutRow>,
    pub(super) traces: Vec<KeptLayoutRow>,
    pub(super) functions: Vec<KeptFunction>,
    pub(super) reactions: Vec<KeptReaction>,
    /// The row each pin call added, in call order across the three pin tables: the order of the pins that are
    /// neither parameters nor ports.
    pub(super) pin_calls: Vec<TablePin>,
    /// Where the copied layouts live.
    storage: ShapeBuffer,
}

impl ShapeBuilder {
    /// An empty shape.
    pub fn new() -> Self {
        Self::default()
    }

    /// The position the next row of a table of `length` rows gets.
    fn next_position(length: usize) -> u32 {
        u32::try_from(length).expect("a table of a shape holds at most u32::MAX rows")
    }

    /// Adds a continuous pin; returns its index.
    pub fn continuous_pin(&mut self, pin: ContinuousPinSpecification<'_>) -> ContinuousPinIndex {
        self.continuous_pins.push(KeptContinuousPin::keep(&pin));
        self.pin_calls.push(TablePin::Continuous(self.continuous_pins.len() - 1));
        ContinuousPinIndex::at(Self::next_position(self.continuous_pins.len() - 1))
    }

    /// Adds a discrete pin; returns its index.
    pub fn discrete_pin(&mut self, pin: DiscretePinSpecification<'_>) -> DiscretePinIndex {
        self.discrete_pins.push(KeptDiscretePin::keep(&pin, &mut self.storage));
        self.pin_calls.push(TablePin::Discrete(self.discrete_pins.len() - 1));
        DiscretePinIndex::at(Self::next_position(self.discrete_pins.len() - 1))
    }

    /// Adds an event pin; returns its index.
    pub fn event_pin(&mut self, pin: EventPinSpecification<'_>) -> EventPinIndex {
        self.event_pins.push(KeptEventPin::keep(&pin));
        self.pin_calls.push(TablePin::Event(self.event_pins.len() - 1));
        EventPinIndex::at(Self::next_position(self.event_pins.len() - 1))
    }

    /// Adds a term; returns its index.
    pub fn term(&mut self, term: TermSpecification<'_>) -> TermIndex {
        self.terms.push(KeptTerm::keep(&term));
        TermIndex::at(Self::next_position(self.terms.len() - 1))
    }

    /// Adds a limit; returns its index.
    pub fn limit(&mut self, limit: LimitSpecification<'_>) -> LimitIndex {
        self.limits.push(KeptLimit::keep(&limit));
        LimitIndex::at(Self::next_position(self.limits.len() - 1))
    }

    /// Adds a small-signal source; returns its index.
    pub fn small_signal_source(&mut self, source: SmallSignalSourceSpecification<'_>) -> SmallSignalSourceIndex {
        self.small_signal_sources.push(KeptSmallSignalSource::keep(&source));
        SmallSignalSourceIndex::at(Self::next_position(self.small_signal_sources.len() - 1))
    }

    /// Adds a crossing; returns its index.
    pub fn crossing(&mut self, crossing: CrossingSpecification<'_>) -> CrossingIndex {
        self.crossings.push(KeptCrossing::keep(&crossing));
        CrossingIndex::at(Self::next_position(self.crossings.len() - 1))
    }

    /// Adds an operating-point variable; returns its index.
    pub fn operating_point_variable(&mut self, variable: OperatingPointVariableSpecification<'_>) -> OperatingPointVariableIndex {
        self.operating_point_variables.push(KeptLayoutRow::variable(&variable, &mut self.storage));
        OperatingPointVariableIndex::at(Self::next_position(self.operating_point_variables.len() - 1))
    }

    /// Adds a trace; returns its index.
    pub fn trace(&mut self, trace: TraceSpecification<'_>) -> TraceIndex {
        self.traces.push(KeptLayoutRow::trace(&trace, &mut self.storage));
        TraceIndex::at(Self::next_position(self.traces.len() - 1))
    }

    /// Adds a function; returns its index.
    pub fn function(&mut self, function: FunctionSpecification<'_>) -> FunctionIndex {
        self.functions.push(KeptFunction::keep(function));
        FunctionIndex::at(Self::next_position(self.functions.len() - 1))
    }

    /// Adds a reaction; returns its index.
    pub fn reaction(&mut self, reaction: ReactionSpecification<'_>) -> ReactionIndex {
        self.reactions.push(KeptReaction::keep(reaction));
        ReactionIndex::at(Self::next_position(self.reactions.len() - 1))
    }

    /// The byte length a read of `read` has (ABI §7.1); `None` when the row it names does not exist.
    pub fn read_length(&self, read: Read) -> Option<u32> {
        AspectLengths::length_of(self, read.aspect(), read.index(), read.element_number())
    }

    /// The byte length a write of `write` has (ABI §7.1); `None` when the row it names does not exist.
    pub fn write_length(&self, write: Write) -> Option<u32> {
        AspectLengths::length_of(self, write.aspect(), write.index(), 0)
    }

    /// The pins, in the order of the calls that added them, each with its index.
    pub fn pins(&self) -> Vec<AuthoredPin<'_>> {
        self.pin_calls
            .iter()
            .map(|pin| match *pin {
                TablePin::Continuous(row) => AuthoredPin::Continuous(ContinuousPinIndex::at(row as u32), self.continuous_pins[row].view()),
                TablePin::Discrete(row) => AuthoredPin::Discrete(DiscretePinIndex::at(row as u32), self.discrete_pins[row].view()),
                TablePin::Event(row) => AuthoredPin::Event(EventPinIndex::at(row as u32), self.event_pins[row].view()),
            })
            .collect()
    }

    /// The terms, in table order.
    pub fn terms(&self) -> Vec<TermSpecification<'_>> {
        self.terms.iter().map(KeptTerm::view).collect()
    }

    /// The limits, in table order.
    pub fn limits(&self) -> Vec<LimitSpecification<'_>> {
        self.limits.iter().map(KeptLimit::view).collect()
    }

    /// The small-signal sources, in table order.
    pub fn small_signal_sources(&self) -> Vec<SmallSignalSourceSpecification<'_>> {
        self.small_signal_sources.iter().map(KeptSmallSignalSource::view).collect()
    }

    /// The crossings, in table order.
    pub fn crossings(&self) -> Vec<CrossingSpecification<'_>> {
        self.crossings.iter().map(KeptCrossing::view).collect()
    }

    /// The operating-point variables, in table order.
    pub fn operating_point_variables(&self) -> Vec<OperatingPointVariableSpecification<'_>> {
        self.operating_point_variables.iter().map(KeptLayoutRow::variable_view).collect()
    }

    /// The traces, in table order.
    pub fn traces(&self) -> Vec<TraceSpecification<'_>> {
        self.traces.iter().map(KeptLayoutRow::trace_view).collect()
    }

    /// The functions, in table order.
    pub fn functions(&self) -> Vec<FunctionSpecification<'_>> {
        self.functions.iter().map(KeptFunction::view).collect()
    }

    /// The reactions, in table order.
    pub fn reactions(&self) -> Vec<ReactionSpecification<'_>> {
        self.reactions.iter().map(KeptReaction::view).collect()
    }

    /// Every table, each in index order.
    pub fn tables(&self) -> ShapeTables<'_> {
        ShapeTables {
            continuous_pins: self.continuous_pins.iter().map(KeptContinuousPin::view).collect(),
            discrete_pins: self.discrete_pins.iter().map(KeptDiscretePin::view).collect(),
            event_pins: self.event_pins.iter().map(KeptEventPin::view).collect(),
            terms: self.terms(),
            limits: self.limits(),
            small_signal_sources: self.small_signal_sources(),
            crossings: self.crossings(),
            operating_point_variables: self.operating_point_variables(),
            traces: self.traces(),
            functions: self.functions(),
            reactions: self.reactions(),
        }
    }

    /// Checks the shape and shares it: the rows are lowered to the present layout and validated, and every typed
    /// read and write must have the byte length its aspect gives (ABI §7.1).
    pub fn freeze(&self) -> Result<SharedShape, ShapeRefused> {
        let lowered = Lowering::of(self)?;
        Validator::validate(lowered.buffer.shape()).map_err(ShapeRefused::Validation)?;
        AspectLengths { builder: self }.check()?;
        Ok(SharedShape { present: lowered.buffer.freeze(), pins: Arc::new(lowered.pins) })
    }
}

/// One pin of a builder, with its index in its table: what a printer of the builder's calls reads.
#[derive(Clone, Debug)]
pub enum AuthoredPin<'a> {
    /// A row of the continuous pin table.
    Continuous(ContinuousPinIndex, ContinuousPinSpecification<'a>),
    /// A row of the discrete pin table.
    Discrete(DiscretePinIndex, DiscretePinSpecification<'a>),
    /// A row of the event pin table.
    Event(EventPinIndex, EventPinSpecification<'a>),
}

/// The rows of a shape whose entries give an aspect its byte length (ABI §7.1): what the builder and the reading view
/// both answer, so the two give every aspect the same length.
pub(crate) trait SizedRows {
    /// The byte length of the value of the discrete pin at `row`; `None` past its table.
    fn discrete_pin_size(&self, row: usize) -> Option<u32>;
    /// The kind of the small-signal source at `row`; `None` past its table.
    fn small_signal_source_kind(&self, row: usize) -> Option<SmallSignalSourceKind>;
    /// The byte length of the operating-point variable at `row`; `None` past its table.
    fn operating_point_variable_size(&self, row: usize) -> Option<u32>;
    /// The byte length of the record of the trace at `row`; `None` past its table.
    fn trace_size(&self, row: usize) -> Option<u32>;
}

impl SizedRows for ShapeBuilder {
    fn discrete_pin_size(&self, row: usize) -> Option<u32> {
        self.discrete_pins.get(row).map(|pin| pin.view().layout.size)
    }

    fn small_signal_source_kind(&self, row: usize) -> Option<SmallSignalSourceKind> {
        self.small_signal_sources.get(row).map(|source| source.view().kind)
    }

    fn operating_point_variable_size(&self, row: usize) -> Option<u32> {
        self.operating_point_variables.get(row).map(|variable| variable.variable_view().layout.size)
    }

    fn trace_size(&self, row: usize) -> Option<u32> {
        self.traces.get(row).map(|trace| trace.trace_view().layout.size)
    }
}

/// The byte lengths the aspects of one shape give (ABI §7.1), and the check of every typed read and write against
/// them.
pub(crate) struct AspectLengths<'b> {
    /// The shape whose tables give the lengths.
    builder: &'b ShapeBuilder,
}

impl AspectLengths<'_> {
    /// The byte length of a real, an `I64` or a step bound.
    const REAL: u32 = 8;
    /// The byte length of a flag.
    const FLAG: u32 = 1;

    /// Every typed read and write of every function and reaction has its aspect's byte length.
    fn check(&self) -> Result<(), ShapeRefused> {
        for function in self.builder.functions.iter().map(KeptFunction::view) {
            self.check_reads(&format!("function {}", function.name), function.origin, &function.reads)?;
            self.check_writes(&format!("function {}", function.name), function.origin, &function.writes)?;
        }
        for reaction in self.builder.reactions.iter().map(KeptReaction::view) {
            self.check_reads(&format!("reaction {}", reaction.name), reaction.origin, &reaction.reads)?;
        }
        Ok(())
    }

    /// Each read of an entry has its aspect's byte length.
    fn check_reads(&self, entry: &str, origin: &str, reads: &[TypedRead]) -> Result<(), ShapeRefused> {
        for (position, typed) in reads.iter().enumerate() {
            let length = Self::length_of(self.builder, typed.read.aspect(), typed.read.index(), typed.read.element_number());
            self.compare(ByteLengthMismatch::named(entry, origin, "read", position), typed.read.aspect(), length, typed.byte_length)?;
        }
        Ok(())
    }

    /// Each write of an entry has its aspect's byte length.
    fn check_writes(&self, entry: &str, origin: &str, writes: &[TypedWrite]) -> Result<(), ShapeRefused> {
        for (position, typed) in writes.iter().enumerate() {
            let length = Self::length_of(self.builder, typed.write.aspect(), typed.write.index(), 0);
            self.compare(ByteLengthMismatch::named(entry, origin, "write", position), typed.write.aspect(), length, typed.byte_length)?;
        }
        Ok(())
    }

    /// Refuses a typed length that differs from the aspect's.
    fn compare(&self, mismatch: ByteLengthMismatch, aspect: Aspect, expected: Option<u32>, given: u32) -> Result<(), ShapeRefused> {
        match expected {
            Some(expected) if expected == given => Ok(()),
            expected => Err(ShapeRefused::ByteLength(ByteLengthMismatch { aspect: Some(aspect), expected, given, ..mismatch })),
        }
    }

    /// The byte length of an aspect of the row `index` of its table in `rows`; `None` when the row does not exist.
    pub(crate) fn length_of(rows: &impl SizedRows, aspect: Aspect, index: u32, element: u64) -> Option<u32> {
        let row = index as usize;
        match aspect {
            Aspect::DiscretePinValue | Aspect::DiscretePinPrevious if element == Read::WHOLE_ARRAY => Some(size_of::<ArrayView>() as u32),
            Aspect::DiscretePinValue | Aspect::DiscretePinPrevious => rows.discrete_pin_size(row),
            Aspect::SmallSignalSourceStrength => rows.small_signal_source_kind(row).map(SmallSignalSourceKind::strength_bytes),
            Aspect::OperatingPointVariableValue => rows.operating_point_variable_size(row),
            Aspect::TraceRecord => rows.trace_size(row),
            Aspect::DiscretePinChanged | Aspect::EventPinFired | Aspect::LimitAge | Aspect::Equilibrium => Some(Self::FLAG),
            _ => Some(Self::REAL),
        }
    }
}

/// A typed read or write whose byte length is not its aspect's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ByteLengthMismatch {
    /// The function or reaction, by kind and name.
    pub entry: String,
    /// Its source position.
    pub origin: String,
    /// `read` or `write`.
    pub access: &'static str,
    /// The position of the read or write in its list.
    pub position: usize,
    /// The aspect read or written.
    pub aspect: Option<Aspect>,
    /// The aspect's byte length; `None` when the row it names does not exist.
    pub expected: Option<u32>,
    /// The byte length of the type the author gave.
    pub given: u32,
}

impl ByteLengthMismatch {
    /// A mismatch of one read or write of an entry, its lengths still to be given.
    fn named(entry: &str, origin: &str, access: &'static str, position: usize) -> Self {
        Self { entry: entry.to_string(), origin: origin.to_string(), access, position, aspect: None, expected: None, given: 0 }
    }
}

/// Why a shape was refused at `freeze`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShapeRefused {
    /// A typed read or write whose byte length is not its aspect's (ABI §7.1).
    ByteLength(ByteLengthMismatch),
    /// A typed index past the end of its table.
    IndexOutOfRange {
        /// The row that holds the index, by kind and name.
        entry: String,
        /// The table the index names.
        table: &'static str,
        /// The index.
        position: u32,
    },
    /// Port positions that are not each of `0` to one less than the number of ports, once (ABI §5.1).
    PortPositions {
        /// The positions, in the order of the pin tables.
        positions: Vec<u32>,
    },
    /// Two parameters of one name (ABI §5.2).
    ParameterNamedTwice {
        /// The name.
        name: String,
    },
    /// A read or a write of an aspect the entry may not use that way, or a commit site on another target (ABI §7.3,
    /// §7.5).
    AspectNotAllowed {
        /// The row that holds it, by kind and name.
        entry: String,
        /// The aspect.
        aspect: Aspect,
        /// `read`, `write` or `commit target`.
        access: &'static str,
    },
    /// A rule of the present layout's validator.
    Validation(ShapeError),
}

impl fmt::Display for ShapeRefused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShapeRefused::ByteLength(mismatch) => write!(
                formatter,
                "{}: {} {} {} of {:?}: the type has {} bytes, the aspect {}",
                mismatch.origin,
                mismatch.entry,
                mismatch.access,
                mismatch.position,
                mismatch.aspect,
                mismatch.given,
                mismatch.expected.map_or("names no row".to_string(), |expected| format!("has {expected}"))
            ),
            ShapeRefused::IndexOutOfRange { entry, table, position } => write!(formatter, "{entry}: index {position} is past the end of {table}"),
            ShapeRefused::PortPositions { positions } => write!(formatter, "port positions {positions:?} are not 0 to {} once each", positions.len()),
            ShapeRefused::ParameterNamedTwice { name } => write!(formatter, "two parameters are named {name}"),
            ShapeRefused::AspectNotAllowed { entry, aspect, access } => write!(formatter, "{entry}: {aspect:?} is not allowed as a {access}"),
            ShapeRefused::Validation(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for ShapeRefused {}

/// A frozen shape, shared by every instance of equal structure. Until the raw layout flips it holds the present raw
/// shape that [`Lowering`] wrote, and the numbering of its pins: the present list alone does not say which row of
/// its table a pin was, and the thunks need that to hand a parameter's value to the device by its discrete pin.
#[derive(Clone, Debug)]
pub struct SharedShape {
    present: ShapeRef,
    pins: Arc<LoweredPins>,
}

impl SharedShape {
    /// The present shape, as the present `Device` and `Factory` return it.
    pub fn present(&self) -> &ShapeRef {
        &self.present
    }

    /// The raw shape.
    pub fn raw(&self) -> &RawShape<'_> {
        self.present.shape()
    }

    /// The discrete pin that lowered to the present pin `present`; `None` for a pin of another table, or none.
    pub fn discrete_pin_at(&self, present: u32) -> Option<DiscretePinIndex> {
        self.pins.discrete_pin_at(present)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{BIT, F64};
    use crate::shape::specification::{Linkage, TermEnd, TermOperator, Write};

    /// A resistor on the builder: two ports, a parameter, a term and the function that writes it.
    struct Resistor;

    impl Resistor {
        fn shape(current: CurrentFunction) -> ShapeBuilder {
            let mut builder = ShapeBuilder::new();
            let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
            let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
            let r = builder.discrete_pin(DiscretePinSpecification::new("r", &F64, Linkage::parameter()).initial_value(&[0, 0, 0, 0, 0, 0, 240, 63]));
            let i = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)));
            let mut function = FunctionSpecification::new("current").origin("r.msl:3:5");
            let read_p = function.read::<f64>(Read::continuous_pin_value(p));
            function.read::<f64>(Read::continuous_pin_value(n));
            match current {
                CurrentFunction::Matching => function.read::<f64>(Read::discrete_pin_value(r)),
                CurrentFunction::ShortRead => function.read::<f32>(Read::discrete_pin_value(r)),
                CurrentFunction::LongWrite => function.read::<f64>(Read::discrete_pin_value(r)),
            };
            let written = match current {
                CurrentFunction::LongWrite => function.write::<[f64; 2]>(Write::term_value(i)),
                _ => function.write::<f64>(Write::term_value(i)),
            };
            function.partial(written, read_p);
            builder.function(function);
            builder
        }
    }

    /// What the resistor's function gets wrong, if anything.
    #[derive(Clone, Copy)]
    enum CurrentFunction {
        Matching,
        ShortRead,
        LongWrite,
    }

    #[test]
    fn freeze_shares_the_present_shape_of_a_valid_builder() {
        let shared = Resistor::shape(CurrentFunction::Matching).freeze().expect("the resistor freezes");
        let names: Vec<&str> = shared.raw().pins.iter().map(|pin| pin.name.as_str()).collect();
        assert_eq!(names, ["r", "p", "n"]);
        assert_eq!(shared.present().shape().functions.len(), 1);
    }

    #[test]
    fn freeze_refuses_a_typed_read_whose_length_is_not_the_aspect_length() {
        let refused = Resistor::shape(CurrentFunction::ShortRead).freeze().err();
        let expected = ByteLengthMismatch {
            entry: "function current".into(),
            origin: "r.msl:3:5".into(),
            access: "read",
            position: 2,
            aspect: Some(Aspect::DiscretePinValue),
            expected: Some(8),
            given: 4,
        };
        assert_eq!(refused, Some(ShapeRefused::ByteLength(expected)));
    }

    #[test]
    fn freeze_refuses_a_typed_write_whose_length_is_not_the_aspect_length() {
        let refused = Resistor::shape(CurrentFunction::LongWrite).freeze().err();
        let expected = ByteLengthMismatch {
            entry: "function current".into(),
            origin: "r.msl:3:5".into(),
            access: "write",
            position: 0,
            aspect: Some(Aspect::TermValue),
            expected: Some(8),
            given: 16,
        };
        assert_eq!(refused, Some(ShapeRefused::ByteLength(expected)));
    }

    #[test]
    fn freeze_gives_a_whole_array_read_the_length_of_an_array_view() {
        let mut builder = ShapeBuilder::new();
        let memory = builder.discrete_pin(DiscretePinSpecification::new("memory", &BIT, Linkage::private()).element_count(4));
        let clock = builder.event_pin(crate::shape::specification::EventPinSpecification::new("clock", Linkage::private()));
        let mut reaction = ReactionSpecification::new("scan");
        reaction.triggered_by(clock);
        reaction.read::<u8>(Read::discrete_pin_value(memory).whole_array());
        builder.reaction(reaction);
        let Some(ShapeRefused::ByteLength(mismatch)) = builder.freeze().err() else { panic!("a whole-array read of one byte is refused") };
        assert_eq!((mismatch.expected, mismatch.given), (Some(size_of::<ArrayView>() as u32), 1));
    }

    #[test]
    fn freeze_refuses_what_the_present_validator_refuses() {
        let mut builder = ShapeBuilder::new();
        builder.discrete_pin(DiscretePinSpecification::new("condition", &F64, Linkage::private()).flag(crate::shape::specification::DiscretePinFlag::WhereCondition));
        let Some(ShapeRefused::Validation(error)) = builder.freeze().err() else { panic!("a where condition that is no boolean is refused") };
        assert_eq!(error.rule, crate::validate::Rule::CheckNotBool);
    }
}
