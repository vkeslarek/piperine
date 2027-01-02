//! `LiveCsv`: the CSV of a run whose `csv` is `-`, on standard output a row at a time as the run hands them. A table
//! with composite values has one column per leaf, which only the whole table says: it is written at the end.

use std::io::{self, Write};

use piperine_api::{CsvTable, Table, TableCell};

/// How far the CSV got.
enum CsvProgress {
    /// No row yet.
    Nothing,
    /// The header, and each row as it came.
    Rows,
    /// The rows hold composite values: nothing until the whole table.
    Whole,
}

/// The CSV written as the run goes.
pub(crate) struct LiveCsv {
    /// Standard output.
    to: Box<dyn Write>,
    /// The columns the run told.
    columns: Vec<String>,
    /// What is written.
    written: CsvProgress,
    /// The first write that failed: nothing is written after it.
    closed: Option<io::Error>,
}

impl LiveCsv {
    /// A CSV to `to`.
    pub(crate) fn new(to: Box<dyn Write>) -> LiveCsv {
        LiveCsv { to, columns: Vec::new(), written: CsvProgress::Nothing, closed: None }
    }

    /// Takes the columns of the table.
    pub(crate) fn columns(&mut self, columns: &[String]) {
        self.columns = columns.to_vec();
    }

    /// Writes one row, after the header at the first.
    pub(crate) fn row(&mut self, row: &[TableCell]) {
        if self.closed.is_some() {
            return;
        }
        if let CsvProgress::Nothing = self.written
            && row.iter().any(|cell| matches!(cell, TableCell::Composite(_)))
        {
            self.written = CsvProgress::Whole;
        }
        let written = match self.written {
            CsvProgress::Whole => return,
            CsvProgress::Nothing => CsvTable::write_header(&self.columns, &mut self.to),
            CsvProgress::Rows => Ok(()),
        };
        self.written = CsvProgress::Rows;
        if let Err(error) = written.and_then(|()| CsvTable::write_row(row, &mut self.to)).and_then(|()| self.to.flush()) {
            self.closed = Some(error);
        }
    }

    /// Whether a write failed: the reader is gone, or the disk is full.
    pub(crate) fn is_closed(&self) -> bool {
        self.closed.is_some()
    }

    /// Writes what is left once the run is over, `table` being what it made: the whole table of composite values, the
    /// header of a run with no row. The error of a failed write, whenever it happened.
    pub(crate) fn finish(&mut self, table: &Table) -> io::Result<()> {
        if let Some(error) = self.closed.take() {
            return Err(error);
        }
        match self.written {
            CsvProgress::Whole => CsvTable::write(table, &mut self.to)?,
            CsvProgress::Nothing => CsvTable::write_header(&table.columns, &mut self.to)?,
            CsvProgress::Rows => {}
        }
        self.to.flush()
    }
}
