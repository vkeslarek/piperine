//! The devices of the solver target `temperature`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "temperature.rs";

/// A current of `T · 1 µA` drawn out of `p` into `n`, `T` the `TEMPERATURE`
/// global.
/// pins: t=0 (GLOBAL TEMPERATURE F64); p=1, n=2 (PORT)
/// terms: T0 FLOW{p, n}; fn 0: reads [t] writes [T0], no partial (constant in the unknowns)
pub struct Thermal;
static THERMO: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for Thermal {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TemperatureShapes::thermal_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((Thermal, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let t = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &(-t * 1.0e-6))
    }
}

impl Thermal {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<Thermal>(&THERMO, "Thermo")
    }
}

/// A conductance of `1 mS / T` and a source of `k · 1 mA`, each value made from the temperature or a param alone and kept in a pin of
/// its own, as a compiled body keeps what it computes once.
/// pins: t=0 (GLOBAL TEMPERATURE F64); k=1 (PARAM F64, default 1); kelvin=2, drawn=3 (private); p, n (PORT)
/// terms: T0 FLOW{p, n}; fn 0 "prepared" (digital): reads [t, k] writes [kelvin, drawn];
/// fn 1 "i": reads [p, n, kelvin, drawn] writes [T0] partials (0<-0) (0<-1): not finite while nothing wrote `kelvin`
pub struct PreparedConductance;
static PREPARED_CONDUCTANCE: OnceLock<RawDeviceType> = OnceLock::new();
/// The default of `k`.
const DRAWN_DEFAULT: [u8; 8] = 1.0_f64.to_le_bytes();

impl DeviceImplementation for PreparedConductance {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TemperatureShapes::prepared_conductance_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((PreparedConductance, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function == FunctionIndex::at(0) {
            let (temperature, k) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
            frame.write(WritePosition::at(0), &temperature)?;
            return frame.write(WritePosition::at(1), &(k * 1.0e-3));
        }
        let (p, n, kelvin, drawn) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?, ShapeParts::real(frame, 3)?);
        frame.write(WritePosition::at(0), &(1.0e-3 * (p - n) / kelvin + drawn))?;
        frame.partials(&[1.0e-3 / kelvin, -1.0e-3 / kelvin])
    }
}

impl PreparedConductance {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<PreparedConductance>(&PREPARED_CONDUCTANCE, "PreparedConductance")
    }
}

/// The shapes the `temperature` devices are built from.
pub struct TemperatureShapes;

impl TemperatureShapes {
    /// The shape of `Thermal`, built once and shared by every instance.
    pub fn thermal_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let t = builder.discrete_pin(DiscretePinSpecification::new("t", &F64, Linkage::temperature()));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin(ORIGIN));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        code.read::<f64>(Read::discrete_pin_value(t));
        code.write::<f64>(Write::term_value(current));
        builder.function(code);
        builder.freeze().expect("the thermal device freezes")
    }

    /// The shape of `PreparedConductance`, built once and shared by every instance.
    pub fn prepared_conductance_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let t = builder.discrete_pin(DiscretePinSpecification::new("t", &F64, Linkage::temperature()));
        let k = ShapeParts::real_parameter(&mut builder, "k", Some(&DRAWN_DEFAULT));
        let kelvin = builder.discrete_pin(DiscretePinSpecification::new("kelvin", &F64, Linkage::private()));
        let drawn = builder.discrete_pin(DiscretePinSpecification::new("drawn", &F64, Linkage::private()));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let current = builder.term(ShapeParts::flow_between("i", p, n));
        let mut prepared = FunctionSpecification::new("prepared").origin(ORIGIN);
        prepared.read::<f64>(Read::discrete_pin_value(t));
        prepared.read::<f64>(Read::discrete_pin_value(k));
        prepared.write::<f64>(Write::discrete_pin_value(kelvin));
        prepared.write::<f64>(Write::discrete_pin_value(drawn));
        builder.function(prepared);
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let (positive, negative) = (code.read::<f64>(Read::continuous_pin_value(p)), code.read::<f64>(Read::continuous_pin_value(n)));
        code.read::<f64>(Read::discrete_pin_value(kelvin));
        code.read::<f64>(Read::discrete_pin_value(drawn));
        let written = code.write::<f64>(Write::term_value(current));
        code.partial(written, positive);
        code.partial(written, negative);
        builder.function(code);
        builder.freeze().expect("the prepared conductance freezes")
    }
}
