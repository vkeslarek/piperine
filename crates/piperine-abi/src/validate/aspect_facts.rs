//! What ABI §7.1 says of each aspect: whether it is defined, which table it indexes, whether it takes an element,
//! and the bytes it carries.

use crate::raw::{RawShape, ShapeField, ShapeLayout, aspect, leaf, small_signal_source_kind};

/// The ten tables an aspect can index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AspectTable {
    /// `continuous_pins`.
    ContinuousPins,
    /// `discrete_pins`.
    DiscretePins,
    /// `event_pins`.
    EventPins,
    /// `terms`.
    Terms,
    /// `limits`.
    Limits,
    /// `small_signal_sources`.
    SmallSignalSources,
    /// `crossings`.
    Crossings,
    /// `operating_point_variables`.
    OperatingPointVariables,
    /// `traces`.
    Traces,
}

impl AspectTable {
    /// The number of rows the table has in `shape`.
    pub(crate) fn length(self, shape: &RawShape<'_>) -> usize {
        match self {
            AspectTable::ContinuousPins => shape.continuous_pins.len(),
            AspectTable::DiscretePins => shape.discrete_pins.len(),
            AspectTable::EventPins => shape.event_pins.len(),
            AspectTable::Terms => shape.terms.len(),
            AspectTable::Limits => shape.limits.len(),
            AspectTable::SmallSignalSources => shape.small_signal_sources.len(),
            AspectTable::Crossings => shape.crossings.len(),
            AspectTable::OperatingPointVariables => shape.operating_point_variables.len(),
            AspectTable::Traces => shape.traces.len(),
        }
    }
}

/// The bytes a read or a write carries, as far as a check needs them.
#[derive(Clone, Copy, Debug)]
pub(crate) enum AspectBytes<'s> {
    /// One real, at byte 0.
    Real,
    /// Two reals, at bytes 0 and 8.
    TwoReals,
    /// The bytes of a layout.
    Layout(&'s ShapeLayout<'s>),
    /// Bytes that start no real: a flag, a tick, or the view of a whole array.
    NoReal,
}

impl AspectBytes<'_> {
    /// Whether a real starts at byte `at`.
    pub(crate) fn real_at(self, at: u32) -> bool {
        match self {
            AspectBytes::Real => at == 0,
            AspectBytes::TwoReals => at == 0 || at == 8,
            AspectBytes::NoReal => false,
            AspectBytes::Layout(layout) => layout.fields.iter().any(|field| Self::field_has_real_at(field, at)),
        }
    }

    /// Where the floating-point values of the bytes start, each with its width in bytes, inside one value of
    /// `stride` bytes; a write of more bytes repeats them every `stride` (an array).
    pub(crate) fn floats(self) -> (Option<u32>, Vec<(u32, u32)>) {
        match self {
            AspectBytes::Real => (None, vec![(0, 8)]),
            AspectBytes::TwoReals => (None, vec![(0, 8), (8, 8)]),
            AspectBytes::NoReal => (None, Vec::new()),
            AspectBytes::Layout(layout) => {
                let widths = layout.fields.iter().filter_map(|field| match field.leaf {
                    leaf::F64 => Some((field, 8)),
                    leaf::F32 => Some((field, 4)),
                    _ => None,
                });
                (Some(layout.size), widths.flat_map(|(field, width)| (0..field.count).map(move |at| (field.offset + at * width, width))).collect())
            }
        }
    }

    /// Whether `field` is a run of reals one of which starts at byte `at`.
    fn field_has_real_at(field: &ShapeField<'_>, at: u32) -> bool {
        field.leaf == leaf::F64 && at >= field.offset && (at - field.offset).is_multiple_of(8) && (at - field.offset) / 8 < field.count
    }
}

/// The facts of ABI §7.1, as functions of the aspect's number.
#[derive(Debug)]
pub(crate) struct AspectFacts;

impl AspectFacts {
    /// Whether `value` is a defined aspect.
    pub(crate) fn is_defined(value: u32) -> bool {
        (aspect::CONTINUOUS_PIN_VALUE..=aspect::TERM_OUTPUT).contains(&value)
    }

    /// The table the aspect indexes; none for the eight that index none.
    pub(crate) fn table(value: u32) -> Option<AspectTable> {
        match value {
            aspect::CONTINUOUS_PIN_VALUE => Some(AspectTable::ContinuousPins),
            aspect::DISCRETE_PIN_VALUE | aspect::DISCRETE_PIN_PREVIOUS | aspect::DISCRETE_PIN_CHANGED => Some(AspectTable::DiscretePins),
            aspect::EVENT_PIN_FIRED => Some(AspectTable::EventPins),
            aspect::TERM_VALUE | aspect::TERM_DELAY | aspect::TERM_KERNEL_LAG | aspect::TERM_KERNEL_VALUE | aspect::TERM_STEADY_GAIN | aspect::TERM_RESPONSE | aspect::TERM_OUTPUT => Some(AspectTable::Terms),
            aspect::LIMIT_VALUE | aspect::LIMIT_PREVIOUS | aspect::LIMIT_AGE | aspect::LIMIT_PROPOSED => Some(AspectTable::Limits),
            aspect::SMALL_SIGNAL_SOURCE_VALUE | aspect::SMALL_SIGNAL_SOURCE_STRENGTH => Some(AspectTable::SmallSignalSources),
            aspect::CROSSING_VALUE => Some(AspectTable::Crossings),
            aspect::OPERATING_POINT_VARIABLE_VALUE => Some(AspectTable::OperatingPointVariables),
            aspect::TRACE_RECORD => Some(AspectTable::Traces),
            _ => None,
        }
    }

    /// Whether the aspect is one of a discrete pin, the only ones that take an element.
    pub(crate) fn takes_element(value: u32) -> bool {
        Self::table(value) == Some(AspectTable::DiscretePins)
    }

    /// Whether the aspect is of a limit.
    pub(crate) fn is_of_limit(value: u32) -> bool {
        Self::table(value) == Some(AspectTable::Limits)
    }

    /// The bytes the aspect carries for entry `index` of its table, which the caller has checked is in range; a
    /// `WHOLE_ARRAY` read carries a view.
    pub(crate) fn bytes<'s>(shape: &'s RawShape<'s>, value: u32, index: u32, whole_array: bool) -> AspectBytes<'s> {
        match value {
            aspect::DISCRETE_PIN_VALUE | aspect::DISCRETE_PIN_PREVIOUS => Self::discrete_bytes(shape, index, whole_array),
            aspect::OPERATING_POINT_VARIABLE_VALUE => {
                shape.operating_point_variables.get(index as usize).map_or(AspectBytes::NoReal, |row| AspectBytes::Layout(&row.layout))
            }
            aspect::TRACE_RECORD => shape.traces.get(index as usize).map_or(AspectBytes::NoReal, |row| AspectBytes::Layout(&row.layout)),
            aspect::SMALL_SIGNAL_SOURCE_STRENGTH => Self::strength_bytes(shape, index),
            aspect::TERM_RESPONSE => AspectBytes::TwoReals,
            _ => Self::fixed_bytes(value),
        }
    }

    /// The bytes of a discrete pin's value or previous value.
    fn discrete_bytes<'s>(shape: &'s RawShape<'s>, index: u32, whole_array: bool) -> AspectBytes<'s> {
        match shape.discrete_pins.get(index as usize) {
            Some(pin) if !whole_array => AspectBytes::Layout(&pin.layout),
            _ => AspectBytes::NoReal,
        }
    }

    /// The bytes of a small-signal source's strength: a real for noise, two for a stimulus.
    fn strength_bytes<'s>(shape: &'s RawShape<'s>, index: u32) -> AspectBytes<'s> {
        match shape.small_signal_sources.get(index as usize).map(|row| row.small_signal_source_kind) {
            Some(small_signal_source_kind::STIMULUS) => AspectBytes::TwoReals,
            Some(_) => AspectBytes::Real,
            None => AspectBytes::NoReal,
        }
    }

    /// The bytes of an aspect whose size does not depend on the shape.
    fn fixed_bytes<'s>(value: u32) -> AspectBytes<'s> {
        match value {
            aspect::CONTINUOUS_PIN_VALUE
            | aspect::TERM_VALUE
            | aspect::TERM_DELAY
            | aspect::TERM_KERNEL_LAG
            | aspect::TERM_KERNEL_VALUE
            | aspect::TERM_STEADY_GAIN
            | aspect::TERM_OUTPUT
            | aspect::LIMIT_VALUE
            | aspect::LIMIT_PREVIOUS
            | aspect::LIMIT_PROPOSED
            | aspect::SMALL_SIGNAL_SOURCE_VALUE
            | aspect::CROSSING_VALUE
            | aspect::TIME
            | aspect::FREQUENCY
            | aspect::MINIMUM_CONDUCTANCE
            | aspect::SOURCE_SCALE
            | aspect::STEP_BOUND => AspectBytes::Real,
            _ => AspectBytes::NoReal,
        }
    }
}
