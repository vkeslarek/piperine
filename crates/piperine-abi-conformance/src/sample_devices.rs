//! The device the unit tests judge: a resistor with a comparator, written in Rust, conforming or broken in one way.
//!
//! What safe Rust cannot do (write past a buffer, leave an entry null, commit outside a site) is tested on the rules themselves here and, end to end, by the
//! device written in C of `fixtures/`.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::thread::ThreadId;

use piperine_abi::device::{DeviceFactory, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, F64};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{SharedShape, ShapeBuilder};
use piperine_abi::shape::index::{CommitSiteIndex, ContinuousPinIndex, DiscretePinIndex, FunctionIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinFlag, DiscretePinSpecification, EventPinSpecification,
    FunctionSpecification, Linkage, Read, ReactionSpecification, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::{CheckName, CheckOutcome, ConformanceLine, ConformanceSink, LibraryConformance};

/// The one way in which a sample device breaks the ABI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleDefect {
    /// None: it conforms.
    None,
    /// None: it has no reaction.
    NoReaction,
    /// None: its parameter has no default, and it faults without a value.
    NeedsResistance,
    /// None: its reaction is irreversible.
    Irreversible,
    /// None: `create` always faults.
    NeverCreates,
    /// None: `current` always faults.
    AlwaysFaults,
    /// Two ports at one position in the default shape (§2.2).
    InvalidDefaultShape,
    /// A shape of its own for every instance (§2.2).
    AnotherShape,
    /// It takes no value at all (§2.5).
    RefusesValues,
    /// The created shape has no parameter (§3.3).
    LacksParameter,
    /// It keeps the address of the first read it saw (§8.1.2).
    KeepsAddress,
    /// It reads otherwise at an address that is no multiple of 8 (§8.1.3).
    NeedsAlignment,
    /// The state of others changes when an instance is destroyed (§8.3).
    DestroyChangesOthers,
    /// `current` adds the number of its calls (§8.4).
    CountsCalls,
    /// `current` adds the voltage `threshold` saw last (§8.4).
    UsesAnotherFunction,
    /// The partial of `current` against the second voltage has the wrong sign (§8.4).
    WrongPartial,
    /// The value of `current` depends on the wanted flags (§8.4).
    ReadsDemand,
    /// `current` answers RESHAPE (§8.4).
    AsksForAnotherShape,
    /// `compare` commits another value at every call (§8.5).
    ReactionKeepsState,
    /// `compare` commits now where its site promises a delay (§8.6).
    CommitsEarly,
    /// `current` adds the number of the instance (§12.2).
    CountsInstances,
    /// `current` adds one on another thread than its creator's (§12.5).
    KeepsThread,
    /// `create` faults on every thread but the first that called it (§12.6).
    CreatesOnOneThread,
}

/// The instances of `CountsInstances` created so far; the one test of that defect runs them.
static INSTANCES: AtomicU64 = AtomicU64::new(0);
/// The instances of `DestroyChangesOthers` destroyed so far; the one test of that defect runs them.
static DESTROYED: AtomicU64 = AtomicU64::new(0);
/// The calls of an irreversible `compare`; the one test of that device runs them.
static IRREVERSIBLE_CALLS: AtomicUsize = AtomicUsize::new(0);

/// The device type: the shape it gives by default and the one its instances have.
pub struct SampleDevice {
    defect: SampleDefect,
    default_shape: SharedShape,
    created_shape: SharedShape,
    /// The thread of the first `create`.
    first_thread: OnceLock<ThreadId>,
}

/// One instance, with the state a device must not have.
pub struct SampleInstance {
    defect: SampleDefect,
    own_thread: ThreadId,
    number: u64,
    calls: AtomicU64,
    voltage: AtomicU64,
    address: AtomicUsize,
}

impl Drop for SampleInstance {
    /// Counts the instance as destroyed, for the defect that is about it.
    fn drop(&mut self) {
        if self.defect == SampleDefect::DestroyChangesOthers {
            DESTROYED.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl SampleDevice {
    /// The position of the parameter `resistance` in the discrete pin table.
    pub const RESISTANCE: u32 = 0;
    /// The resistance by default, in ohms.
    pub const DEFAULT_RESISTANCE: f64 = 1000.0;
    /// The position of the function `current`.
    pub const CURRENT: u32 = 0;
    /// The position of the function `threshold`.
    const THRESHOLD: u32 = 1;
    /// The position of the function `admitted`, which computes the where condition of the parameter.
    pub const CONDITION: u32 = 2;
    /// The voltage above which `compare` commits a one.
    const LEVEL: f64 = 1.0;
    /// The delay of a commit of `compare`, in seconds.
    const DELAY: f64 = 1e-9;

    /// The device type with `defect`, kept until the process ends.
    pub fn device_type(defect: SampleDefect) -> &'static RawDeviceType {
        let builder = Self::shape(defect);
        let created_shape = match defect {
            SampleDefect::LacksParameter => Self::shape_with(defect, Linkage::private()),
            SampleDefect::AnotherShape => {
                let mut other = Self::shape(defect);
                other.discrete_pin(DiscretePinSpecification::new("extra", &BIT, Linkage::private()));
                other
            }
            SampleDefect::InvalidDefaultShape => Self::shape(SampleDefect::None),
            _ => Self::shape(defect),
        };
        let created_shape = created_shape.freeze().expect("the created shape is valid");
        let factory: &'static SampleDevice = Box::leak(Box::new(SampleDevice { defect, default_shape: builder.written_unchecked(), created_shape, first_thread: OnceLock::new() }));
        Box::leak(Box::new(RawDeviceType::made_by("sample", factory)))
    }

    /// The calls of an irreversible `compare` so far.
    pub fn irreversible_calls() -> usize {
        IRREVERSIBLE_CALLS.load(Ordering::SeqCst)
    }

    /// The default shape with `defect`.
    fn shape(defect: SampleDefect) -> ShapeBuilder {
        Self::shape_with(defect, Linkage::parameter())
    }

    /// The shape with `defect` whose resistance has `linkage`.
    fn shape_with(defect: SampleDefect, linkage: Linkage) -> ShapeBuilder {
        let mut builder = ShapeBuilder::new();
        let second = if defect == SampleDefect::InvalidDefaultShape { 0 } else { 1 };
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(second)));
        let default = Self::DEFAULT_RESISTANCE.to_le_bytes();
        let mut parameter = DiscretePinSpecification::new("resistance", &F64, linkage);
        if defect != SampleDefect::NeedsResistance {
            parameter = parameter.initial_value(&default);
        }
        let resistance = builder.discrete_pin(parameter);
        let positive = builder.discrete_pin(DiscretePinSpecification::new("positive", &BIT, Linkage::private()).flag(DiscretePinFlag::WhereCondition));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)));
        Self::add_current(&mut builder, [p, n], resistance, Write::term_value(current));
        let rises = builder.event_pin(EventPinSpecification::new("rises", Linkage::private()));
        let crossing = builder.crossing(CrossingSpecification::new("rises", rises));
        let mut threshold = FunctionSpecification::new("threshold");
        let voltages = [threshold.read::<f64>(Read::continuous_pin_value(p)), threshold.read::<f64>(Read::continuous_pin_value(n))];
        let distance = threshold.write::<f64>(Write::crossing_value(crossing));
        voltages.into_iter().for_each(|voltage| threshold.partial(distance, voltage));
        builder.function(threshold);
        let mut admitted = FunctionSpecification::new("admitted");
        admitted.read::<f64>(Read::discrete_pin_value(resistance));
        admitted.write::<u8>(Write::discrete_pin_value(positive));
        builder.function(admitted);
        if defect != SampleDefect::NoReaction {
            let output = builder.discrete_pin(DiscretePinSpecification::new("output", &BIT, Linkage::private()));
            let mut compare = ReactionSpecification::new("compare");
            compare.triggered_by(rises);
            compare.read::<f64>(Read::continuous_pin_value(p));
            let delay = Self::DELAY.to_le_bytes();
            let least = builder.discrete_pin(DiscretePinSpecification::new("least", &F64, Linkage::private()).initial_value(&delay));
            compare.commit_site(CommitSiteSpecification::discrete_pin(output, 0, 1).minimum_delay(least));
            if defect == SampleDefect::Irreversible {
                compare.irreversible();
            }
            builder.reaction(compare);
        }
        builder
    }

    /// Adds the function `current`, of the voltages at `ends` and of `resistance`.
    fn add_current(builder: &mut ShapeBuilder, ends: [ContinuousPinIndex; 2], resistance: DiscretePinIndex, target: Write) {
        let mut current = FunctionSpecification::new("current");
        let mut reads: Vec<ReadPosition> = ends.into_iter().map(|pin| current.read::<f64>(Read::continuous_pin_value(pin))).collect();
        reads.push(current.read::<f64>(Read::discrete_pin_value(resistance)));
        let value = current.write::<f64>(target);
        reads.into_iter().for_each(|read| current.partial(value, read));
        builder.function(current);
    }
}

impl SampleInstance {
    /// `(p - n) / resistance` and its partials, with what the defect adds to the value.
    fn current(&self, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match self.defect {
            SampleDefect::AlwaysFaults => return Err(Fault::new(1, "the current is never known")),
            SampleDefect::AsksForAnotherShape => return Err(Fault::needs_another_shape("another shape")),
            _ => {}
        }
        let (p, n, resistance) = (frame.read::<f64>(ReadPosition::at(0))?, frame.read::<f64>(ReadPosition::at(1))?, frame.read::<f64>(ReadPosition::at(2))?);
        let value = (p - n) / resistance + self.added(frame)?;
        let sign = if self.defect == SampleDefect::WrongPartial { 1.0 } else { -1.0 };
        frame.write(WritePosition::at(0), &value)?;
        frame.partials(&[1.0 / resistance, sign / resistance, -(p - n) / resistance / resistance])
    }

    /// What the defect adds to the current: 0 for a device that keeps to its reads.
    fn added(&self, frame: &FunctionFrameLens<'_>) -> Result<f64, Fault> {
        let one = |added: bool| if added { 1.0 } else { 0.0 };
        let address = frame.with_bytes(ReadPosition::at(0), |bytes| bytes.as_ptr() as usize)?;
        Ok(match self.defect {
            SampleDefect::KeepsAddress => {
                let first = self.address.compare_exchange(0, address, Ordering::SeqCst, Ordering::SeqCst).unwrap_or_else(|kept| kept);
                one(first != 0 && first != address)
            }
            SampleDefect::NeedsAlignment => one(!address.is_multiple_of(8)),
            SampleDefect::DestroyChangesOthers => DESTROYED.load(Ordering::SeqCst) as f64,
            SampleDefect::CountsCalls => self.calls.fetch_add(1, Ordering::SeqCst) as f64,
            SampleDefect::UsesAnotherFunction => f64::from_bits(self.voltage.load(Ordering::SeqCst)),
            SampleDefect::ReadsDemand => one(frame.wanted(0)),
            SampleDefect::CountsInstances => self.number as f64,
            SampleDefect::KeepsThread => one(std::thread::current().id() != self.own_thread),
            _ => 0.0,
        })
    }

    /// The distance of the voltage from the level.
    fn threshold(&self, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let voltage = frame.read::<f64>(ReadPosition::at(0))? - frame.read::<f64>(ReadPosition::at(1))?;
        self.voltage.store(voltage.to_bits(), Ordering::SeqCst);
        frame.write(WritePosition::at(0), &(voltage - SampleDevice::LEVEL))?;
        frame.partials(&[1.0, -1.0])
    }
}

impl DeviceFactory for SampleDevice {
    type Instance = SampleInstance;

    fn default_shape(&self) -> &SharedShape {
        &self.default_shape
    }

    fn create(&self, values: &ParameterValues<'_>) -> Result<(SampleInstance, SharedShape), Fault> {
        let given = values.get(DiscretePinIndex::at(Self::RESISTANCE)).is_some();
        match self.defect {
            SampleDefect::NeverCreates => return Err(Fault::new(1, "there is no instance")),
            SampleDefect::RefusesValues if given => return Err(Fault::new(1, "no value is taken")),
            SampleDefect::NeedsResistance if !given => return Err(Fault::new(1, "the resistance is not given")),
            SampleDefect::CreatesOnOneThread if *self.first_thread.get_or_init(|| std::thread::current().id()) != std::thread::current().id() => {
                return Err(Fault::new(1, "another thread creates instances already"));
            }
            _ => {}
        }
        let number = if self.defect == SampleDefect::CountsInstances { INSTANCES.fetch_add(1, Ordering::SeqCst) } else { 0 };
        let instance = SampleInstance {
            defect: self.defect,
            own_thread: std::thread::current().id(),
            number,
            calls: AtomicU64::new(0),
            voltage: AtomicU64::new(0),
            address: AtomicUsize::new(0),
        };
        Ok((instance, self.created_shape.clone()))
    }

    fn evaluate(instance: &SampleInstance, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            Self::CURRENT => instance.current(frame),
            Self::THRESHOLD => instance.threshold(frame),
            Self::CONDITION => {
                let positive = frame.read::<f64>(ReadPosition::at(0))? > 0.0;
                frame.write(WritePosition::at(0), &u8::from(positive))
            }
            _ => Err(Fault::unknown_function(function)),
        }
    }

    fn react(instance: &SampleInstance, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        if reaction.position() != 0 || instance.defect == SampleDefect::NoReaction {
            return Err(Fault::unknown_reaction(reaction));
        }
        if instance.defect == SampleDefect::Irreversible {
            IRREVERSIBLE_CALLS.fetch_add(1, Ordering::SeqCst);
        }
        let above = frame.read::<f64>(ReadPosition::at(0))? > Self::LEVEL;
        let value = match instance.defect {
            SampleDefect::ReactionKeepsState => instance.calls.fetch_add(1, Ordering::SeqCst).is_multiple_of(2),
            _ => above,
        };
        let after = if instance.defect == SampleDefect::CommitsEarly { 0.0 } else { Self::DELAY };
        frame.commit_site(CommitSiteIndex::at(0)).commit(&u8::from(value), after)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// The lines of one run of every check over a sample device.
#[derive(Default)]
pub struct SampleReport {
    started: usize,
    lines: Vec<ConformanceLine>,
}

impl ConformanceSink for SampleReport {
    fn starting(&mut self, _check: CheckName<'_>) {
        assert_eq!(self.started, self.lines.len(), "a check starts once the one before ended");
        self.started += 1;
    }

    fn finished(&mut self, line: &ConformanceLine) {
        self.lines.push(line.clone());
    }
}

impl SampleReport {
    /// The report of the device with `defect`; the run's own verdict agrees with its lines.
    pub fn of(defect: SampleDefect) -> SampleReport {
        let mut report = SampleReport::default();
        let conforms = LibraryConformance::of(vec![SampleDevice::device_type(defect)]).run(&mut report);
        assert_eq!(conforms, report.failed_sections().is_empty());
        report
    }

    /// Every line.
    pub fn lines(&self) -> &[ConformanceLine] {
        &self.lines
    }

    /// The sections that failed, each once.
    pub fn failed_sections(&self) -> Vec<&'static str> {
        let mut sections: Vec<&str> = self.lines.iter().filter(|line| line.outcome.is_failure()).map(|line| line.section).collect();
        sections.dedup();
        sections
    }

    /// The outcomes of every line of `section`.
    pub fn outcomes(&self, section: &str) -> Vec<&CheckOutcome> {
        self.lines.iter().filter(|line| line.section == section).map(|line| &line.outcome).collect()
    }

    /// The outcome of `section` on `entry`.
    pub fn outcome(&self, section: &str, entry: &str) -> &CheckOutcome {
        let line = self.lines.iter().find(|line| line.section == section && line.entry.as_deref() == Some(entry));
        &line.unwrap_or_else(|| panic!("no line of {section} on {entry}")).outcome
    }

    /// Why `section` failed.
    pub fn cause(&self, section: &str) -> &str {
        let failure = self.outcomes(section).into_iter().find_map(|outcome| match outcome {
            CheckOutcome::Failed(cause) => Some(cause.as_str()),
            _ => None,
        });
        failure.unwrap_or_else(|| panic!("section {section} does not fail"))
    }
}
