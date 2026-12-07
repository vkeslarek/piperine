//! The three pin tables and the linkage of ABI §4 and §5, and the shape that holds all the tables (ABI §3), in the
//! layout of the specification. Nothing reads them yet: they stand beside the present `Pin` and `RawShape` until
//! the raw layout flips.

use super::{Bytes, List, ShapeLayout, Str};
use super::{RawCrossing, RawFunction, RawLimit, RawOperatingPointVariable, RawReaction, RawSmallSignalSource, RawTerm, RawTrace};

/// The net a pin is on (ABI §5).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawLinkage {
    /// A `linkage_kind::*` constant.
    pub linkage_kind: u32,
    /// The connection number of a `PORT`; 0 under every other kind.
    pub port_position: u32,
    /// `linkage_flag::*` bits.
    pub flags: u32,
}

/// A continuous pin: one unknown of the circuit (ABI §4.1).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawContinuousPin<'a> {
    /// The pin's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
    /// The unit of the pin.
    pub unit: Str<'a>,
    /// The net the pin is on.
    pub linkage: RawLinkage,
    /// Bit n set: optional field n holds a value.
    pub present: u32,
    /// Optional 0: where Newton starts, and the hold of an operating point.
    pub hold_potential: f64,
    /// Optional 1: the absolute tolerance on a node.
    pub potential_tolerance: f64,
    /// Optional 2: the absolute tolerance on a branch unknown.
    pub flow_tolerance: f64,
}

/// A discrete pin: a net of bytes that change only at a microstep (ABI §4.2).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawDiscretePin<'a> {
    /// The pin's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
    /// The unit of the pin.
    pub unit: Str<'a>,
    /// The layout of the bytes the net holds.
    pub layout: ShapeLayout<'a>,
    /// The net the pin is on.
    pub linkage: RawLinkage,
    /// Bit n set: optional field n holds a value.
    pub present: u32,
    /// `discrete_pin_flag::*` bits.
    pub flags: u32,
    /// Optional 0: what the net holds when an analysis starts from initial values.
    pub initial_value: Bytes<'a>,
    /// Optional 1: the pin is an array of this many elements.
    pub element_count: u64,
}

/// An event pin: a net that holds no bytes and fires (ABI §4.3).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawEventPin<'a> {
    /// The pin's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
    /// The net the pin is on.
    pub linkage: RawLinkage,
}

/// The complete, immutable description of an instance, in the layout of ABI §3. It takes the name `Shape` has in the
/// specification when the raw layout flips and the present `RawShape` goes.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawShapeTables<'a> {
    /// The size of this descriptor in bytes.
    pub size: u32,
    /// The continuous pin table.
    pub continuous_pins: List<'a, RawContinuousPin<'a>>,
    /// The discrete pin table.
    pub discrete_pins: List<'a, RawDiscretePin<'a>>,
    /// The event pin table.
    pub event_pins: List<'a, RawEventPin<'a>>,
    /// The term table.
    pub terms: List<'a, RawTerm<'a>>,
    /// The limit table.
    pub limits: List<'a, RawLimit<'a>>,
    /// The small-signal source table.
    pub small_signal_sources: List<'a, RawSmallSignalSource<'a>>,
    /// The crossing table.
    pub crossings: List<'a, RawCrossing<'a>>,
    /// The operating-point variable table.
    pub operating_point_variables: List<'a, RawOperatingPointVariable<'a>>,
    /// The trace table.
    pub traces: List<'a, RawTrace<'a>>,
    /// The function table.
    pub functions: List<'a, RawFunction<'a>>,
    /// The reaction table.
    pub reactions: List<'a, RawReaction<'a>>,
}

