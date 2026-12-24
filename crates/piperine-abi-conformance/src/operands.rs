//! The bytes the checks give an entry: each read's present value, then values drawn from a fixed seed by the kind of its layout.
//!
//! An `OperandPoint` is one state of everything a shape can read (its nets, its limits, the call environment), so two reads of one pin agree. The
//! `OperandGenerator` draws points from a fixed seed: the present state first, then values of an ordinary size, then the ones that are zero, one, tiny or
//! the largest of their kind. An aspect keeps the values its section allows (a small-signal source reads as 0, an age is 0, 1 or 2, a time is not
//! negative). The value of a parameter changes only as far as the where conditions of the device admit, which `parameter_cone` decides.

use piperine_abi::caller::ElementSource;
use piperine_abi::raw::{ShapeField, ShapeLayout, aspect, leaf};
use piperine_abi::shape::specification::{Aspect, DiscretePinFlag, DiscretePinSpecification, LinkageKind, Read, TypedRead};
use piperine_abi::shape::view::ShapeView;

/// What sort of values a point holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperandScale {
    /// The present state: initial values, and zero where there is none.
    Rest,
    /// Values of an ordinary size and no special one, at which a derivative can be measured.
    Ordinary,
    /// Zero, one, the smallest and the largest of a kind among ordinary ones.
    Mixed,
}

impl OperandScale {
    /// The scale of each point a check tries, in order.
    pub const POINTS: [OperandScale; 8] = [
        OperandScale::Rest,
        OperandScale::Ordinary,
        OperandScale::Ordinary,
        OperandScale::Ordinary,
        OperandScale::Mixed,
        OperandScale::Mixed,
        OperandScale::Mixed,
        OperandScale::Mixed,
    ];
}

/// One element of a discrete net: what the three aspects of its pin read.
#[derive(Clone, Debug)]
struct HeldElement {
    value: Vec<u8>,
    previous: Vec<u8>,
    changed: [u8; 1],
}

impl HeldElement {
    /// An element at rest on `value`.
    fn resting(value: Vec<u8>) -> HeldElement {
        HeldElement { previous: value.clone(), value, changed: [0] }
    }
}

/// The net of one discrete pin. A long array keeps its first elements and repeats them, so its size costs no memory.
#[derive(Clone, Debug)]
pub struct DiscreteNet {
    elements: Vec<HeldElement>,
    element_count: u64,
    element_size: u32,
}

impl DiscreteNet {
    /// The most elements kept of an array.
    const KEPT_ELEMENTS: u64 = 16;

    /// The net of `pin` holding `given`, or its initial value, or zeros: one element, which every element starts with, or every element in turn.
    fn resting(pin: &DiscretePinSpecification<'_>, given: Option<&[u8]>) -> DiscreteNet {
        let size = pin.layout.size as usize;
        let element_count = pin.element_count.unwrap_or(1);
        let zeros = vec![0; size];
        let bytes = given.or(pin.initial_value).unwrap_or(&zeros);
        let element = |position: u64| {
            let start = position as usize * size;
            let own = bytes.get(start..start + size).or_else(|| bytes.get(..size));
            HeldElement::resting(own.map_or_else(|| zeros.clone(), <[u8]>::to_vec))
        };
        DiscreteNet { elements: (0..element_count.min(Self::KEPT_ELEMENTS)).map(element).collect(), element_count, element_size: pin.layout.size }
    }

    /// The kept state of `element`.
    fn state(&self, element: u64) -> &HeldElement {
        &self.elements[(element % self.elements.len() as u64) as usize]
    }

    /// The bytes of the first element.
    pub fn value(&self) -> &[u8] {
        &self.state(0).value
    }

    /// Puts every element at rest on `value`.
    pub fn rest_on(&mut self, value: &[u8]) {
        self.elements.fill(HeldElement::resting(value.to_vec()));
    }

    /// Whether the first element, read as a boolean at byte 0, holds.
    pub fn holds(&self) -> bool {
        self.value().first().is_some_and(|byte| *byte != 0)
    }
}

impl ElementSource for DiscreteNet {
    fn element_count(&self) -> u64 {
        self.element_count
    }

    fn element_size(&self) -> u32 {
        self.element_size
    }

    fn element(&self, element: u64, aspect: u32) -> &[u8] {
        let state = self.state(element);
        match aspect {
            aspect::DISCRETE_PIN_PREVIOUS => &state.previous,
            aspect::DISCRETE_PIN_CHANGED => &state.changed,
            _ => &state.value,
        }
    }
}

/// What the solver keeps of one limit.
#[derive(Clone, Copy, Debug)]
struct LimitMemory {
    value: f64,
    previous: f64,
    age: u8,
}

/// The values that belong to one call and to no net.
#[derive(Clone, Copy, Debug)]
struct CallEnvironment {
    time: f64,
    frequency: f64,
    equilibrium: bool,
    minimum_conductance: f64,
    source_scale: f64,
    tick: i64,
    horizon: i64,
}

/// One state of everything the entries of a shape read.
#[derive(Clone, Debug)]
pub struct OperandPoint {
    scale: OperandScale,
    discrete: Vec<DiscreteNet>,
    continuous: Vec<f64>,
    fired: Vec<bool>,
    limits: Vec<LimitMemory>,
    kernel_lags: Vec<f64>,
    environment: CallEnvironment,
}

impl OperandPoint {
    /// The temperature of a point at rest, in kelvin.
    const TEMPERATURE: f64 = 300.15;
    /// The time resolution of every point, in seconds.
    const RESOLUTION: f64 = 1e-12;

    /// The present state of the shape `view` reads; the parameters named in `given` hold the bytes beside their names.
    pub fn resting(view: &ShapeView<'_>, given: &[(String, Vec<u8>)]) -> OperandPoint {
        let tables = view.tables();
        let net = |pin: &DiscretePinSpecification<'_>| {
            let bytes = given.iter().find(|(name, _)| pin.linkage.kind() == LinkageKind::Parameter && name == pin.name).map(|(_, bytes)| bytes.as_slice());
            let mut net = DiscreteNet::resting(pin, bytes);
            if let Some(real) = Self::session_real(pin) {
                net.rest_on(&OperandGenerator::with_first_real(pin.layout, real));
            }
            net
        };
        OperandPoint {
            scale: OperandScale::Rest,
            discrete: tables.discrete_pins.iter().map(net).collect(),
            continuous: tables.continuous_pins.iter().map(|pin| pin.hold_potential.unwrap_or(0.0)).collect(),
            fired: vec![false; tables.event_pins.len()],
            limits: vec![LimitMemory { value: 0.0, previous: 0.0, age: 0 }; tables.limits.len()],
            kernel_lags: vec![0.0; tables.terms.len()],
            environment: CallEnvironment { time: 0.0, frequency: 0.0, equilibrium: true, minimum_conductance: 1e-12, source_scale: 1.0, tick: 0, horizon: 0 },
        }
    }

    /// The value of a session net that is never zero.
    fn session_real(pin: &DiscretePinSpecification<'_>) -> Option<f64> {
        match pin.linkage.kind() {
            LinkageKind::Temperature => Some(Self::TEMPERATURE),
            LinkageKind::Resolution => Some(Self::RESOLUTION),
            _ => None,
        }
    }

    /// What sort of values the point holds.
    pub fn scale(&self) -> OperandScale {
        self.scale
    }

    /// The net of the discrete pin at `position`.
    pub fn discrete_net(&self, position: u32) -> Option<&DiscreteNet> {
        self.discrete.get(position as usize)
    }

    /// Puts the discrete pin at `position` at rest on `value`, the bytes of one element.
    pub fn rest_pin_on(&mut self, position: u32, value: &[u8]) {
        if let Some(net) = self.discrete.get_mut(position as usize) {
            net.rest_on(value);
        }
    }

    /// Marks the event pin at `position` as fired.
    pub fn fire(&mut self, position: u32) {
        if let Some(fired) = self.fired.get_mut(position as usize) {
            *fired = true;
        }
    }

    /// Holds `value` as what the limit at `position` had in the iteration before.
    pub fn hold_limit(&mut self, position: u32, value: f64) {
        if let Some(limit) = self.limits.get_mut(position as usize) {
            *limit = LimitMemory { value, previous: value, age: 2 };
        }
    }

    /// The net a whole-array read views; `None` for a read of plain bytes.
    pub fn array_net(&self, read: Read) -> Option<&DiscreteNet> {
        let whole = read.element_number() == Read::WHOLE_ARRAY && matches!(read.aspect(), Aspect::DiscretePinValue | Aspect::DiscretePinPrevious);
        if whole { self.discrete_net(read.index()) } else { None }
    }

    /// The bytes of a read that views no array, as long as its entry reads.
    pub fn bytes(&self, typed: &TypedRead) -> Vec<u8> {
        let read = typed.read;
        let at = read.index() as usize;
        let real = |value: Option<f64>| value.unwrap_or(0.0).to_le_bytes().to_vec();
        let environment = &self.environment;
        let mut bytes = match read.aspect() {
            Aspect::ContinuousPinValue => real(self.continuous.get(at).copied()),
            Aspect::DiscretePinValue | Aspect::DiscretePinPrevious | Aspect::DiscretePinChanged => {
                self.discrete.get(at).map(|net| net.element(read.element_number(), read.aspect().value()).to_vec()).unwrap_or_default()
            }
            Aspect::EventPinFired => vec![u8::from(self.fired.get(at).copied().unwrap_or(false))],
            Aspect::LimitValue => real(self.limits.get(at).map(|limit| limit.value)),
            Aspect::LimitPrevious => real(self.limits.get(at).map(|limit| limit.previous)),
            Aspect::LimitAge => vec![self.limits.get(at).map_or(0, |limit| limit.age)],
            Aspect::Time => real(Some(environment.time)),
            Aspect::Frequency => real(Some(environment.frequency)),
            Aspect::Equilibrium => vec![u8::from(environment.equilibrium)],
            Aspect::MinimumConductance => real(Some(environment.minimum_conductance)),
            Aspect::SourceScale => real(Some(environment.source_scale)),
            Aspect::Tick => environment.tick.to_le_bytes().to_vec(),
            Aspect::Horizon => environment.horizon.to_le_bytes().to_vec(),
            Aspect::TermKernelLag => real(self.kernel_lags.get(at).copied()),
            // a small-signal source reads as 0 in every solve (ABI §6.3); the other aspects are only written
            _ => Vec::new(),
        };
        bytes.resize(typed.byte_length as usize, 0);
        bytes
    }
}

/// Draws operands from a fixed seed: the same shape is always given the same points.
#[derive(Clone, Debug)]
pub struct OperandGenerator {
    state: u64,
}

impl OperandGenerator {
    /// The seed of every run.
    const SEED: u64 = 0x5049_5045_5249_4e45;
    /// The largest share of its own value by which an ordinary parameter changes.
    const PARAMETER_SHARE: f64 = 0.05;

    /// A generator at the start of its sequence.
    pub fn new() -> OperandGenerator {
        OperandGenerator { state: Self::SEED }
    }

    /// The next 64 bits (SplitMix64).
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.state ^ (self.state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// The next real from 0 to under 1.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// The next boolean.
    fn flag(&mut self) -> bool {
        self.next() & 1 == 1
    }

    /// A real of `scale`, of either sign; always finite.
    fn real(&mut self, scale: OperandScale) -> f64 {
        let sign = if self.flag() { 1.0 } else { -1.0 };
        sign * self.magnitude(scale)
    }

    /// A real of `scale` that is not negative; always finite.
    fn magnitude(&mut self, scale: OperandScale) -> f64 {
        let ordinary = 0.05 + 2.95 * self.unit();
        match (scale, self.next() % 6) {
            (OperandScale::Rest, _) | (OperandScale::Mixed, 0) => 0.0,
            (OperandScale::Mixed, 1) => 1.0,
            (OperandScale::Mixed, 2) => f64::MAX,
            (OperandScale::Mixed, 3) => f64::MIN_POSITIVE,
            (OperandScale::Mixed, 4) => 1e-12 * ordinary,
            _ => ordinary,
        }
    }

    /// The bits of an integer of `width` bytes, in the low bytes: small when ordinary, else also the extremes of a signed and of an unsigned one.
    fn integer(&mut self, width: usize, scale: OperandScale) -> u64 {
        let small = self.next() % 4;
        let top = 1u64 << (8 * width - 1);
        match (scale, self.next() % 6) {
            (OperandScale::Rest, _) | (OperandScale::Mixed, 0) => 0,
            (OperandScale::Mixed, 1) => u64::MAX,
            (OperandScale::Mixed, 2) => top,
            (OperandScale::Mixed, 3) => top - 1,
            (OperandScale::Mixed, 4) => self.next(),
            _ => small,
        }
    }

    /// The bytes of one leaf of `width` bytes.
    fn leaf(&mut self, constant: u32, width: usize, scale: OperandScale) -> Vec<u8> {
        match constant {
            leaf::BOOL => vec![u8::from(scale != OperandScale::Rest && self.flag())],
            leaf::F64 => self.real(scale).to_le_bytes().to_vec(),
            leaf::F32 => (self.real(scale).clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32).to_le_bytes().to_vec(),
            // the first text the producer kept (ABI §1.7), and any letter of a text
            leaf::TEXT_INDEX => vec![0; width],
            leaf::TEXT => vec![b'a' + (self.next() % 26) as u8],
            _ => self.integer(width, scale).to_le_bytes()[..width].to_vec(),
        }
    }

    /// The bytes of a value of `layout`, every leaf of `scale`.
    fn value(&mut self, layout: &ShapeLayout<'_>, scale: OperandScale) -> Vec<u8> {
        let mut bytes = vec![0; layout.size as usize];
        for field in layout.fields.iter() {
            let Some(width) = ShapeField::leaf_size(field.leaf) else { continue };
            for position in 0..field.count as usize {
                let start = field.offset as usize + position * width;
                let drawn = self.leaf(field.leaf, width, scale);
                if let Some(target) = bytes.get_mut(start..start + width) {
                    target.copy_from_slice(&drawn);
                }
            }
        }
        bytes
    }

    /// A value of `layout` whose first field, when it is a real, holds `real`; zeros elsewhere.
    fn with_first_real(layout: &ShapeLayout<'_>, real: f64) -> Vec<u8> {
        let mut bytes = vec![0; layout.size as usize];
        let Some(field) = layout.fields.get(0) else { return bytes };
        let encoded = match field.leaf {
            leaf::F64 => real.to_le_bytes().to_vec(),
            leaf::F32 => (real as f32).to_le_bytes().to_vec(),
            _ => return bytes,
        };
        let start = field.offset as usize;
        if let Some(target) = bytes.get_mut(start..start + encoded.len()) {
            target.copy_from_slice(&encoded);
        }
        bytes
    }

    /// Another value of a parameter of `layout` that holds `present`: at the ordinary scale each `f64` moves by a small share of itself, or a little above
    /// zero, and every other leaf stays; at the mixed scale every leaf is drawn anew.
    pub fn another_value(&mut self, layout: &ShapeLayout<'_>, present: &[u8], scale: OperandScale) -> Vec<u8> {
        if scale == OperandScale::Mixed {
            return self.value(layout, scale);
        }
        let mut bytes = present.to_vec();
        for field in layout.fields.iter().filter(|field| field.leaf == leaf::F64) {
            for position in 0..field.count as usize {
                let start = field.offset as usize + position * 8;
                let Some(target) = bytes.get_mut(start..start + 8) else { continue };
                let mut held = [0; 8];
                held.copy_from_slice(target);
                let moved = self.near(f64::from_le_bytes(held));
                target.copy_from_slice(&moved.to_le_bytes());
            }
        }
        bytes
    }

    /// A real near `present`, on either side of it; a small positive one when it is 0.
    fn near(&mut self, present: f64) -> f64 {
        let share = Self::PARAMETER_SHARE * (2.0 * self.unit() - 1.0);
        if present == 0.0 { share.abs() } else { present * (1.0 + share) }
    }

    /// `resting` with everything but its parameters drawn anew at `scale`.
    pub fn point(&mut self, view: &ShapeView<'_>, resting: &OperandPoint, scale: OperandScale) -> OperandPoint {
        let mut point = resting.clone();
        point.scale = scale;
        if scale == OperandScale::Rest {
            return point;
        }
        for (net, pin) in point.discrete.iter_mut().zip(&view.tables().discrete_pins) {
            self.draw_net(net, pin, scale);
        }
        point.continuous.iter_mut().for_each(|value| *value = self.real(scale));
        point.fired.iter_mut().for_each(|fired| *fired = self.flag());
        for limit in &mut point.limits {
            *limit = LimitMemory { value: self.real(scale), previous: self.real(scale), age: (self.next() % 3) as u8 };
        }
        point.kernel_lags.iter_mut().for_each(|lag| *lag = self.magnitude(scale));
        point.environment = self.environment(scale);
        point
    }

    /// Draws the net of `pin` anew, unless it is a parameter or a session net whose value the point at rest fixes.
    fn draw_net(&mut self, net: &mut DiscreteNet, pin: &DiscretePinSpecification<'_>, scale: OperandScale) {
        match pin.linkage.kind() {
            LinkageKind::Parameter | LinkageKind::Resolution => {}
            LinkageKind::Temperature => {
                let temperature = OperandPoint::TEMPERATURE + 50.0 * (2.0 * self.unit() - 1.0);
                net.rest_on(&OperandGenerator::with_first_real(pin.layout, temperature));
            }
            _ => {
                for element in &mut net.elements {
                    let (value, previous) = (self.value(pin.layout, scale), self.value(pin.layout, scale));
                    // a net says it changed only when its bytes did (ABI §7.1)
                    let changed = [u8::from(value != previous && self.flag())];
                    *element = HeldElement { value, previous, changed };
                }
            }
        }
    }

    /// A call environment of `scale`: no time, frequency, conductance or scale is negative, and the horizon is not before the tick.
    fn environment(&mut self, scale: OperandScale) -> CallEnvironment {
        let tick = (self.next() % 1_000_000) as i64;
        CallEnvironment {
            time: tick as f64 * OperandPoint::RESOLUTION,
            frequency: self.magnitude(scale),
            equilibrium: self.flag(),
            minimum_conductance: 1e-12 * (1.0 + self.unit()),
            source_scale: self.unit(),
            tick,
            horizon: tick + (self.next() % 1_000) as i64,
        }
    }
}

/// The parameters of a shape a point may change without another instance: every one but the structural ones (ABI §9.3).
pub struct OrdinaryParameters;

impl OrdinaryParameters {
    /// Their positions in the discrete pin table of `view`.
    pub fn of(view: &ShapeView<'_>) -> Vec<u32> {
        let ordinary = |pin: &DiscretePinSpecification<'_>| pin.linkage.kind() == LinkageKind::Parameter && !pin.has_flag(DiscretePinFlag::Structural);
        view.discrete_pins().filter(|(_, pin)| ordinary(pin)).map(|(index, _)| index.position()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piperine_abi::layout::{BIT, F64};
    use piperine_abi::raw::{List, Str};
    use piperine_abi::shape::builder::ShapeBuilder;
    use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, SmallSignalSourceIndex};
    use piperine_abi::shape::specification::{ContinuousPinSpecification, Linkage, SmallSignalSourceKind, SmallSignalSourceSpecification};

    /// A shape with one of each thing the tests read.
    struct ReadableShape;

    impl ReadableShape {
        /// The builder of the shape: a continuous pin, a parameter of 2.5, a bit, an array of three bits, the temperature and a noise source.
        fn builder() -> ShapeBuilder {
            let mut builder = ShapeBuilder::new();
            builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
            builder.discrete_pin(DiscretePinSpecification::new("r", &F64, Linkage::parameter()).initial_value(&2.5f64.to_le_bytes()));
            builder.discrete_pin(DiscretePinSpecification::new("b", &BIT, Linkage::private()));
            builder.discrete_pin(DiscretePinSpecification::new("bits", &BIT, Linkage::private()).initial_value(&[1, 0, 1]).element_count(3));
            builder.discrete_pin(DiscretePinSpecification::new("temperature", &F64, Linkage::temperature()));
            builder.small_signal_source(SmallSignalSourceSpecification::new("shot", SmallSignalSourceKind::Noise));
            builder
        }

        /// The bytes `point` gives `read`, of `length` bytes.
        fn bytes(point: &OperandPoint, read: Read, length: u32) -> Vec<u8> {
            point.bytes(&TypedRead { read, byte_length: length })
        }
    }

    #[test]
    fn a_point_at_rest_holds_the_initial_values() {
        let shape = ReadableShape::builder().freeze().expect("the shape freezes");
        let view = ShapeView::of(shape.raw()).expect("the view reads it");
        let point = OperandPoint::resting(&view, &[]);
        let pin = |position| Read::discrete_pin_value(DiscretePinIndex::at(position));
        assert_eq!(ReadableShape::bytes(&point, pin(0), 8), 2.5f64.to_le_bytes());
        assert_eq!(ReadableShape::bytes(&point, pin(1), 1), [0]);
        assert_eq!((0..3).map(|element| ReadableShape::bytes(&point, pin(2).element(element), 1)[0]).collect::<Vec<_>>(), [1, 0, 1]);
        assert_eq!(ReadableShape::bytes(&point, pin(3), 8), 300.15f64.to_le_bytes());
        let given = OperandPoint::resting(&view, &[("r".to_string(), 4.0f64.to_le_bytes().to_vec())]);
        assert_eq!(ReadableShape::bytes(&given, pin(0), 8), 4.0f64.to_le_bytes());
    }

    #[test]
    fn drawn_points_repeat_and_keep_what_their_aspects_allow() {
        let shape = ReadableShape::builder().freeze().expect("the shape freezes");
        let view = ShapeView::of(shape.raw()).expect("the view reads it");
        let resting = OperandPoint::resting(&view, &[]);
        let (mut first, mut second) = (OperandGenerator::new(), OperandGenerator::new());
        for scale in OperandScale::POINTS.into_iter().chain([OperandScale::Mixed; 200]) {
            let (point, again) = (first.point(&view, &resting, scale), second.point(&view, &resting, scale));
            let continuous = Read::continuous_pin_value(ContinuousPinIndex::at(0));
            assert_eq!(ReadableShape::bytes(&point, continuous, 8), ReadableShape::bytes(&again, continuous, 8), "one seed, one sequence");
            assert!(point.continuous[0].is_finite() && point.environment.time >= 0.0 && point.environment.horizon >= point.environment.tick);
            let source = Read::small_signal_source_value(SmallSignalSourceIndex::at(0));
            assert_eq!(ReadableShape::bytes(&point, source, 8), [0; 8], "a small-signal source reads as zero");
            assert_eq!(point.discrete[0].value(), 2.5f64.to_le_bytes(), "a parameter is changed only through its cone");
            assert!(point.discrete[1].value()[0] < 2, "a boolean is 0 or 1");
        }
    }

    #[test]
    fn another_value_of_a_parameter_stays_near_it_at_the_ordinary_scale() {
        static FIELDS: [ShapeField<'static>; 2] =
            [ShapeField { name: Str::from_static("x"), leaf: leaf::F64, offset: 0, count: 1 }, ShapeField { name: Str::from_static("n"), leaf: leaf::U8, offset: 8, count: 1 }];
        let layout = ShapeLayout { size: 16, align: 8, fields: List::from_slice(&FIELDS) };
        let mut present = vec![0; 16];
        present[..8].copy_from_slice(&1000.0f64.to_le_bytes());
        present[8] = 7;
        let mut generator = OperandGenerator::new();
        for _ in 0..100 {
            let value = generator.another_value(&layout, &present, OperandScale::Ordinary);
            let real = f64::from_le_bytes(value[..8].try_into().expect("8 bytes"));
            assert!((950.0..=1050.0).contains(&real) && real != 1000.0, "{real}");
            assert_eq!(value[8], 7, "an integer keeps its value");
        }
    }
}
