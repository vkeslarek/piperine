//! What a host says and hears when it runs a transient in pieces (`Session::run_until`): the instants, the states a session
//! goes through and the calls each one takes, what a run waits for, why a call ended, when an action takes effect, and how
//! far a run got.

use piperine_solver::prelude::Seconds;
use piperine_solver::prelude::CrossDirection;

use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::record::Record;

/// An instant of a run: a time and the microstep there (§5.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instant {
    /// Its time, seconds.
    pub time: f64,
    /// The last microstep run there.
    pub microstep: u32,
}

/// Where a session is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SessionState {
    /// Opened and not run.
    Ready,
    /// A transient stopped at this instant, before its stop: the next `run_until` goes on from there.
    Suspended(Instant),
    /// The run reached its stop, or the model finished it, at this instant. An analysis that is no transient is finished at
    /// time 0.
    Finished(Instant),
    /// The run failed: every later call gives that failure.
    Failed,
}

/// One thing `Session::run_until` waits for. A carrier is named by its path, in full or relative to the top.
#[derive(Debug, Clone, PartialEq)]
pub enum Wait {
    /// The carrier changes, as the model's `changed()` sees it: its initial value at time 0 is a change.
    Change(String),
    /// The `Bit` goes from false to true.
    Rise(String),
    /// The `Bit` goes from true to false.
    Fall(String),
    /// The carrier changes to this value; a carrier that already holds it does not fire.
    Equals(String, HostValue),
    /// A record is written to the stream of this name, by any instance.
    Record(String),
    /// This time comes, seconds.
    Time(f64),
    /// A potential crosses a level.
    Cross {
        /// The potential: `v(<node>)` or `v(<node>, <node>)`.
        probe: String,
        /// The level crossed.
        level: f64,
        /// The direction it is crossed in.
        direction: CrossDirection,
    },
}

/// Where a `Session::run_until` ended, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    /// The instant the session is at.
    pub at: Instant,
    /// Why the call ended there.
    pub reason: StopReason,
}

/// Why a `Session::run_until` ended.
#[derive(Debug, Clone, PartialEq)]
pub enum StopReason {
    /// A wait fired.
    Wait {
        /// Its place among the waits given: the first of the ones that fired there.
        index: usize,
        /// The record it waited for, when it waits for one.
        record: Option<Record>,
    },
    /// The stop given, or the run's own, was reached.
    StopTime,
    /// The model finished the run.
    Finished {
        /// The `sim` record whose `finish` is true.
        record: Record,
    },
    /// The run's `CancelToken` was cancelled: the run can go on once it is reset. One cancelled inside its operating point has
    /// not begun, and the session is `Ready` again.
    Cancelled,
}

/// When an action of the host takes effect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum At {
    /// Before the run.
    Start,
    /// Where the run is: before the run for a session that has not run, else the microstep after the instant it is at.
    Now,
    /// At microstep 0 of this time, seconds.
    Time(f64),
}

/// How far a transient got, at an accepted step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    /// The instant of the step.
    pub at: Instant,
    /// The stop of the run, seconds.
    pub stop: f64,
    /// The steps accepted since the run began.
    pub steps: u64,
}

/// A call of `Session` a state may refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SessionCall {
    /// `read`.
    Read,
    /// `subscribe`.
    Subscribe,
    /// `source`.
    Source,
    /// `forceable`.
    Forceable,
    /// `set`.
    Set,
    /// `drive`.
    Drive,
    /// `force`.
    Force,
    /// `release`.
    Release,
    /// `run_until`.
    RunUntil,
    /// `run`.
    Run,
    /// `continue_to`.
    ContinueTo,
    /// `analyze_here`.
    AnalyzeHere,
}

impl SessionCall {
    /// The method's name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            SessionCall::Read => "read",
            SessionCall::Subscribe => "subscribe",
            SessionCall::Source => "source",
            SessionCall::Forceable => "forceable",
            SessionCall::Set => "set",
            SessionCall::Drive => "drive",
            SessionCall::Force => "force",
            SessionCall::Release => "release",
            SessionCall::RunUntil => "run_until",
            SessionCall::Run => "run",
            SessionCall::ContinueTo => "continue_to",
            SessionCall::AnalyzeHere => "analyze_here",
        }
    }

    /// Whether the call acts on the running design: `set`, `drive`, `force`, `release`.
    fn is_action(self) -> bool {
        matches!(self, SessionCall::Set | SessionCall::Drive | SessionCall::Force | SessionCall::Release)
    }
}

/// What a state does not say of itself and a refusal needs.
#[derive(Debug, Clone, Default)]
pub(crate) struct RunPast {
    /// The analysis that ran is a transient.
    pub(crate) is_transient: bool,
    /// `continue_to` moved the stop since the run reached it.
    pub(crate) stop_moved: bool,
    /// The model finished the run: when, seconds.
    pub(crate) finish: Option<f64>,
    /// Something is still due at the last instant: an action given there, or a commit of the model's.
    pub(crate) still_due: bool,
    /// The failure the run ended with, as text.
    pub(crate) failure: Option<String>,
}

impl RunPast {
    /// Why nothing is done after the `finish` of the model.
    fn after_the_finish(&self) -> String {
        format!(": the model finished the run with a `finish` record at {}, and nothing goes on after it", Seconds(self.finish.unwrap_or_default()))
    }
}

impl SessionState {
    /// The state as a refusal names it.
    fn shown(self) -> String {
        match self {
            SessionState::Ready => "ready: it has not run".to_string(),
            SessionState::Suspended(at) => format!("suspended at {}, microstep {}", Seconds(at.time), at.microstep),
            SessionState::Finished(at) => format!("finished at {}", Seconds(at.time)),
            SessionState::Failed => "failed".to_string(),
        }
    }

    /// Refuses `call` when this state does not take it: `P0012` naming the call and the state, `E0805` for a subscription
    /// after the run began. The one place of every refusal by state; an `At` a state does not take is the action's own.
    pub(crate) fn refuse(self, call: SessionCall, past: &RunPast) -> Result<(), Failure> {
        let refused = |why: &str| Failure::Host { code: "P0012", message: format!("`{}` is not taken now: the session is {}{why}", call.name(), self.shown()) };
        match (self, call) {
            (SessionState::Failed, _) => {
                let failure = past.failure.as_deref().unwrap_or("the run failed");
                Err(refused(&format!(" ({failure})")))
            }
            (SessionState::Ready, SessionCall::ContinueTo | SessionCall::AnalyzeHere) => Err(refused("; run it to its stop first")),
            (SessionState::Ready, _) => Ok(()),
            (_, SessionCall::Subscribe) => Err(Failure::Host { code: "E0805", message: "the session has run: it cannot subscribe to a stream now".to_string() }),
            (_, SessionCall::Source | SessionCall::Forceable) => Err(refused("; this is said before the run")),
            (SessionState::Suspended(_), SessionCall::ContinueTo | SessionCall::AnalyzeHere) => Err(refused("; run it to its stop first")),
            (SessionState::Suspended(_), call) if past.finish.is_some() && call.is_action() => Err(refused(&past.after_the_finish())),
            (SessionState::Suspended(_), _) => Ok(()),
            (SessionState::Finished(_), SessionCall::Read) => Ok(()),
            (SessionState::Finished(_), call) if !past.is_transient => {
                let why = if call.is_action() || matches!(call, SessionCall::ContinueTo | SessionCall::AnalyzeHere) { ", and its analysis is no transient" } else { ": it has already run, open another" };
                Err(refused(why))
            }
            (SessionState::Finished(_), call) if past.finish.is_some() && (call.is_action() || matches!(call, SessionCall::ContinueTo | SessionCall::Run | SessionCall::RunUntil)) => {
                Err(refused(&past.after_the_finish()))
            }
            (SessionState::Finished(_), SessionCall::Run | SessionCall::RunUntil) if !past.stop_moved => Err(refused(": it has already run to its stop, and `continue_to` moves the stop")),
            (SessionState::Finished(_), SessionCall::AnalyzeHere) if past.still_due => {
                let way_out = if past.finish.is_some() { "" } else { "; move the stop with `continue_to` and run on for it to happen" };
                Err(refused(&format!(", where an action or a commit is still due{way_out}")))
            }
            (SessionState::Finished(_), _) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table of the calls each state takes (`design.md` of `host-iii`, "What each state takes").
    struct StateTable;

    impl StateTable {
        /// Every call.
        const CALLS: [SessionCall; 12] = [
            SessionCall::Read,
            SessionCall::Subscribe,
            SessionCall::Source,
            SessionCall::Forceable,
            SessionCall::Set,
            SessionCall::Drive,
            SessionCall::Force,
            SessionCall::Release,
            SessionCall::RunUntil,
            SessionCall::Run,
            SessionCall::ContinueTo,
            SessionCall::AnalyzeHere,
        ];

        /// The instant the states of the tests are at.
        const AT: Instant = Instant { time: 1e-6, microstep: 2 };

        /// The past of a transient.
        fn transient() -> RunPast {
            RunPast { is_transient: true, ..RunPast::default() }
        }

        /// The code of each call's refusal in `state`, in the order of `CALLS`; empty for a call that is taken.
        fn codes(state: SessionState, past: &RunPast) -> Vec<&'static str> {
            let code = |call: &SessionCall| match state.refuse(*call, past) {
                Ok(()) => "",
                Err(Failure::Host { code, message }) => {
                    assert!(code == "E0805" || message.contains(&format!("`{}`", call.name())), "the refusal names the call: {message}");
                    code
                }
                Err(other) => panic!("a refusal with a code, found {other}"),
            };
            Self::CALLS.iter().map(code).collect()
        }
    }

    #[test]
    fn each_state_refuses_the_calls_of_the_table() {
        const NO: &str = "P0012";
        let past = StateTable::transient();
        // read, subscribe, source, forceable, set, drive, force, release, run_until, run, continue_to, analyze_here
        assert_eq!(StateTable::codes(SessionState::Ready, &past), ["", "", "", "", "", "", "", "", "", "", NO, NO]);
        assert_eq!(StateTable::codes(SessionState::Suspended(StateTable::AT), &past), ["", "E0805", NO, NO, "", "", "", "", "", "", NO, NO]);
        assert_eq!(StateTable::codes(SessionState::Finished(StateTable::AT), &past), ["", "E0805", NO, NO, "", "", "", "", NO, NO, "", ""]);
        assert_eq!(StateTable::codes(SessionState::Failed, &past), [NO; 12]);
        let moved = RunPast { stop_moved: true, ..StateTable::transient() };
        assert_eq!(StateTable::codes(SessionState::Finished(StateTable::AT), &moved), ["", "E0805", NO, NO, "", "", "", "", "", "", "", ""]);
        let finished = RunPast { finish: Some(1e-6), ..StateTable::transient() };
        assert_eq!(StateTable::codes(SessionState::Finished(StateTable::AT), &finished), ["", "E0805", NO, NO, NO, NO, NO, NO, NO, NO, NO, ""]);
        // a wait told first: the next call still says that the run finished
        assert_eq!(StateTable::codes(SessionState::Suspended(StateTable::AT), &finished), ["", "E0805", NO, NO, NO, NO, NO, NO, "", "", NO, NO]);
        let due = RunPast { still_due: true, ..StateTable::transient() };
        assert_eq!(StateTable::codes(SessionState::Finished(StateTable::AT), &due), ["", "E0805", NO, NO, "", "", "", "", NO, NO, "", NO]);
        let no_transient = RunPast::default();
        assert_eq!(StateTable::codes(SessionState::Finished(Instant { time: 0.0, microstep: 0 }), &no_transient), ["", "E0805", NO, NO, NO, NO, NO, NO, NO, NO, NO, NO]);
    }

    #[test]
    fn a_refusal_names_the_failure_or_the_way_out() {
        let text = |state: SessionState, call: SessionCall, past: &RunPast| state.refuse(call, past).expect_err("refused").to_string();
        let failed = RunPast { failure: Some("E0503: singular".into()), ..StateTable::transient() };
        assert!(text(SessionState::Failed, SessionCall::Drive, &failed).contains("E0503: singular"));
        assert!(text(SessionState::Finished(StateTable::AT), SessionCall::RunUntil, &StateTable::transient()).contains("`continue_to`"));
        let finished = RunPast { finish: Some(1e-6), ..StateTable::transient() };
        assert!(text(SessionState::Finished(StateTable::AT), SessionCall::ContinueTo, &finished).contains("`finish`"));
        assert!(text(SessionState::Suspended(StateTable::AT), SessionCall::Drive, &finished).contains("`finish`"));
        let due = RunPast { still_due: true, ..StateTable::transient() };
        assert!(text(SessionState::Finished(StateTable::AT), SessionCall::AnalyzeHere, &due).contains("still due"));
        assert!(text(SessionState::Suspended(StateTable::AT), SessionCall::Source, &StateTable::transient()).contains("suspended at 1 us, microstep 2"));
    }
}
