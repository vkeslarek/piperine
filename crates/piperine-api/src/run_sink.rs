//! `RunSink`: what a host lends a run to observe it, for the length of one call, and `Unobserved`, the sink of a host
//! that observes nothing.

use crate::record::Record;

/// What a host lends a run to observe it: read only, and it never holds the session.
pub trait RunSink {
    /// One decoded record, as the solver delivers it. A sink that does not say what it does with a record drops it.
    fn record(&mut self, record: &Record) {
        let _ = record;
    }
}

/// A sink that observes nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unobserved;

impl RunSink for Unobserved {}
