//! A transient a host writes to at times given before it starts, for the tests of scheduled writes.

use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_solver::prelude::{
    ActAt, AnalysisContext, CircuitInstance, HostHands, LiveAction, LiveOptions, LiveTransient, ParamValue, SetOutcome,
    SideObservation, Sink, StepObserver, StepView, TransientAnalysisOptions, TransientAnalysisResult, Until,
};
use piperine_solver::protocol::SinkInterest;

/// A transient with scheduled writes.
pub struct ScheduledRun;

/// A host that reads nothing as the run goes.
struct Unread;

impl Sink for Unread {
    fn observe(&mut self, _: &SideObservation) {}

    /// Nothing, so the run is one a fused circuit takes too.
    fn interest(&self) -> SinkInterest {
        SinkInterest::Selected { nets: Vec::new(), streams: Vec::new(), traces: false, commits: false }
    }
}

impl StepObserver for Unread {
    fn step(&mut self, _: &StepView<'_>) {}
}

impl ScheduledRun {
    /// The write of `value` to the param `param` of the instance at `path`.
    pub fn set(path: &str, param: &str, value: ParamValue) -> LiveAction {
        LiveAction::Set { path: path.to_string(), param: param.to_string(), value }
    }

    /// The write of `value` to the discrete net `net`.
    pub fn write(net: &str, value: ParamValue) -> LiveAction {
        LiveAction::Write { net: net.to_string(), value }
    }

    /// Runs `circuit` to the stop of `options` with each action of `writes` done at its time, and gives the circuit
    /// back with the result; a refused action is the run's error.
    pub fn run(
        circuit: CircuitInstance,
        options: TransientAnalysisOptions,
        writes: Vec<(f64, LiveAction)>,
    ) -> (Result<TransientAnalysisResult, AnalogError>, CircuitInstance) {
        let mut live = match LiveTransient::new(circuit, LiveOptions { options, context: AnalysisContext::default() }) {
            Ok(live) => live,
            Err(error) => panic!("the analysis starts: {error}"),
        };
        let ran = Self::drive(&mut live, writes);
        let (result, circuit) = live.close();
        (ran.and(result), circuit)
    }

    /// Gives `live` its writes and runs it to its stop.
    fn drive(live: &mut LiveTransient, writes: Vec<(f64, LiveAction)>) -> Result<(), AnalogError> {
        for (time, action) in writes {
            if let SetOutcome::Refused { reason } = live.act(&action, ActAt::Time(time))? {
                return Err(AnalogError::simple(SolverDomain::Transient, reason));
            }
        }
        let hands = HostHands { sink: Box::new(Unread), observer: Box::new(Unread) };
        live.advance(&Until { waits: Vec::new(), stop: None }, hands).map(|_| ())
    }
}
