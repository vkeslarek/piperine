//! `RecordFile`: the file a run's records are written to as the solver delivers them, as JSON Lines in the layout of `JsonRecord`,
//! beside the host's own sink and kept nowhere in memory.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::failure::Failure;
use crate::json_record::JsonRecord;
use crate::record::Record;
use crate::run_control::Progress;
use crate::run_sink::RunSink;
use crate::table::TableCell;

/// A sink that appends each record to a file, then hands it to the sink of the host.
pub(crate) struct RecordFile<'s> {
    /// The sink of the host, lent for the run.
    host: &'s mut dyn RunSink,
    out: BufWriter<File>,
    path: PathBuf,
    /// The first failed write: later records are still handed to the host, and the run reports it at its end.
    error: Option<std::io::Error>,
}

impl<'s> RecordFile<'s> {
    /// Creates (or truncates) the file at `path`; the records go to it and to `host`.
    pub(crate) fn create(path: &Path, host: &'s mut dyn RunSink) -> Result<RecordFile<'s>, Failure> {
        let file = File::create(path).map_err(|error| Failure::Io { path: path.to_path_buf(), error })?;
        Ok(RecordFile { host, out: BufWriter::new(file), path: path.to_path_buf(), error: None })
    }

    /// Writes out what is buffered; the failure of the first write that failed, whenever it happened.
    pub(crate) fn finish(&mut self) -> Result<(), Failure> {
        if let Err(error) = self.out.flush() {
            self.error.get_or_insert(error);
        }
        match self.error.take() {
            Some(error) => Err(Failure::Io { path: self.path.clone(), error }),
            None => Ok(()),
        }
    }
}

impl RunSink for RecordFile<'_> {
    /// Appends the record to the file, unless a write failed before, and hands it to the host.
    fn record(&mut self, record: &Record) {
        if self.error.is_none() {
            if let Err(error) = JsonRecord::write(record, &mut self.out) {
                self.error = Some(error);
            }
        }
        self.host.record(record);
    }

    /// Hands the row to the host: the file holds records alone.
    fn row(&mut self, row: &[TableCell]) {
        self.host.row(row);
    }

    /// Hands the progress to the host.
    fn progress(&mut self, progress: &Progress) {
        self.host.progress(progress);
    }
}
