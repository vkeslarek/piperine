//! The devices of the solver target `abi_tran`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "abi_tran.rs";
const C_DEFAULT: [u8; 8] = 1.0e-6_f64.to_le_bytes();
const INITIAL_VOLTAGE: f64 = 3.0;
const FLAKY_AFTER: f64 = 8.0e-6;

// ---------------------------------------------------------------------------
// ChargedC: the capacitor of `@initial { V(p, n) <- 3.0 }`
// ---------------------------------------------------------------------------

/// pins: c=0 (PARAM F64, 1e-6); p=1 (PORT, init 3.0); n=2 (PORT)
/// terms: T0 DDT{p, n}; fn 0: reads [p, n, c] writes [T0]
pub struct ChargedCapacitor;
static CHARGED_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for ChargedCapacitor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, AbiTranShapes::charged_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((ChargedCapacitor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (p, n, c) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(c * (p - n)))?;
        frame.partials(&[c, -c])
    }
}

// ---------------------------------------------------------------------------
// FlakyC: the same capacitor, whose function faults late in time
// ---------------------------------------------------------------------------

/// `ChargedCapacitor` plus a read of `TIME`: the function returns a `FAULT` once the
/// time passes `FLAKY_AFTER`, so a step's second stage fails after its first
/// converged and pushed a row of every history.
/// fn 0: reads [p, n, c, TIME] writes [T0]
pub struct FlakyCapacitor;
static FLAKY_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for FlakyCapacitor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, AbiTranShapes::flaky_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((FlakyCapacitor, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if ShapeParts::real(frame, 3)? > FLAKY_AFTER {
            return Err(Fault::new(7, "late"));
        }
        let (p, n, c) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
        frame.write(WritePosition::at(0), &(c * (p - n)))?;
        frame.partials(&[c, -c])
    }
}

impl ChargedCapacitor {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<ChargedCapacitor>(&CHARGED_MODULE, "ChargedC")
    }
}

impl FlakyCapacitor {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<FlakyCapacitor>(&FLAKY_MODULE, "FlakyC")
    }
}

/// The shapes the `abi_tran` devices are built from.
pub struct AbiTranShapes;

impl AbiTranShapes {
    /// The shared part of both shapes: the pins, the term `q` and its function, still open for more reads.
    fn capacitor(builder: &mut ShapeBuilder) -> FunctionSpecification<'static> {
        let c = ShapeParts::real_parameter(builder, "c", Some(&C_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)).hold_potential(INITIAL_VOLTAGE));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let charge = builder.term(TermSpecification::new("q", TermOperator::TimeDerivative, TermEnd::Pin(p), TermEnd::Pin(n)).origin(ORIGIN));
        let mut code = FunctionSpecification::new("q").origin(ORIGIN);
        let read_p = code.read::<f64>(Read::continuous_pin_value(p));
        let read_n = code.read::<f64>(Read::continuous_pin_value(n));
        code.read::<f64>(Read::discrete_pin_value(c));
        let write = code.write::<f64>(Write::term_value(charge));
        code.partial(write, read_p);
        code.partial(write, read_n);
        code
    }

    /// The shape of `ChargedCapacitor`, built once and shared by every instance.
    pub fn charged_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let code = AbiTranShapes::capacitor(&mut builder);
        builder.function(code);
        builder.freeze().expect("the charged capacitor freezes")
    }

    /// The shape of `FlakyCapacitor`, built once and shared by every instance.
    pub fn flaky_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let mut code = AbiTranShapes::capacitor(&mut builder);
        code.read::<f64>(Read::time());
        builder.function(code);
        builder.freeze().expect("the flaky capacitor freezes")
    }
}
