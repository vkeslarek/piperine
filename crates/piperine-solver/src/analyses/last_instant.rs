//! The analyses at the last instant of a transient (§16.4 rule 2): an operating point, a DC sweep, an AC sweep or a
//! noise run taken from the state the transient reached, which is put back after them.

use piperine_analog_solver::error::{AnalogError, SolverDomain};

use crate::analyses::ac::AcSweepAnalysisOptions;
use crate::analyses::noise::NoiseAnalysisOptions;
use crate::analyses::transient::{HostHands, LiveTransient};
use crate::circuit::result::{AcAnalysisResult, DcAnalysisResult, NoiseAnalysisResult, Result};

/// An analysis at the last instant of a transient.
pub enum InstantAnalysis {
    /// One more instant at the same time, solved as an equilibrium.
    OperatingPoint,
    /// A sweep of a param from the instant's discrete state.
    Dc {
        /// The path of the instance.
        path: String,
        /// The param swept.
        param: String,
        /// Its values, in order.
        points: Vec<f64>,
    },
    /// A small-signal sweep around the instant's solution.
    Ac(AcSweepAnalysisOptions),
    /// A noise run around the instant's solution.
    Noise(NoiseAnalysisOptions),
}

/// What an analysis at the last instant gives, by its kind.
pub enum InstantResult {
    /// The solution of the operating point.
    OperatingPoint(DcAnalysisResult),
    /// The solution at each point of the sweep.
    Dc(Vec<DcAnalysisResult>),
    /// The sweep over frequency.
    Ac(AcAnalysisResult),
    /// The noise over frequency.
    Noise(NoiseAnalysisResult),
}

impl LiveTransient {
    /// Runs `analysis` at the last instant of the run and puts the run back as it was, whether or not it succeeds.
    pub fn analyze(&mut self, _analysis: &InstantAnalysis, _hands: HostHands<'_>) -> Result<InstantResult> {
        Err(AnalogError::simple(SolverDomain::Transient, "`LiveTransient::analyze` is not written yet: host-iii T16 and T17 write it"))
    }
}
