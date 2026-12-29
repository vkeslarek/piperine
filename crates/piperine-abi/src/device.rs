//! The authoring surface of a device (ABI §8, annex E): the traits a device written in Rust implements
//! (`DeviceImplementation`, `DeviceFactory`), the values `create` receives (`ParameterValues`), what a reaction asks of
//! the analysis (`ReactionOutcome`), and a device's error (`Fault`). The device sees its frames through the lenses of
//! `lens`, so nothing here is `unsafe`.

use std::fmt;

pub use crate::raw::PlainOldData;
use crate::raw::status;
use crate::lens::{FunctionFrameLens, ReactionFrameLens};
use crate::shape::builder::SharedShape;
use crate::shape::index::{DiscretePinIndex, FunctionIndex, ReactionIndex};

/// A device's error: status `FAULT` with `code` and `message` in the failure message, or
/// `RESHAPE` when these parameter values need another shape (ABI §9.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// Device-chosen fault code.
    pub code: u32,
    /// Diagnostic text for the caller.
    pub message: String,
    /// Whether the parameter values require another shape.
    pub reshape: bool,
}

impl Fault {
    /// What the thunk writes before the text of a panic in the message of the fault it makes of one.
    pub(crate) const PANIC_MARKER: &'static str = "panic: ";

    /// A `FAULT` with a device-chosen code.
    pub fn new(code: u32, message: impl Into<String>) -> Fault {
        Fault { code, message: message.into(), reshape: false }
    }

    /// A `RESHAPE`: these parameter values need another shape.
    pub fn needs_another_shape(message: impl Into<String>) -> Fault {
        Self::reshape(message)
    }

    /// The fault of a call at a function index that the shape does not have: the device's dispatch refuses it
    /// instead of panicking.
    pub fn unknown_function(function: FunctionIndex) -> Fault {
        Fault::new(status::FAULT, format!("the device has no function at position {}", function.position()))
    }

    /// The fault of a call at a reaction index that the shape does not have.
    pub fn unknown_reaction(reaction: ReactionIndex) -> Fault {
        Fault::new(status::FAULT, format!("the device has no reaction at position {}", reaction.position()))
    }

    /// A `RESHAPE`: these param values need another shape.
    pub fn reshape(message: impl Into<String>) -> Fault {
        Fault { code: 0, message: message.into(), reshape: true }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (code {})", self.message, self.code)
    }
}

impl std::error::Error for Fault {}

/// A device written in Rust against the authoring surface: the shape is built with `ShapeBuilder`, and the code
/// is run through copying lenses. `RawDeviceType::implemented_by::<D>` turns it into the C entry points.
pub trait DeviceImplementation: Sized + Send + 'static {
    /// The shape at default values, frozen once.
    fn default_shape() -> &'static SharedShape;
    /// An instance and its shape for these parameter values.
    fn create(values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault>;
    /// Runs function `function`.
    fn evaluate(&self, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault>;
    /// Runs reaction `reaction`. A device with no reaction needs not write this: the default answers `FAULT`,
    /// naming the position, since it is only reached for a reaction the device declares and does not run.
    fn react(&self, reaction: ReactionIndex, _frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {
        Err(Fault::unknown_reaction(reaction))
    }
}

/// A device whose library carries data: `create` reads a value in place of a type, so one Rust type serves many
/// device types (a compiled library's bodies, one factory each). `RawDeviceType::made_by` turns a `&'static` factory into
/// the C entry points; the factory is the device type's data.
pub trait DeviceFactory: Sized + Send + Sync + 'static {
    /// What `create` makes; `destroy` drops it.
    type Instance: Send + 'static;
    /// The shape at default values, frozen once (as [`DeviceImplementation::default_shape`]).
    fn default_shape(&self) -> &SharedShape;
    /// An instance and its shape for these parameter values.
    fn create(&self, values: &ParameterValues<'_>) -> Result<(Self::Instance, SharedShape), Fault>;
    /// Runs function `function` of `instance`.
    fn evaluate(instance: &Self::Instance, function: FunctionIndex, frame: &mut FunctionFrameLens<'_>) -> Result<(), Fault>;
    /// Runs reaction `reaction` of `instance`.
    fn react(instance: &Self::Instance, reaction: ReactionIndex, frame: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault>;
}

/// What a reaction asks of the analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReactionOutcome {
    /// Continue the analysis after this reaction.
    Continue,
    /// End the analysis after this instant.
    Finish,
}

/// The initial values of the parameters `create` receives, by the discrete pin that is the parameter.
#[derive(Clone, Debug, Default)]
pub struct ParameterValues<'a> {
    entries: Vec<(DiscretePinIndex, &'a [u8])>,
}

impl<'a> ParameterValues<'a> {
    /// The values given, each with the discrete pin it belongs to.
    pub fn new(entries: Vec<(DiscretePinIndex, &'a [u8])>) -> Self {
        Self { entries }
    }

    /// The bytes given for `pin`, if any.
    pub fn get(&self, pin: DiscretePinIndex) -> Option<&'a [u8]> {
        self.entries.iter().find(|(entry, _)| *entry == pin).map(|(_, bytes)| *bytes)
    }

    /// The `f64` at byte 0 of the bytes given for `pin`, if any.
    pub fn real(&self, pin: DiscretePinIndex) -> Option<f64> {
        f64::copy_from_bytes(self.get(pin)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_index_that_names_no_code_is_a_fault_naming_its_position() {
        let function = Fault::unknown_function(FunctionIndex::at(7));
        assert_eq!((function.code, function.reshape, function.message.as_str()), (status::FAULT, false, "the device has no function at position 7"));
        let reaction = Fault::unknown_reaction(ReactionIndex::at(2));
        assert_eq!((reaction.code, reaction.message.as_str()), (status::FAULT, "the device has no reaction at position 2"));
    }
}
