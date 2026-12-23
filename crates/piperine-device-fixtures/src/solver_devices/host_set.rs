//! The devices of the solver target `host_set`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::{BIT, F64, HIGH, LOW};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{ContinuousPinIndex, DiscretePinIndex, FunctionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinFlag, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "host_set.rs";
const KILOHM: [u8; 8] = 1.0e3_f64.to_le_bytes();

// ---------------------------------------------------------------------------
// CheckedR: a resistor whose `r` has `where r > 0`
// ---------------------------------------------------------------------------

/// pins: r=0 (PARAM F64, default 1 kΩ); p=1, n=2 (PORT); ok=3 (PRIVATE BIT, WHERE_CONDITION)
/// terms: T0 FLOW{p, n}
/// fn 0 "where": reads [r] writes [ok]; ok = r > 0
/// fn 1 "i": reads [p, n, r] writes [T0] partials (0<-0) (0<-1); g = 1/r
pub struct CheckedResistor;
static CHECKED: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for CheckedResistor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, HostSetShapes::checked_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((CheckedResistor, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let ok = if ShapeParts::real(frame, 0)? > 0.0 { HIGH } else { LOW };
            return frame.write(WritePosition::at(0), &ok);
        }
        let g = 1.0 / ShapeParts::real(frame, 2)?;
        let (p, n) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &(g * p - g * n))?;
        frame.partials(&[g, -g])
    }
}

// ---------------------------------------------------------------------------
// Collapsible: a resistor with an internal node above a threshold
// ---------------------------------------------------------------------------

const THRESHOLD: f64 = 100.0;

/// At `r >= THRESHOLD`: two halves `r/2` in series through a private node `m`;
/// below it the node collapses: one resistor `r`. Each shape's setup function
/// asks for the other shape when `r` crosses the threshold (`RESHAPE`).
///
/// split pins: r=0 (PARAM F64, default 1 kΩ); p=1, n=2 (PORT); big=3 (PRIVATE BIT); m=4 (PRIVATE)
///   terms T0 FLOW{p, m}, T1 FLOW{m, n}; fn 0 "setup": reads [r] writes [big];
///   fn 1 "i": reads [p, m, n, r] writes [T0, T1] partials (0<-0) (0<-1) (1<-1) (1<-2)
/// whole pins: r=0; p=1, n=2; big=3; terms T0 FLOW{p, n}; fn 0 "setup"; fn 1 "i": reads [p, n, r]
pub struct Collapsible {
    split: bool,
}

/// The shape `Collapsible` takes when `r` is at or above its threshold: the `big` pin and the middle node `m` exist.
pub static SPLIT_SHAPE: OnceLock<SharedShape> = OnceLock::new();
/// The shape `Collapsible` takes when `r` is below its threshold: one resistor with no middle node.
pub static WHOLE_SHAPE: OnceLock<SharedShape> = OnceLock::new();
static COLLAPSIBLE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Collapsible {
    fn default_shape() -> &'static SharedShape {
        HostSetShapes::split_shape()
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        let split = values.real(DiscretePinIndex::at(0)).unwrap_or(1.0e3) >= THRESHOLD;
        let shape = if split { HostSetShapes::split_shape() } else { HostSetShapes::whole_shape() };
        Ok((Collapsible { split }, shape.clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            if (ShapeParts::real(frame, 0)? >= THRESHOLD) != self.split {
                return Err(Fault::reshape("r crossed the threshold"));
            }
            return frame.write(WritePosition::at(0), &HIGH);
        }
        if self.split {
            let g = 2.0 / ShapeParts::real(frame, 3)?;
            let (p, m, n) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
            frame.write(WritePosition::at(0), &(g * p - g * m))?;
            frame.write(WritePosition::at(1), &(g * m - g * n))?;
            frame.partials(&[g, -g, g, -g])
        } else {
            let g = 1.0 / ShapeParts::real(frame, 2)?;
            let (p, n) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
            frame.write(WritePosition::at(0), &(g * p - g * n))?;
            frame.partials(&[g, -g])
        }
    }
}

// ---------------------------------------------------------------------------
// GatedInverter: a structural param that says whether a discrete port exists
// ---------------------------------------------------------------------------

/// The `gated` a `GatedInverter` has by default: the port `enable` exists.
const GATED: [u8; 8] = 1.0_f64.to_le_bytes();

/// Its structural param `gated` says whether it has the discrete port `enable`: with it, `closed` is the inverse of
/// `enable`; without it, `gated <= 0`, it has neither pin and the nets bound after them take earlier ids.
///
/// gated pins: gated=0 (PARAM F64 STRUCTURAL, default 1); set=1 (PRIVATE BIT); enable=2 (PORT BIT); closed=3 (PRIVATE BIT)
///   fn 0 "setup": reads [gated] writes [set]; fn 1 "gate": reads [enable] writes [closed]
/// plain pins: gated=0; set=1; fn 0 "setup"
pub struct GatedInverter;

/// The shape of `GatedInverter` with the port `enable`.
static GATED_SHAPE: OnceLock<SharedShape> = OnceLock::new();
/// The shape of `GatedInverter` without the port `enable`.
static PLAIN_SHAPE: OnceLock<SharedShape> = OnceLock::new();
static GATED_INVERTER: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for GatedInverter {
    fn default_shape() -> &'static SharedShape {
        ShapeParts::shape_of(&GATED_SHAPE, || HostSetShapes::gated_inverter_shape(true))
    }

    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        let gated = values.real(DiscretePinIndex::at(0)).unwrap_or(1.0) > 0.0;
        let shape = if gated { Self::default_shape() } else { ShapeParts::shape_of(&PLAIN_SHAPE, || HostSetShapes::gated_inverter_shape(false)) };
        Ok((GatedInverter, shape.clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            return frame.write(WritePosition::at(0), &HIGH);
        }
        let enable = frame.read::<u8>(ReadPosition::at(0))?;
        frame.write(WritePosition::at(0), &u8::from(enable == 0))
    }
}

impl GatedInverter {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<GatedInverter>(&GATED_INVERTER, "GatedInverter")
    }
}

impl CheckedResistor {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<CheckedResistor>(&CHECKED, "CheckedR")
    }
}

impl Collapsible {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Collapsible>(&COLLAPSIBLE, "Collapsible")
    }
}

/// The shapes the `host_set` devices are built from.
pub struct HostSetShapes;

impl HostSetShapes {
    /// The `FLOW` term `name` between two pins.
    fn flow(name: &'static str, plus: ContinuousPinIndex, minus: ContinuousPinIndex) -> TermSpecification<'static> {
        TermSpecification::new(name, TermOperator::Direct, TermEnd::Pin(plus), TermEnd::Pin(minus)).origin(ORIGIN)
    }

    /// The shape of `CheckedResistor`, built once and shared by every instance.
    pub fn checked_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = ShapeParts::real_parameter(&mut builder, "r", Some(&KILOHM));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let ok = builder.discrete_pin(DiscretePinSpecification::new("ok", &BIT, Linkage::private()).flag(DiscretePinFlag::WhereCondition));
        let current = builder.term(HostSetShapes::flow("i", p, n));
        let mut condition = FunctionSpecification::new("where").origin(ORIGIN);
        condition.read::<f64>(Read::discrete_pin_value(r));
        condition.write::<u8>(Write::discrete_pin_value(ok));
        builder.function(condition);
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        code.read::<f64>(Read::discrete_pin_value(r));
        let write = code.write::<f64>(Write::term_value(current));
        code.partial(write, read_p);
        code.partial(write, read_n);
        builder.function(code);
        builder.freeze().expect("the checked resistor freezes")
    }

    /// The shape of `GatedInverter`, with the port `enable` or without it (`gated`).
    pub fn gated_inverter_shape(gated: bool) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let param = DiscretePinSpecification::new("gated", &F64, Linkage::parameter()).flag(DiscretePinFlag::Structural).initial_value(&GATED);
        let param = builder.discrete_pin(param);
        let set = builder.discrete_pin(DiscretePinSpecification::new("set", &BIT, Linkage::private()));
        let mut setup = FunctionSpecification::new("setup").origin(ORIGIN);
        setup.read::<f64>(Read::discrete_pin_value(param));
        setup.write::<u8>(Write::discrete_pin_value(set));
        builder.function(setup);
        if gated {
            let enable = builder.discrete_pin(DiscretePinSpecification::new("enable", &BIT, Linkage::port(0)));
            let closed = builder.discrete_pin(DiscretePinSpecification::new("closed", &BIT, Linkage::private()));
            let mut gate = FunctionSpecification::new("gate").origin(ORIGIN);
            gate.read::<u8>(Read::discrete_pin_value(enable));
            gate.write::<u8>(Write::discrete_pin_value(closed));
            builder.function(gate);
        }
        builder.freeze().expect("the gated inverter freezes")
    }

    /// The shape of the collapsible fixture, built once and shared by every instance.
    pub fn collapsible_shape(split: bool) -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = ShapeParts::real_parameter(&mut builder, "r", Some(&KILOHM));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let big = builder.discrete_pin(DiscretePinSpecification::new("big", &BIT, Linkage::private()));
        let mut setup = FunctionSpecification::new("setup").origin(ORIGIN);
        setup.read::<f64>(Read::discrete_pin_value(r));
        setup.write::<u8>(Write::discrete_pin_value(big));
        builder.function(setup);
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        if split {
            let m = builder.continuous_pin(ContinuousPinSpecification::new("m", Linkage::private()));
            let first = builder.term(HostSetShapes::flow("a", p, m));
            let second = builder.term(HostSetShapes::flow("b", m, n));
            let read_p = code.read::<f64>(Read::continuous_pin_value(p));
            let read_m = code.read::<f64>(Read::continuous_pin_value(m));
            let read_n = code.read::<f64>(Read::continuous_pin_value(n));
            code.read::<f64>(Read::discrete_pin_value(r));
            let write_first = code.write::<f64>(Write::term_value(first));
            let write_second = code.write::<f64>(Write::term_value(second));
            code.partial(write_first, read_p);
            code.partial(write_first, read_m);
            code.partial(write_second, read_m);
            code.partial(write_second, read_n);
        } else {
            let only = builder.term(HostSetShapes::flow("a", p, n));
            let read_p = code.read::<f64>(Read::continuous_pin_value(p));
            let read_n = code.read::<f64>(Read::continuous_pin_value(n));
            code.read::<f64>(Read::discrete_pin_value(r));
            let write = code.write::<f64>(Write::term_value(only));
            code.partial(write, read_p);
            code.partial(write, read_n);
        }
        builder.function(code);
        builder.freeze().expect("the collapsible resistor freezes")
    }

    /// The shape of `Collapsible`, built once and shared by every instance.
    pub fn split_shape() -> &'static SharedShape {
        ShapeParts::shape_of(&SPLIT_SHAPE, || HostSetShapes::collapsible_shape(true))
    }

    /// The shape of `Collapsible`, built once and shared by every instance.
    pub fn whole_shape() -> &'static SharedShape {
        ShapeParts::shape_of(&WHOLE_SHAPE, || HostSetShapes::collapsible_shape(false))
    }
}
