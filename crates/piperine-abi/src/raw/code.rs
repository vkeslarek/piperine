//! The code tables of ABI §7: reads, writes, partials, functions, reactions and commit sites, in the layout of the
//! specification.

use super::{List, Str};

// listing code
/// One read of a function or a reaction: one facet of one entry of one table (ABI §7.1).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawRead {
    /// An `aspect::*` constant.
    pub aspect: u32,
    /// The index in the aspect's table; 0 for an aspect with no table.
    pub index: u32,
    /// The element of an array, or `WHOLE_ARRAY`; 0 where the aspect takes none.
    pub element: u64,
}

/// One write of a function, or the target of a commit site.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawWrite {
    /// An `aspect::*` constant.
    pub aspect: u32,
    /// The index in the aspect's table; 0 for an aspect with no table.
    pub index: u32,
}

/// A declared partial: the derivative of a write's byte against a read's byte (ABI §7.4).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawPartial {
    /// The position of the write differentiated.
    pub write: u32,
    /// The byte of the write, the start of a real.
    pub write_offset: u32,
    /// The position of the read it is differentiated against.
    pub read: u32,
    /// The byte of the read, the start of a real.
    pub read_offset: u32,
}

/// A function of the shape (ABI §7).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawFunction<'a> {
    /// The function's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
    /// `function_flag::*` bits.
    pub flags: u32,
    /// What it reads.
    pub reads: List<'a, RawRead>,
    /// What it writes.
    pub writes: List<'a, RawWrite>,
    /// The derivatives it declares.
    pub partials: List<'a, RawPartial>,
}

/// A reaction of the shape (ABI §7).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawReaction<'a> {
    /// The reaction's name.
    pub name: Str<'a>,
    /// The source position.
    pub origin: Str<'a>,
    /// `reaction_flag::*` bits.
    pub flags: u32,
    /// The indices into `event_pins` of the events that trigger it.
    pub triggering_events: List<'a, u32>,
    /// What it reads.
    pub reads: List<'a, RawRead>,
    /// The sites it commits through.
    pub commit_sites: List<'a, RawCommitSite>,
}

/// A place a reaction commits through (ABI §7.5).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawCommitSite {
    /// The pin written: aspect `DISCRETE_PIN_VALUE` or `EVENT_PIN_FIRED`.
    pub target: RawWrite,
    /// The first byte commits through the site may write.
    pub offset: u32,
    /// The number of such bytes; an event pin has none.
    pub length: u32,
    /// `commit_site_flag::*` bits.
    pub flags: u32,
    /// A discrete pin holding a real at byte 0, the least delay of every commit through the site in seconds, or
    /// `NO_LEAST_DELAY` (ABI §7.5).
    pub minimum_delay: u32,
}
// end listing
