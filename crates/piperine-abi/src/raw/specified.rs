//! The measured layout of every struct of the specification, for the test that holds each to the listings of
//! `docs/abi/`: its Rust type, its size, its alignment and the offset of each field under the specification's name
//! for it. The specification's `Str`, `Bytes`, `List`, `Layout` and `Field` are the present views; the others are
//! the types of `library`, `pins`, `analog_tables`, `code` and `frames`.

use core::mem::{align_of, offset_of, size_of};

use super::{Bytes, List, ShapeField, ShapeLayout, Str};
use super::{aspect, commit_site_flag, delay_interpolation, discrete_pin_flag, function_flag, leaf, linkage_flag, linkage_kind, reaction_flag, small_signal_source_kind, status, term_operator};
use super::{GROUND, NO_LEAST_DELAY, SESSION_DEFAULT, WHOLE_ARRAY};
use super::{
    RawArrayView, RawCommitQueue, RawCommitSite, RawContinuousPin, RawCreated, RawCrossing, RawDeviceType, RawDiscretePin, RawEventPin, RawFailureMessage,
    RawFunction, RawFunctionFrame, RawInstance, RawLibrary, RawLimit, RawLinkage, RawOperatingPointVariable, RawParameterValue, RawPartial, RawRead,
    RawReaction, RawReactionFrame, RawShape, RawSmallSignalSource, RawTerm, RawTrace, RawWrite,
};

/// One struct of the specification as the Rust type that stands for it measures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecifiedStruct {
    /// The struct's name in the specification.
    pub name: &'static str,
    /// The size of the Rust type in bytes.
    pub size: usize,
    /// The alignment of the Rust type in bytes.
    pub alignment: usize,
    /// Each field's name in the specification and its offset in the Rust type, in field order.
    pub fields: Vec<(&'static str, usize)>,
}

impl SpecifiedStruct {
    /// The measures of `T` with its `fields`.
    fn of<T>(name: &'static str, fields: Vec<(&'static str, usize)>) -> Self {
        Self { name, size: size_of::<T>(), alignment: align_of::<T>(), fields }
    }
}

/// Every struct of the specification, measured.
#[derive(Debug)]
pub struct SpecifiedStructs;

impl SpecifiedStructs {
    /// The 32 structs of ABI Parts I to III, in the order the specification gives them.
    pub fn all() -> Vec<SpecifiedStruct> {
        let mut all = Self::views();
        all.extend(Self::library());
        all.extend(Self::pins());
        all.extend(Self::analog_tables());
        all.extend(Self::code());
        all.extend(Self::frames());
        all
    }

    /// The primitive views (ABI §1.6).
    fn views() -> Vec<SpecifiedStruct> {
        vec![
            SpecifiedStruct::of::<Str<'static>>("Str", vec![("pointer", offset_of!(Str, pointer)), ("length", offset_of!(Str, len))]),
            SpecifiedStruct::of::<Bytes<'static>>("Bytes", vec![("pointer", offset_of!(Bytes, pointer)), ("length", offset_of!(Bytes, len))]),
            SpecifiedStruct::of::<List<'static, u8>>(
                "List",
                vec![("pointer", offset_of!(List<u8>, pointer)), ("length", offset_of!(List<u8>, len)), ("stride", offset_of!(List<u8>, stride))],
            ),
            SpecifiedStruct::of::<ShapeLayout<'static>>(
                "Layout",
                vec![("size", offset_of!(ShapeLayout, size)), ("alignment", offset_of!(ShapeLayout, align)), ("fields", offset_of!(ShapeLayout, fields))],
            ),
            SpecifiedStruct::of::<ShapeField<'static>>(
                "Field",
                vec![
                    ("name", offset_of!(ShapeField, name)),
                    ("leaf", offset_of!(ShapeField, leaf)),
                    ("offset", offset_of!(ShapeField, offset)),
                    ("count", offset_of!(ShapeField, count)),
                ],
            ),
        ]
    }

    /// The library and the device type (ABI §2).
    fn library() -> Vec<SpecifiedStruct> {
        vec![
            SpecifiedStruct::of::<RawLibrary>(
                "Library",
                vec![
                    ("size", offset_of!(RawLibrary, size)),
                    ("minor", offset_of!(RawLibrary, minor)),
                    ("name", offset_of!(RawLibrary, name)),
                    ("build", offset_of!(RawLibrary, build)),
                    ("device_types", offset_of!(RawLibrary, device_types)),
                ],
            ),
            SpecifiedStruct::of::<RawDeviceType>(
                "DeviceType",
                vec![
                    ("name", offset_of!(RawDeviceType, name)),
                    ("default_shape", offset_of!(RawDeviceType, default_shape)),
                    ("data", offset_of!(RawDeviceType, data)),
                    ("create", offset_of!(RawDeviceType, create)),
                    ("destroy", offset_of!(RawDeviceType, destroy)),
                    ("evaluate", offset_of!(RawDeviceType, evaluate)),
                    ("react", offset_of!(RawDeviceType, react)),
                ],
            ),
            SpecifiedStruct::of::<RawParameterValue<'static>>(
                "ParameterValue",
                vec![("discrete_pin", offset_of!(RawParameterValue, discrete_pin)), ("bytes", offset_of!(RawParameterValue, bytes))],
            ),
            SpecifiedStruct::of::<RawCreated>(
                "Created",
                vec![("status", offset_of!(RawCreated, status)), ("instance", offset_of!(RawCreated, instance)), ("shape", offset_of!(RawCreated, shape))],
            ),
            SpecifiedStruct::of::<RawInstance>("Instance", vec![]),
            SpecifiedStruct::of::<RawFailureMessage>(
                "FailureMessage",
                vec![("code", offset_of!(RawFailureMessage, code)), ("length", offset_of!(RawFailureMessage, length)), ("text", offset_of!(RawFailureMessage, text))],
            ),
        ]
    }

    /// The shape, the pins and the linkage (ABI §3 to §5).
    fn pins() -> Vec<SpecifiedStruct> {
        vec![
            SpecifiedStruct::of::<RawShape<'static>>(
                "Shape",
                vec![
                    ("size", offset_of!(RawShape, size)),
                    ("continuous_pins", offset_of!(RawShape, continuous_pins)),
                    ("discrete_pins", offset_of!(RawShape, discrete_pins)),
                    ("event_pins", offset_of!(RawShape, event_pins)),
                    ("terms", offset_of!(RawShape, terms)),
                    ("limits", offset_of!(RawShape, limits)),
                    ("small_signal_sources", offset_of!(RawShape, small_signal_sources)),
                    ("crossings", offset_of!(RawShape, crossings)),
                    ("operating_point_variables", offset_of!(RawShape, operating_point_variables)),
                    ("traces", offset_of!(RawShape, traces)),
                    ("functions", offset_of!(RawShape, functions)),
                    ("reactions", offset_of!(RawShape, reactions)),
                ],
            ),
            SpecifiedStruct::of::<RawContinuousPin<'static>>(
                "ContinuousPin",
                vec![
                    ("name", offset_of!(RawContinuousPin, name)),
                    ("origin", offset_of!(RawContinuousPin, origin)),
                    ("unit", offset_of!(RawContinuousPin, unit)),
                    ("linkage", offset_of!(RawContinuousPin, linkage)),
                    ("present", offset_of!(RawContinuousPin, present)),
                    ("hold_potential", offset_of!(RawContinuousPin, hold_potential)),
                    ("potential_tolerance", offset_of!(RawContinuousPin, potential_tolerance)),
                    ("flow_tolerance", offset_of!(RawContinuousPin, flow_tolerance)),
                ],
            ),
            SpecifiedStruct::of::<RawDiscretePin<'static>>(
                "DiscretePin",
                vec![
                    ("name", offset_of!(RawDiscretePin, name)),
                    ("origin", offset_of!(RawDiscretePin, origin)),
                    ("unit", offset_of!(RawDiscretePin, unit)),
                    ("layout", offset_of!(RawDiscretePin, layout)),
                    ("linkage", offset_of!(RawDiscretePin, linkage)),
                    ("present", offset_of!(RawDiscretePin, present)),
                    ("flags", offset_of!(RawDiscretePin, flags)),
                    ("initial_value", offset_of!(RawDiscretePin, initial_value)),
                    ("element_count", offset_of!(RawDiscretePin, element_count)),
                ],
            ),
            SpecifiedStruct::of::<RawEventPin<'static>>(
                "EventPin",
                vec![("name", offset_of!(RawEventPin, name)), ("origin", offset_of!(RawEventPin, origin)), ("linkage", offset_of!(RawEventPin, linkage))],
            ),
            SpecifiedStruct::of::<RawLinkage>(
                "Linkage",
                vec![
                    ("linkage_kind", offset_of!(RawLinkage, linkage_kind)),
                    ("port_position", offset_of!(RawLinkage, port_position)),
                    ("flags", offset_of!(RawLinkage, flags)),
                ],
            ),
        ]
    }

    /// The analog tables (ABI §6).
    fn analog_tables() -> Vec<SpecifiedStruct> {
        vec![
            SpecifiedStruct::of::<RawTerm<'static>>(
                "Term",
                vec![
                    ("name", offset_of!(RawTerm, name)),
                    ("origin", offset_of!(RawTerm, origin)),
                    ("operator", offset_of!(RawTerm, operator)),
                    ("positive", offset_of!(RawTerm, positive)),
                    ("negative", offset_of!(RawTerm, negative)),
                    ("state_tolerance", offset_of!(RawTerm, state_tolerance)),
                    ("maximum_delay", offset_of!(RawTerm, maximum_delay)),
                    ("compaction_relative_tolerance", offset_of!(RawTerm, compaction_relative_tolerance)),
                    ("compaction_absolute_tolerance", offset_of!(RawTerm, compaction_absolute_tolerance)),
                    ("interpolation", offset_of!(RawTerm, interpolation)),
                ],
            ),
            SpecifiedStruct::of::<RawLimit<'static>>("Limit", vec![("name", offset_of!(RawLimit, name)), ("origin", offset_of!(RawLimit, origin))]),
            SpecifiedStruct::of::<RawSmallSignalSource<'static>>(
                "SmallSignalSource",
                vec![
                    ("name", offset_of!(RawSmallSignalSource, name)),
                    ("origin", offset_of!(RawSmallSignalSource, origin)),
                    ("small_signal_source_kind", offset_of!(RawSmallSignalSource, small_signal_source_kind)),
                ],
            ),
            SpecifiedStruct::of::<RawCrossing<'static>>(
                "Crossing",
                vec![
                    ("name", offset_of!(RawCrossing, name)),
                    ("origin", offset_of!(RawCrossing, origin)),
                    ("event_pin", offset_of!(RawCrossing, event_pin)),
                    ("time_tolerance", offset_of!(RawCrossing, time_tolerance)),
                    ("value_tolerance", offset_of!(RawCrossing, value_tolerance)),
                ],
            ),
            SpecifiedStruct::of::<RawOperatingPointVariable<'static>>(
                "OperatingPointVariable",
                vec![
                    ("name", offset_of!(RawOperatingPointVariable, name)),
                    ("origin", offset_of!(RawOperatingPointVariable, origin)),
                    ("layout", offset_of!(RawOperatingPointVariable, layout)),
                ],
            ),
            SpecifiedStruct::of::<RawTrace<'static>>(
                "Trace",
                vec![("name", offset_of!(RawTrace, name)), ("origin", offset_of!(RawTrace, origin)), ("layout", offset_of!(RawTrace, layout))],
            ),
        ]
    }

    /// The code tables (ABI §7).
    fn code() -> Vec<SpecifiedStruct> {
        vec![
            SpecifiedStruct::of::<RawRead>(
                "Read",
                vec![("aspect", offset_of!(RawRead, aspect)), ("index", offset_of!(RawRead, index)), ("element", offset_of!(RawRead, element))],
            ),
            SpecifiedStruct::of::<RawWrite>("Write", vec![("aspect", offset_of!(RawWrite, aspect)), ("index", offset_of!(RawWrite, index))]),
            SpecifiedStruct::of::<RawPartial>(
                "Partial",
                vec![
                    ("write", offset_of!(RawPartial, write)),
                    ("write_offset", offset_of!(RawPartial, write_offset)),
                    ("read", offset_of!(RawPartial, read)),
                    ("read_offset", offset_of!(RawPartial, read_offset)),
                ],
            ),
            SpecifiedStruct::of::<RawFunction<'static>>(
                "Function",
                vec![
                    ("name", offset_of!(RawFunction, name)),
                    ("origin", offset_of!(RawFunction, origin)),
                    ("flags", offset_of!(RawFunction, flags)),
                    ("reads", offset_of!(RawFunction, reads)),
                    ("writes", offset_of!(RawFunction, writes)),
                    ("partials", offset_of!(RawFunction, partials)),
                ],
            ),
            SpecifiedStruct::of::<RawReaction<'static>>(
                "Reaction",
                vec![
                    ("name", offset_of!(RawReaction, name)),
                    ("origin", offset_of!(RawReaction, origin)),
                    ("flags", offset_of!(RawReaction, flags)),
                    ("triggering_events", offset_of!(RawReaction, triggering_events)),
                    ("reads", offset_of!(RawReaction, reads)),
                    ("commit_sites", offset_of!(RawReaction, commit_sites)),
                ],
            ),
            SpecifiedStruct::of::<RawCommitSite>(
                "CommitSite",
                vec![
                    ("target", offset_of!(RawCommitSite, target)),
                    ("offset", offset_of!(RawCommitSite, offset)),
                    ("length", offset_of!(RawCommitSite, length)),
                    ("flags", offset_of!(RawCommitSite, flags)),
                    ("minimum_delay", offset_of!(RawCommitSite, minimum_delay)),
                ],
            ),
        ]
    }

    /// The frames, the commit queue and the array view (ABI §8).
    fn frames() -> Vec<SpecifiedStruct> {
        vec![
            SpecifiedStruct::of::<RawFunctionFrame>(
                "FunctionFrame",
                vec![
                    ("size", offset_of!(RawFunctionFrame, size)),
                    ("reads", offset_of!(RawFunctionFrame, reads)),
                    ("writes", offset_of!(RawFunctionFrame, writes)),
                    ("wanted", offset_of!(RawFunctionFrame, wanted)),
                    ("partials", offset_of!(RawFunctionFrame, partials)),
                    ("message", offset_of!(RawFunctionFrame, message)),
                ],
            ),
            SpecifiedStruct::of::<RawReactionFrame>(
                "ReactionFrame",
                vec![
                    ("size", offset_of!(RawReactionFrame, size)),
                    ("reads", offset_of!(RawReactionFrame, reads)),
                    ("commit_queue", offset_of!(RawReactionFrame, commit_queue)),
                    ("commit_queue_context", offset_of!(RawReactionFrame, commit_queue_context)),
                    ("message", offset_of!(RawReactionFrame, message)),
                ],
            ),
            SpecifiedStruct::of::<RawCommitQueue>("CommitQueue", vec![("size", offset_of!(RawCommitQueue, size)), ("commit", offset_of!(RawCommitQueue, commit))]),
            SpecifiedStruct::of::<RawArrayView>(
                "ArrayView",
                vec![
                    ("context", offset_of!(RawArrayView, context)),
                    ("element_count", offset_of!(RawArrayView, element_count)),
                    ("element_size", offset_of!(RawArrayView, element_size)),
                    ("read", offset_of!(RawArrayView, read)),
                ],
            ),
        ]
    }
}

/// One group of named constants of the specification, as the Rust constants have them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecifiedGroup {
    /// The group's name in the specification, such as `linkage_kind`.
    pub name: &'static str,
    /// Each constant's name and value.
    pub constants: Vec<(&'static str, u64)>,
}

/// Every group of constants of the specification, and the three named values that stand where an index or an element
/// is expected.
#[derive(Debug)]
pub struct SpecifiedConstants;

impl SpecifiedConstants {
    /// The eleven groups of ABI Parts I to III.
    pub fn groups() -> Vec<SpecifiedGroup> {
        let mut all = Self::leaf_and_status_groups();
        all.extend(Self::pin_groups());
        all.extend(Self::table_groups());
        all.push(Self::aspect_group());
        all.extend(Self::flag_groups());
        all
    }

    /// The named values: `GROUND`, `SESSION_DEFAULT`, `NO_LEAST_DELAY` and `WHOLE_ARRAY`.
    pub fn named_values() -> Vec<(&'static str, u64)> {
        vec![("GROUND", GROUND as u64), ("SESSION_DEFAULT", SESSION_DEFAULT as u64), ("NO_LEAST_DELAY", NO_LEAST_DELAY as u64), ("WHOLE_ARRAY", WHOLE_ARRAY)]
    }

    /// A group from its constants.
    fn group(name: &'static str, constants: Vec<(&'static str, u32)>) -> SpecifiedGroup {
        SpecifiedGroup { name, constants: constants.into_iter().map(|(constant, value)| (constant, value as u64)).collect() }
    }

    /// The leaves of a layout and the statuses of a call.
    fn leaf_and_status_groups() -> Vec<SpecifiedGroup> {
        vec![
            Self::group(
                "leaf",
                vec![
                    ("BOOL", leaf::BOOL), ("U8", leaf::U8), ("U16", leaf::U16), ("U32", leaf::U32), ("U64", leaf::U64), ("I8", leaf::I8),
                    ("I16", leaf::I16), ("I32", leaf::I32), ("I64", leaf::I64), ("F32", leaf::F32), ("F64", leaf::F64), ("TEXT", leaf::TEXT), ("TEXT_INDEX", leaf::TEXT_INDEX),
                ],
            ),
            Self::group("status", vec![("OK", status::OK), ("FAULT", status::FAULT), ("RESHAPE", status::RESHAPE), ("FINISH", status::FINISH)]),
        ]
    }

    /// The groups of the pin tables: the flags of a discrete pin and the linkage.
    fn pin_groups() -> Vec<SpecifiedGroup> {
        vec![
            Self::group(
                "discrete_pin_flag",
                vec![
                    ("UNTRACKED", discrete_pin_flag::UNTRACKED),
                    ("RECORD_STREAM", discrete_pin_flag::RECORD_STREAM),
                    ("RELAXED_LOOP_ALLOWED", discrete_pin_flag::RELAXED_LOOP_ALLOWED),
                    ("STRUCTURAL", discrete_pin_flag::STRUCTURAL),
                    ("WHERE_CONDITION", discrete_pin_flag::WHERE_CONDITION),
                ],
            ),
            Self::group(
                "linkage_kind",
                vec![
                    ("PRIVATE", linkage_kind::PRIVATE),
                    ("PORT", linkage_kind::PORT),
                    ("PARAMETER", linkage_kind::PARAMETER),
                    ("TEMPERATURE", linkage_kind::TEMPERATURE),
                    ("TEMPERATURE_GIVEN", linkage_kind::TEMPERATURE_GIVEN),
                    ("RESOLUTION", linkage_kind::RESOLUTION),
                    ("ANALYSIS_DC", linkage_kind::ANALYSIS_DC),
                    ("ANALYSIS_TRANSIENT", linkage_kind::ANALYSIS_TRANSIENT),
                    ("ANALYSIS_AC", linkage_kind::ANALYSIS_AC),
                    ("ANALYSIS_NOISE", linkage_kind::ANALYSIS_NOISE),
                    ("START", linkage_kind::START),
                    ("SETTLE", linkage_kind::SETTLE),
                    ("SESSION_PARAMETER", linkage_kind::SESSION_PARAMETER),
                    ("ANALYSIS_DC_SWEEP", linkage_kind::ANALYSIS_DC_SWEEP),
                ],
            ),
            Self::group("linkage_flag", vec![("OPTIONAL", linkage_flag::OPTIONAL)]),
        ]
    }

    /// The groups of the analog tables: the operators of a term, the interpolations of a delay and the kinds of a small-signal
    /// source.
    fn table_groups() -> Vec<SpecifiedGroup> {
        vec![
            Self::group(
                "term_operator",
                vec![("DIRECT", term_operator::DIRECT), ("TIME_DERIVATIVE", term_operator::TIME_DERIVATIVE), ("DELAY", term_operator::DELAY), ("CONVOLUTION", term_operator::CONVOLUTION), ("LAST_ACCEPTED", term_operator::LAST_ACCEPTED)],
            ),
            Self::group(
                "delay_interpolation",
                vec![("LINEAR", delay_interpolation::LINEAR), ("QUADRATIC", delay_interpolation::QUADRATIC), ("MIXED", delay_interpolation::MIXED)],
            ),
            Self::group(
                "small_signal_source_kind",
                vec![("NOISE", small_signal_source_kind::NOISE), ("STIMULUS", small_signal_source_kind::STIMULUS)],
            ),
        ]
    }

    /// The aspect group.
    fn aspect_group() -> SpecifiedGroup {
        Self::group(
            "aspect",
            vec![
                ("CONTINUOUS_PIN_VALUE", aspect::CONTINUOUS_PIN_VALUE),
                ("DISCRETE_PIN_VALUE", aspect::DISCRETE_PIN_VALUE),
                ("DISCRETE_PIN_PREVIOUS", aspect::DISCRETE_PIN_PREVIOUS),
                ("DISCRETE_PIN_CHANGED", aspect::DISCRETE_PIN_CHANGED),
                ("EVENT_PIN_FIRED", aspect::EVENT_PIN_FIRED),
                ("TERM_VALUE", aspect::TERM_VALUE),
                ("TERM_DELAY", aspect::TERM_DELAY),
                ("LIMIT_VALUE", aspect::LIMIT_VALUE),
                ("LIMIT_PREVIOUS", aspect::LIMIT_PREVIOUS),
                ("LIMIT_AGE", aspect::LIMIT_AGE),
                ("LIMIT_PROPOSED", aspect::LIMIT_PROPOSED),
                ("SMALL_SIGNAL_SOURCE_VALUE", aspect::SMALL_SIGNAL_SOURCE_VALUE),
                ("SMALL_SIGNAL_SOURCE_STRENGTH", aspect::SMALL_SIGNAL_SOURCE_STRENGTH),
                ("CROSSING_VALUE", aspect::CROSSING_VALUE),
                ("OPERATING_POINT_VARIABLE_VALUE", aspect::OPERATING_POINT_VARIABLE_VALUE),
                ("TRACE_RECORD", aspect::TRACE_RECORD),
                ("TIME", aspect::TIME),
                ("FREQUENCY", aspect::FREQUENCY),
                ("EQUILIBRIUM", aspect::EQUILIBRIUM),
                ("MINIMUM_CONDUCTANCE", aspect::MINIMUM_CONDUCTANCE),
                ("SOURCE_SCALE", aspect::SOURCE_SCALE),
                ("TICK", aspect::TICK),
                ("HORIZON", aspect::HORIZON),
                ("STEP_BOUND", aspect::STEP_BOUND),
                ("TERM_KERNEL_LAG", aspect::TERM_KERNEL_LAG),
                ("TERM_KERNEL_VALUE", aspect::TERM_KERNEL_VALUE),
                ("TERM_STEADY_GAIN", aspect::TERM_STEADY_GAIN),
                ("TERM_RESPONSE", aspect::TERM_RESPONSE),
                ("TERM_OUTPUT", aspect::TERM_OUTPUT),
            ],
        )
    }

    /// The flags of functions, reactions and commit sites.
    fn flag_groups() -> Vec<SpecifiedGroup> {
        vec![
            Self::group("function_flag", vec![("OWNS_LIMIT_CORRECTION", function_flag::OWNS_LIMIT_CORRECTION)]),
            Self::group("reaction_flag", vec![("IRREVERSIBLE", reaction_flag::IRREVERSIBLE)]),
            Self::group("commit_site_flag", vec![("REPLACES_PENDING", commit_site_flag::REPLACES_PENDING)]),
        ]
    }
}
