//! The specifications an author hands to the shape builder (ABI §4 to §7): one
//! plain value per row of a table, with the contract's enumerations as Rust
//! enums in qualified variants that convert to their constants. No bare number
//! names a kind or a flag in authored code.

use crate::raw::ShapeLayout;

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
}
