//! Making the instances the checks call: the values `create` is given, and why it gave no instance.
//!
//! `DeviceHandle::create` makes the caller's checks of ABI §8.2 and answers with one kind of error. `CreationFailure` sorts it: a fault the device chose is
//! allowed, everything else breaks a section.

use piperine_abi::caller::{CallError, CallStatus, DeviceHandle};
use piperine_abi::raw::{RawDeviceType, RawFailureMessage};
use piperine_abi::shape::specification::LinkageKind;
use piperine_abi::shape::view::ShapeView;
use piperine_abi::validate::Validator;

use crate::CheckOutcome;
use crate::guarded_call::CallerRefusal;
use crate::operands::{OperandGenerator, OperandScale};

/// Why `create` gave no instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CreationFailure {
    /// It answered `FAULT` with this text, as a device type that cannot build an instance for the values may (ABI §8.2).
    Faulted(String),
    /// What it answered is no answer of `create`, or its shape is not valid (ABI §8.2).
    BadAnswer(String),
    /// The shape it gave has other parameters than the default shape (ABI §3.3).
    OtherParameters(String),
}

impl CreationFailure {
    /// How the caller's text of a created shape's own defect, or of a forbidden status, begins; any other refusal of a created shape is about its parameters.
    const BAD_ANSWERS: [&str; 3] = ["the entry create returned status", "the created shape is refused", "the created shape is unreadable"];

    /// The failure `error` reports of the device type `name`.
    fn of(name: &str, error: &CallError) -> CreationFailure {
        if error.call_status() == Some(CallStatus::Ok) {
            return CreationFailure::BadAnswer("`create` answered OK with a null instance or a null shape".to_string());
        }
        match CallerRefusal::of(name, &error.message) {
            None => CreationFailure::Faulted(error.message.clone()),
            Some(refusal) if Self::BAD_ANSWERS.iter().any(|begins| refusal.starts_with(begins)) => CreationFailure::BadAnswer(refusal.to_string()),
            Some(refusal) => CreationFailure::OtherParameters(refusal.to_string()),
        }
    }

    /// Why a check that needs an instance has none.
    pub fn reason(&self) -> String {
        match self {
            CreationFailure::Faulted(text) => format!("`create` gave no instance: it answered FAULT, \"{text}\""),
            CreationFailure::BadAnswer(_) => "`create` gave no instance: section 8.2 fails".to_string(),
            CreationFailure::OtherParameters(_) => "`create` gave no instance: section 3.3 fails".to_string(),
        }
    }
}

/// How an instance is made: the device type and the values `create` receives, each by its pin in the default shape.
#[derive(Clone, Debug)]
pub struct InstanceRecipe {
    device_type: &'static RawDeviceType,
    values: Vec<(u32, Vec<u8>)>,
}

impl InstanceRecipe {
    /// The draws tried for a device type that has no instance without values.
    const DRAWS: usize = 8;

    /// An instance made with an empty list of values.
    pub fn plain(device_type: &'static RawDeviceType) -> InstanceRecipe {
        InstanceRecipe { device_type, values: Vec::new() }
    }

    /// The same recipe with `bytes` for the parameter at `pin` of the default shape, in place of what it had.
    pub fn with(&self, pin: u32, bytes: Vec<u8>) -> InstanceRecipe {
        let mut recipe = self.clone();
        recipe.values.retain(|(given, _)| *given != pin);
        recipe.values.push((pin, bytes));
        recipe
    }

    /// Makes an instance.
    pub fn create(&self) -> Result<DeviceHandle, CreationFailure> {
        self.create_with_message().0
    }

    /// Makes an instance, and gives the failure message `create` left, as the device wrote it.
    pub fn create_with_message(&self) -> (Result<DeviceHandle, CreationFailure>, RawFailureMessage) {
        let values: Vec<(u32, &[u8])> = self.values.iter().map(|(pin, bytes)| (*pin, bytes.as_slice())).collect();
        let (created, message) = DeviceHandle::create_with_message(self.device_type, &values);
        (created.map_err(|error| CreationFailure::of(self.device_type.name().as_str(), &error)), message)
    }

    /// Changes every byte of the values in place, where the last instance made by this recipe saw them.
    pub fn change_values(&mut self) {
        self.values.iter_mut().flat_map(|(_, bytes)| bytes.iter_mut()).for_each(|byte| *byte = !*byte);
    }

    /// The values given, by the names of their parameters.
    pub fn given(&self) -> Vec<(String, Vec<u8>)> {
        let name = |pin: u32| self.device_type.default_shape().discrete_pins.get(pin as usize).map(|pin| pin.name.as_str().to_string());
        self.values.iter().filter_map(|(pin, bytes)| Some((name(*pin)?, bytes.clone()))).collect()
    }

    /// A recipe that gives an instance: with no value, or, when the device faults on that, with drawn values for the parameters that have no default.
    /// Otherwise what a check of this device type answers.
    pub fn working(device_type: &'static RawDeviceType) -> Result<InstanceRecipe, CheckOutcome> {
        DescriptorFields::check(device_type)?;
        let plain = InstanceRecipe::plain(device_type);
        let failure = match plain.create() {
            Ok(_) => return Ok(plain),
            Err(failure) => failure,
        };
        let drawn = matches!(failure, CreationFailure::Faulted(_)).then(|| InstanceRecipe::drawn(&plain)).flatten();
        drawn.ok_or_else(|| CheckOutcome::NotExercised(failure.reason()))
    }

    /// `plain` with drawn values for the parameters without a default, when some draw gives an instance.
    fn drawn(plain: &InstanceRecipe) -> Option<InstanceRecipe> {
        let view = ShapeView::of(plain.device_type.default_shape()).ok()?;
        let wanting: Vec<_> = view.discrete_pins().filter(|(_, pin)| pin.linkage.kind() == LinkageKind::Parameter && pin.initial_value.is_none()).collect();
        let mut generator = OperandGenerator::new();
        (0..Self::DRAWS).filter(|_| !wanting.is_empty()).find_map(|draw| {
            let scale = if draw % 2 == 0 { OperandScale::Ordinary } else { OperandScale::Mixed };
            let recipe = wanting.iter().fold(plain.clone(), |recipe, (index, pin)| {
                recipe.with(index.position(), generator.another_value(pin.layout, &vec![0; pin.layout.size as usize], scale))
            });
            recipe.create().is_ok().then_some(recipe)
        })
    }
}

/// The fields of a device type every other check relies on.
pub struct DescriptorFields;

impl DescriptorFields {
    /// The entries whose pointer is null, by name. A function pointer of Rust is never null, so the compiler may take the comparison for decided; the address
    /// passes through `black_box`, which hides from it where the number came from.
    pub fn null_entries(device_type: &RawDeviceType) -> Vec<&'static str> {
        let addresses = [
            ("create", device_type.create() as usize),
            ("destroy", device_type.destroy() as usize),
            ("evaluate", device_type.evaluate() as usize),
            ("react", device_type.react() as usize),
        ];
        Self::null_among(&addresses)
    }

    /// The names whose address is 0.
    fn null_among(addresses: &[(&'static str, usize)]) -> Vec<&'static str> {
        addresses.iter().filter(|(_, address)| std::hint::black_box(*address) == 0).map(|(name, _)| *name).collect()
    }

    /// What is wrong with the default shape, if anything.
    pub fn default_shape_defect(device_type: &RawDeviceType) -> Option<String> {
        let pointer = device_type.default_shape_pointer();
        if pointer.is_null() || !pointer.is_aligned() {
            return Some("`default_shape` is null or misaligned".to_string());
        }
        Validator::check(device_type.default_shape()).err().map(|refusal| refusal.to_string())
    }

    /// Whether the device type can be called at all; otherwise what a check of another section answers.
    pub fn check(device_type: &RawDeviceType) -> Result<(), CheckOutcome> {
        if !Self::null_entries(device_type).is_empty() {
            return Err(CheckOutcome::NotExercised("the device type cannot be called: section 2.3 fails".to_string()));
        }
        match Self::default_shape_defect(device_type) {
            Some(_) => Err(CheckOutcome::NotExercised("the device type has no valid default shape: section 2.2 fails".to_string())),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_devices::{SampleDefect, SampleDevice};
    use piperine_abi::raw::status;

    #[test]
    fn a_null_entry_is_named() {
        assert_eq!(DescriptorFields::null_among(&[("create", 1), ("destroy", 0), ("evaluate", 2), ("react", 0)]), ["destroy", "react"]);
        assert_eq!(DescriptorFields::null_entries(SampleDevice::device_type(SampleDefect::None)), Vec::<&str>::new());
    }

    #[test]
    fn a_failure_of_create_is_sorted_by_its_text() {
        let error = |status: u32, message: &str| CallError { status, code: 0, message: message.to_string() };
        assert_eq!(CreationFailure::of("d", &error(status::FAULT, "no such value")), CreationFailure::Faulted("no such value".to_string()));
        assert!(matches!(CreationFailure::of("d", &error(status::OK, "")), CreationFailure::BadAnswer(text) if text.contains("null instance")));
        let refused = "instance of device type `d`: the entry create returned status RESHAPE, which it does not allow here";
        assert!(matches!(CreationFailure::of("d", &error(status::FAULT, refused)), CreationFailure::BadAnswer(text) if text.starts_with("the entry create")));
        let lacks = "instance of device type `d`: the created shape lacks the parameter `r` of the default shape";
        assert!(matches!(CreationFailure::of("d", &error(status::FAULT, lacks)), CreationFailure::OtherParameters(text) if text.contains("`r`")));
    }

    #[test]
    fn a_device_type_that_needs_a_value_is_given_one() {
        let recipe = InstanceRecipe::working(SampleDevice::device_type(SampleDefect::NeedsResistance)).unwrap_or_else(|outcome| panic!("{outcome:?}"));
        assert_eq!(recipe.given().len(), 1);
        assert_eq!(recipe.given()[0].0, "resistance");
        let never = InstanceRecipe::working(SampleDevice::device_type(SampleDefect::NeverCreates));
        assert!(matches!(never, Err(CheckOutcome::NotExercised(why)) if why.contains("FAULT")));
    }
}
