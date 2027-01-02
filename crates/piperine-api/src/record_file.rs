//! `RecordFile`: the file a run's records are written to as the solver delivers them, as JSON Lines in the layout of `JsonRecord`,
//! beside the host's own sink and kept nowhere in memory. A run in several calls writes one file: `RecordLines` lives as long as
//! the run, `RecordFile` as long as one call.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::failure::Failure;
use crate::json_record::JsonRecord;
use crate::record::Record;
use crate::run_control::Progress;
use crate::run_sink::RunSink;
use crate::table::TableCell;

/// The records file of a run, open as long as the run may go on: several calls append to it.
pub(crate) struct RecordLines {
    out: BufWriter<File>,
    path: PathBuf,
    /// The first failed write: nothing is written after it, and `write_out` reports it.
    error: Option<std::io::Error>,
}

impl RecordLines {
    /// Creates (or truncates) the file at `path`.
    pub(crate) fn create(path: &Path) -> Result<RecordLines, Failure> {
        let file = File::create(path).map_err(|error| Failure::Io { path: path.to_path_buf(), error })?;
        Ok(RecordLines { out: BufWriter::new(file), path: path.to_path_buf(), error: None })
    }

    /// Appends one record, unless a write failed before.
    fn append(&mut self, record: &Record) {
        if self.error.is_none()
            && let Err(error) = JsonRecord::write(record, &mut self.out)
        {
            self.error = Some(error);
        }
    }

    /// Writes out what is buffered; the failure of the first write that failed, whenever it happened.
    fn write_out(&mut self) -> Result<(), Failure> {
        if let Err(error) = self.out.flush() {
            self.error.get_or_insert(error);
        }
        match self.error.take() {
            Some(error) => Err(Failure::Io { path: self.path.clone(), error }),
            None => Ok(()),
        }
    }
}

/// A sink that appends each record to a file, then hands it to the sink of the host, for the length of one call.
pub(crate) struct RecordFile<'s> {
    /// The sink of the host, lent for the call.
    host: &'s mut dyn RunSink,
    /// The file, which outlives the call when the run does.
    lines: RecordLines,
}

impl<'s> RecordFile<'s> {
    /// Creates (or truncates) the file at `path`; the records go to it and to `host`.
    pub(crate) fn create(path: &Path, host: &'s mut dyn RunSink) -> Result<RecordFile<'s>, Failure> {
        Ok(RecordFile::over(RecordLines::create(path)?, host))
    }

    /// The records of one more call of a run go after those of `lines`, and to `host`.
    pub(crate) fn over(lines: RecordLines, host: &'s mut dyn RunSink) -> RecordFile<'s> {
        RecordFile { host, lines }
    }

    /// Writes out what is buffered; the failure of the first write that failed, whenever it happened.
    pub(crate) fn finish(&mut self) -> Result<(), Failure> {
        self.lines.write_out()
    }

    /// The file, for the next call of the run.
    pub(crate) fn into_lines(self) -> RecordLines {
        self.lines
    }
}

impl RunSink for RecordFile<'_> {
    /// Appends the record to the file and hands it to the host.
    fn record(&mut self, record: &Record) {
        self.lines.append(record);
        self.host.record(record);
    }

    /// Hands the columns to the host: the file holds records alone.
    fn columns(&mut self, columns: &[String]) {
        self.host.columns(columns);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::RecordField;
    use crate::run_sink::Unobserved;

    #[test]
    fn the_records_of_a_later_call_follow_those_of_the_first() {
        // HIII-05 AC 19: a run in two calls writes the file of the run in one
        let directory = tempfile::tempdir().expect("tmp");
        let record = |time: f64| Record { time: Some(time), point: None, microstep: 0, instance: "Top".into(), stream: "s".into(), fields: vec![("k".into(), RecordField::Integer(1))], iteration: None, analysis: None };
        let (whole, parts) = (directory.path().join("whole.jsonl"), directory.path().join("parts.jsonl"));
        let mut host = Unobserved;
        let mut file = RecordFile::create(&whole, &mut host).expect("the file");
        file.record(&record(1e-6));
        file.record(&record(2e-6));
        file.finish().expect("written");
        let mut first = RecordFile::create(&parts, &mut host).expect("the file");
        first.record(&record(1e-6));
        first.finish().expect("written");
        let lines = first.into_lines();
        assert_eq!(std::fs::read_to_string(&parts).expect("the file").lines().count(), 1, "a pause leaves the records so far in the file");
        let mut second = RecordFile::over(lines, &mut host);
        second.record(&record(2e-6));
        second.finish().expect("written");
        assert_eq!(std::fs::read(&parts).expect("the file"), std::fs::read(&whole).expect("the file"));
    }
}
