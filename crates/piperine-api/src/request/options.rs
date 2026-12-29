//! The session options of a run, read for every analysis.

use std::path::PathBuf;

use piperine_digital_solver::landing::TimePointRule;
use piperine_plan::{FusionChoice, FusionModeRequest};

use crate::cancel::CancelToken;

/// The session options of a run, read for every analysis: ngspice's `.options` names,
/// lowercase. `None` leaves the solver's own default, so a run that gives none runs as it did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RequestOptions {
    /// The relative tolerance of a Newton iterate and of a step's error.
    pub reltol: Option<f64>,
    /// The absolute tolerance of a flow, amperes.
    pub abstol: Option<f64>,
    /// The absolute tolerance of a potential, volts.
    pub vntol: Option<f64>,
    /// The factor on the local truncation error a transient accepts.
    pub trtol: Option<f64>,
    /// The temperature of the run in degrees Celsius.
    pub temp: Option<f64>,
    /// The session's tick length in seconds.
    pub resolution: Option<f64>,
    /// The bound on the rounds of an operating point.
    pub maxrounds: Option<u32>,
    /// The bound on the microsteps of one instant.
    pub maxmicro: Option<u32>,
    /// The budget of attempts a transient may make before it fails; the solver's 2,000,000 when
    /// not given.
    pub max_steps: Option<u32>,
    /// How many threads evaluate the analog devices of a run; `None` is one, as for a point of a batch
    /// (`RunSpec::point`). The results are the same bits for any number.
    pub threads: Option<u32>,
    /// Crossing time tolerance in seconds: the `ttol` of a `cross` that writes none (§17.3 rule 2).
    pub ttol: Option<f64>,
    /// Smallest step of a transient in seconds (Appendix C.2.1).
    pub dt_min: Option<f64>,
    /// Whether a transient is fast (§17.2); `true` without a `fast_step` takes the stop time divided by 1000.
    pub fast: Option<bool>,
    /// The fast step of a transient in seconds (§17.2): the shortest time whose detail the run keeps. A run that gives
    /// it is fast.
    pub fast_step: Option<f64>,
    /// The node values that seed the first Newton iterate of an operating point: a path and a
    /// value each, in the order given.
    pub nodeset: Vec<(String, f64)>,
    /// The session parameters a design reads with `simparam("name")`, in the order given: a name
    /// and a value each (the key `simparam`, the flag `--simparam`).
    pub session_parameters: Vec<(String, f64)>,
    /// Which scheduled instants the digital engine lands the analog step on. A host's choice of
    /// the solver's reference mode (`Declared`): no run key, no flag names it, so a run table never
    /// gives it and it stays `None` (the solver's `Observable`).
    pub time_point_rule: Option<TimePointRule>,
    /// Whether the run places each fused domain as one device (design.md §8.6). A host field, as `time_point_rule` is:
    /// no run key, no flag names it. `None` fuses unless a reason of `FusionDecision` holds; `FusionChoice::Members`
    /// places every instance as its own device, the way out of a refusal only an unfused run accepts.
    pub fusion: Option<FusionChoice>,
    /// The mode of every fused domain (design.md §9, spec DP-P6 AC 2): `Chosen`, each domain's own by its `ModeRule`, or
    /// `Full` or `Tracked` forced on every domain. A host field, as `fusion` is: no run key, no flag names it. `None` is
    /// `Chosen`. A run that is not fused has no domain and ignores it.
    pub fusion_mode: Option<FusionModeRequest>,
    /// A file the run's table is written to as the run goes, in the layout of `--csv`: each row is appended as it is made and
    /// a transient keeps none of them in memory (a table with a column of composite values is written when the run ends).
    /// A host field: no run key, no flag names it, so a run table never gives it. Not with a plot.
    pub table_file: Option<PathBuf>,
    /// A file the run's records are appended to as the solver delivers them, as JSON Lines in the layout of `--records`;
    /// the host's own sink receives them too. A host field, as `table_file` is.
    pub record_file: Option<PathBuf>,
    /// The token another thread cancels to end the run with `Failure::Cancelled`: a transient stops after the step it is
    /// accepting, any other analysis between two solves. A host field: no run key, no flag names it, so a run table never gives it.
    pub cancel: Option<CancelToken>,
}

impl RequestOptions {
    /// The share of the stop time that is the fast step of a run that says `fast` and no step.
    const FAST_STEPS_TO_THE_STOP: f64 = 1000.0;

    /// The fast step of a transient that ends at `stop`: the one given, else for a `fast` run the stop time divided by
    /// 1000; `None` for a normal run.
    pub(crate) fn fast_step_for(&self, stop: f64) -> Option<f64> {
        self.fast_step.or_else(|| (self.fast == Some(true)).then(|| stop / Self::FAST_STEPS_TO_THE_STOP))
    }
}
