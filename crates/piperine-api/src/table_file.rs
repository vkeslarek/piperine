//! `TableFile`: the file a run's table is written to as the run goes, in the CSV layout of `CsvTable`, kept nowhere in memory.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::csv_table::CsvTable;
use crate::failure::Failure;
use crate::table::{Table, TableCell};

/// An append-only, buffered CSV file: the header once, then one line per row, in the order the rows are made.
pub(crate) struct TableFile {
    out: BufWriter<File>,
    path: PathBuf,
    rows: u64,
}

impl TableFile {
    /// Creates (or truncates) the file at `path` and writes the header line of `columns`.
    pub(crate) fn create(path: &Path, columns: &[String]) -> Result<TableFile, Failure> {
        let file = File::create(path).map_err(|error| Failure::Io { path: path.to_path_buf(), error })?;
        let mut table = TableFile { out: BufWriter::new(file), path: path.to_path_buf(), rows: 0 };
        let header = CsvTable::write_header(columns, &mut table.out);
        header.map_err(|error| table.fault(error))?;
        Ok(table)
    }

    /// Writes a whole table to the file at `path`, as `CsvTable::write` lays it out, and gives its number of rows: the way an
    /// analysis that has no rows to stream is written.
    pub(crate) fn write_table(path: &Path, table: &Table) -> Result<u64, Failure> {
        let file = File::create(path).map_err(|error| Failure::Io { path: path.to_path_buf(), error })?;
        let mut out = BufWriter::new(file);
        CsvTable::write(table, &mut out).and_then(|()| out.flush()).map_err(|error| Failure::Io { path: path.to_path_buf(), error })?;
        Ok(table.rows.len() as u64)
    }

    /// Appends one data row.
    pub(crate) fn row(&mut self, cells: &[TableCell]) -> Result<(), Failure> {
        CsvTable::write_row(cells, &mut self.out).map_err(|error| self.fault(error))?;
        self.rows += 1;
        Ok(())
    }

    /// Writes out what is buffered and gives the number of rows the file holds (the header is not a row). The file stays open:
    /// a run that goes on after its stop appends to it.
    pub(crate) fn write_out(&mut self) -> Result<u64, Failure> {
        self.out.flush().map_err(|error| self.fault(error))?;
        Ok(self.rows)
    }

    /// A failed write as the failure that names the file.
    fn fault(&self, error: std::io::Error) -> Failure {
        Failure::Io { path: self.path.clone(), error }
    }
}
