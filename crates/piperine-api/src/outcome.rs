//! `RunOutcome`: what a run gives beside its table, one section for each kind of report, read by `Session::outcome`.

use crate::fourier::FourierTable;
use crate::fusion::FusionRunReport;
use crate::gradients::Gradients;
use crate::noise::NoiseReport;
use crate::run_timing::RunTiming;
use crate::statistics::{FastReport, TransientStatistics};

/// What a run gives beside its rows. Before the run it holds the fusion report alone, which the open of the session decides.
#[derive(Debug, Clone)]
pub struct RunOutcome {
    /// The densities, totals and groups of a `noise` run; `None` for any other analysis.
    pub noise: Option<NoiseReport>,
    /// One table for each printed analog signal of a run with the key `fourier`, in print order; empty without it.
    pub fourier: Vec<FourierTable>,
    /// How the steps of a transient were spent; `None` for any other analysis.
    pub statistics: Option<TransientStatistics>,
    /// How long the setup, the steps and the teardown of a transient took; `None` for any other analysis.
    pub timing: Option<RunTiming>,
    /// Whether the run is fused, every reason it is not, and the report of the design's fusion plan: its domains and each
    /// instance left out with its reason.
    pub fusion: FusionRunReport,
    /// The derivatives of a run with the key `gradients`; `None` without it.
    pub gradients: Option<Gradients>,
    /// What a fast transient did not check; `None` for any other run.
    pub fast: Option<FastReport>,
}

impl RunOutcome {
    /// The outcome of a session opened and not yet run.
    pub(crate) fn opened(fusion: FusionRunReport) -> RunOutcome {
        RunOutcome { noise: None, fourier: Vec::new(), statistics: None, timing: None, fusion, gradients: None, fast: None }
    }

    /// The Fourier table of the column `signal`, by the name the run's table gives it.
    pub fn fourier_of(&self, signal: &str) -> Option<&FourierTable> {
        self.fourier.iter().find(|table| table.signal == signal)
    }
}
