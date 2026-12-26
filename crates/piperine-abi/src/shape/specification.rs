//! The specifications an author hands to the shape builder (ABI §4 to §7): one
//! plain value per row of a table, with the contract's enumerations as Rust
//! enums in qualified variants that convert to their constants. No bare number
//! names a kind or a flag in authored code.

use crate::raw::{RawArrayView, PlainOldData, ShapeLayout};
use crate::shape::index::{
    CommitSiteIndex, ContinuousPinIndex, CrossingIndex, DiscretePinIndex, EventPinIndex, LimitIndex, OperatingPointVariableIndex, ReadPosition,
    SmallSignalSourceIndex, TermIndex, TraceIndex, WritePosition,
};

/// The kind of net a pin is on (ABI §5, `linkage_kind::*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinkageKind {
    /// A net of the instance's own.
    Private,
    /// The net of the netlist's connection number `port_position`.
    Port,
    /// A net the host writes under the pin's name.
    Parameter,
    /// The run's temperature.
    Temperature,
    /// Whether the run set its temperature.
    TemperatureGiven,
    /// The time resolution, in seconds.
    Resolution,
    /// The analysis in course is a DC analysis.
    AnalysisDc,
    /// The analysis in course is a transient.
    AnalysisTransient,
    /// The analysis in course is an AC analysis.
    AnalysisAc,
    /// The analysis in course is a noise analysis.
    AnalysisNoise,
    /// Fires once when an analysis starts from initial values.
    Start,
    /// Fires in the settle phase of a time point.
    Settle,
    /// The session parameter whose name is the pin's name.
    SessionParameter,
    /// The analysis in course is a DC sweep.
    AnalysisDcSweep,
}

impl LinkageKind {
    /// Every kind, in the order of their constants.
    pub(crate) const ALL: [LinkageKind; 14] = [
        LinkageKind::Private,
        LinkageKind::Port,
        LinkageKind::Parameter,
        LinkageKind::Temperature,
        LinkageKind::TemperatureGiven,
        LinkageKind::Resolution,
        LinkageKind::AnalysisDc,
        LinkageKind::AnalysisTransient,
        LinkageKind::AnalysisAc,
        LinkageKind::AnalysisNoise,
        LinkageKind::Start,
        LinkageKind::Settle,
        LinkageKind::SessionParameter,
        LinkageKind::AnalysisDcSweep
    ];

    /// The kind whose constant is `value`; `None` for a value the contract does not have.
    pub(crate) fn of(value: u32) -> Option<LinkageKind> {
        Self::ALL.into_iter().find(|kind| kind.value() == value)
    }

    /// The contract's `linkage_kind::*` constant.
    pub const fn value(self) -> u32 {
        match self {
            LinkageKind::Private => 1,
            LinkageKind::Port => 2,
            LinkageKind::Parameter => 3,
            LinkageKind::Temperature => 4,
            LinkageKind::TemperatureGiven => 5,
            LinkageKind::Resolution => 6,
            LinkageKind::AnalysisDc => 7,
            LinkageKind::AnalysisTransient => 8,
            LinkageKind::AnalysisAc => 9,
            LinkageKind::AnalysisNoise => 10,
            LinkageKind::Start => 11,
            LinkageKind::Settle => 12,
            LinkageKind::SessionParameter => 13,
            LinkageKind::AnalysisDcSweep => 14,
        }
    }
}

/// The flags of a discrete pin (ABI §4.2, `discrete_pin_flag::*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiscretePinFlag {
    /// The store keeps no previous value and no change for the net.
    Untracked,
    /// Every commit to the net is delivered to the host as a record.
    RecordStream,
    /// A dependency loop among digital functions may pass through the net.
    RelaxedLoopAllowed,
    /// The net refuses a host write during a run.
    Structural,
    /// The pin is a where condition.
    WhereCondition,
}

impl DiscretePinFlag {
    /// The contract's `discrete_pin_flag::*` bit.
    pub const fn bit(self) -> u32 {
        match self {
            DiscretePinFlag::Untracked => 1,
            DiscretePinFlag::RecordStream => 2,
            DiscretePinFlag::RelaxedLoopAllowed => 4,
            DiscretePinFlag::Structural => 8,
            DiscretePinFlag::WhereCondition => 16,
        }
    }
}

/// The linkage of a pin: the net it is on (ABI §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Linkage {
    kind: LinkageKind,
    port_position: u32,
    optional: bool,
}

impl Linkage {
    /// A linkage of the given kind, not optional, with no port position.
    const fn of(kind: LinkageKind) -> Self {
        Self { kind, port_position: 0, optional: false }
    }

    /// The linkage a shape holds: its kind, its port position and whether it is optional.
    pub(crate) const fn held(kind: LinkageKind, port_position: u32, optional: bool) -> Self {
        Self { kind, port_position, optional }
    }

    /// A net of the instance's own.
    pub const fn private() -> Self {
        Self::of(LinkageKind::Private)
    }

    /// The net of the netlist's connection number `position`.
    pub const fn port(position: u32) -> Self {
        Self { kind: LinkageKind::Port, port_position: position, optional: false }
    }

    /// A net the host writes under the pin's name.
    pub const fn parameter() -> Self {
        Self::of(LinkageKind::Parameter)
    }

    /// The run's temperature.
    pub const fn temperature() -> Self {
        Self::of(LinkageKind::Temperature)
    }

    /// Whether the run set its temperature.
    pub const fn temperature_given() -> Self {
        Self::of(LinkageKind::TemperatureGiven)
    }

    /// The time resolution, in seconds.
    pub const fn resolution() -> Self {
        Self::of(LinkageKind::Resolution)
    }

    /// The analysis in course is a DC analysis.
    pub const fn analysis_dc() -> Self {
        Self::of(LinkageKind::AnalysisDc)
    }

    /// The analysis in course is a transient.
    pub const fn analysis_transient() -> Self {
        Self::of(LinkageKind::AnalysisTransient)
    }

    /// The analysis in course is an AC analysis.
    pub const fn analysis_ac() -> Self {
        Self::of(LinkageKind::AnalysisAc)
    }

    /// The analysis in course is a noise analysis.
    pub const fn analysis_noise() -> Self {
        Self::of(LinkageKind::AnalysisNoise)
    }

    /// The analysis in course is a DC sweep.
    pub const fn analysis_dc_sweep() -> Self {
        Self::of(LinkageKind::AnalysisDcSweep)
    }

    /// Fires once when an analysis starts from initial values.
    pub const fn start() -> Self {
        Self::of(LinkageKind::Start)
    }

    /// Fires in the settle phase of a time point.
    pub const fn settle() -> Self {
        Self::of(LinkageKind::Settle)
    }

    /// The session parameter whose name is the pin's name.
    pub const fn session_parameter() -> Self {
        Self::of(LinkageKind::SessionParameter)
    }

    /// The same linkage, absent when nothing provides the net (ABI §5.4).
    pub const fn optional(self) -> Self {
        Self { optional: true, ..self }
    }

    /// The kind of net.
    pub const fn kind(&self) -> LinkageKind {
        self.kind
    }

    /// The position of the port; 0 under every other kind.
    pub const fn port_position(&self) -> u32 {
        self.port_position
    }

    /// Whether the pin is absent when nothing provides the net.
    pub const fn is_optional(&self) -> bool {
        self.optional
    }
}

/// A row of the continuous pin table (ABI §4.1).
#[derive(Clone, Debug, PartialEq)]
pub struct ContinuousPinSpecification<'a> {
    /// The pin's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
    /// The unit of the pin.
    pub unit: &'a str,
    /// The net the pin is on.
    pub linkage: Linkage,
    /// Where Newton starts, and the hold of an operating point; absent if not given.
    pub hold_potential: Option<f64>,
    /// The absolute tolerance on a node; absent if not given.
    pub potential_tolerance: Option<f64>,
    /// The absolute tolerance on a branch unknown; absent if not given.
    pub flow_tolerance: Option<f64>,
}

impl<'a> ContinuousPinSpecification<'a> {
    /// A continuous pin with a name and a linkage, and nothing else given.
    pub fn new(name: &'a str, linkage: Linkage) -> Self {
        Self { name, origin: "", unit: "", linkage, hold_potential: None, potential_tolerance: None, flow_tolerance: None }
    }

    /// The same pin with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }

    /// The same pin with a unit.
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    /// The same pin with a hold potential.
    pub fn hold_potential(mut self, potential: f64) -> Self {
        self.hold_potential = Some(potential);
        self
    }

    /// The same pin with a potential tolerance.
    pub fn potential_tolerance(mut self, tolerance: f64) -> Self {
        self.potential_tolerance = Some(tolerance);
        self
    }

    /// The same pin with a flow tolerance.
    pub fn flow_tolerance(mut self, tolerance: f64) -> Self {
        self.flow_tolerance = Some(tolerance);
        self
    }
}

/// A row of the discrete pin table (ABI §4.2).
#[derive(Clone, Debug)]
pub struct DiscretePinSpecification<'a> {
    /// The pin's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
    /// The unit of the pin.
    pub unit: &'a str,
    /// The layout of the bytes the net holds.
    pub layout: &'a ShapeLayout<'a>,
    /// The net the pin is on.
    pub linkage: Linkage,
    /// The `discrete_pin_flag::*` bits set.
    pub flags: u32,
    /// What the net holds when an analysis starts from initial values; absent if not given.
    pub initial_value: Option<&'a [u8]>,
    /// With a value, the pin is an array of this many elements.
    pub element_count: Option<u64>,
}

impl<'a> DiscretePinSpecification<'a> {
    /// A discrete pin with a name, a layout and a linkage, and nothing else given.
    pub fn new(name: &'a str, layout: &'a ShapeLayout<'a>, linkage: Linkage) -> Self {
        Self { name, origin: "", unit: "", layout, linkage, flags: 0, initial_value: None, element_count: None }
    }

    /// The same pin with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }

    /// The same pin with a unit.
    pub fn unit(mut self, unit: &'a str) -> Self {
        self.unit = unit;
        self
    }

    /// The same pin with a flag set.
    pub fn flag(mut self, flag: DiscretePinFlag) -> Self {
        self.flags |= flag.bit();
        self
    }

    /// The same pin with an initial value.
    pub fn initial_value(mut self, bytes: &'a [u8]) -> Self {
        self.initial_value = Some(bytes);
        self
    }

    /// The same pin as an array of `count` elements.
    pub fn element_count(mut self, count: u64) -> Self {
        self.element_count = Some(count);
        self
    }

    /// Whether the flag is set.
    pub fn has_flag(&self, flag: DiscretePinFlag) -> bool {
        self.flags & flag.bit() != 0
    }
}

impl PartialEq for DiscretePinSpecification<'_> {
    /// Two discrete pins are equal when every field is, the layouts by rule P4 (the names of their fields aside).
    fn eq(&self, other: &Self) -> bool {
        (self.name, self.origin, self.unit, self.linkage, self.flags, self.initial_value, self.element_count)
            == (other.name, other.origin, other.unit, other.linkage, other.flags, other.initial_value, other.element_count)
            && self.layout.equals(other.layout)
    }
}

/// A row of the event pin table (ABI §4.3).
#[derive(Clone, Debug, PartialEq)]
pub struct EventPinSpecification<'a> {
    /// The pin's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
    /// The net the pin is on.
    pub linkage: Linkage,
}

impl<'a> EventPinSpecification<'a> {
    /// An event pin with a name and a linkage.
    pub fn new(name: &'a str, linkage: Linkage) -> Self {
        Self { name, origin: "", linkage }
    }

    /// The same pin with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }
}

/// What a term does with its value (ABI §6.1, `term_operator::*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TermOperator {
    /// The solver adds the value.
    Direct,
    /// The solver differentiates the value in time.
    TimeDerivative,
    /// The solver uses the value as it was some seconds earlier.
    Delay,
    /// The solver keeps the accepted history of the value and adds its convolution with the device's kernel
    /// (ABI §6.1.1).
    Convolution,
    /// The solver adds the value the term's function wrote at the last accepted solution, one real per instance
    /// (ABI §6.1.2).
    LastAccepted,
}

impl TermOperator {
    /// Every operator, in the order of their constants.
    const ALL: [TermOperator; 5] = [TermOperator::Direct, TermOperator::TimeDerivative, TermOperator::Delay, TermOperator::Convolution, TermOperator::LastAccepted];

    /// The operator whose constant is `value`; `None` for a value the contract does not have.
    pub(crate) fn of(value: u32) -> Option<TermOperator> {
        Self::ALL.into_iter().find(|operator| operator.value() == value)
    }

    /// The contract's `term_operator::*` constant.
    pub const fn value(self) -> u32 {
        match self {
            TermOperator::Direct => 1,
            TermOperator::TimeDerivative => 2,
            TermOperator::Delay => 3,
            TermOperator::Convolution => 4,
            TermOperator::LastAccepted => 5,
        }
    }
}

/// How a `DELAY` term reads its history between two accepted points (ABI §6.1, `delay_interpolation::*`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DelayInterpolation {
    /// The line through the two neighbouring points.
    #[default]
    Linear,
    /// The quadratic through the two neighbouring points and the point before them.
    Quadratic,
    /// The quadratic, or the line where the quadratic value leaves the range of the three points.
    Mixed,
}

impl DelayInterpolation {
    /// Every interpolation, in the order of their constants.
    const ALL: [DelayInterpolation; 3] = [DelayInterpolation::Linear, DelayInterpolation::Quadratic, DelayInterpolation::Mixed];

    /// The interpolation whose constant is `value`; `None` for a value the contract does not have.
    pub(crate) fn of(value: u32) -> Option<DelayInterpolation> {
        Self::ALL.into_iter().find(|interpolation| interpolation.value() == value)
    }

    /// The contract's `delay_interpolation::*` constant.
    pub const fn value(self) -> u32 {
        match self {
            DelayInterpolation::Linear => 1,
            DelayInterpolation::Quadratic => 2,
            DelayInterpolation::Mixed => 3,
        }
    }
}

/// One end of a term: a continuous pin, or the reference node (ABI §6, `GROUND`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermEnd {
    /// A continuous pin.
    Pin(ContinuousPinIndex),
    /// The reference node, which has no equation.
    Ground,
}

impl TermEnd {
    /// The contract's `GROUND`.
    pub const GROUND: u32 = u32::MAX;

    /// The field value: the pin's position, or `GROUND`.
    pub const fn value(self) -> u32 {
        match self {
            TermEnd::Pin(pin) => pin.position(),
            TermEnd::Ground => Self::GROUND,
        }
    }
}

/// A tolerance or bound that a discrete pin gives, or the session's own (ABI §6, `SESSION_DEFAULT`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToleranceSource {
    /// A discrete pin holding a real at byte 0.
    Pin(DiscretePinIndex),
    /// The session's own tolerance or bound.
    SessionDefault,
}

impl ToleranceSource {
    /// The contract's `SESSION_DEFAULT`.
    pub const SESSION_DEFAULT: u32 = u32::MAX - 1;

    /// The field value: the pin's position, or `SESSION_DEFAULT`.
    pub const fn value(self) -> u32 {
        match self {
            ToleranceSource::Pin(pin) => pin.position(),
            ToleranceSource::SessionDefault => Self::SESSION_DEFAULT,
        }
    }
}

/// The promise of a commit site about the delay of every commit through it (ABI §7.5, `NO_LEAST_DELAY`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeastDelay {
    /// A discrete pin holding a real at byte 0, the least delay in seconds.
    Pin(DiscretePinIndex),
    /// No promise.
    NotPromised,
}

impl LeastDelay {
    /// The contract's `NO_LEAST_DELAY`.
    pub const NO_LEAST_DELAY: u32 = u32::MAX - 2;

    /// The field value: the pin's position, or `NO_LEAST_DELAY`.
    pub const fn value(self) -> u32 {
        match self {
            LeastDelay::Pin(pin) => pin.position(),
            LeastDelay::NotPromised => Self::NO_LEAST_DELAY,
        }
    }
}

/// A row of the term table (ABI §6.1).
#[derive(Clone, Debug, PartialEq)]
pub struct TermSpecification<'a> {
    /// The term's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
    /// What the solver does with the value.
    pub operator: TermOperator,
    /// The pin the term counts with a plus sign.
    pub positive: TermEnd,
    /// The pin the term counts with a minus sign.
    pub negative: TermEnd,
    /// The truncation tolerance of a time derivative.
    pub state_tolerance: ToleranceSource,
    /// The history bound of a delay.
    pub maximum_delay: ToleranceSource,
    /// The relative tolerance of the compaction of a convolution's history.
    pub compaction_relative_tolerance: ToleranceSource,
    /// The absolute tolerance of the compaction of a convolution's history.
    pub compaction_absolute_tolerance: ToleranceSource,
    /// How a delay reads its history between accepted points; `Linear` for every other operator.
    pub interpolation: DelayInterpolation,
}

impl<'a> TermSpecification<'a> {
    /// A term between two ends, with the session's tolerance and bound.
    pub fn new(name: &'a str, operator: TermOperator, positive: TermEnd, negative: TermEnd) -> Self {
        Self {
            name,
            origin: "",
            operator,
            positive,
            negative,
            state_tolerance: ToleranceSource::SessionDefault,
            maximum_delay: ToleranceSource::SessionDefault,
            compaction_relative_tolerance: ToleranceSource::SessionDefault,
            compaction_absolute_tolerance: ToleranceSource::SessionDefault,
            interpolation: DelayInterpolation::Linear,
        }
    }

    /// The same term with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }

    /// The same term with the pin that gives its state tolerance.
    pub fn state_tolerance(mut self, source: ToleranceSource) -> Self {
        self.state_tolerance = source;
        self
    }

    /// The same term with the pin that gives its maximum delay.
    pub fn maximum_delay(mut self, source: ToleranceSource) -> Self {
        self.maximum_delay = source;
        self
    }

    /// The same term with the pin that gives the relative tolerance of its history's compaction.
    pub fn compaction_relative_tolerance(mut self, source: ToleranceSource) -> Self {
        self.compaction_relative_tolerance = source;
        self
    }

    /// The same term with the pin that gives the absolute tolerance of its history's compaction.
    pub fn compaction_absolute_tolerance(mut self, source: ToleranceSource) -> Self {
        self.compaction_absolute_tolerance = source;
        self
    }

    /// The same term with the interpolation by which a delay reads its history.
    pub fn interpolation(mut self, interpolation: DelayInterpolation) -> Self {
        self.interpolation = interpolation;
        self
    }
}

/// A row of the limit table (ABI §6.2).
#[derive(Clone, Debug, PartialEq)]
pub struct LimitSpecification<'a> {
    /// The limit's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
}

impl<'a> LimitSpecification<'a> {
    /// A limit with a name.
    pub fn new(name: &'a str) -> Self {
        Self { name, origin: "" }
    }

    /// The same limit with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }
}

/// What a small-signal source injects (ABI §6.3, `small_signal_source_kind::*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SmallSignalSourceKind {
    /// A spectral density, one real.
    Noise,
    /// A phasor, two reals.
    Stimulus,
}

impl SmallSignalSourceKind {
    /// Every kind, in the order of their constants.
    const ALL: [SmallSignalSourceKind; 2] = [SmallSignalSourceKind::Noise, SmallSignalSourceKind::Stimulus];

    /// The kind whose constant is `value`; `None` for a value the contract does not have.
    pub(crate) fn of(value: u32) -> Option<SmallSignalSourceKind> {
        Self::ALL.into_iter().find(|kind| kind.value() == value)
    }

    /// The contract's `small_signal_source_kind::*` constant.
    pub const fn value(self) -> u32 {
        match self {
            SmallSignalSourceKind::Noise => 1,
            SmallSignalSourceKind::Stimulus => 2,
        }
    }

    /// The bytes of the strength: one real for noise, two for a stimulus.
    pub const fn strength_bytes(self) -> u32 {
        match self {
            SmallSignalSourceKind::Noise => 8,
            SmallSignalSourceKind::Stimulus => 16,
        }
    }
}

/// A row of the small-signal source table (ABI §6.3).
#[derive(Clone, Debug, PartialEq)]
pub struct SmallSignalSourceSpecification<'a> {
    /// The source's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
    /// What the source injects.
    pub kind: SmallSignalSourceKind,
}

impl<'a> SmallSignalSourceSpecification<'a> {
    /// A small-signal source of a kind.
    pub fn new(name: &'a str, kind: SmallSignalSourceKind) -> Self {
        Self { name, origin: "", kind }
    }

    /// The same source with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }
}

/// A row of the crossing table (ABI §6.4).
#[derive(Clone, Debug, PartialEq)]
pub struct CrossingSpecification<'a> {
    /// The crossing's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
    /// The event pin the crossing fires.
    pub event_pin: EventPinIndex,
    /// The time tolerance of locating the crossing.
    pub time_tolerance: ToleranceSource,
    /// The value tolerance of locating the crossing.
    pub value_tolerance: ToleranceSource,
}

impl<'a> CrossingSpecification<'a> {
    /// A crossing that fires an event pin, with the session's tolerances.
    pub fn new(name: &'a str, event_pin: EventPinIndex) -> Self {
        Self {
            name,
            origin: "",
            event_pin,
            time_tolerance: ToleranceSource::SessionDefault,
            value_tolerance: ToleranceSource::SessionDefault,
        }
    }

    /// The same crossing with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }

    /// The same crossing with the pin that gives its time tolerance.
    pub fn time_tolerance(mut self, source: ToleranceSource) -> Self {
        self.time_tolerance = source;
        self
    }

    /// The same crossing with the pin that gives its value tolerance.
    pub fn value_tolerance(mut self, source: ToleranceSource) -> Self {
        self.value_tolerance = source;
        self
    }
}

/// A row of the operating-point variable table (ABI §6.5).
#[derive(Clone, Debug)]
pub struct OperatingPointVariableSpecification<'a> {
    /// The variable's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
    /// The layout of the value.
    pub layout: &'a ShapeLayout<'a>,
}

impl<'a> OperatingPointVariableSpecification<'a> {
    /// An operating-point variable of a layout.
    pub fn new(name: &'a str, layout: &'a ShapeLayout<'a>) -> Self {
        Self { name, origin: "", layout }
    }

    /// The same variable with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }
}

impl PartialEq for OperatingPointVariableSpecification<'_> {
    /// Two variables are equal when their names and origins are, and their layouts by rule P4.
    fn eq(&self, other: &Self) -> bool {
        (self.name, self.origin) == (other.name, other.origin) && self.layout.equals(other.layout)
    }
}

/// A row of the trace table (ABI §6.6).
#[derive(Clone, Debug)]
pub struct TraceSpecification<'a> {
    /// The trace's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
    /// The layout of a record.
    pub layout: &'a ShapeLayout<'a>,
}

impl<'a> TraceSpecification<'a> {
    /// A trace of a layout.
    pub fn new(name: &'a str, layout: &'a ShapeLayout<'a>) -> Self {
        Self { name, origin: "", layout }
    }

    /// The same trace with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }
}

impl PartialEq for TraceSpecification<'_> {
    /// Two traces are equal when their names and origins are, and their layouts by rule P4.
    fn eq(&self, other: &Self) -> bool {
        (self.name, self.origin) == (other.name, other.origin) && self.layout.equals(other.layout)
    }
}

/// One facet of the entries of one table, or of the call (ABI §7.1, `aspect::*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Aspect {
    /// Aspect 1.
    ContinuousPinValue,
    /// Aspect 2.
    DiscretePinValue,
    /// Aspect 3.
    DiscretePinPrevious,
    /// Aspect 4.
    DiscretePinChanged,
    /// Aspect 5.
    EventPinFired,
    /// Aspect 6.
    TermValue,
    /// Aspect 7.
    TermDelay,
    /// Aspect 8.
    LimitValue,
    /// Aspect 9.
    LimitPrevious,
    /// Aspect 10.
    LimitAge,
    /// Aspect 11.
    LimitProposed,
    /// Aspect 12.
    SmallSignalSourceValue,
    /// Aspect 13.
    SmallSignalSourceStrength,
    /// Aspect 14.
    CrossingValue,
    /// Aspect 15.
    OperatingPointVariableValue,
    /// Aspect 16.
    TraceRecord,
    /// Aspect 17.
    Time,
    /// Aspect 18.
    Frequency,
    /// Aspect 19.
    Equilibrium,
    /// Aspect 20.
    MinimumConductance,
    /// Aspect 21.
    SourceScale,
    /// Aspect 22.
    Tick,
    /// Aspect 23.
    Horizon,
    /// Aspect 24.
    StepBound,
    /// Aspect 25.
    TermKernelLag,
    /// Aspect 26.
    TermKernelValue,
    /// Aspect 27.
    TermSteadyGain,
    /// Aspect 28.
    TermResponse,
    /// Aspect 29.
    TermOutput,
}

impl Aspect {
    /// Every aspect, in the order of their constants.
    const ALL: [Aspect; 29] = [
        Aspect::ContinuousPinValue,
        Aspect::DiscretePinValue,
        Aspect::DiscretePinPrevious,
        Aspect::DiscretePinChanged,
        Aspect::EventPinFired,
        Aspect::TermValue,
        Aspect::TermDelay,
        Aspect::LimitValue,
        Aspect::LimitPrevious,
        Aspect::LimitAge,
        Aspect::LimitProposed,
        Aspect::SmallSignalSourceValue,
        Aspect::SmallSignalSourceStrength,
        Aspect::CrossingValue,
        Aspect::OperatingPointVariableValue,
        Aspect::TraceRecord,
        Aspect::Time,
        Aspect::Frequency,
        Aspect::Equilibrium,
        Aspect::MinimumConductance,
        Aspect::SourceScale,
        Aspect::Tick,
        Aspect::Horizon,
        Aspect::StepBound,
        Aspect::TermKernelLag,
        Aspect::TermKernelValue,
        Aspect::TermSteadyGain,
        Aspect::TermResponse,
        Aspect::TermOutput,
    ];

    /// The aspect whose constant is `value`; `None` for a value the contract does not have.
    pub(crate) fn of(value: u32) -> Option<Aspect> {
        Self::ALL.into_iter().find(|aspect| aspect.value() == value)
    }

    /// The contract's `aspect::*` constant.
    pub const fn value(self) -> u32 {
        match self {
            Aspect::ContinuousPinValue => 1,
            Aspect::DiscretePinValue => 2,
            Aspect::DiscretePinPrevious => 3,
            Aspect::DiscretePinChanged => 4,
            Aspect::EventPinFired => 5,
            Aspect::TermValue => 6,
            Aspect::TermDelay => 7,
            Aspect::LimitValue => 8,
            Aspect::LimitPrevious => 9,
            Aspect::LimitAge => 10,
            Aspect::LimitProposed => 11,
            Aspect::SmallSignalSourceValue => 12,
            Aspect::SmallSignalSourceStrength => 13,
            Aspect::CrossingValue => 14,
            Aspect::OperatingPointVariableValue => 15,
            Aspect::TraceRecord => 16,
            Aspect::Time => 17,
            Aspect::Frequency => 18,
            Aspect::Equilibrium => 19,
            Aspect::MinimumConductance => 20,
            Aspect::SourceScale => 21,
            Aspect::Tick => 22,
            Aspect::Horizon => 23,
            Aspect::StepBound => 24,
            Aspect::TermKernelLag => 25,
            Aspect::TermKernelValue => 26,
            Aspect::TermSteadyGain => 27,
            Aspect::TermResponse => 28,
            Aspect::TermOutput => 29,
        }
    }
}

/// A read of an aspect (ABI §7): the aspect, the entry of its table, and the element of an array.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Read {
    pub(crate) aspect: Aspect,
    pub(crate) index: u32,
    pub(crate) element: u64,
}

impl Read {
    /// The contract's `WHOLE_ARRAY`: the read holds an array view.
    pub const WHOLE_ARRAY: u64 = u64::MAX;

    /// A read of an aspect at an index, of element 0.
    const fn of(aspect: Aspect, index: u32) -> Self {
        Self { aspect, index, element: 0 }
    }

    /// Reads the `ContinuousPinValue` aspect of the entry.
    pub const fn continuous_pin_value(index: ContinuousPinIndex) -> Self {
        Self::of(Aspect::ContinuousPinValue, index.position())
    }

    /// Reads the `DiscretePinValue` aspect of the entry.
    pub const fn discrete_pin_value(index: DiscretePinIndex) -> Self {
        Self::of(Aspect::DiscretePinValue, index.position())
    }

    /// Reads the `DiscretePinPrevious` aspect of the entry.
    pub const fn discrete_pin_previous(index: DiscretePinIndex) -> Self {
        Self::of(Aspect::DiscretePinPrevious, index.position())
    }

    /// Reads the `DiscretePinChanged` aspect of the entry.
    pub const fn discrete_pin_changed(index: DiscretePinIndex) -> Self {
        Self::of(Aspect::DiscretePinChanged, index.position())
    }

    /// Reads the `EventPinFired` aspect of the entry.
    pub const fn event_pin_fired(index: EventPinIndex) -> Self {
        Self::of(Aspect::EventPinFired, index.position())
    }

    /// Reads the `LimitValue` aspect of the entry.
    pub const fn limit_value(index: LimitIndex) -> Self {
        Self::of(Aspect::LimitValue, index.position())
    }

    /// Reads the `LimitPrevious` aspect of the entry.
    pub const fn limit_previous(index: LimitIndex) -> Self {
        Self::of(Aspect::LimitPrevious, index.position())
    }

    /// Reads the `LimitAge` aspect of the entry.
    pub const fn limit_age(index: LimitIndex) -> Self {
        Self::of(Aspect::LimitAge, index.position())
    }

    /// Reads the `SmallSignalSourceValue` aspect of the entry.
    pub const fn small_signal_source_value(index: SmallSignalSourceIndex) -> Self {
        Self::of(Aspect::SmallSignalSourceValue, index.position())
    }

    /// Reads the `TermKernelLag` aspect of the entry: the lag at which the solver asks for the kernel of a
    /// `CONVOLUTION` term.
    pub const fn term_kernel_lag(index: TermIndex) -> Self {
        Self::of(Aspect::TermKernelLag, index.position())
    }

    /// Reads the `TermOutput` aspect of the entry: what a term that names no pin, and whose operator keeps a history, gives at the
    /// solution read.
    pub const fn term_output(index: TermIndex) -> Self {
        Self::of(Aspect::TermOutput, index.position())
    }

    /// Reads the `Time` aspect of the call.
    pub const fn time() -> Self {
        Self::of(Aspect::Time, 0)
    }

    /// Reads the `Frequency` aspect of the call.
    pub const fn frequency() -> Self {
        Self::of(Aspect::Frequency, 0)
    }

    /// Reads the `Equilibrium` aspect of the call.
    pub const fn equilibrium() -> Self {
        Self::of(Aspect::Equilibrium, 0)
    }

    /// Reads the `MinimumConductance` aspect of the call.
    pub const fn minimum_conductance() -> Self {
        Self::of(Aspect::MinimumConductance, 0)
    }

    /// Reads the `SourceScale` aspect of the call.
    pub const fn source_scale() -> Self {
        Self::of(Aspect::SourceScale, 0)
    }

    /// Reads the `Tick` aspect of the call.
    pub const fn tick() -> Self {
        Self::of(Aspect::Tick, 0)
    }

    /// Reads the `Horizon` aspect of the call.
    pub const fn horizon() -> Self {
        Self::of(Aspect::Horizon, 0)
    }

    /// The same read of a constant element of an array pin.
    pub const fn element(self, element: u64) -> Self {
        Self { element, ..self }
    }

    /// The same read of a whole array pin, which the reader sees as an array view.
    pub const fn whole_array(self) -> Self {
        Self { element: Self::WHOLE_ARRAY, ..self }
    }

    /// The aspect read.
    pub const fn aspect(&self) -> Aspect {
        self.aspect
    }

    /// The position in the aspect's table; 0 for an aspect with no table.
    pub const fn index(&self) -> u32 {
        self.index
    }

    /// The element of an array, `WHOLE_ARRAY` for all of it, 0 for a single value.
    pub const fn element_number(&self) -> u64 {
        self.element
    }
}

/// A write of an aspect, or the target of a commit (ABI §7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Write {
    pub(crate) aspect: Aspect,
    pub(crate) index: u32,
}

impl Write {
    /// A write of an aspect at an index.
    const fn of(aspect: Aspect, index: u32) -> Self {
        Self { aspect, index }
    }

    /// Writes the `DiscretePinValue` aspect of the entry.
    pub const fn discrete_pin_value(index: DiscretePinIndex) -> Self {
        Self::of(Aspect::DiscretePinValue, index.position())
    }

    /// Writes the `EventPinFired` aspect of the entry.
    pub const fn event_pin_fired(index: EventPinIndex) -> Self {
        Self::of(Aspect::EventPinFired, index.position())
    }

    /// Writes the `TermValue` aspect of the entry.
    pub const fn term_value(index: TermIndex) -> Self {
        Self::of(Aspect::TermValue, index.position())
    }

    /// Writes the `TermDelay` aspect of the entry.
    pub const fn term_delay(index: TermIndex) -> Self {
        Self::of(Aspect::TermDelay, index.position())
    }

    /// Writes the `TermKernelValue` aspect of the entry: the second integral of a `CONVOLUTION` term's kernel.
    pub const fn term_kernel_value(index: TermIndex) -> Self {
        Self::of(Aspect::TermKernelValue, index.position())
    }

    /// Writes the `TermSteadyGain` aspect of the entry: the integral of a `CONVOLUTION` term's kernel.
    pub const fn term_steady_gain(index: TermIndex) -> Self {
        Self::of(Aspect::TermSteadyGain, index.position())
    }

    /// Writes the `TermResponse` aspect of the entry: the frequency response of a `CONVOLUTION` term's kernel, the
    /// real part then the imaginary.
    pub const fn term_response(index: TermIndex) -> Self {
        Self::of(Aspect::TermResponse, index.position())
    }

    /// Writes the `LimitValue` aspect of the entry.
    pub const fn limit_value(index: LimitIndex) -> Self {
        Self::of(Aspect::LimitValue, index.position())
    }

    /// Writes the `LimitProposed` aspect of the entry.
    pub const fn limit_proposed(index: LimitIndex) -> Self {
        Self::of(Aspect::LimitProposed, index.position())
    }

    /// Writes the `SmallSignalSourceStrength` aspect of the entry.
    pub const fn small_signal_source_strength(index: SmallSignalSourceIndex) -> Self {
        Self::of(Aspect::SmallSignalSourceStrength, index.position())
    }

    /// Writes the `CrossingValue` aspect of the entry.
    pub const fn crossing_value(index: CrossingIndex) -> Self {
        Self::of(Aspect::CrossingValue, index.position())
    }

    /// Writes the `OperatingPointVariableValue` aspect of the entry.
    pub const fn operating_point_variable_value(index: OperatingPointVariableIndex) -> Self {
        Self::of(Aspect::OperatingPointVariableValue, index.position())
    }

    /// Writes the `TraceRecord` aspect of the entry.
    pub const fn trace_record(index: TraceIndex) -> Self {
        Self::of(Aspect::TraceRecord, index.position())
    }

    /// Writes the `StepBound` aspect of the call.
    pub const fn step_bound() -> Self {
        Self::of(Aspect::StepBound, 0)
    }

    /// The aspect written.
    pub const fn aspect(&self) -> Aspect {
        self.aspect
    }

    /// The position in the aspect's table; 0 for an aspect with no table.
    pub const fn index(&self) -> u32 {
        self.index
    }
}

/// A read together with the byte length of the type the author reads it as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypedRead {
    /// The read.
    pub read: Read,
    /// The size in bytes of the type of the read.
    pub byte_length: u32,
}

/// A write together with the byte length of the type the author writes it as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypedWrite {
    /// The write.
    pub write: Write,
    /// The size in bytes of the type of the write.
    pub byte_length: u32,
}

/// A declared partial (ABI §7.4): the derivative of a write's byte against a read's byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartialSpecification {
    /// The write differentiated.
    pub write: WritePosition,
    /// The byte of the write, the start of a real.
    pub write_offset: u32,
    /// The read it is differentiated against.
    pub read: ReadPosition,
    /// The byte of the read, the start of a real.
    pub read_offset: u32,
}

/// A function: what it reads, writes and declares (ABI §7).
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionSpecification<'a> {
    /// The function's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
    /// Whether the function writes a limit and its dependents in one call (ABI §6.2).
    pub owns_limit_correction: bool,
    /// The reads, in position order.
    pub reads: Vec<TypedRead>,
    /// The writes, in position order.
    pub writes: Vec<TypedWrite>,
    /// The declared partials.
    pub partials: Vec<PartialSpecification>,
}

impl<'a> FunctionSpecification<'a> {
    /// A function with a name and nothing else.
    pub fn new(name: &'a str) -> Self {
        Self { name, origin: "", owns_limit_correction: false, reads: Vec::new(), writes: Vec::new(), partials: Vec::new() }
    }

    /// The same function with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }

    /// Adds a read of the type `T`, whose byte length the read records.
    pub fn read<T: PlainOldData>(&mut self, read: Read) -> ReadPosition {
        self.record_read(read, size_of::<T>() as u32)
    }

    /// Adds a read of a whole array pin, which the reader sees as an array view of the length of
    /// `RawArrayView` (ABI §7.1). The read is made a whole-array read here.
    pub fn read_array(&mut self, read: Read) -> ReadPosition {
        self.record_read(read.whole_array(), size_of::<RawArrayView>() as u32)
    }

    /// Records a read with the byte length of its type and gives its position.
    fn record_read(&mut self, read: Read, byte_length: u32) -> ReadPosition {
        self.reads.push(TypedRead { read, byte_length });
        ReadPosition::at(self.reads.len() as u32 - 1)
    }

    /// Adds a write of the type `T`, whose byte length the write records.
    pub fn write<T: PlainOldData>(&mut self, write: Write) -> WritePosition {
        self.write_bytes(write, size_of::<T>() as u32)
    }

    /// Adds a read of `byte_length` bytes, for a producer that knows the length of what it reads but no Rust type of
    /// it (a compiler's plan, the code it prints).
    pub fn read_bytes(&mut self, read: Read, byte_length: u32) -> ReadPosition {
        self.record_read(read, byte_length)
    }

    /// Adds a write of `byte_length` bytes, for a producer that knows the length of what it writes but no Rust type
    /// of it.
    pub fn write_bytes(&mut self, write: Write, byte_length: u32) -> WritePosition {
        self.writes.push(TypedWrite { write, byte_length });
        WritePosition::at(self.writes.len() as u32 - 1)
    }

    /// Declares the partial of a write against a read, both at byte 0.
    pub fn partial(&mut self, write: WritePosition, read: ReadPosition) {
        self.partial_at(write, 0, read, 0);
    }

    /// Declares the partial of a byte of a write against a byte of a read.
    pub fn partial_at(&mut self, write: WritePosition, write_offset: u32, read: ReadPosition, read_offset: u32) {
        self.partials.push(PartialSpecification { write, write_offset, read, read_offset });
    }

    /// Marks the function as owning the correction of the limits it writes.
    pub fn owns_limit_correction(&mut self) {
        self.owns_limit_correction = true;
    }
}

/// A commit site (ABI §7.5): where a reaction may commit, and the promises it makes about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CommitSiteSpecification {
    /// The discrete pin value or event pin the commits go to.
    pub target: Write,
    /// The first byte a commit through the site may write.
    pub offset: u32,
    /// The number of bytes a commit through the site may write; none for an event pin.
    pub length: u32,
    /// Whether each commit removes every pending commit of the site.
    pub replaces_pending: bool,
    /// The pin of the promised least delay of every commit.
    pub minimum_delay: LeastDelay,
}

impl CommitSiteSpecification {
    /// A site on `target`, committing `length` bytes from `offset`: the form the attributes write, which name the
    /// target by its aspect.
    pub const fn new(target: Write, offset: u32, length: u32) -> Self {
        Self { target, offset, length, replaces_pending: false, minimum_delay: LeastDelay::NotPromised }
    }

    /// A site that commits `length` bytes from `offset` of a discrete pin.
    pub const fn discrete_pin(pin: DiscretePinIndex, offset: u32, length: u32) -> Self {
        Self { target: Write::discrete_pin_value(pin), offset, length, replaces_pending: false, minimum_delay: LeastDelay::NotPromised }
    }

    /// A site that fires an event pin.
    pub const fn event_pin(pin: EventPinIndex) -> Self {
        Self { target: Write::event_pin_fired(pin), offset: 0, length: 0, replaces_pending: false, minimum_delay: LeastDelay::NotPromised }
    }

    /// The same site, each commit replacing the pending commits of the site.
    pub const fn replaces_pending(self) -> Self {
        Self { replaces_pending: true, ..self }
    }

    /// The same site, promising as least delay the seconds the real at byte 0 of `pin` holds.
    pub const fn minimum_delay(self, pin: DiscretePinIndex) -> Self {
        Self { minimum_delay: LeastDelay::Pin(pin), ..self }
    }
}

/// A reaction: what triggers it, what it reads and where it commits (ABI §7).
#[derive(Clone, Debug, PartialEq)]
pub struct ReactionSpecification<'a> {
    /// The reaction's name.
    pub name: &'a str,
    /// The source position, normally `file:line:col`.
    pub origin: &'a str,
    /// Whether the reaction cannot be undone.
    pub irreversible: bool,
    /// The event pins that trigger it.
    pub triggering_events: Vec<EventPinIndex>,
    /// The reads, in position order.
    pub reads: Vec<TypedRead>,
    /// The commit sites, in order.
    pub commit_sites: Vec<CommitSiteSpecification>,
}

impl<'a> ReactionSpecification<'a> {
    /// A reaction with a name and nothing else.
    pub fn new(name: &'a str) -> Self {
        Self { name, origin: "", irreversible: false, triggering_events: Vec::new(), reads: Vec::new(), commit_sites: Vec::new() }
    }

    /// The same reaction with a source position.
    pub fn origin(mut self, origin: &'a str) -> Self {
        self.origin = origin;
        self
    }

    /// Adds an event pin that triggers the reaction.
    pub fn triggered_by(&mut self, event: EventPinIndex) {
        self.triggering_events.push(event);
    }

    /// Adds a read of the type `T`, whose byte length the read records.
    pub fn read<T: PlainOldData>(&mut self, read: Read) -> ReadPosition {
        self.record_read(read, size_of::<T>() as u32)
    }

    /// Adds a read of a whole array pin, which the reader sees as an array view (ABI §7.1).
    pub fn read_array(&mut self, read: Read) -> ReadPosition {
        self.record_read(read.whole_array(), size_of::<RawArrayView>() as u32)
    }

    /// Adds a read of `byte_length` bytes, for a producer that knows the length of what it reads but no Rust type of
    /// it.
    pub fn read_bytes(&mut self, read: Read, byte_length: u32) -> ReadPosition {
        self.record_read(read, byte_length)
    }

    /// Records a read with the byte length of its type and gives its position.
    fn record_read(&mut self, read: Read, byte_length: u32) -> ReadPosition {
        self.reads.push(TypedRead { read, byte_length });
        ReadPosition::at(self.reads.len() as u32 - 1)
    }

    /// Adds a commit site and gives its position.
    pub fn commit_site(&mut self, site: CommitSiteSpecification) -> CommitSiteIndex {
        self.commit_sites.push(site);
        CommitSiteIndex::at(self.commit_sites.len() as u32 - 1)
    }

    /// Marks the reaction as irreversible.
    pub fn irreversible(&mut self) {
        self.irreversible = true;
    }
}

/// The eleven tables of a shape, each a list of the specifications of its rows in index order: what a builder was
/// given, and what the reading view reads back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapeTables<'a> {
    /// The continuous pin table.
    pub continuous_pins: Vec<ContinuousPinSpecification<'a>>,
    /// The discrete pin table.
    pub discrete_pins: Vec<DiscretePinSpecification<'a>>,
    /// The event pin table.
    pub event_pins: Vec<EventPinSpecification<'a>>,
    /// The term table.
    pub terms: Vec<TermSpecification<'a>>,
    /// The limit table.
    pub limits: Vec<LimitSpecification<'a>>,
    /// The small-signal source table.
    pub small_signal_sources: Vec<SmallSignalSourceSpecification<'a>>,
    /// The crossing table.
    pub crossings: Vec<CrossingSpecification<'a>>,
    /// The operating-point variable table.
    pub operating_point_variables: Vec<OperatingPointVariableSpecification<'a>>,
    /// The trace table.
    pub traces: Vec<TraceSpecification<'a>>,
    /// The function table.
    pub functions: Vec<FunctionSpecification<'a>>,
    /// The reaction table.
    pub reactions: Vec<ReactionSpecification<'a>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kinds of linkage, one constructor each, in the order of the contract's constants.
    struct LinkageCases;

    impl LinkageCases {
        fn all() -> Vec<(Linkage, LinkageKind, u32)> {
            vec![
                (Linkage::private(), LinkageKind::Private, 1),
                (Linkage::port(0), LinkageKind::Port, 2),
                (Linkage::parameter(), LinkageKind::Parameter, 3),
                (Linkage::temperature(), LinkageKind::Temperature, 4),
                (Linkage::temperature_given(), LinkageKind::TemperatureGiven, 5),
                (Linkage::resolution(), LinkageKind::Resolution, 6),
                (Linkage::analysis_dc(), LinkageKind::AnalysisDc, 7),
                (Linkage::analysis_transient(), LinkageKind::AnalysisTransient, 8),
                (Linkage::analysis_ac(), LinkageKind::AnalysisAc, 9),
                (Linkage::analysis_noise(), LinkageKind::AnalysisNoise, 10),
                (Linkage::start(), LinkageKind::Start, 11),
                (Linkage::settle(), LinkageKind::Settle, 12),
                (Linkage::session_parameter(), LinkageKind::SessionParameter, 13),
                (Linkage::analysis_dc_sweep(), LinkageKind::AnalysisDcSweep, 14),
            ]
        }
    }

    #[test]
    fn each_linkage_kind_has_a_constructor_and_its_constant() {
        let cases = LinkageCases::all();
        assert_eq!(cases.len(), 14);
        for (linkage, kind, value) in cases {
            assert_eq!(linkage.kind(), kind);
            assert_eq!(kind.value(), value);
            assert!(!linkage.is_optional());
        }
    }

    #[test]
    fn a_port_keeps_its_position_and_every_other_kind_has_zero() {
        assert_eq!(Linkage::port(7).port_position(), 7);
        assert!(LinkageCases::all().iter().filter(|case| case.1 != LinkageKind::Port).all(|case| case.0.port_position() == 0));
    }

    #[test]
    fn optional_marks_a_linkage_and_keeps_its_kind() {
        let linkage = Linkage::session_parameter().optional();
        assert!(linkage.is_optional());
        assert_eq!(linkage.kind(), LinkageKind::SessionParameter);
    }

    #[test]
    fn a_continuous_pin_starts_with_nothing_but_name_and_linkage() {
        let pin = ContinuousPinSpecification::new("p", Linkage::port(0));
        assert_eq!((pin.name, pin.origin, pin.unit), ("p", "", ""));
        assert_eq!(pin.linkage, Linkage::port(0));
        assert_eq!((pin.hold_potential, pin.potential_tolerance, pin.flow_tolerance), (None, None, None));
    }

    #[test]
    fn a_continuous_pin_keeps_origin_and_unit() {
        let pin = ContinuousPinSpecification::new("p", Linkage::private()).origin("a.msl:1:2").unit("V");
        assert_eq!((pin.origin, pin.unit), ("a.msl:1:2", "V"));
    }

    #[test]
    fn a_continuous_pin_keeps_its_hold_potential() {
        assert_eq!(ContinuousPinSpecification::new("p", Linkage::private()).hold_potential(1.5).hold_potential, Some(1.5));
    }

    #[test]
    fn a_continuous_pin_keeps_its_potential_tolerance() {
        assert_eq!(ContinuousPinSpecification::new("p", Linkage::private()).potential_tolerance(1e-6).potential_tolerance, Some(1e-6));
    }

    #[test]
    fn a_continuous_pin_keeps_its_flow_tolerance() {
        assert_eq!(ContinuousPinSpecification::new("p", Linkage::private()).flow_tolerance(1e-12).flow_tolerance, Some(1e-12));
    }

    #[test]
    fn a_discrete_pin_starts_with_nothing_but_name_layout_and_linkage() {
        let pin = DiscretePinSpecification::new("d", &crate::layout::BIT, Linkage::parameter());
        assert_eq!((pin.name, pin.origin, pin.unit), ("d", "", ""));
        assert_eq!(pin.layout.size, 1);
        assert_eq!(pin.linkage, Linkage::parameter());
        assert_eq!((pin.flags, pin.initial_value, pin.element_count), (0, None, None));
    }

    #[test]
    fn a_discrete_pin_keeps_origin_and_unit() {
        let pin = DiscretePinSpecification::new("d", &crate::layout::F64, Linkage::private()).origin("a.msl:3:4").unit("s");
        assert_eq!((pin.origin, pin.unit), ("a.msl:3:4", "s"));
    }

    #[test]
    fn a_discrete_pin_keeps_its_initial_value() {
        let pin = DiscretePinSpecification::new("d", &crate::layout::BIT, Linkage::private()).initial_value(&crate::layout::HIGH);
        assert_eq!(pin.initial_value, Some(&crate::layout::HIGH[..]));
    }

    #[test]
    fn a_discrete_pin_keeps_its_element_count() {
        assert_eq!(DiscretePinSpecification::new("d", &crate::layout::BYTE, Linkage::private()).element_count(4).element_count, Some(4));
    }

    #[test]
    fn each_discrete_pin_flag_sets_its_own_bit_only() {
        let cases = [
            (DiscretePinFlag::Untracked, 1),
            (DiscretePinFlag::RecordStream, 2),
            (DiscretePinFlag::RelaxedLoopAllowed, 4),
            (DiscretePinFlag::Structural, 8),
            (DiscretePinFlag::WhereCondition, 16),
        ];
        for (flag, bit) in cases {
            let pin = DiscretePinSpecification::new("d", &crate::layout::BIT, Linkage::private()).flag(flag);
            assert_eq!((flag.bit(), pin.flags), (bit, bit));
            assert!(pin.has_flag(flag));
        }
    }

    #[test]
    fn flags_accumulate() {
        let pin = DiscretePinSpecification::new("d", &crate::layout::BIT, Linkage::private())
            .flag(DiscretePinFlag::Structural)
            .flag(DiscretePinFlag::WhereCondition);
        assert_eq!(pin.flags, 24);
        assert!(!pin.has_flag(DiscretePinFlag::Untracked));
    }

    #[test]
    fn an_event_pin_keeps_name_origin_and_linkage() {
        let pin = EventPinSpecification::new("e", Linkage::start()).origin("a.msl:5:6");
        assert_eq!((pin.name, pin.origin), ("e", "a.msl:5:6"));
        assert_eq!(pin.linkage, Linkage::start());
    }

    #[test]
    fn each_term_operator_has_its_constant() {
        let cases = [(TermOperator::Direct, 1), (TermOperator::TimeDerivative, 2), (TermOperator::Delay, 3), (TermOperator::Convolution, 4), (TermOperator::LastAccepted, 5)];
        for (operator, value) in cases {
            assert_eq!(operator.value(), value);
        }
    }

    #[test]
    fn a_term_keeps_name_operator_and_both_ends() {
        let term = TermSpecification::new("t", TermOperator::Delay, TermEnd::Pin(ContinuousPinIndex::at(2)), TermEnd::Ground);
        assert_eq!((term.name, term.origin, term.operator), ("t", "", TermOperator::Delay));
        assert_eq!((term.positive.value(), term.negative.value()), (2, u32::MAX));
    }

    #[test]
    fn a_term_keeps_its_origin() {
        let term = TermSpecification::new("t", TermOperator::Direct, TermEnd::Ground, TermEnd::Ground).origin("a.msl:1:1");
        assert_eq!(term.origin, "a.msl:1:1");
    }

    #[test]
    fn a_term_names_the_session_default_until_a_pin_is_given() {
        let term = TermSpecification::new("t", TermOperator::Direct, TermEnd::Ground, TermEnd::Ground);
        assert_eq!((term.state_tolerance.value(), term.maximum_delay.value()), (u32::MAX - 1, u32::MAX - 1));
    }

    #[test]
    fn a_term_keeps_its_state_tolerance_pin() {
        let term = TermSpecification::new("t", TermOperator::TimeDerivative, TermEnd::Ground, TermEnd::Ground)
            .state_tolerance(ToleranceSource::Pin(DiscretePinIndex::at(4)));
        assert_eq!(term.state_tolerance, ToleranceSource::Pin(DiscretePinIndex::at(4)));
        assert_eq!(term.maximum_delay, ToleranceSource::SessionDefault);
    }

    #[test]
    fn a_term_keeps_its_maximum_delay_pin() {
        let term = TermSpecification::new("t", TermOperator::Delay, TermEnd::Ground, TermEnd::Ground)
            .maximum_delay(ToleranceSource::Pin(DiscretePinIndex::at(5)));
        assert_eq!(term.maximum_delay.value(), 5);
        assert_eq!(term.state_tolerance, ToleranceSource::SessionDefault);
    }

    #[test]
    fn a_limit_keeps_name_and_origin() {
        let limit = LimitSpecification::new("l").origin("a.msl:2:2");
        assert_eq!((limit.name, limit.origin), ("l", "a.msl:2:2"));
    }

    #[test]
    fn each_small_signal_source_kind_has_its_constant_and_strength() {
        assert_eq!((SmallSignalSourceKind::Noise.value(), SmallSignalSourceKind::Noise.strength_bytes()), (1, 8));
        assert_eq!((SmallSignalSourceKind::Stimulus.value(), SmallSignalSourceKind::Stimulus.strength_bytes()), (2, 16));
    }

    #[test]
    fn a_small_signal_source_keeps_name_kind_and_origin() {
        let source = SmallSignalSourceSpecification::new("n", SmallSignalSourceKind::Noise).origin("a.msl:3:3");
        assert_eq!((source.name, source.origin, source.kind), ("n", "a.msl:3:3", SmallSignalSourceKind::Noise));
    }

    #[test]
    fn a_crossing_keeps_name_origin_and_event_pin() {
        let crossing = CrossingSpecification::new("c", EventPinIndex::at(1)).origin("a.msl:4:4");
        assert_eq!((crossing.name, crossing.origin, crossing.event_pin), ("c", "a.msl:4:4", EventPinIndex::at(1)));
    }

    #[test]
    fn a_crossing_names_the_session_default_until_a_pin_is_given() {
        let crossing = CrossingSpecification::new("c", EventPinIndex::at(0));
        assert_eq!(crossing.time_tolerance, ToleranceSource::SessionDefault);
        assert_eq!(crossing.value_tolerance, ToleranceSource::SessionDefault);
    }

    #[test]
    fn a_crossing_keeps_its_time_and_value_tolerance_pins() {
        let crossing = CrossingSpecification::new("c", EventPinIndex::at(0))
            .time_tolerance(ToleranceSource::Pin(DiscretePinIndex::at(6)))
            .value_tolerance(ToleranceSource::Pin(DiscretePinIndex::at(7)));
        assert_eq!((crossing.time_tolerance.value(), crossing.value_tolerance.value()), (6, 7));
    }

    #[test]
    fn an_operating_point_variable_keeps_name_origin_and_layout() {
        let variable = OperatingPointVariableSpecification::new("o", &crate::layout::F64).origin("a.msl:5:5");
        assert_eq!((variable.name, variable.origin, variable.layout.size), ("o", "a.msl:5:5", 8));
    }

    #[test]
    fn a_trace_keeps_name_origin_and_layout() {
        let trace = TraceSpecification::new("r", &crate::layout::BIT).origin("a.msl:6:6");
        assert_eq!((trace.name, trace.origin, trace.layout.size), ("r", "a.msl:6:6", 1));
    }

    #[test]
    fn the_continuous_pin_value_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::ContinuousPinValue.value(), 1);
        let read = Read::continuous_pin_value(ContinuousPinIndex::at(3));
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::ContinuousPinValue, 3, 0));
    }

    #[test]
    fn the_discrete_pin_value_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::DiscretePinValue.value(), 2);
        let read = Read::discrete_pin_value(DiscretePinIndex::at(3));
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::DiscretePinValue, 3, 0));
        let write = Write::discrete_pin_value(DiscretePinIndex::at(3));
        assert_eq!((write.aspect(), write.index()), (Aspect::DiscretePinValue, 3));
    }

    #[test]
    fn the_discrete_pin_previous_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::DiscretePinPrevious.value(), 3);
        let read = Read::discrete_pin_previous(DiscretePinIndex::at(3));
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::DiscretePinPrevious, 3, 0));
    }

    #[test]
    fn the_discrete_pin_changed_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::DiscretePinChanged.value(), 4);
        let read = Read::discrete_pin_changed(DiscretePinIndex::at(3));
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::DiscretePinChanged, 3, 0));
    }

    #[test]
    fn the_event_pin_fired_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::EventPinFired.value(), 5);
        let read = Read::event_pin_fired(EventPinIndex::at(3));
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::EventPinFired, 3, 0));
        let write = Write::event_pin_fired(EventPinIndex::at(3));
        assert_eq!((write.aspect(), write.index()), (Aspect::EventPinFired, 3));
    }

    #[test]
    fn the_term_value_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::TermValue.value(), 6);
        let write = Write::term_value(TermIndex::at(3));
        assert_eq!((write.aspect(), write.index()), (Aspect::TermValue, 3));
    }

    #[test]
    fn the_term_delay_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::TermDelay.value(), 7);
        let write = Write::term_delay(TermIndex::at(3));
        assert_eq!((write.aspect(), write.index()), (Aspect::TermDelay, 3));
    }

    #[test]
    fn the_limit_value_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::LimitValue.value(), 8);
        let read = Read::limit_value(LimitIndex::at(3));
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::LimitValue, 3, 0));
        let write = Write::limit_value(LimitIndex::at(3));
        assert_eq!((write.aspect(), write.index()), (Aspect::LimitValue, 3));
    }

    #[test]
    fn the_limit_previous_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::LimitPrevious.value(), 9);
        let read = Read::limit_previous(LimitIndex::at(3));
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::LimitPrevious, 3, 0));
    }

    #[test]
    fn the_limit_age_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::LimitAge.value(), 10);
        let read = Read::limit_age(LimitIndex::at(3));
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::LimitAge, 3, 0));
    }

    #[test]
    fn the_limit_proposed_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::LimitProposed.value(), 11);
        let write = Write::limit_proposed(LimitIndex::at(3));
        assert_eq!((write.aspect(), write.index()), (Aspect::LimitProposed, 3));
    }

    #[test]
    fn the_small_signal_source_value_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::SmallSignalSourceValue.value(), 12);
        let read = Read::small_signal_source_value(SmallSignalSourceIndex::at(3));
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::SmallSignalSourceValue, 3, 0));
    }

    #[test]
    fn the_small_signal_source_strength_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::SmallSignalSourceStrength.value(), 13);
        let write = Write::small_signal_source_strength(SmallSignalSourceIndex::at(3));
        assert_eq!((write.aspect(), write.index()), (Aspect::SmallSignalSourceStrength, 3));
    }

    #[test]
    fn the_crossing_value_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::CrossingValue.value(), 14);
        let write = Write::crossing_value(CrossingIndex::at(3));
        assert_eq!((write.aspect(), write.index()), (Aspect::CrossingValue, 3));
    }

    #[test]
    fn the_operating_point_variable_value_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::OperatingPointVariableValue.value(), 15);
        let write = Write::operating_point_variable_value(OperatingPointVariableIndex::at(3));
        assert_eq!((write.aspect(), write.index()), (Aspect::OperatingPointVariableValue, 3));
    }

    #[test]
    fn the_trace_record_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::TraceRecord.value(), 16);
        let write = Write::trace_record(TraceIndex::at(3));
        assert_eq!((write.aspect(), write.index()), (Aspect::TraceRecord, 3));
    }

    #[test]
    fn the_time_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::Time.value(), 17);
        let read = Read::time();
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::Time, 0, 0));
    }

    #[test]
    fn the_frequency_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::Frequency.value(), 18);
        let read = Read::frequency();
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::Frequency, 0, 0));
    }

    #[test]
    fn the_equilibrium_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::Equilibrium.value(), 19);
        let read = Read::equilibrium();
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::Equilibrium, 0, 0));
    }

    #[test]
    fn the_minimum_conductance_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::MinimumConductance.value(), 20);
        let read = Read::minimum_conductance();
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::MinimumConductance, 0, 0));
    }

    #[test]
    fn the_source_scale_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::SourceScale.value(), 21);
        let read = Read::source_scale();
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::SourceScale, 0, 0));
    }

    #[test]
    fn the_tick_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::Tick.value(), 22);
        let read = Read::tick();
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::Tick, 0, 0));
    }

    #[test]
    fn the_horizon_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::Horizon.value(), 23);
        let read = Read::horizon();
        assert_eq!((read.aspect(), read.index(), read.element_number()), (Aspect::Horizon, 0, 0));
    }

    #[test]
    fn the_step_bound_aspect_has_its_constant_and_its_constructor() {
        assert_eq!(Aspect::StepBound.value(), 24);
        let write = Write::step_bound();
        assert_eq!((write.aspect(), write.index()), (Aspect::StepBound, 0));
    }

    #[test]
    fn a_read_names_a_constant_element_or_the_whole_array() {
        let read = Read::discrete_pin_value(DiscretePinIndex::at(1));
        assert_eq!(read.element(5).element_number(), 5);
        assert_eq!(read.whole_array().element_number(), u64::MAX);
        assert_eq!(read.whole_array().index(), 1);
    }

    #[test]
    fn a_typed_read_records_the_byte_length_of_its_type() {
        let mut function = FunctionSpecification::new("f");
        let first = function.read::<f64>(Read::continuous_pin_value(ContinuousPinIndex::at(0)));
        let second = function.read::<u8>(Read::discrete_pin_changed(DiscretePinIndex::at(0)));
        let third = function.read::<[u32; 3]>(Read::discrete_pin_value(DiscretePinIndex::at(1)));
        assert_eq!((first.position(), second.position(), third.position()), (0, 1, 2));
        assert_eq!(function.reads.iter().map(|read| read.byte_length).collect::<Vec<_>>(), vec![8, 1, 12]);
    }

    #[test]
    fn a_typed_write_records_the_byte_length_of_its_type() {
        let mut function = FunctionSpecification::new("f");
        let position = function.write::<f64>(Write::term_value(TermIndex::at(2)));
        assert_eq!(position.position(), 0);
        assert_eq!((function.writes[0].byte_length, function.writes[0].write.index()), (8, 2));
    }

    #[test]
    fn a_function_keeps_its_name_origin_and_limit_flag() {
        let mut function = FunctionSpecification::new("f").origin("a.msl:7:7");
        assert_eq!((function.name, function.origin, function.owns_limit_correction), ("f", "a.msl:7:7", false));
        function.owns_limit_correction();
        assert!(function.owns_limit_correction);
    }

    #[test]
    fn a_partial_defaults_to_byte_zero_of_both() {
        let mut function = FunctionSpecification::new("f");
        let write = function.write::<f64>(Write::term_value(TermIndex::at(0)));
        let read = function.read::<f64>(Read::continuous_pin_value(ContinuousPinIndex::at(0)));
        function.partial(write, read);
        assert_eq!(function.partials, vec![PartialSpecification { write, write_offset: 0, read, read_offset: 0 }]);
    }

    #[test]
    fn a_partial_at_keeps_both_offsets() {
        let mut function = FunctionSpecification::new("f");
        let write = function.write::<[f64; 2]>(Write::small_signal_source_strength(SmallSignalSourceIndex::at(0)));
        let read = function.read::<[f64; 2]>(Read::continuous_pin_value(ContinuousPinIndex::at(0)));
        function.partial_at(write, 8, read, 8);
        assert_eq!((function.partials[0].write_offset, function.partials[0].read_offset), (8, 8));
    }

    #[test]
    fn a_reaction_keeps_name_origin_and_irreversible_flag() {
        let mut reaction = ReactionSpecification::new("r").origin("a.msl:8:8");
        assert_eq!((reaction.name, reaction.origin, reaction.irreversible), ("r", "a.msl:8:8", false));
        reaction.irreversible();
        assert!(reaction.irreversible);
    }

    #[test]
    fn a_reaction_keeps_its_triggering_events_in_order() {
        let mut reaction = ReactionSpecification::new("r");
        reaction.triggered_by(EventPinIndex::at(2));
        reaction.triggered_by(EventPinIndex::at(0));
        assert_eq!(reaction.triggering_events, vec![EventPinIndex::at(2), EventPinIndex::at(0)]);
    }

    #[test]
    fn a_reaction_read_records_the_byte_length_of_its_type() {
        let mut reaction = ReactionSpecification::new("r");
        let position = reaction.read::<u64>(Read::tick());
        assert_eq!((position.position(), reaction.reads[0].byte_length), (0, 8));
    }

    #[test]
    fn a_reaction_commit_site_gives_its_index() {
        let mut reaction = ReactionSpecification::new("r");
        let first = reaction.commit_site(CommitSiteSpecification::event_pin(EventPinIndex::at(0)));
        let second = reaction.commit_site(CommitSiteSpecification::discrete_pin(DiscretePinIndex::at(1), 0, 8));
        assert_eq!((first.position(), second.position()), (0, 1));
        assert_eq!(reaction.commit_sites.len(), 2);
    }

    #[test]
    fn a_commit_site_of_a_discrete_pin_keeps_target_offset_and_length() {
        let site = CommitSiteSpecification::discrete_pin(DiscretePinIndex::at(4), 2, 6);
        assert_eq!((site.target.aspect(), site.target.index(), site.offset, site.length), (Aspect::DiscretePinValue, 4, 2, 6));
    }

    #[test]
    fn a_commit_site_of_an_event_pin_has_no_bytes() {
        let site = CommitSiteSpecification::event_pin(EventPinIndex::at(3));
        assert_eq!((site.target.aspect(), site.target.index(), site.offset, site.length), (Aspect::EventPinFired, 3, 0, 0));
    }

    #[test]
    fn a_commit_site_replaces_pending_only_when_asked() {
        let site = CommitSiteSpecification::event_pin(EventPinIndex::at(0));
        assert!(!site.replaces_pending);
        assert!(site.replaces_pending().replaces_pending);
    }

    #[test]
    fn a_commit_site_keeps_its_minimum_delay() {
        let site = CommitSiteSpecification::event_pin(EventPinIndex::at(0));
        assert_eq!(site.minimum_delay, LeastDelay::NotPromised);
        assert_eq!(site.minimum_delay(DiscretePinIndex::at(3)).minimum_delay, LeastDelay::Pin(DiscretePinIndex::at(3)));
        assert_eq!(LeastDelay::NO_LEAST_DELAY, crate::raw::NO_LEAST_DELAY);
    }

    #[test]
    fn a_whole_array_read_records_the_length_of_an_array_view() {
        let mut function = FunctionSpecification::new("f");
        let position = function.read_array(Read::discrete_pin_value(DiscretePinIndex::at(2)));
        assert_eq!(position.position(), 0);
        assert_eq!(function.reads[0].byte_length as usize, size_of::<RawArrayView>());
        assert_eq!(function.reads[0].read.element_number(), u64::MAX);
        let mut reaction = ReactionSpecification::new("r");
        reaction.read_array(Read::discrete_pin_value(DiscretePinIndex::at(2)));
        assert_eq!((reaction.reads[0].byte_length as usize, reaction.reads[0].read.element_number()), (size_of::<RawArrayView>(), u64::MAX));
    }
}
