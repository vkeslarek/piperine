//! The devices of the solver target `abi_sensitivity`, one type per device.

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

const ORIGIN: &str = "abi_sens.rs";
const R_DEFAULT: [u8; 8] = 1.0e3_f64.to_le_bytes();

// ---------------------------------------------------------------------------
// Gd: a conductance derived from a param by a discrete function
// ---------------------------------------------------------------------------

/// pins: r=0 (PARAM F64, 1e3); p=1, n=2 (PORT); g=3 (PRIVATE discrete F64)
/// terms: T0 FLOW{p, n}
/// fn 0 "g" (discrete): reads [r] writes [g] partials (0<-0) = -1/r^2
/// fn 1 "i" (analog): reads [p, n, g] writes [T0] partials (0<-p) = g, (0<-n) = -g, (0<-g) = vp - vn
pub struct DiscreteConductance;
static GD_MODULE: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for DiscreteConductance {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, AbiSensitivityShapes::discrete_conductance_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((DiscreteConductance, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        if function.position() == 0 {
            let r = ShapeParts::real(frame, 0)?;
            frame.write(WritePosition::at(0), &(1.0 / r))?;
            frame.partials(&[-1.0 / (r * r)])
        } else {
            let (vp, vn, g) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
            frame.write(WritePosition::at(0), &(g * vp - g * vn))?;
            frame.partials(&[g, -g, vp - vn])
        }
    }
}

impl DiscreteConductance {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<DiscreteConductance>(&GD_MODULE, "Gd")
    }
}

/// The shapes the `abi_sensitivity` devices are built from.
pub struct AbiSensitivityShapes;

impl AbiSensitivityShapes {
    /// The shape of `DiscreteConductance`, built once and shared by every instance.
    pub fn discrete_conductance_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = ShapeParts::real_parameter(&mut builder, "r", Some(&R_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let g = builder.discrete_pin(DiscretePinSpecification::new("g", &F64, Linkage::private()));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin(ORIGIN));
        let mut derive = FunctionSpecification::new("g").origin(ORIGIN);
        let read_r = derive.read::<f64>(Read::discrete_pin_value(r));
        let write_g = derive.write::<f64>(Write::discrete_pin_value(g));
        derive.partial(write_g, read_r);
        builder.function(derive);
        let mut analog = FunctionSpecification::new("i").origin(ORIGIN);
        let reads = [
            analog.read::<f64>(Read::continuous_pin_value(p)),
            analog.read::<f64>(Read::continuous_pin_value(n)),
            analog.read::<f64>(Read::discrete_pin_value(g)),
        ];
        let write = analog.write::<f64>(Write::term_value(current));
        for read in reads {
            analog.partial(write, read);
        }
        builder.function(analog);
        builder.freeze().expect("the discrete conductance freezes")
    }
}
