//! The six worked examples of abi.md §11 (resistor, diode, capacitor, flip-flop, comparator, DAC) written on the
//! authoring surface: a `ShapeBuilder` shape and `DeviceImplementation` code over copying lenses. Each is the
//! present fixture of the same name, equation for equation, so a test holds the two shapes and the two answers
//! to one another. The names carry `Authored`: the present fixtures keep the plain ones.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues, ReactionOutcome};
use piperine_abi::layout::{BIT, BYTE, F64, HIGH, LOW};
use piperine_abi::lens::{FunctionFrameLens, ReactionFrameLens};
use piperine_abi::raw::{CallModule, DeviceType, RawShape};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{CommitSiteIndex, DiscretePinIndex, FunctionIndex, LimitIndex, ReactionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    CommitSiteSpecification, ContinuousPinSpecification, CrossingSpecification, DiscretePinSpecification, EventPinSpecification,
    FunctionSpecification, LimitSpecification, Linkage, OperatingPointVariableSpecification, ReactionSpecification, Read,
    SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::{K_B, KF, LimitingDiode, Q};

/// The origin the circuit fixtures give their terms and functions.
const CIRCUIT_ORIGIN: &str = "abi.md:11";
/// The origin the diode example gives its limit, sources and operating-point variable.
const DIODE_ORIGIN: &str = "abi.md:11.2";
/// The origin the mixed-signal fixtures give their crossings, function and reactions.
const MIXED_ORIGIN: &str = "abi_mixed.rs";
/// The default of the resistor's `r`.
const RESISTANCE_DEFAULT: [u8; 8] = 1.0e3_f64.to_le_bytes();
/// The default of the capacitor's `c`.
const CAPACITANCE_DEFAULT: [u8; 8] = 1.0e-6_f64.to_le_bytes();

/// The read positions of the pins of a two-terminal device: `p`, `n` and its one parameter.
const TWO_TERMINAL_READS: [ReadPosition; 3] = [ReadPosition::at(0), ReadPosition::at(1), ReadPosition::at(2)];

/// The shape of a two-terminal device with one parameter, one term of `operator`, and one function reading `p`, `n`
/// and the parameter: the resistor and the capacitor differ in nothing else.
struct TwoTerminalShape;

impl TwoTerminalShape {
    /// The shape of the device whose parameter is `parameter` (default bytes `default`), whose term is `term` of
    /// `operator`, and whose function is `function`.
    fn of(parameter: &str, default: &'static [u8; 8], term: &str, operator: TermOperator, function: &str) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let value = builder.discrete_pin(DiscretePinSpecification::new(parameter, &F64, Linkage::parameter()).initial_value(default));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let written = builder.term(TermSpecification::new(term, operator, TermEnd::Pin(p), TermEnd::Pin(n)).origin(CIRCUIT_ORIGIN));
        let mut code = FunctionSpecification::new(function).origin(CIRCUIT_ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        let read_parameter = code.read::<f64>(Read::discrete_pin_value(value));
        let write = code.write::<f64>(Write::term_value(written));
        for read in [read_p, read_n, read_parameter] {
            code.partial(write, read);
        }
        builder.function(code);
        builder.freeze().expect("a two-terminal shape freezes")
    }

    /// The three reads of the function: the potentials of `p` and `n`, and the parameter.
    fn reads(frame: &FunctionFrameLens<'_>) -> Result<(f64, f64, f64), Fault> {
        let [p, n, parameter] = TWO_TERMINAL_READS;
        Ok((frame.read(p)?, frame.read(n)?, frame.read(parameter)?))
    }
}

/// The resistor of §11.1: `i = v / r`.
pub struct AuthoredResistor;

impl AuthoredResistor {
    /// The device type of the resistor, built once.
    pub fn device_type() -> &'static CallModule {
        static DEVICE_TYPE: OnceLock<CallModule> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| DeviceType::implemented_by::<AuthoredResistor>("R"))
    }
}

impl DeviceImplementation for AuthoredResistor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(|| TwoTerminalShape::of("r", &RESISTANCE_DEFAULT, "i", TermOperator::Direct, "i"))
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AuthoredResistor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vp, vn, r) = TwoTerminalShape::reads(frame)?;
        let g = 1.0 / r;
        frame.write(WritePosition::at(0), &(g * vp - g * vn))?;
        frame.partials(&[g, -g, -(vp - vn) / (r * r)])
    }
}

/// The capacitor of §11.3: the charge `q = c · v`.
pub struct AuthoredCapacitor;

impl AuthoredCapacitor {
    /// The device type of the capacitor, built once.
    pub fn device_type() -> &'static CallModule {
        static DEVICE_TYPE: OnceLock<CallModule> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| DeviceType::implemented_by::<AuthoredCapacitor>("C"))
    }
}

impl DeviceImplementation for AuthoredCapacitor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(|| TwoTerminalShape::of("c", &CAPACITANCE_DEFAULT, "q", TermOperator::TimeDerivative, "q"))
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AuthoredCapacitor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vp, vn, c) = TwoTerminalShape::reads(frame)?;
        let v = vp - vn;
        frame.write(WritePosition::at(0), &(c * v))?;
        frame.partials(&[c, -c, v])
    }
}

/// The diode of §11.2 with limiting and noise.
pub struct AuthoredDiode;

impl AuthoredDiode {
    /// The device type of the diode, built once.
    pub fn device_type() -> &'static CallModule {
        static DEVICE_TYPE: OnceLock<CallModule> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| DeviceType::implemented_by::<AuthoredDiode>("Diode"))
    }

    /// The thermal voltage `n · k · T / q` from the reads `n` and `T`.
    fn thermal_voltage(n: f64, temperature: f64) -> f64 {
        n * K_B * temperature / Q
    }

    /// `is · (exp(vd / nvt) − 1)` over the reads `[vd, is, n, temperature]` of the noise and watch functions.
    fn current(frame: &FunctionFrameLens<'_>) -> Result<f64, Fault> {
        let (vd, is, n, temperature) = Self::junction_reads(frame)?;
        Ok(is * ((vd / Self::thermal_voltage(n, temperature)).exp() - 1.0))
    }

    /// The reads `[vd, is, n, temperature]` shared by the functions `shot`, `flicker` and `op`.
    fn junction_reads(frame: &FunctionFrameLens<'_>) -> Result<(f64, f64, f64, f64), Fault> {
        let at = |position: u32| frame.read::<f64>(ReadPosition::at(position));
        Ok((at(0)?, at(1)?, at(2)?, at(3)?))
    }

    /// Function `limit`: the proposed value `a − k` and the value the junction limiter gives.
    fn limit(frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let at = |position: u32| frame.read::<f64>(ReadPosition::at(position));
        let (a, k, is, n, temperature, last) = (at(0)?, at(1)?, at(2)?, at(3)?, at(4)?, at(5)?);
        let (age, is_static) = (frame.read::<u8>(ReadPosition::at(6))?, frame.read::<u8>(ReadPosition::at(7))? != 0);
        let nvt = Self::thermal_voltage(n, temperature);
        let vcrit = nvt * (nvt / (std::f64::consts::SQRT_2 * is)).ln();
        let v = a - k;
        let old = if age == 0 || (is_static && age == 1) { vcrit } else { last };
        frame.write(WritePosition::at(0), &v)?;
        frame.write(WritePosition::at(1), &LimitingDiode::limit_junction(v, old, nvt, vcrit))?;
        frame.partials(&[1.0, -1.0])
    }

    /// Function `current`: the junction current and the charge, with the noise values added.
    fn current_and_charge(frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let at = |position: u32| frame.read::<f64>(ReadPosition::at(position));
        let (vd, is, n, cj, temperature, shot, flicker) = (at(0)?, at(1)?, at(2)?, at(3)?, at(4)?, at(5)?, at(6)?);
        let nvt = Self::thermal_voltage(n, temperature);
        let e = (vd / nvt).exp();
        frame.write(WritePosition::at(0), &(is * (e - 1.0) + shot + flicker))?;
        frame.write(WritePosition::at(1), &(cj * vd))?;
        frame.partials(&[is * e / nvt, cj, 1.0, 1.0])
    }

    /// Function `op`: the conductance `is · exp(vd / nvt) / nvt`.
    fn conductance(frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vd, is, n, temperature) = Self::junction_reads(frame)?;
        let nvt = Self::thermal_voltage(n, temperature);
        frame.write(WritePosition::at(0), &(is * (vd / nvt).exp() / nvt))
    }

    /// A function that reads the junction (`vd`, `is`, `n`, `temperature`) and, when given, `extra`.
    fn junction_function<'a>(name: &'a str, parts: DiodeParts, extra: Option<Read>) -> FunctionSpecification<'a> {
        let mut code = FunctionSpecification::new(name);
        code.read::<f64>(Read::limit_value(parts.limit));
        for parameter in [parts.saturation, parts.emission] {
            code.read::<f64>(Read::discrete_pin_value(parameter));
        }
        code.read::<f64>(Read::discrete_pin_value(parts.temperature));
        if let Some(read) = extra {
            code.read::<f64>(read);
        }
        code
    }
}

/// The rows of the diode's tables that its functions name.
#[derive(Clone, Copy)]
struct DiodeParts {
    /// The limit `vd`.
    limit: LimitIndex,
    /// The parameter `is`.
    saturation: DiscretePinIndex,
    /// The parameter `n`.
    emission: DiscretePinIndex,
    /// The temperature of the run.
    temperature: DiscretePinIndex,
}

impl DeviceImplementation for AuthoredDiode {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(DiodeShape::build)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AuthoredDiode, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => Self::limit(frame),
            1 => Self::current_and_charge(frame),
            2 => {
                let value = 2.0 * Q * Self::current(frame)?.abs();
                frame.write(WritePosition::at(0), &value)
            }
            3 => {
                let value = KF * Self::current(frame)?.abs() / frame.read::<f64>(ReadPosition::at(4))?;
                frame.write(WritePosition::at(0), &value)
            }
            _ => Self::conductance(frame),
        }
    }
}

/// Builds the shape of the diode.
struct DiodeShape;

impl DiodeShape {
    /// The shape every diode shares.
    fn build() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let saturation = builder.discrete_pin(DiscretePinSpecification::new("is", &F64, Linkage::parameter()));
        let emission = builder.discrete_pin(DiscretePinSpecification::new("n", &F64, Linkage::parameter()));
        let junction = builder.discrete_pin(DiscretePinSpecification::new("cj0", &F64, Linkage::parameter()));
        let anode = builder.continuous_pin(ContinuousPinSpecification::new("a", Linkage::port(0)));
        let cathode = builder.continuous_pin(ContinuousPinSpecification::new("k", Linkage::port(1)));
        let temperature = builder.discrete_pin(DiscretePinSpecification::new("temperature", &F64, Linkage::temperature()));
        let limit = builder.limit(LimitSpecification::new("vd").origin(DIODE_ORIGIN));
        let shot = builder.small_signal_source(SmallSignalSourceSpecification::new("shot", SmallSignalSourceKind::Noise).origin(DIODE_ORIGIN));
        let flicker = builder.small_signal_source(SmallSignalSourceSpecification::new("flicker", SmallSignalSourceKind::Noise).origin(DIODE_ORIGIN));
        let current = builder.term(TermSpecification::new("id", TermOperator::Direct, TermEnd::Pin(anode), TermEnd::Pin(cathode)).origin(CIRCUIT_ORIGIN));
        let charge = builder.term(TermSpecification::new("qj", TermOperator::TimeDerivative, TermEnd::Pin(anode), TermEnd::Pin(cathode)).origin(CIRCUIT_ORIGIN));
        let conductance = builder.operating_point_variable(OperatingPointVariableSpecification::new("gd", &F64).origin(DIODE_ORIGIN));
        let parts = DiodeParts { limit, saturation, emission, temperature };

        let mut limiting = FunctionSpecification::new("limit");
        let (a, k) = (limiting.read::<f64>(Read::continuous_pin_value(anode)), limiting.read::<f64>(Read::continuous_pin_value(cathode)));
        for pin in [saturation, emission, temperature] {
            limiting.read::<f64>(Read::discrete_pin_value(pin));
        }
        limiting.read::<f64>(Read::limit_previous(limit));
        limiting.read::<u8>(Read::limit_age(limit));
        limiting.read::<u8>(Read::equilibrium());
        let proposed = limiting.write::<f64>(Write::limit_proposed(limit));
        limiting.write::<f64>(Write::limit_value(limit));
        limiting.partial(proposed, a);
        limiting.partial(proposed, k);
        builder.function(limiting);

        let mut flowing = FunctionSpecification::new("current");
        flowing.read::<f64>(Read::limit_value(limit));
        for pin in [saturation, emission, junction, temperature] {
            flowing.read::<f64>(Read::discrete_pin_value(pin));
        }
        let (shot_value, flicker_value) =
            (flowing.read::<f64>(Read::small_signal_source_value(shot)), flowing.read::<f64>(Read::small_signal_source_value(flicker)));
        let (id, qj) = (flowing.write::<f64>(Write::term_value(current)), flowing.write::<f64>(Write::term_value(charge)));
        let vd = ReadPosition::at(0);
        flowing.partial(id, vd);
        flowing.partial(qj, vd);
        flowing.partial(id, shot_value);
        flowing.partial(id, flicker_value);
        builder.function(flowing);

        let mut noise = AuthoredDiode::junction_function("shot", parts, None);
        noise.write::<f64>(Write::small_signal_source_strength(shot));
        builder.function(noise);
        let mut flicker_noise = AuthoredDiode::junction_function("flicker", parts, Some(Read::frequency()));
        flicker_noise.write::<f64>(Write::small_signal_source_strength(flicker));
        builder.function(flicker_noise);
        let mut operating_point = AuthoredDiode::junction_function("op", parts, None);
        operating_point.write::<f64>(Write::operating_point_variable_value(conductance));
        builder.function(operating_point);
        builder.freeze().expect("the diode freezes")
    }
}

/// The flip-flop of §11.4: `rise` fires on a rising clock, and the reaction `sample` stores `d` in `q`.
pub struct AuthoredDataFlipFlop;

impl AuthoredDataFlipFlop {
    /// The device type of the flip-flop, built once.
    pub fn device_type() -> &'static CallModule {
        static DEVICE_TYPE: OnceLock<CallModule> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| DeviceType::implemented_by::<AuthoredDataFlipFlop>("dff"))
    }

    /// The shape every flip-flop shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let clock = builder.discrete_pin(DiscretePinSpecification::new("clk", &BIT, Linkage::port(0)));
        let data = builder.discrete_pin(DiscretePinSpecification::new("d", &BIT, Linkage::port(1)));
        let stored = builder.discrete_pin(DiscretePinSpecification::new("q", &BIT, Linkage::port(2)).initial_value(&LOW));
        let rise = builder.event_pin(EventPinSpecification::new("rise", Linkage::private()));
        let mut edge = FunctionSpecification::new("rise");
        edge.read::<u8>(Read::discrete_pin_value(clock));
        edge.read::<u8>(Read::discrete_pin_previous(clock));
        edge.read::<u8>(Read::discrete_pin_changed(clock));
        edge.write::<u8>(Write::event_pin_fired(rise));
        builder.function(edge);
        let mut sample = ReactionSpecification::new("sample");
        sample.triggered_by(rise);
        sample.read::<u8>(Read::discrete_pin_value(data));
        sample.commit_site(CommitSiteSpecification::discrete_pin(stored, 0, 1));
        builder.reaction(sample);
        builder.freeze().expect("the flip-flop freezes")
    }
}

impl DeviceImplementation for AuthoredDataFlipFlop {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(AuthoredDataFlipFlop::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AuthoredDataFlipFlop, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (now, previous, changed) =
            (frame.read::<[u8; 1]>(ReadPosition::at(0))?, frame.read::<[u8; 1]>(ReadPosition::at(1))?, frame.read::<u8>(ReadPosition::at(2))?);
        let rising = changed == 1 && now == HIGH && previous == LOW;
        frame.write(WritePosition::at(0), &(rising as u8))
    }

    fn react(&self, _: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let data = frame.read::<u8>(ReadPosition::at(0))?;
        frame.commit_site(CommitSiteIndex::at(0)).commit(&data, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// The comparator of §11.5: `up` and `down` fire when `inp − inn` crosses zero, and commit `out`.
pub struct AuthoredComparator;

impl AuthoredComparator {
    /// The device type of the comparator, built once.
    pub fn device_type() -> &'static CallModule {
        static DEVICE_TYPE: OnceLock<CallModule> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| DeviceType::implemented_by::<AuthoredComparator>("Comparator"))
    }

    /// The shape every comparator shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let inp = builder.continuous_pin(ContinuousPinSpecification::new("inp", Linkage::port(0)));
        let inn = builder.continuous_pin(ContinuousPinSpecification::new("inn", Linkage::port(1)));
        let out = builder.discrete_pin(DiscretePinSpecification::new("out", &BIT, Linkage::port(2)).initial_value(&LOW));
        let up = builder.event_pin(EventPinSpecification::new("up", Linkage::private()));
        let down = builder.event_pin(EventPinSpecification::new("down", Linkage::private()));
        let rising = builder.crossing(CrossingSpecification::new("up", up).origin(MIXED_ORIGIN));
        let falling = builder.crossing(CrossingSpecification::new("down", down).origin(MIXED_ORIGIN));
        let mut error = FunctionSpecification::new("e").origin(MIXED_ORIGIN);
        let (read_inp, read_inn) = (error.read::<f64>(Read::continuous_pin_value(inp)), error.read::<f64>(Read::continuous_pin_value(inn)));
        let (first, second) = (error.write::<f64>(Write::crossing_value(rising)), error.write::<f64>(Write::crossing_value(falling)));
        for (write, read) in [(first, read_inp), (first, read_inn), (second, read_inp), (second, read_inn)] {
            error.partial(write, read);
        }
        builder.function(error);
        for (name, event) in [("up", up), ("down", down)] {
            let mut reaction = ReactionSpecification::new(name).origin(MIXED_ORIGIN);
            reaction.triggered_by(event);
            reaction.commit_site(CommitSiteSpecification::discrete_pin(out, 0, 1));
            builder.reaction(reaction);
        }
        builder.freeze().expect("the comparator freezes")
    }
}

impl DeviceImplementation for AuthoredComparator {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(AuthoredComparator::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AuthoredComparator, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let error = frame.read::<f64>(ReadPosition::at(0))? - frame.read::<f64>(ReadPosition::at(1))?;
        frame.write(WritePosition::at(0), &error)?;
        frame.write(WritePosition::at(1), &-error)?;
        frame.partials(&[1.0, -1.0, -1.0, 1.0])
    }

    fn react(&self, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        let level = if reaction.position() == 0 { HIGH } else { LOW };
        frame.commit_site(CommitSiteIndex::at(0)).commit(&level, 0.0)?;
        Ok(ReactionOutcome::Continue)
    }
}

/// The DAC of §11.6: `out` is `code / 255 · vref`, through the branch flow `f`.
pub struct AuthoredDigitalToAnalog;

impl AuthoredDigitalToAnalog {
    /// The device type of the DAC, built once.
    pub fn device_type() -> &'static CallModule {
        static DEVICE_TYPE: OnceLock<CallModule> = OnceLock::new();
        DEVICE_TYPE.get_or_init(|| DeviceType::implemented_by::<AuthoredDigitalToAnalog>("Dac"))
    }

    /// The shape every DAC shares.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let reference = builder.discrete_pin(DiscretePinSpecification::new("vref", &F64, Linkage::parameter()));
        let code = builder.discrete_pin(DiscretePinSpecification::new("code", &BYTE, Linkage::port(0)));
        let out = builder.continuous_pin(ContinuousPinSpecification::new("out", Linkage::port(1)));
        let flow = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(out), TermEnd::Ground).origin(CIRCUIT_ORIGIN));
        let equation = builder.term(TermSpecification::new("eq", TermOperator::Direct, TermEnd::Pin(flow), TermEnd::Ground).origin(CIRCUIT_ORIGIN));
        let mut dac = FunctionSpecification::new("dac");
        dac.read::<u8>(Read::discrete_pin_value(code));
        let (read_out, read_flow) = (dac.read::<f64>(Read::continuous_pin_value(out)), dac.read::<f64>(Read::continuous_pin_value(flow)));
        let read_reference = dac.read::<f64>(Read::discrete_pin_value(reference));
        let (first, second) = (dac.write::<f64>(Write::term_value(current)), dac.write::<f64>(Write::term_value(equation)));
        dac.partial(first, read_flow);
        dac.partial(second, read_out);
        dac.partial(second, read_reference);
        builder.function(dac);
        builder.freeze().expect("the DAC freezes")
    }
}

impl DeviceImplementation for AuthoredDigitalToAnalog {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        SHAPE.get_or_init(AuthoredDigitalToAnalog::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AuthoredDigitalToAnalog, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let share = frame.read::<u8>(ReadPosition::at(0))? as f64 / 255.0;
        let (out, flow, reference) = (frame.read::<f64>(ReadPosition::at(1))?, frame.read::<f64>(ReadPosition::at(2))?, frame.read::<f64>(ReadPosition::at(3))?);
        frame.write(WritePosition::at(0), &flow)?;
        frame.write(WritePosition::at(1), &(out - share * reference))?;
        frame.partials(&[1.0, 1.0, -share])
    }
}

/// The default shape of any of the six, for a test to read without the device type.
pub struct AuthoredShapes;

impl AuthoredShapes {
    /// The raw shape of the device `D`.
    pub fn raw<D: DeviceImplementation>() -> &'static RawShape<'static> {
        D::default_shape().raw()
    }
}
