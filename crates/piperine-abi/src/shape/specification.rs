//! The specifications an author hands to the shape builder (ABI §4 to §7): one
//! plain value per row of a table, with the contract's enumerations as Rust
//! enums in qualified variants that convert to their constants. No bare number
//! names a kind or a flag in authored code.

use crate::raw::ShapeLayout;
use crate::shape::index::{ContinuousPinIndex, DiscretePinIndex, EventPinIndex};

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
}

impl LinkageKind {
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
#[derive(Clone, Debug)]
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

/// A row of the event pin table (ABI §4.3).
#[derive(Clone, Debug)]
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
}

impl TermOperator {
    /// The contract's `term_operator::*` constant.
    pub const fn value(self) -> u32 {
        match self {
            TermOperator::Direct => 1,
            TermOperator::TimeDerivative => 2,
            TermOperator::Delay => 3,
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

/// A row of the term table (ABI §6.1).
#[derive(Clone, Debug)]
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
}

/// A row of the limit table (ABI §6.2).
#[derive(Clone, Debug)]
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
#[derive(Clone, Debug)]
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
#[derive(Clone, Debug)]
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
            ]
        }
    }

    #[test]
    fn each_linkage_kind_has_a_constructor_and_its_constant() {
        let cases = LinkageCases::all();
        assert_eq!(cases.len(), 13);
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
        let cases = [(TermOperator::Direct, 1), (TermOperator::TimeDerivative, 2), (TermOperator::Delay, 3)];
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
}
