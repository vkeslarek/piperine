//! The checks of a library, of its device types' shapes and of `create` (ABI §2, §3, §8.2, §10).
//!
//! What a loader has already checked is not checked again: the symbol, the size, the minor and the revision (ABI §2.1, §11.1, §11.3, §11.5) are refused
//! before there is a device type to hand to the kit.

use piperine_abi::raw::{RawDeviceType, RawFailureMessage, RawShape};
use piperine_abi::shape::specification::{DiscretePinSpecification, LinkageKind};
use piperine_abi::shape::view::ShapeView;
use piperine_abi::validate::Validator;

use crate::entry_trial::InstanceTrial;
use crate::frame_rules::FrameRules;
use crate::instance::{CreationFailure, DescriptorFields, InstanceRecipe};
use crate::parameter_cone::PointSource;
use crate::{CheckOutcome, ConformanceCheck};

/// The checks of this module that call `create` alone, in the order of the sections they hold.
pub const CHECKS: &[ConformanceCheck] = &[
    ConformanceCheck { section: "2.2", entries: ConformanceCheck::whole, judge: |device_type, _| ShapeRules::default_shape(device_type) },
    ConformanceCheck { section: "2.3", entries: ConformanceCheck::whole, judge: |device_type, _| ShapeRules::entry_fields(device_type) },
    ConformanceCheck { section: "2.5", entries: ShapeRules::parameters, judge: ShapeRules::parameter_value },
    ConformanceCheck { section: "3.3", entries: ConformanceCheck::whole, judge: |device_type, _| ShapeRules::created_parameters(device_type) },
    ConformanceCheck { section: "8.1.4", entries: ConformanceCheck::whole, judge: |device_type, _| ShapeRules::creation_messages(device_type) },
    ConformanceCheck { section: "8.2", entries: ConformanceCheck::whole, judge: |device_type, _| ShapeRules::creation(device_type) },
];

/// The check of the shape of an instance in use. It calls every entry, so it runs after the checks that name the entry they call: a device that ends the
/// process in one is told by that entry's name.
pub const CHECKS_IN_USE: &[ConformanceCheck] = &[
    ConformanceCheck { section: "3.2", entries: ConformanceCheck::whole, judge: |device_type, _| ShapeRules::shape_in_use(device_type) },
];

/// One call of `create`.
struct Creation {
    /// The value it was given, in words.
    given: String,
    /// Why it gave no instance; `None` when it did.
    failure: Option<CreationFailure>,
    /// The failure message it left.
    message: RawFailureMessage,
}

impl Creation {
    /// The call `recipe` makes, `given` the words for its values.
    fn by(recipe: &InstanceRecipe, given: String) -> Creation {
        let (created, message) = recipe.create_with_message();
        Creation { given, failure: created.err(), message }
    }
}

/// How the sections on shapes and on `create` are judged.
struct ShapeRules;

impl ShapeRules {
    /// ABI §2.2: the default shape keeps V1 to V9, and it is the shape of an instance created with no value.
    fn default_shape(device_type: &'static RawDeviceType) -> CheckOutcome {
        if let Some(defect) = DescriptorFields::default_shape_defect(device_type) {
            return CheckOutcome::Failed(format!("the default shape is refused: {defect}"));
        }
        if !DescriptorFields::null_entries(device_type).is_empty() {
            return CheckOutcome::Passed;
        }
        let Ok(handle) = InstanceRecipe::plain(device_type).create() else { return CheckOutcome::Passed };
        match ShapeDifference::between(device_type.default_shape(), handle.shape()) {
            Some(table) => CheckOutcome::Failed(format!("an instance created with no value has another shape than the default one: `{table}` differs")),
            None => CheckOutcome::Passed,
        }
    }

    /// ABI §2.3: no entry field is null.
    fn entry_fields(device_type: &'static RawDeviceType) -> CheckOutcome {
        let null = DescriptorFields::null_entries(device_type);
        if null.is_empty() {
            return CheckOutcome::Passed;
        }
        CheckOutcome::Failed(format!("null in the device type: `{}`; a device type with no function or no reaction points the entry at code that returns FAULT", null.join("`, `")))
    }

    /// The parameters of the default shape by name; `None` alone when there is none, or when the shape cannot be read.
    fn parameters(device_type: &'static RawDeviceType) -> Vec<Option<String>> {
        let names: Vec<Option<String>> = Self::parameter_pins(device_type).into_iter().map(|(_, pin)| Some(pin.name.to_string())).collect();
        if names.is_empty() { vec![None] } else { names }
    }

    /// The parameters of the default shape, each at its position; none when the shape cannot be read.
    fn parameter_pins(device_type: &'static RawDeviceType) -> Vec<(u32, DiscretePinSpecification<'static>)> {
        if DescriptorFields::check(device_type).is_err() {
            return Vec::new();
        }
        let Ok(view) = ShapeView::of(device_type.default_shape()) else { return Vec::new() };
        view.discrete_pins().filter(|(_, pin)| pin.linkage.kind() == LinkageKind::Parameter).map(|(index, pin)| (index.position(), pin.clone())).collect()
    }

    /// ABI §2.5: the parameter `name` given the bytes it has by default makes the instance no value makes; for an array, in the short form and in the long.
    fn parameter_value(device_type: &'static RawDeviceType, name: Option<&str>) -> CheckOutcome {
        let recipe = match InstanceRecipe::working(device_type) {
            Ok(recipe) => recipe,
            Err(outcome) => return outcome,
        };
        let Some((position, pin)) = Self::parameter_pins(device_type).into_iter().find(|(_, pin)| Some(pin.name) == name) else {
            return CheckOutcome::NotApplicable("the device type has no parameter".to_string());
        };
        let Some(default) = pin.initial_value else {
            return CheckOutcome::NotExercised("the parameter has no default bytes to give it".to_string());
        };
        let reference = match recipe.create() {
            Ok(handle) => handle,
            Err(failure) => return CheckOutcome::NotExercised(failure.reason()),
        };
        for (form, bytes) in Self::forms(&pin, default) {
            let given = match recipe.with(position, bytes).create() {
                Ok(handle) => handle,
                Err(CreationFailure::Faulted(text)) => return CheckOutcome::Failed(format!("`create` refuses the parameter's own default bytes in {form}: \"{text}\"")),
                Err(failure) => return CheckOutcome::NotExercised(failure.reason()),
            };
            if let Some(table) = ShapeDifference::between(reference.shape(), given.shape()) {
                return CheckOutcome::Failed(format!("given its own default bytes in {form}, the parameter makes another shape than when it is not given: `{table}` differs"));
            }
        }
        CheckOutcome::Passed
    }

    /// The longest value, in bytes, the kit makes in the long form.
    const LONGEST_VALUE: u64 = 1 << 20;

    /// The default bytes of a parameter in the forms ABI §2.5 allows: one element, when the default is one, and, for an array, every element in turn.
    fn forms(pin: &DiscretePinSpecification<'_>, default: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
        let size = u64::from(pin.layout.size);
        let one = default.len() as u64 == size;
        let mut forms = Vec::new();
        if one {
            forms.push(("the short form", default.to_vec()));
        }
        if let Some(count) = pin.element_count.filter(|count| count.saturating_mul(size) <= Self::LONGEST_VALUE) {
            forms.push(("the long form", if one { default.repeat(count as usize) } else { default.to_vec() }));
        }
        forms
    }

    /// ABI §3.2: the shape of a living instance stays valid while its entries are called and once another instance is destroyed.
    fn shape_in_use(device_type: &'static RawDeviceType) -> CheckOutcome {
        Self::shape_after_use(device_type).unwrap_or_else(|outcome| outcome)
    }

    /// The outcome of a look at the shape after each of the two.
    fn shape_after_use(device_type: &'static RawDeviceType) -> Result<CheckOutcome, CheckOutcome> {
        let recipe = InstanceRecipe::working(device_type)?;
        let instance = || recipe.create().map_err(|failure| CheckOutcome::NotExercised(failure.reason()));
        let mut kept = InstanceTrial::of(instance()?, &recipe)?;
        kept.steady_entries();
        if let Err(refusal) = Validator::check(kept.handle().shape()) {
            return Ok(CheckOutcome::Failed(format!("once its entries were called, the shape of an instance is no longer valid: {refusal}")));
        }
        drop(instance()?);
        Ok(match Validator::check(kept.handle().shape()) {
            Err(refusal) => CheckOutcome::Failed(format!("once another instance was destroyed, the shape of a living one is no longer valid: {refusal}")),
            Ok(()) => CheckOutcome::Passed,
        })
    }

    /// ABI §3.3: every shape `create` gives has the parameters of the default shape.
    fn created_parameters(device_type: &'static RawDeviceType) -> CheckOutcome {
        match Self::created_instances(device_type) {
            Ok(creations) => Self::judge(&creations, |failure| match failure {
                CreationFailure::OtherParameters(cause) => Some(cause.clone()),
                _ => None,
            }),
            Err(outcome) => outcome,
        }
    }

    /// ABI §8.1.4 for `create`: it writes its message only with a `FAULT`, at most 248 bytes of it, and they are UTF-8.
    fn creation_messages(device_type: &'static RawDeviceType) -> CheckOutcome {
        let creations = match Self::created_instances(device_type) {
            Ok(creations) => creations,
            Err(outcome) => return outcome,
        };
        let defect = |creation: &Creation| Some(format!("created with {}: {}", creation.given, FrameRules::message_defect(creation.failure.is_none(), &creation.message)?));
        match creations.iter().find_map(defect) {
            Some(cause) => CheckOutcome::Failed(cause),
            None if creations.iter().any(|creation| matches!(creation.failure, Some(CreationFailure::Faulted(_)))) => CheckOutcome::Passed,
            None => CheckOutcome::NotExercised(format!("none of the {} creations tried faults, and none left a message", creations.len())),
        }
    }

    /// ABI §8.2: `create` answers `OK` or `FAULT`, on `OK` gives an instance and a valid shape, and keeps no pointer into the values.
    fn creation(device_type: &'static RawDeviceType) -> CheckOutcome {
        let answered = match Self::created_instances(device_type) {
            Ok(creations) => Self::judge(&creations, |failure| match failure {
                CreationFailure::BadAnswer(cause) => Some(cause.clone()),
                _ => None,
            }),
            Err(outcome) => return outcome,
        };
        match Self::kept_values(device_type) {
            Some(cause) if answered == CheckOutcome::Passed => CheckOutcome::Failed(cause),
            _ => answered,
        }
    }

    /// How an instance created with every default value answers otherwise once the bytes of those values are changed; `None` when it does not, or when there
    /// is no such instance.
    fn kept_values(device_type: &'static RawDeviceType) -> Option<String> {
        let working = InstanceRecipe::working(device_type).ok()?;
        let defaults = Self::parameter_pins(device_type).into_iter().filter_map(|(position, pin)| Some((position, pin.initial_value?.to_vec())));
        let mut recipe = defaults.fold(working, |recipe, (position, bytes)| recipe.with(position, bytes));
        let mut instance = InstanceTrial::of(recipe.create().ok()?, &recipe).ok()?;
        let steady = instance.steady_entries();
        recipe.change_values();
        steady.iter().find_map(|(entry, reference)| {
            let difference = instance.departure(*entry, reference)?;
            Some(format!("the instance keeps a pointer into the values `create` was given: once their bytes changed, {}: {difference}", instance.entries()[*entry].name()))
        })
    }

    /// The outcome of `creations`: the first cause `breaks` finds; a pass when some creation gave an instance.
    fn judge(creations: &[Creation], breaks: impl Fn(&CreationFailure) -> Option<String>) -> CheckOutcome {
        let broken = creations.iter().find_map(|creation| Some(format!("created with {}: {}", creation.given, breaks(creation.failure.as_ref()?)?)));
        match (broken, creations.iter().find_map(|creation| creation.failure.as_ref())) {
            (Some(cause), _) => CheckOutcome::Failed(cause),
            (None, Some(failure)) if creations.iter().all(|creation| creation.failure.is_some()) => CheckOutcome::NotExercised(failure.reason()),
            _ => CheckOutcome::Passed,
        }
    }

    /// What `create` answered with no value, and with another value for each parameter in turn, as far as the where conditions admit one.
    fn created_instances(device_type: &'static RawDeviceType) -> Result<Vec<Creation>, CheckOutcome> {
        DescriptorFields::check(device_type)?;
        let mut creations = vec![Creation::by(&InstanceRecipe::plain(device_type), "no value".to_string())];
        let Ok(recipe) = InstanceRecipe::working(device_type) else { return Ok(creations) };
        let handle = recipe.create().map_err(|failure| CheckOutcome::NotExercised(failure.reason()))?;
        let Ok(view) = ShapeView::of(handle.shape()) else { return Ok(creations) };
        let mut source = PointSource::new(&handle, &view);
        let given = recipe.given();
        for (position, pin) in Self::parameter_pins(device_type) {
            let created = view.discrete_pins().find(|(_, held)| held.linkage.kind() == LinkageKind::Parameter && held.name == pin.name);
            let another = created.and_then(|(index, _)| source.another_parameter_value(index.position(), &given));
            if let Some(bytes) = another {
                let given = format!("`{}` = {bytes:02x?}", pin.name);
                creations.push(Creation::by(&recipe.with(position, bytes), given));
            }
        }
        Ok(creations)
    }
}

/// Where two shapes differ.
struct ShapeDifference;

impl ShapeDifference {
    /// The first table in which `one` and `two` differ; `None` when they are equal.
    fn between(one: &RawShape<'_>, two: &RawShape<'_>) -> Option<&'static str> {
        let (Ok(one), Ok(two)) = (ShapeView::of(one), ShapeView::of(two)) else { return Some("shape") };
        let (one, two) = (one.tables(), two.tables());
        let equal = [
            ("continuous_pins", one.continuous_pins == two.continuous_pins),
            ("discrete_pins", one.discrete_pins == two.discrete_pins),
            ("event_pins", one.event_pins == two.event_pins),
            ("terms", one.terms == two.terms),
            ("limits", one.limits == two.limits),
            ("small_signal_sources", one.small_signal_sources == two.small_signal_sources),
            ("crossings", one.crossings == two.crossings),
            ("operating_point_variables", one.operating_point_variables == two.operating_point_variables),
            ("traces", one.traces == two.traces),
            ("functions", one.functions == two.functions),
            ("reactions", one.reactions == two.reactions),
        ];
        equal.into_iter().find(|(_, equal)| !equal).map(|(table, _)| table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_devices::{SampleDefect, SampleDevice, SampleReport};

    #[test]
    fn a_sound_device_passes_every_shape_check() {
        let report = SampleReport::of(SampleDefect::None);
        for section in ["2.2", "2.3", "2.5", "3.2", "3.3", "8.2"] {
            assert!(report.outcomes(section).iter().all(|outcome| **outcome == CheckOutcome::Passed), "{section}: {:?}", report.outcomes(section));
        }
        assert_eq!(report.failed_sections(), Vec::<&str>::new());
    }

    #[test]
    fn a_default_shape_that_breaks_a_rule_is_named_by_the_rule() {
        let report = SampleReport::of(SampleDefect::InvalidDefaultShape);
        assert_eq!(report.failed_sections(), ["2.2"]);
        assert!(report.cause("2.2").contains("V6 LinkageRepeated"), "{}", report.cause("2.2"));
        assert!(matches!(report.outcomes("8.4")[..], [CheckOutcome::NotExercised(why)] if why.contains("section 2.2 fails")));
    }

    #[test]
    fn a_default_shape_no_instance_has_is_reported() {
        let report = SampleReport::of(SampleDefect::AnotherShape);
        assert_eq!(report.failed_sections(), ["2.2"]);
        assert!(report.cause("2.2").ends_with("`discrete_pins` differs"), "{}", report.cause("2.2"));
    }

    #[test]
    fn a_parameter_that_refuses_its_own_default_is_reported() {
        let report = SampleReport::of(SampleDefect::RefusesValues);
        assert_eq!(report.failed_sections(), ["2.5"]);
        assert!(report.cause("2.5").contains("in the short form: \"no value is taken\""), "{}", report.cause("2.5"));
    }

    #[test]
    fn a_parameter_lost_by_create_is_reported_once() {
        let report = SampleReport::of(SampleDefect::LacksParameter);
        assert_eq!(report.failed_sections(), ["3.3"]);
        assert!(report.cause("3.3").contains("lacks the parameter `resistance`"), "{}", report.cause("3.3"));
    }

    #[test]
    fn a_bad_answer_of_create_is_told_from_other_parameters_and_from_a_fault() {
        let creation = |given: &str, failure| Creation { given: given.to_string(), failure, message: RawFailureMessage::EMPTY };
        let creations = [creation("no value", Some(CreationFailure::BadAnswer("a null instance".to_string()))), creation("`r` = [01]", None)];
        let bad = |failure: &CreationFailure| matches!(failure, CreationFailure::BadAnswer(_)).then(|| failure.reason());
        assert!(matches!(ShapeRules::judge(&creations, bad), CheckOutcome::Failed(cause) if cause.starts_with("created with no value: ")));
        let never = [creation("no value", Some(CreationFailure::Faulted("no".to_string())))];
        assert!(matches!(ShapeRules::judge(&never, bad), CheckOutcome::NotExercised(_)));
        assert_eq!(ShapeRules::creation(SampleDevice::device_type(SampleDefect::NeedsResistance)), CheckOutcome::Passed);
    }

    #[test]
    fn the_message_of_create_is_judged_where_it_faults() {
        assert_eq!(ShapeRules::creation_messages(SampleDevice::device_type(SampleDefect::NeverCreates)), CheckOutcome::Passed);
        let sound = ShapeRules::creation_messages(SampleDevice::device_type(SampleDefect::None));
        assert!(matches!(sound, CheckOutcome::NotExercised(_)), "{sound:?}");
    }

    #[test]
    fn an_array_parameter_is_given_in_both_forms() {
        let layout = &piperine_abi::layout::BYTE;
        let array = DiscretePinSpecification::new("table", layout, piperine_abi::shape::specification::Linkage::parameter()).element_count(3);
        assert_eq!(ShapeRules::forms(&array, &[7]), [("the short form", vec![7]), ("the long form", vec![7, 7, 7])]);
        assert_eq!(ShapeRules::forms(&array, &[1, 2, 3]), [("the long form", vec![1, 2, 3])]);
        let single = DiscretePinSpecification::new("one", layout, piperine_abi::shape::specification::Linkage::parameter());
        assert_eq!(ShapeRules::forms(&single, &[7]), [("the short form", vec![7])]);
    }
}
