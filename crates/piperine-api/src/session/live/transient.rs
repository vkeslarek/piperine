//! The `LiveRun` methods of `session::transient`.

use crate::session::transient::CallTraces;
use crate::session::transient::CallSink;
use std::cell::RefCell;
use std::rc::Rc;
use piperine_solver::prelude::{AnalogError, HostHands, LiveReason, LiveStop, StepObserver};
use piperine_solver::protocol::SideObservation;
use crate::session::fourier_window::WindowTap;
use crate::session::live::LiveRun;
use crate::failure::Failure;
use crate::record::{Record, RecordDelivery, Streams};
use crate::record_file::RecordFile;
use crate::recorder::{SinkTap, Tap};
use crate::run_control::{Instant, SessionState, Stop, StopReason};
use crate::run_sink::{LentSink, RunSink};
use crate::run_timing::{StepClock, StepStamps};
use crate::session::transient::*;

impl LiveRun {
    /// One call: runs as far as `call` says, the records, the rows and the progress to `sink` and the records to the file of
    /// the run. An error is a run that did not come back.
    pub(in crate::session) fn advance(mut self, call: TransientCall, sink: &mut dyn RunSink) -> Result<CallReport, Failure> {
        let Some(lines) = self.lines.take() else { return self.step_through(call, sink) };
        let mut file = RecordFile::over(lines, sink);
        let mut report = self.step_through(call, &mut file)?;
        let written = file.finish();
        report.run.lines = Some(file.into_lines());
        // a run that failed keeps its own failure
        let is_stopped = matches!(report.end, CallEnd::Stopped(_));
        if let (true, Err(unwritten)) = (is_stopped, written) {
            report.end = CallEnd::Failed(unwritten);
        }
        Ok(report)
    }

    /// One call, its records to `sink` alone.
    pub(in crate::session) fn step_through(mut self, call: TransientCall, sink: &mut dyn RunSink) -> Result<CallReport, Failure> {
        let TransientCall { until, watched, streams, design, deny_warnings, verdict } = call;
        let mut host = LentSink::new(sink);
        self.external.watch(watched);
        let recorder = Rc::new(RefCell::new(self.recorder));
        let window = self.window.map(|window| Rc::new(RefCell::new(window)));
        let stamps = Rc::new(RefCell::new(StepStamps::default()));
        let broken = Rc::new(RefCell::new(None));
        let finish = Rc::new(RefCell::new(None));
        let mut records = host.clone();
        let delivery = Rc::new(RefCell::new(RecordDelivery {
            streams: streams.clone(),
            sink: &mut records,
            failure: Rc::clone(&broken),
            recorder: Some(Rc::clone(&recorder)),
            finished: Rc::default(),
            point: Rc::default(),
            decoded: Record::empty(),
            deny_warnings,
            external: self.external,
            verdict,
        }));
        delivery.borrow_mut().deliver_released()?;
        let tap = Tap(Rc::clone(&recorder));
        let observer: Box<dyn StepObserver> = match &window {
            Some(window) => Box::new(WindowTap { window: Rc::clone(window), next: tap }),
            None => Box::new(tap),
        };
        let clock = StepClock { observer, stamps: Rc::clone(&stamps) };
        let hands = HostHands {
            sink: Box::new(CallSink { delivery: Rc::clone(&delivery), finish: Rc::clone(&finish) }),
            observer: Box::new(SinkTap { next: Box::new(clock), recorder: Rc::clone(&recorder), sink: host.clone(), stop: self.stop }),
        };
        let ended = self.transient.advance(&until, hands);

        // the solver held the other handles; with them gone the run has what it lent again
        self.external = LiveRun::taken_back(delivery)?.external;
        self.recorder = LiveRun::taken_back(recorder)?;
        self.window = window.map(LiveRun::taken_back).transpose()?;
        let (stamps, broken, finish) = (LiveRun::taken_back(stamps)?, LiveRun::taken_back(broken)?, LiveRun::taken_back(finish)?);
        let traces = CallTraces { broken, finish, streams: &streams, design: &design };
        let (end, file_rows) = match self.call_end(ended, traces, &mut host) {
            Ok((stop, file_rows)) => (CallEnd::Stopped(stop), file_rows),
            Err(end) => (end, None),
        };
        Ok(CallReport { run: self, end, file_rows, stamps })
    }

    /// What was lent for a call, back with its one owner.
    pub(in crate::session) fn taken_back<T>(lent: Rc<RefCell<T>>) -> Result<T, Failure> {
        Rc::try_unwrap(lent).map(RefCell::into_inner).map_err(|_| Failure::Backend("what records the run is still held after the call".into()))
    }

    /// How a call `ended`, read with the `traces` it left; the last rows of a run that got to its end go to `host`.
    pub(in crate::session) fn call_end(&mut self, ended: Result<LiveStop, AnalogError>, traces: CallTraces<'_>, host: &mut LentSink<'_>) -> Result<(Stop, Option<u64>), CallEnd> {
        let CallTraces { broken, finish, streams, design } = traces;
        // a record that could not be decoded is a defect the run reports first: the records before it were delivered, none
        // after it was guessed
        if let Some(broken) = broken {
            return Err(CallEnd::Failed(broken));
        }
        let stop = ended.map_err(|error| {
            if matches!(error, AnalogError::Cancelled { .. }) && !self.transient.has_begun() {
                return CallEnd::NeverBegan;
            }
            let is_refusal = self.transient.failure().is_none();
            let failure = Failure::from_fault("transient", error, self.recorder.reached(), design);
            if is_refusal { CallEnd::Refused(failure) } else { CallEnd::Failed(failure) }
        })?;
        self.stopped(stop, finish, streams, host).map_err(CallEnd::Failed)
    }

    /// Takes note of where and why the call stopped; at the end of the run the last rows are made and handed on, and the
    /// number of rows of a table file written as the run went is given.
    pub(in crate::session) fn stopped(&mut self, stop: LiveStop, finish: Option<SideObservation>, streams: &Streams, host: &mut LentSink<'_>) -> Result<(Stop, Option<u64>), Failure> {
        if let Some(finish) = finish {
            self.finish = Some(LiveRun::decoded(&finish, streams)?);
        }
        let at = Instant { time: stop.at.time, microstep: stop.at.microstep };
        let is_over = matches!(stop.reason, LiveReason::End | LiveReason::Finish);
        let reason = match stop.reason {
            LiveReason::Wait { index, record } => StopReason::Wait { index, record: record.map(|record| self.waited(&record, streams)).transpose()? },
            LiveReason::Stop => StopReason::StopTime,
            LiveReason::Cancelled => StopReason::Cancelled,
            LiveReason::End if self.finish.is_none() => StopReason::StopTime,
            LiveReason::End | LiveReason::Finish => match &self.finish {
                Some(record) => StopReason::Finished { record: record.clone() },
                None => return Err(Failure::Backend(format!("the model finished the run at {:e} s and no `finish` record says so", at.time))),
            },
        };
        self.stop_moved = false;
        self.state = if is_over { SessionState::Finished(at) } else { SessionState::Suspended(at) };
        let mut file_rows = None;
        if is_over {
            file_rows = self.close_rows()?;
            self.recorder.hand_settled(host);
        }
        Ok((Stop { at, reason }, file_rows))
    }

    /// The record a wait fired on: an extern device's is stamped at the instant it comes due, as it is delivered.
    pub(in crate::session) fn waited(&mut self, observed: &SideObservation, streams: &Streams) -> Result<Record, Failure> {
        match self.external.first_on(&observed.path) {
            Some(record) => Ok(record),
            None => LiveRun::decoded(observed, streams),
        }
    }

    /// `observed` as a record, whether or not the run keeps its stream.
    pub(in crate::session) fn decoded(observed: &SideObservation, streams: &Streams) -> Result<Record, Failure> {
        streams.decode_any(observed).unwrap_or_else(|| Err(Failure::Backend(format!("the observation on `{}` is no record", observed.path))))
    }

    /// Makes the last rows of a run at its end. A run that stopped short of the tick of its stop has no table to give: how far
    /// it got is the last step the observer saw, which a design with no analog unknown reaches too. A model that wrote
    /// `finish` ended the run at that instant: it is the run's end, and the grid stops there.
    pub(in crate::session) fn close_rows(&mut self) -> Result<Option<u64>, Failure> {
        let stop = self.transient.stop();
        let finished = self.finish.as_ref().and_then(|record| record.time).map(|time| time.min(stop.seconds()));
        let end = finished.unwrap_or(stop.seconds());
        self.recorder.reaching(stop, finished);
        let reached = self.recorder.reached();
        if reached.is_none_or(|last| !stop.reaches(last, end)) {
            let at = reached.map_or_else(|| "no step".to_string(), |time| format!("the last step at {time:e}"));
            return Err(Failure::Backend(format!("the transient ended with {at}, before its stop at {end:e}")));
        }
        self.recorder.close()
    }
}
