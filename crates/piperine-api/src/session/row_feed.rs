//! `RowFeed`: the table of an analysis that is no transient as it is made, each row handed to the host's sink when it is
//! added. What a stopped or failed analysis made stays here for `Session::table`.

use crate::failure::Failure;
use crate::run_sink::RunSink;
use crate::table::{Table, TableCell};

/// The rows of one analysis, on their way to the table and to the sink.
pub(super) struct RowFeed<'s> {
    /// The columns and the rows so far.
    table: &'s mut Table,
    /// The sink of the host, which the solver's observations share.
    sink: Box<dyn RunSink + 's>,
    /// The first row that could not be read: no row is added after it.
    failure: Option<Failure>,
}

impl<'s> RowFeed<'s> {
    /// A feed that fills the empty `table` and hands its rows to `sink`.
    pub(super) fn new(table: &'s mut Table, sink: Box<dyn RunSink + 's>) -> RowFeed<'s> {
        RowFeed { table, sink, failure: None }
    }

    /// Takes the columns of `table`, which the sink is told, and hands on each of its rows.
    pub(super) fn give(&mut self, mut table: Table) {
        let rows = std::mem::take(&mut table.rows);
        self.sink.columns(&table.columns);
        *self.table = table;
        rows.into_iter().for_each(|row| self.push(row));
    }

    /// Adds `row` after the last and hands it to the sink.
    pub(super) fn push(&mut self, row: Vec<TableCell>) {
        if self.failure.is_some() {
            return;
        }
        self.sink.row(&row);
        self.table.rows.push(row);
    }

    /// [`RowFeed::push`] of a row that may not be read; [`RowFeed::finish`] says why.
    pub(super) fn push_read(&mut self, row: Result<Vec<TableCell>, Failure>) {
        match row {
            Ok(row) => self.push(row),
            Err(failure) => {
                self.failure.get_or_insert(failure);
            }
        }
    }

    /// The failure of the first row that could not be read.
    pub(super) fn finish(&mut self) -> Result<(), Failure> {
        self.failure.take().map_or(Ok(()), Err)
    }
}
