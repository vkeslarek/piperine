//! The six analog tables of ABI §6, in the layout of the specification.

use super::{ShapeLayout, Str};

// listing analog_tables
/// A term: a value added to the equation of one unknown and subtracted from another's (ABI §6.1).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawTerm<'a> {
    /// The term's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
    /// A `term_operator::*` constant.
    pub operator: u32,
    /// A continuous pin, or `GROUND`.
    pub positive: u32,
    /// A continuous pin, or `GROUND`.
    pub negative: u32,
    /// A discrete pin holding a real at byte 0, or `SESSION_DEFAULT`.
    pub state_tolerance: u32,
    /// A discrete pin holding a real at byte 0, or `SESSION_DEFAULT`.
    pub maximum_delay: u32,
    /// The relative tolerance of the compaction of a `CONVOLUTION` term's history: a discrete pin holding a real at
    /// byte 0, or `SESSION_DEFAULT` (ABI §6.1.1).
    pub compaction_relative_tolerance: u32,
    /// The absolute tolerance of the compaction of a `CONVOLUTION` term's history: a discrete pin holding a real at
    /// byte 0, or `SESSION_DEFAULT` (ABI §6.1.1).
    pub compaction_absolute_tolerance: u32,
    /// How a `DELAY` term reads its history between accepted points: a `delay_interpolation::*` constant (ABI §6.1). Every
    /// other operator writes `LINEAR`.
    pub interpolation: u32,
}

/// A limit: a value held between Newton iterations (ABI §6.2).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawLimit<'a> {
    /// The limit's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
}

/// A small-signal source: read as zero in every solve, injected by its own analysis (ABI §6.3).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawSmallSignalSource<'a> {
    /// The source's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
    /// A `small_signal_source_kind::*` constant.
    pub small_signal_source_kind: u32,
}

/// A crossing: a real value whose rise through zero fires an event (ABI §6.4).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawCrossing<'a> {
    /// The crossing's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
    /// An index into `event_pins`.
    pub event_pin: u32,
    /// A discrete pin holding a real at byte 0, or `SESSION_DEFAULT`.
    pub time_tolerance: u32,
    /// A discrete pin holding a real at byte 0, or `SESSION_DEFAULT`.
    pub value_tolerance: u32,
}

/// An operating-point variable: a value the host reads by name at each accepted solution (ABI §6.5).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawOperatingPointVariable<'a> {
    /// The variable's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
    /// The layout of the value.
    pub layout: ShapeLayout<'a>,
}

/// A trace: records of evaluations, not of solutions (ABI §6.6).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawTrace<'a> {
    /// The trace's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
    /// The layout of a record.
    pub layout: ShapeLayout<'a>,
}
// end listing
