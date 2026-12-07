//! The three pin tables and the linkage of ABI §4 and §5.

use super::{Bytes, ShapeLayout, Str};

// listing pins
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
// end listing
