//! An analysis at the last instant of a finished transient (§16.4 rule 2).

use super::Session;
use crate::failure::Failure;
use crate::request::RequestAnalysis;
use crate::run_control::SessionCall;
use crate::run_sink::RunSink;
use crate::table::Table;

impl Session {
    /// Runs `analysis` (`op`, `dc`, `ac` or `noise`) from the state the transient reached and gives its table; the transient,
    /// its table and its outcome stay as they were, whatever happened.
    pub fn analyze_here(&mut self, analysis: RequestAnalysis, sink: &mut dyn RunSink) -> Result<Table, Failure> {
        let _ = (analysis, sink);
        self.admit(SessionCall::AnalyzeHere)?;
        Err(SessionCall::AnalyzeHere.not_written("T24"))
    }
}
