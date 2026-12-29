//! A conductance by one of a few laws, which declares no partial: what its derivative is, or that it has none, is for a difference to
//! tell.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::F64;
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, WritePosition};
use piperine_abi::shape::specification::{ContinuousPinSpecification, DiscretePinSpecification, FunctionSpecification, Linkage, Read, TermEnd, TermOperator, TermSpecification, Write};

use crate::examples::ShapeParts;

/// The current of the pin `p` to ground, by the law the pin `law` selects.
/// pins: law=0 (PORT F64), p=1 (PORT continuous)   terms: T0 FLOW{p, GROUND} "i"
/// fn 0 "i": reads [law, p] writes [T0], no partial
pub struct UndeclaredSlope;
static UNDECLARED: OnceLock<RawDeviceType> = OnceLock::new();

impl UndeclaredSlope {
    /// `floor(4 v) / 4`, which jumps by 1/4 at 0.5.
    pub const STAIRS: f64 = 0.0;
    /// `|v - 0.5|`, with a corner at 0.5.
    pub const CORNER: f64 = 1.0;
    /// `exp(1e5 (v - 0.5))`, with the slope 1e5 at 0.5.
    pub const STEEP: f64 = 2.0;

    /// The current at `v` by `law`.
    fn current(law: f64, v: f64) -> f64 {
        if law == Self::STAIRS {
            (4.0 * v).floor() / 4.0
        } else if law == Self::CORNER {
            (v - 0.5).abs()
        } else {
            (1e5 * (v - 0.5)).exp()
        }
    }

    /// The shape of `UndeclaredSlope`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let law = builder.discrete_pin(DiscretePinSpecification::new("law", &F64, Linkage::port(0)));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(1)));
        let i = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground).origin("undeclared_slope.rs"));
        let mut current = FunctionSpecification::new("i").origin("undeclared_slope.rs");
        current.read::<f64>(Read::discrete_pin_value(law));
        current.read::<f64>(Read::continuous_pin_value(p));
        current.write::<f64>(Write::term_value(i));
        builder.function(current);
        builder.freeze().expect("the conductance without a partial freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<UndeclaredSlope>(&UNDECLARED, "UndeclaredSlope")
    }
}

impl DeviceImplementation for UndeclaredSlope {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, UndeclaredSlope::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((UndeclaredSlope, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let (law, v) = (ShapeParts::real(frame, 0)?, ShapeParts::real(frame, 1)?);
        frame.write(WritePosition::at(0), &Self::current(law, v))
    }
}

/// The current of the pin `p` to ground is the value the pin `level` held before its last change.
/// pins: level=0 (PORT F64), p=1 (PORT continuous)   terms: T0 FLOW{p, GROUND} "i"
/// fn 0 "i": reads [level.PREVIOUS] writes [T0], no partial
pub struct PreviousLevel;
static PREVIOUS: OnceLock<RawDeviceType> = OnceLock::new();

impl PreviousLevel {
    /// The shape of `PreviousLevel`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let level = builder.discrete_pin(DiscretePinSpecification::new("level", &F64, Linkage::port(0)));
        let p = builder.continuous_pin(ContinuousPinSpecification::new("p", Linkage::port(1)));
        let i = builder.term(TermSpecification::new("i", TermOperator::Direct, TermEnd::Pin(p), TermEnd::Ground).origin("undeclared_slope.rs"));
        let mut current = FunctionSpecification::new("i").origin("undeclared_slope.rs");
        current.read::<f64>(Read::discrete_pin_previous(level));
        current.write::<f64>(Write::term_value(i));
        builder.function(current);
        builder.freeze().expect("the reader of a previous value freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        ShapeParts::module_of::<PreviousLevel>(&PREVIOUS, "PreviousLevel")
    }
}

impl DeviceImplementation for PreviousLevel {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, PreviousLevel::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((PreviousLevel, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let level = ShapeParts::real(frame, 0)?;
        frame.write(WritePosition::at(0), &level)
    }
}
