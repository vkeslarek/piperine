//! The devices of the solver target `abi_noise`, one type per device.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{
    ContinuousPinSpecification, FunctionSpecification, Linkage, Read, SmallSignalSourceKind, SmallSignalSourceSpecification, TermEnd, TermOperator,
    TermSpecification, Write,
};

use crate::examples::ShapeParts;

const ORIGIN: &str = "abi_noise.rs";
const R_DEFAULT: [u8; 8] = 1.0e3_f64.to_le_bytes();

/// A resistor whose branch carries two noise sources: a thermal one of density
/// `4kT/r` (T = 300 K) and a flicker one of `1e-24`.
/// pins: r=0 (PARAM F64, 1e3); p=1, n=2 (PORT)
/// sources: I0 NOISE "thermal", I1 NOISE "flicker"; terms: T0 FLOW{p, n}
/// fn 0 "i": reads [p, n, r, I0, I1] writes [T0] partials against all five
/// fn 1 "thermal": reads [r] writes [I0 strength]; fn 2 "flicker": reads [] writes [I1 strength]
pub struct AbiNoisyResistor;
static NOISY: OnceLock<RawDeviceType> = OnceLock::new();

impl DeviceImplementation for AbiNoisyResistor {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, AbiNoiseShapes::noisy_shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((AbiNoisyResistor, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => {
                let (vp, vn, r) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
                let (thermal, flicker) = (ShapeParts::real(frame, 3)?, ShapeParts::real(frame, 4)?);
                let g = 1.0 / r;
                frame.write(WritePosition::at(0), &(g * vp - g * vn + thermal + flicker))?;
                frame.partials(&[g, -g, -(vp - vn) / (r * r), 1.0, 1.0])
            }
            1 => {
                let r = ShapeParts::real(frame, 0)?;
                frame.write(WritePosition::at(0), &(4.0 * 1.380649e-23 * 300.0 / r))
            }
            _ => frame.write(WritePosition::at(0), &1.0e-24_f64),
        }
    }
}

impl AbiNoisyResistor {
    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<AbiNoisyResistor>(&NOISY, "NoisyR")
    }
}

/// The shapes the `abi_noise` devices are built from.
pub struct AbiNoiseShapes;

impl AbiNoiseShapes {
    /// The shape of `AbiNoisyResistor`, built once and shared by every instance.
    pub fn noisy_shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = ShapeParts::real_parameter(&mut builder, "r", Some(&R_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let thermal = builder.small_signal_source(SmallSignalSourceSpecification::new("thermal", SmallSignalSourceKind::Noise).origin(ORIGIN));
        let flicker = builder.small_signal_source(SmallSignalSourceSpecification::new("flicker", SmallSignalSourceKind::Noise).origin(ORIGIN));
        let i = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin(ORIGIN));
        let mut current = FunctionSpecification::new("i").origin(ORIGIN);
        let reads = [
            current.read::<f64>(Read::continuous_pin_value(p)),
            current.read::<f64>(Read::continuous_pin_value(n)),
            current.read::<f64>(Read::discrete_pin_value(r)),
            current.read::<f64>(Read::small_signal_source_value(thermal)),
            current.read::<f64>(Read::small_signal_source_value(flicker)),
        ];
        let write = current.write::<f64>(Write::term_value(i));
        for read in reads {
            current.partial(write, read);
        }
        builder.function(current);
        let mut thermal_density = FunctionSpecification::new("thermal").origin(ORIGIN);
        thermal_density.read::<f64>(Read::discrete_pin_value(r));
        thermal_density.write::<f64>(Write::small_signal_source_strength(thermal));
        builder.function(thermal_density);
        let mut flicker_density = FunctionSpecification::new("flicker").origin(ORIGIN);
        flicker_density.write::<f64>(Write::small_signal_source_strength(flicker));
        builder.function(flicker_density);
        builder.freeze().expect("the noisy resistor freezes")
    }
}
