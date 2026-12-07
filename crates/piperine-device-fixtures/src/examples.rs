//! The worked examples of ABI Annex E (the diode and the DAC) as `impl DeviceImplementation`, constant for
//! constant: the diode with limiting and noise and the DAC (the other four examples are the
//! `circuit` resistor and capacitor, the `digital` flip-flop and the `mixed` comparator). Each shape is built as its comment states, `PARAM`
//! pins first (P5); the shape is shared by every instance (ABI §3.2).

use std::sync::OnceLock;

use piperine_abi::device::{Device, DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::{BYTE, F64};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::{CallModule, DeviceType, ShapeCell, DEFAULT, Partial, cell, part, role};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, FunctionIndex, LimitIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, LimitSpecification, Linkage, OperatingPointVariableSpecification,
    Read, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator, TermSpecification, Write,
};
use piperine_abi::shape::{PinSpec, ShapeRef, TermSpec};
use piperine_abi::thunk::module;

/// Boltzmann's constant, in joules per kelvin.
pub const K_B: f64 = 1.380649e-23;
/// The charge of an electron, in coulombs.
pub const Q: f64 = 1.602176634e-19;
/// The flicker-noise coefficient of the diode.
pub const KF: f64 = 1e-16;

// ─── 11.2 LimitingDiode with limiting and noise ─────────────────────────────────────

/// The diode of §11.2 with limiting and noise.
/// pins:    is=0, n=1, cj0=2 (PARAM F64); a=3, k=4 (PORT); temperature=5 (GLOBAL TEMPERATURE)
/// limits:  vd; sources: shot, flicker (NOISE)         terms: T0 FLOW{a,k} "id", T1 DDT{a,k} "qj"; variable: gd
/// fn 0 "limit":   reads [a, k, is, n, temperature, vd.LAST, vd.AGE, STATIC]
///                 writes [vd.PROPOSED, vd.LIMITED]            partials (0←0)=1 (0←1)=-1
/// fn 1 "current": reads [vd, is, n, cj0, temperature, shot, flicker]
///                 writes [T0, T1]                             partials (0←0) (1←0) (0←5) (0←6)
/// fn 2 "shot":    reads [vd, is, n, temperature]        writes [shot]
/// fn 3 "flicker": reads [vd, is, n, temperature, FREQ]  writes [flicker]
/// fn 4 "op":      reads [vd, is, n, temperature]        writes [gd]
pub struct LimitingDiode;

/// The rows of the diode's tables that its functions name.
#[derive(Clone, Copy)]
struct JunctionParts {
    /// The limit `vd`.
    limit: LimitIndex,
    /// The parameter `is`.
    saturation: DiscretePinIndex,
    /// The parameter `n`.
    emission: DiscretePinIndex,
    /// The temperature of the run.
    temperature: DiscretePinIndex,
}

impl LimitingDiode {
    /// The origin of the limit, the sources and the operating-point variable.
    const ORIGIN: &'static str = "abi.md:11.2";

    /// The shape every instance of this device shares.
    pub fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let saturation = builder.discrete_pin(DiscretePinSpecification::new("is", &F64, Linkage::parameter()));
        let emission = builder.discrete_pin(DiscretePinSpecification::new("n", &F64, Linkage::parameter()));
        let junction = builder.discrete_pin(DiscretePinSpecification::new("cj0", &F64, Linkage::parameter()));
        let anode = builder.continuous_pin(ContinuousPinSpecification::new("a", Linkage::port(0)));
        let cathode = builder.continuous_pin(ContinuousPinSpecification::new("k", Linkage::port(1)));
        let temperature = builder.discrete_pin(DiscretePinSpecification::new("temperature", &F64, Linkage::temperature()));
        let limit = builder.limit(LimitSpecification::new("vd").origin(Self::ORIGIN));
        let shot = builder.small_signal_source(SmallSignalSourceSpecification::new("shot", SmallSignalSourceKind::Noise).origin(Self::ORIGIN));
        let flicker = builder.small_signal_source(SmallSignalSourceSpecification::new("flicker", SmallSignalSourceKind::Noise).origin(Self::ORIGIN));
        let current = builder.term(ShapeParts::term_between("id", TermOperator::Direct, TermEnd::Pin(anode), TermEnd::Pin(cathode)));
        let charge = builder.term(ShapeParts::term_between("qj", TermOperator::TimeDerivative, TermEnd::Pin(anode), TermEnd::Pin(cathode)));
        let conductance = builder.operating_point_variable(OperatingPointVariableSpecification::new("gd", &F64).origin(Self::ORIGIN));
        let parts = JunctionParts { limit, saturation, emission, temperature };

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

        let mut noise = Self::junction_function("shot", parts, None);
        noise.write::<f64>(Write::small_signal_source_strength(shot));
        builder.function(noise);
        let mut flicker_noise = Self::junction_function("flicker", parts, Some(Read::frequency()));
        flicker_noise.write::<f64>(Write::small_signal_source_strength(flicker));
        builder.function(flicker_noise);
        let mut operating_point = Self::junction_function("op", parts, None);
        operating_point.write::<f64>(Write::operating_point_variable_value(conductance));
        builder.function(operating_point);
        builder.freeze().expect("the diode freezes")
    }

    /// A function that reads the junction (`vd`, `is`, `n`, `temperature`) and, when given, `extra`.
    fn junction_function<'a>(name: &'a str, parts: JunctionParts, extra: Option<Read>) -> FunctionSpecification<'a> {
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

    /// The thermal voltage `n · k · T / q` from the reads `n` and `T`.
    fn thermal_voltage(n: f64, temperature: f64) -> f64 {
        n * K_B * temperature / Q
    }

    /// `is · (exp(vd / nvt) − 1)` over the reads `[vd, is, n, temperature]`.
    fn current(frame: &FunctionFrameLens<'_>) -> Result<f64, Fault> {
        let (vd, is, n, temperature) = Self::junction_reads(frame)?;
        Ok(is * ((vd / Self::thermal_voltage(n, temperature)).exp() - 1.0))
    }

    /// The reads `[vd, is, n, temperature]` shared by the functions `shot`, `flicker` and `op`.
    fn junction_reads(frame: &FunctionFrameLens<'_>) -> Result<(f64, f64, f64, f64), Fault> {
        Ok((ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?))
    }

    /// Function `limit`: the proposed value `a − k` and the value the junction limiter gives.
    fn limit(frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (a, k, is, n, temperature, last) = (
            ShapeParts::real(frame, 0)?,
            ShapeParts::real(frame, 1)?,
            ShapeParts::real(frame, 2)?,
            ShapeParts::real(frame, 3)?,
            ShapeParts::real(frame, 4)?,
            ShapeParts::real(frame, 5)?,
        );
        let (age, is_static) = (frame.read::<u8>(ReadPosition::at(6))?, frame.read::<u8>(ReadPosition::at(7))? != 0);
        let nvt = Self::thermal_voltage(n, temperature);
        let vcrit = nvt * (nvt / (std::f64::consts::SQRT_2 * is)).ln();
        let v = a - k;
        let old = if age == 0 || (is_static && age == 1) { vcrit } else { last };
        frame.write(WritePosition::at(0), &v)?;
        frame.write(WritePosition::at(1), &Self::limit_junction(v, old, nvt, vcrit))?;
        frame.partials(&[1.0, -1.0])
    }

    /// Function `current`: the junction current and the charge, with the noise values added.
    fn current_and_charge(frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (vd, is, n, cj, temperature, shot, flicker) = (
            ShapeParts::real(frame, 0)?,
            ShapeParts::real(frame, 1)?,
            ShapeParts::real(frame, 2)?,
            ShapeParts::real(frame, 3)?,
            ShapeParts::real(frame, 4)?,
            ShapeParts::real(frame, 5)?,
            ShapeParts::real(frame, 6)?,
        );
        let nvt = Self::thermal_voltage(n, temperature);
        let e = (vd / nvt).exp();
        // plain values at vd; the solver corrects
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

    /// ngspice's junction limiter.
    pub fn limit_junction(vnew: f64, vold: f64, vt: f64, vcrit: f64) -> f64 {
        if vnew > vcrit && (vnew - vold).abs() > vt + vt {
            if vold > 0.0 {
                let arg = 1.0 + (vnew - vold) / vt;
                if arg > 0.0 { vold + vt * arg.ln() } else { vcrit }
            } else {
                vt * (vnew / vt).ln()
            }
        } else {
            vnew
        }
    }
}

impl DeviceImplementation for LimitingDiode {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, LimitingDiode::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((LimitingDiode, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => Self::limit(frame),
            1 => Self::current_and_charge(frame),
            2 => {
                let value = 2.0 * Q * Self::current(frame)?.abs();
                frame.write(WritePosition::at(0), &value)
            }
            // needed, hence run, only in a Noise sweep
            3 => {
                let value = KF * Self::current(frame)?.abs() / ShapeParts::real(frame, 4)?;
                frame.write(WritePosition::at(0), &value)
            }
            _ => Self::conductance(frame),
        }
    }
}

// ─── 11.6 DAC ───────────────────────────────────────────────────────────────

/// pins: vref=0 (PARAM F64);  code=1 (PORT BYTE);  out=2 (PORT continuous);  f=3 (PRIVATE continuous: the branch flow)
/// terms: T0 FLOW{out, GROUND} "i", T1 FLOW{f, GROUND} "eq"
/// fn 0: reads [code, out, f, vref]  writes [T0, T1]  partials (0←2) (1←1) (1←3)
pub struct DigitalToAnalog;

impl DigitalToAnalog {
    /// The shape every instance of this device shares.
    pub fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let reference = builder.discrete_pin(DiscretePinSpecification::new("vref", &F64, Linkage::parameter()));
        let code = builder.discrete_pin(DiscretePinSpecification::new("code", &BYTE, Linkage::port(0)));
        let out = builder.continuous_pin(ContinuousPinSpecification::new("out", Linkage::port(1)));
        let flow = builder.continuous_pin(ContinuousPinSpecification::new("f", Linkage::private()));
        let current = builder.term(ShapeParts::term_between("i", TermOperator::Direct, TermEnd::Pin(out), TermEnd::Ground));
        let equation = builder.term(ShapeParts::term_between("eq", TermOperator::Direct, TermEnd::Pin(flow), TermEnd::Ground));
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

impl DeviceImplementation for DigitalToAnalog {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, DigitalToAnalog::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((DigitalToAnalog, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let share = frame.read::<u8>(ReadPosition::at(0))? as f64 / 255.0;
        let (out, flow, reference) = (ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?);
        frame.write(WritePosition::at(0), &flow)?; // KCL at out
        frame.write(WritePosition::at(1), &(out - share * reference))?; // v(out) = k·vref
        frame.partials(&[1.0, 1.0, -share])
    }
}

/// The cells, specs and shared shapes every fixture device builds its shape from. The `pin`, `term`-cell and
/// `shared` forms belong to the devices still on the present surface; the others serve the migrated ones.
pub struct ShapeParts;

impl ShapeParts {
    /// The origin the circuit fixtures give their terms.
    const CIRCUIT_ORIGIN: &'static str = "abi.md:11";

    /// A term of `operator` between `plus` and `minus`, as ABI Annex E writes it.
    pub fn term_between(name: &'static str, operator: TermOperator, plus: TermEnd, minus: TermEnd) -> TermSpecification<'static> {
        TermSpecification::new(name, operator, plus, minus).origin(Self::CIRCUIT_ORIGIN)
    }

    /// A direct term (`FLOW`) between two pins.
    pub fn flow_between(name: &'static str, plus: ContinuousPinIndex, minus: ContinuousPinIndex) -> TermSpecification<'static> {
        Self::term_between(name, TermOperator::Direct, TermEnd::Pin(plus), TermEnd::Pin(minus))
    }

    /// An `F64` parameter pin, with its default bytes when given.
    pub fn real_parameter(builder: &mut ShapeBuilder, name: &'static str, default: Option<&'static [u8; 8]>) -> DiscretePinIndex {
        let pin = DiscretePinSpecification::new(name, &F64, Linkage::parameter());
        builder.discrete_pin(match default {
            Some(bytes) => pin.initial_value(bytes),
            None => pin,
        })
    }

    /// A shape built once and shared by every instance.
    pub fn shape_of(slot: &'static OnceLock<SharedShape>, build: fn() -> SharedShape) -> &'static SharedShape {
        slot.get_or_init(build)
    }

    /// The `f64` at read position `position` of the frame.
    pub fn real(frame: &FunctionFrameLens<'_>, position: u32) -> Result<f64, Fault> {
        frame.read::<f64>(ReadPosition::at(position))
    }

    /// A static `CallModule` per device type written on the authoring surface.
    pub fn module_of<D: DeviceImplementation>(slot: &'static OnceLock<CallModule>, name: &'static str) -> &'static CallModule {
        slot.get_or_init(|| DeviceType::implemented_by::<D>(name))
    }

    /// A static `CallModule` per device type still on the present surface.
    pub fn present_module_of<D: Device>(slot: &'static OnceLock<CallModule>, name: &'static str) -> &'static CallModule {
        slot.get_or_init(|| module::<D>(name))
    }

    /// The value of a pin.
    pub fn pin(index: u32) -> ShapeCell {
        ShapeCell { kind: cell::PIN, index, part: part::VALUE }
    }

    /// One part (previous, changed, ...) of a pin.
    pub fn pin_part(index: u32, part: u32) -> ShapeCell {
        ShapeCell { kind: cell::PIN, index, part }
    }

    /// The value of a term.
    pub fn term(index: u32) -> ShapeCell {
        ShapeCell { kind: cell::TERM, index, part: part::VALUE }
    }

    /// One part of an input.
    pub fn input_cell(index: u32, part: u32) -> ShapeCell {
        ShapeCell { kind: cell::INPUT, index, part }
    }

    /// An ambient cell (frequency, static, ...).
    pub fn ambient(index: u32) -> ShapeCell {
        ShapeCell { kind: cell::AMBIENT, index, part: part::VALUE }
    }

    /// A partial derivative of write `write` with respect to read `read`.
    pub fn partial(write: u32, read: u32) -> Partial {
        Partial { write, to: 0, read, at: 0 }
    }

    /// A term of operator `op` between `plus` and `minus`, as ABI Annex E writes it.
    pub fn flow(name: &'static str, op: u32, plus: u32, minus: u32) -> TermSpec<'static> {
        TermSpec { name, origin: "abi.md:11", op, plus, minus, abstol: DEFAULT, max: DEFAULT }
    }

    /// An `F64` `PARAM` pin.
    pub fn param(name: &'static str) -> PinSpec<'static> {
        PinSpec::discrete(name, role::PARAM, &F64)
    }

    /// A shape built once and shared by every instance.
    pub fn shared(slot: &'static OnceLock<ShapeRef>, build: fn() -> ShapeRef) -> &'static ShapeRef {
        slot.get_or_init(build)
    }

}
