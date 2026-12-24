//! `piperine abi-check`: a device library opened as a file and held to the device ABI, one line per check. `AbiCheckCommand` opens the library through the
//! loader an external module meets and runs the checks of `piperine-abi-conformance`; `ConformanceReport` writes the lines and counts them.

use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};

use piperine_abi_conformance::{CheckName, CheckOutcome, ConformanceLine, ConformanceSink, LibraryConformance};
use piperine_transpile::{Cache, ExternalLibrary, Settings};

use crate::cli::Out;
use crate::exit::CliExit;

/// `piperine abi-check`: the library to check.
pub struct AbiCheckCommand {
    /// The file of the library.
    pub library: PathBuf,
}

impl AbiCheckCommand {
    /// Exit 0 when no check failed; exit 1 when one did, when the file cannot be opened as a device library (the file and the cause on standard error), and
    /// when nothing was checked: a library with no device type, or one no section of which could be seen. The file is named before it is opened, because opening it already runs its code.
    pub fn execute(&self, out: &Out, err: &mut dyn Write) -> CliExit {
        match self.attempt(&mut *out.borrow_mut()) {
            Ok(true) => CliExit::Done,
            Ok(false) => CliExit::Failed,
            Err(message) => {
                // a closed standard error leaves nothing to tell; the command fails either way
                let _ = writeln!(err, "error: {message}");
                CliExit::Failed
            }
        }
    }

    /// Opens the library and runs every check, writing to `out`; whether none failed, or why nothing was checked.
    fn attempt(&self, out: &mut dyn Write) -> Result<bool, String> {
        let unwritten = |error: std::io::Error| format!("cannot write to standard output: {error}");
        writeln!(out, "checking {}", self.library.display()).and_then(|()| out.flush()).map_err(unwritten)?;
        let library = Self::open(&self.library)?;
        let device_types = library.device_types();
        if device_types.is_empty() {
            return Err(format!("{}: the library has no device type, so there is nothing to check", self.library.display()));
        }
        let mut report = ConformanceReport { out, counts: OutcomeCounts::default() };
        let kept = LibraryConformance::of(device_types).run(&mut report);
        let counts = report.counts;
        writeln!(out, "{counts}").and_then(|()| out.flush()).map_err(unwritten)?;
        if !counts.judged_something() {
            return Err(format!("{}: no section of the device ABI could be seen, so nothing was checked", self.library.display()));
        }
        Ok(kept)
    }

    /// The library at `path`, opened through a copy in the user's cache and held to ABI §2.1, §11.3 and §11.5; otherwise the file and the cause.
    fn open(path: &Path) -> Result<ExternalLibrary, String> {
        let settings = Settings::from_environment().map_err(|error| error.to_string())?;
        let cache = Cache::bounded(&settings.cache, settings.limit).map_err(|error| error.to_string())?;
        ExternalLibrary::at(path, &cache).map_err(|cause| format!("{}: {cause}", path.display()))
    }
}

/// How many checks ended in each way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutcomeCounts {
    /// The sections kept.
    passed: usize,
    /// The sections broken.
    failed: usize,
    /// The sections that do not speak of the device.
    not_applicable: usize,
    /// The sections that could not be seen.
    not_exercised: usize,
}

impl OutcomeCounts {
    /// Counts `outcome`.
    fn count(&mut self, outcome: &CheckOutcome) {
        let counted = match outcome {
            CheckOutcome::Passed => &mut self.passed,
            CheckOutcome::Failed(_) => &mut self.failed,
            CheckOutcome::NotApplicable(_) => &mut self.not_applicable,
            CheckOutcome::NotExercised(_) => &mut self.not_exercised,
        };
        *counted += 1;
    }

    /// Whether some section was seen to be kept or to be broken.
    fn judged_something(&self) -> bool {
        self.passed + self.failed > 0
    }
}

impl fmt::Display for OutcomeCounts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} passed, {} failed, {} not applicable, {} not exercised", self.passed, self.failed, self.not_applicable, self.not_exercised)
    }
}

/// Writes a conformance run as it goes: what a check judges before it starts, so that a library that ends the process is named by the last line, and how it
/// ended after it.
pub struct ConformanceReport<'a> {
    /// The stream the lines go to.
    pub out: &'a mut dyn Write,
    /// The outcomes written so far.
    pub counts: OutcomeCounts,
}

impl ConformanceSink for ConformanceReport<'_> {
    fn starting(&mut self, check: CheckName<'_>) {
        let entry = check.entry.map(|entry| format!(" `{entry}`")).unwrap_or_default();
        // a closed output leaves nothing to tell; the command's exit code says the result
        let _ = write!(self.out, "§{} {}{entry}: ", check.section, check.device_type).and_then(|()| self.out.flush());
    }

    fn finished(&mut self, line: &ConformanceLine) {
        self.counts.count(&line.outcome);
        let outcome = match &line.outcome {
            CheckOutcome::Passed => "passed".to_string(),
            CheckOutcome::Failed(why) => format!("failed: {why}"),
            CheckOutcome::NotApplicable(why) => format!("not applicable: {why}"),
            CheckOutcome::NotExercised(why) => format!("not exercised: {why}"),
        };
        // as above
        let _ = writeln!(self.out, "{outcome}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An output that keeps what was written and how much of it had been flushed at each flush.
    #[derive(Default)]
    struct FlushedOutput {
        /// Everything written.
        written: Vec<u8>,
        /// The text written at each flush.
        flushed: Vec<String>,
    }

    impl Write for FlushedOutput {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.written.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.flushed.push(String::from_utf8_lossy(&self.written).into_owned());
            Ok(())
        }
    }

    /// The ways a check may end.
    struct EveryOutcome;

    impl EveryOutcome {
        /// Each outcome with the text its line ends in.
        fn with_text() -> [(CheckOutcome, &'static str); 4] {
            [
                (CheckOutcome::Passed, "passed"),
                (CheckOutcome::Failed("two calls differ".to_string()), "failed: two calls differ"),
                (CheckOutcome::NotApplicable("no reaction".to_string()), "not applicable: no reaction"),
                (CheckOutcome::NotExercised("every point faulted".to_string()), "not exercised: every point faulted"),
            ]
        }
    }

    #[test]
    fn a_check_is_named_and_flushed_before_it_starts() {
        // CONF-17 AC 3: the section, the device type and the entry are out before the library is called
        let mut out = FlushedOutput::default();
        let mut report = ConformanceReport { out: &mut out, counts: OutcomeCounts::default() };
        report.starting(CheckName { section: "8.4", device_type: "resistor", entry: Some("current") });
        assert_eq!(out.flushed, ["§8.4 resistor `current`: "]);
    }

    #[test]
    fn each_outcome_ends_its_line_and_is_counted() {
        // CONF-17 AC 2 and 6: a failure carries its cause, and what was not seen is never said to have passed
        for (outcome, text) in EveryOutcome::with_text() {
            let mut out = FlushedOutput::default();
            let mut report = ConformanceReport { out: &mut out, counts: OutcomeCounts::default() };
            report.starting(CheckName { section: "2.3", device_type: "resistor", entry: None });
            report.finished(&ConformanceLine { section: "2.3", device_type: "resistor".to_string(), entry: None, outcome });
            assert_eq!(String::from_utf8_lossy(&out.written), format!("§2.3 resistor: {text}\n"));
        }
        let mut counts = OutcomeCounts::default();
        for (outcome, _) in EveryOutcome::with_text() {
            counts.count(&outcome);
        }
        counts.count(&CheckOutcome::Passed);
        assert_eq!(counts.to_string(), "2 passed, 1 failed, 1 not applicable, 1 not exercised");
    }

    #[test]
    fn a_check_that_saw_no_section_judged_nothing() {
        // CONF-17 AC 6: what was not seen is never said to have passed
        for (outcome, _) in EveryOutcome::with_text() {
            let mut counts = OutcomeCounts::default();
            assert!(!counts.judged_something(), "a run with no check");
            counts.count(&outcome);
            assert_eq!(counts.judged_something(), matches!(outcome, CheckOutcome::Passed | CheckOutcome::Failed(_)), "{outcome:?}");
        }
    }
}
