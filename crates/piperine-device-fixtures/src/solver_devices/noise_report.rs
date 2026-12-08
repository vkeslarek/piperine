//! The devices of the solver target `noise_report`, one type per device.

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

const ORIGIN: &str = "noise_report.rs";
const R_DEFAULT: [u8; 8] = 1.0e3_f64.to_le_bytes();
/// The density constants of the two sources of [`TwinFlicker`]: `FIRST/f` and `SECOND/f` A²/Hz.
const FIRST: f64 = 1.0e-24;
const SECOND: f64 = 3.0e-24;

// ─── A resistor whose branch carries two flicker sources of one name ────────

/// A resistor `r` from `p` to `n` carrying two noise sources both named `flicker`, of densities
/// `FIRST/f` and `SECOND/f`.
/// pins: r=0 (PARAM F64, 1e3); p=1, n=2 (PORT)
/// sources: I0 NOISE "flicker", I1 NOISE "flicker"; terms: T0 FLOW{p, n} "i"
/// fn 0 "i": reads [p, n, r, I0, I1] writes [T0] partials against all five
/// fn 1 "first": reads [FREQ] writes [I0 strength]; fn 2 "second": reads [FREQ] writes [I1 strength]
pub struct TwinFlicker;
static TWIN: OnceLock<RawDeviceType> = OnceLock::new();

impl TwinFlicker {
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let r = ShapeParts::real_parameter(&mut builder, "r", Some(&R_DEFAULT));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(0)));
        let n = builder.continuous_pin(ContinuousPinSpecification::new("n", Linkage::port(1)));
        let first = builder.small_signal_source(SmallSignalSourceSpecification::new("flicker", SmallSignalSourceKind::Noise).origin(ORIGIN));
        let second = builder.small_signal_source(SmallSignalSourceSpecification::new("flicker", SmallSignalSourceKind::Noise).origin(ORIGIN));
        let current = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Pin(n)).origin(ORIGIN));
        let mut code = FunctionSpecification::new("i").origin(ORIGIN);
        let reads = [
            code.read::<f64>(Read::continuous_pin_value(p)),
            code.read::<f64>(Read::continuous_pin_value(n)),
            code.read::<f64>(Read::discrete_pin_value(r)),
            code.read::<f64>(Read::small_signal_source_value(first)),
            code.read::<f64>(Read::small_signal_source_value(second)),
        ];
        let write = code.write::<f64>(Write::term_value(current));
        for read in reads {
            code.partial(write, read);
        }
        builder.function(code);
        for (name, source) in [("first", first), ("second", second)] {
            let mut density = FunctionSpecification::new(name).origin(ORIGIN);
            density.read::<f64>(Read::frequency());
            density.write::<f64>(Write::small_signal_source_strength(source));
            builder.function(density);
        }
        builder.freeze().expect("the twin flicker resistor freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<TwinFlicker>(&TWIN, "TwinFlicker")
    }
}

impl DeviceImplementation for TwinFlicker {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, TwinFlicker::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((TwinFlicker, Self::default_shape().clone()))
    }

    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        match function.position() {
            0 => {
                let (vp, vn, r) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?, ShapeParts::real(frame, 2)?);
                let (first, second) = (ShapeParts::real(frame, 3)?, ShapeParts::real(frame, 4)?);
                let g = 1.0 / r;
                frame.write(WritePosition::at(0), &(g * vp - g * vn + first + second))?;
                frame.partials(&[g, -g, -(vp - vn) / (r * r), 1.0, 1.0])
            }
            1 => {
                let frequency = ShapeParts::real(frame, 0)?;
                frame.write(WritePosition::at(0), &(FIRST / frequency))
            }
            _ => {
                let frequency = ShapeParts::real(frame, 0)?;
                frame.write(WritePosition::at(0), &(SECOND / frequency))
            }
        }
    }
}
