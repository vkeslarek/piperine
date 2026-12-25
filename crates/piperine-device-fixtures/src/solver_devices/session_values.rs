//! The device that shows what the session gave it (ABI §5.3): the solver target `transient` reads it.

use std::sync::OnceLock;

use piperine_abi::device::{DeviceImplementation, Fault, ParameterValues};
use piperine_abi::layout::{BIT, F64};
use piperine_abi::lens::FunctionFrameLens;
use piperine_abi::raw::{List, RawDeviceType, ShapeField, ShapeLayout, Str, leaf};
use piperine_abi::shape::builder::{ShapeBuilder, SharedShape};
use piperine_abi::shape::index::{FunctionIndex, ReadPosition, WritePosition};
use piperine_abi::shape::specification::{DiscretePinSpecification, FunctionSpecification, Linkage, OperatingPointVariableSpecification, Read, Write};

use crate::examples::ShapeParts;

/// The fields of a session parameter: its value and whether the session gave one (ABI §5.3).
static SESSION_FIELDS: [ShapeField; 2] = [
    ShapeField { name: Str::from_static("v"), leaf: leaf::F64, offset: 0, count: 1 },
    ShapeField { name: Str::from_static("known"), leaf: leaf::BOOL, offset: 8, count: 1 },
];
/// The layout of a session parameter.
static SESSION_VALUE: ShapeLayout = ShapeLayout { size: 16, align: 8, fields: List::from_slice(&SESSION_FIELDS) };

/// What the session says it was given, as operating-point variables.
/// pins: given=0 (TEMPERATURE_GIVEN BIT); set=1, unset=2 (SESSION_PARAMETER {v, known}, OPTIONAL)
/// fn 0: reads [given, set, unset] writes [given, set, set_known, unset, unset_known], a flag as 1.0 or 0.0
pub struct GivenBySession;

impl GivenBySession {
    /// The names of the operating-point variables, in the order they are written.
    pub const VARIABLES: [&'static str; 5] = ["given", "set", "set_known", "unset", "unset_known"];

    /// The shape of `GivenBySession`, built once and shared by every instance.
    fn shape() -> SharedShape {
        let mut builder = ShapeBuilder::new();
        let given = builder.discrete_pin(DiscretePinSpecification::new("given", &BIT, Linkage::temperature_given()));
        let set = builder.discrete_pin(DiscretePinSpecification::new("set", &SESSION_VALUE, Linkage::session_parameter().optional()));
        let unset = builder.discrete_pin(DiscretePinSpecification::new("unset", &SESSION_VALUE, Linkage::session_parameter().optional()));
        let mut show = FunctionSpecification::new("show");
        show.read::<u8>(Read::discrete_pin_value(given));
        show.read::<[f64; 2]>(Read::discrete_pin_value(set));
        show.read::<[f64; 2]>(Read::discrete_pin_value(unset));
        for name in GivenBySession::VARIABLES {
            let variable = builder.operating_point_variable(OperatingPointVariableSpecification::new(name, &F64));
            show.write::<f64>(Write::operating_point_variable_value(variable));
        }
        builder.function(show);
        builder.freeze().expect("the shape of the session probe freezes")
    }

    /// The module of the device, built once.
    pub fn module() -> &'static RawDeviceType {
        static MODULE: OnceLock<RawDeviceType> = OnceLock::new();
        ShapeParts::module_of::<GivenBySession>(&MODULE, "given_by_session")
    }

    /// The bytes of the session value at `position`: the value and the byte of `known`.
    fn session_value(frame: &FunctionFrameLens<'_>, position: u32) -> Result<[f64; 2], Fault> {
        frame.with_bytes(ReadPosition::at(position), |bytes| {
            let mut value = [0u8; 8];
            value.copy_from_slice(&bytes[..8]);
            [f64::from_le_bytes(value), f64::from(bytes[8])]
        })
    }
}

impl DeviceImplementation for GivenBySession {
    fn default_shape() -> &'static SharedShape {
        static SHAPE: OnceLock<SharedShape> = OnceLock::new();
        ShapeParts::shape_of(&SHAPE, GivenBySession::shape)
    }

    fn create(_: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {
        Ok((GivenBySession, Self::default_shape().clone()))
    }

    fn evaluate(&self, _: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
        let given = f64::from(frame.read::<u8>(ReadPosition::at(0))?);
        let ([set, set_known], [unset, unset_known]) = (GivenBySession::session_value(frame, 1)?, GivenBySession::session_value(frame, 2)?);
        for (position, value) in [given, set, set_known, unset, unset_known].into_iter().enumerate() {
            frame.write(WritePosition::at(position as u32), &value)?;
        }
        Ok(())
    }
}
