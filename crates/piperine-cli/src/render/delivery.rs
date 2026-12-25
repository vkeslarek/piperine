//! `Delivery`: the output of a `csv`, `records` or `raw` key sent where its path says, a file or standard output.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use piperine_api::{Failure, OutputDestination};

use crate::cli::Out;
use crate::commands::run::CommandRunStop;

/// Where the outputs of a run go.
pub(crate) struct Delivery<'a> {
    /// What a relative path is under.
    pub(crate) base: &'a Path,
    /// Standard output.
    pub(crate) standard: &'a Out,
}

impl Delivery<'_> {
    /// A stream for an output written as the run goes: the file at `path`, buffered, or standard output.
    pub(crate) fn stream(&self, path: &Path) -> Result<Box<dyn Write>, Failure> {
        Ok(match OutputDestination::read(path) {
            OutputDestination::StandardOutput => Box::new(SharedOutput(self.standard.clone())),
            OutputDestination::File(file) => Box::new(io::BufWriter::new(File::create(self.base.join(&file)).map_err(|error| Failure::Io { path: file, error })?)),
        })
    }

    /// Writes a whole output, replacing whatever file was there; `true` when `path` is a file, which the report then names.
    pub(crate) fn whole(&self, path: &Path, bytes: &[u8]) -> Result<bool, CommandRunStop> {
        match OutputDestination::read(path) {
            OutputDestination::StandardOutput => {
                let mut standard = self.standard.borrow_mut();
                standard.write_all(bytes)?;
                standard.flush()?;
                Ok(false)
            }
            OutputDestination::File(file) => {
                std::fs::write(self.base.join(&file), bytes).map_err(|error| Failure::Io { path: file, error })?;
                Ok(true)
            }
        }
    }
}

/// Standard output as a writer of its own.
struct SharedOutput(Out);

impl Write for SharedOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.borrow_mut().flush()
    }
}
