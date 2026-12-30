//! `RunSink`: what a host lends a run to observe it, for the length of one call, and `Unobserved`, the sink of a host
//! that observes nothing. `LentSink` lends the one sink of a call to the two halves of the solver's side: the observations and
//! the steps.

use std::cell::RefCell;
use std::rc::Rc;

use crate::record::Record;
use crate::run_control::Progress;
use crate::table::TableCell;

/// What a host lends a run to observe it: read only, and it never holds the session.
pub trait RunSink {
    /// One decoded record, as the solver delivers it. A sink that does not say what it does with a record drops it.
    fn record(&mut self, record: &Record) {
        let _ = record;
    }

    /// The columns of the run's table, told once before its first row. A run stopped inside its operating point has given no
    /// row and begins again, so it tells them again.
    fn columns(&mut self, columns: &[String]) {
        let _ = columns;
    }

    /// One row of the run's table, once no later change can reach it: the rows a sink gets are those of the table, in
    /// order. An analysis with points (`dc`, `ac`, `noise`, `sp`, `transient`) hands each row as it is made; `op`, `tf`,
    /// `pz`, `sens` and `pss` (whose orbit is whole once it is found) hand theirs when they end. A run stopped by its
    /// `CancelToken` keeps the rows it made: a transient is suspended and goes on once the token is reset; any other
    /// analysis with points ends at the point it was at.
    fn row(&mut self, row: &[TableCell]) {
        let _ = row;
    }

    /// One accepted step of a transient: where it is, its stop and how many steps it took.
    fn progress(&mut self, progress: &Progress) {
        let _ = progress;
    }
}

/// A sink that observes nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unobserved;

impl RunSink for Unobserved {}

/// The sink of a host lent to several readers of one call: the solver hands its observations to one box and its accepted
/// steps to another, and both reach the host. It lives for the call, and only one of its holders is called at a time.
#[derive(Clone)]
pub(crate) struct LentSink<'s>(Rc<RefCell<&'s mut dyn RunSink>>);

impl<'s> LentSink<'s> {
    /// `sink`, to be held by several.
    pub(crate) fn new(sink: &'s mut dyn RunSink) -> LentSink<'s> {
        LentSink(Rc::new(RefCell::new(sink)))
    }
}

impl RunSink for LentSink<'_> {
    fn record(&mut self, record: &Record) {
        self.0.borrow_mut().record(record);
    }

    fn columns(&mut self, columns: &[String]) {
        self.0.borrow_mut().columns(columns);
    }

    fn row(&mut self, row: &[TableCell]) {
        self.0.borrow_mut().row(row);
    }

    fn progress(&mut self, progress: &Progress) {
        self.0.borrow_mut().progress(progress);
    }
}
