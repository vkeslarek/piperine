//! `piperine abi-check`: a device library opened as a file and held to the device ABI, one line per check. `ConformanceReport` writes the lines.

use std::io::Write;

use piperine_abi_conformance::{CheckName, CheckOutcome, ConformanceLine, ConformanceSink};

/// Writes a conformance run as it goes: what a check judges before it starts, so that a library that ends the process is named by the last line, and how it
/// ended after it.
pub struct ConformanceReport<'a> {
    /// The stream the lines go to.
    pub out: &'a mut dyn Write,
}

impl ConformanceSink for ConformanceReport<'_> {
    fn starting(&mut self, check: CheckName<'_>) {
        let entry = check.entry.map(|entry| format!(" `{entry}`")).unwrap_or_default();
        // a closed output leaves nothing to tell; the command's exit code says the result
        let _ = write!(self.out, "§{} {}{entry}: ", check.section, check.device_type).and_then(|()| self.out.flush());
    }

    fn finished(&mut self, line: &ConformanceLine) {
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
