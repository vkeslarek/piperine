//! The restarts of the firmware: their causes and their records.
//!
//! A restart stops the firmware's thread, releases every pad, replaces every output still to come, writes a record on
//! `reset`, and runs the firmware again from its entry; while the supply is under its brown-out level it waits first. The
//! `static` values of the library keep what they held, where a chip initialises them: the record says so.

use piperine_abi::layout::TextLeaf;

/// The bytes of the text `cause` of a record of `reset`.
pub const CAUSE_BYTES: usize = 16;

/// The bytes of the text `statics` of a record of `reset`.
pub const STATICS_BYTES: usize = 8;

/// Why the firmware was started again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetCause {
    /// The watchdog was not fed.
    Watchdog,
    /// The supply came back from under its brown-out level.
    BrownOut,
}

impl ResetCause {
    /// The word of the record.
    pub fn name(self) -> &'static str {
        match self {
            ResetCause::Watchdog => "watchdog",
            ResetCause::BrownOut => "brown-out",
        }
    }
}

/// One record of the stream `reset`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResetRecord {
    /// The cause.
    pub cause: ResetCause,
    /// Whether the `static` values of the firmware were initialised again: only in a process of its own.
    pub cleared: bool,
}

impl ResetRecord {
    /// The record's bytes: `cause`, then `statics` (`kept` or `cleared`).
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = TextLeaf::written(self.cause.name(), CAUSE_BYTES);
        bytes.extend(TextLeaf::written(if self.cleared { "cleared" } else { "kept" }, STATICS_BYTES));
        bytes
    }
}
