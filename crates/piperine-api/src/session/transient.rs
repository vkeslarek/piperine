//! The transient, one call at a time: `LiveRun` is what it keeps between two calls of the host, and `LiveRun::advance` one
//! call, which records it step by step. A run made in one call and one made in many take this one path.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use piperine_ir::Ir;
use piperine_solver::prelude::{AnalogError, HostHands, LiveOptions, LiveReason, LiveStop, LiveTransient, Policy, StepObserver, Until};
use piperine_solver::protocol::{RecordGradient, SideObservation, Sink, SinkInterest};

use super::Session;
use super::fourier_window::{FourierWindow, WindowTap};
use super::live::LiveRun;
use crate::external_records::{ExternalDelivery, ExternalRecords};
use crate::failure::Failure;
use crate::gradients::{GradientColumns, GradientRows};
use crate::probe::{Column, Probe};
use crate::record::{Record, RecordDelivery, Streams};
use crate::record_file::{RecordFile, RecordLines};
use crate::recorder::{Recorder, SinkTap, Tap};
use crate::request::RequestAnalysis;
use crate::run_control::{Instant, SessionState, Stop, StopReason};
use crate::run_sink::{LentSink, RunSink};
use crate::run_timing::{StepClock, StepStamps};
use crate::verdict::RunVerdict;

/// What the session gives one call of its transient.
pub(super) struct TransientCall {
    /// How far it runs.
    pub(super) until: Until,
    /// The extern streams its waits name.
    pub(super) watched: ExternalRecords,
    /// The record streams of the design.
    pub(super) streams: Arc<Streams>,
    /// The design, which a fault names its model by.
    pub(super) design: Arc<Ir>,
    /// Whether a warning of the run fails it.
    pub(super) deny_warnings: bool,
    /// The verdict of the run so far, which the call adds to.
    pub(super) verdict: RunVerdict,
}

/// How one call ended.
pub(super) enum CallEnd {
    /// It ran and stopped here.
    Stopped(Stop),
    /// What it was asked is refused, and nothing ran.
    Refused(Failure),
    /// The run failed, for good.
    Failed(Failure),
    /// It was cancelled inside the operating point: the run never began.
    NeverBegan,
}

/// One call, over.
pub(super) struct CallReport {
    /// The run, with everything it holds.
    pub(super) run: LiveRun,
    /// How the call ended.
    pub(super) end: CallEnd,
    /// How many rows the table file holds, when the run got to its end and writes one as it goes.
    pub(super) file_rows: Option<u64>,
    /// When its steps were observed.
    pub(super) stamps: StepStamps,
}

/// What a call left behind for the reading of its end.
struct CallTraces<'c> {
    /// The first record that could not be decoded.
    broken: Option<Failure>,
    /// The record the model finished the run with.
    finish: Option<SideObservation>,
    /// The record streams of the design.
    streams: &'c Streams,
    /// The design.
    design: &'c Ir,
}

/// The sink of one call: the delivery of the records, and the `finish` record of the model, kept whole.
struct CallSink<'s> {
    /// The delivery, which the call takes back when it is over.
    delivery: Rc<RefCell<RecordDelivery<'s>>>,
    /// The record whose `finish` is true.
    finish: Rc<RefCell<Option<SideObservation>>>,
}

impl Sink for CallSink<'_> {
    fn interest(&self) -> SinkInterest {
        self.delivery.borrow().interest()
    }

    fn observe(&mut self, o: &SideObservation) {
        let mut delivery = self.delivery.borrow_mut();
        delivery.observe(o);
        if delivery.finished.borrow().is_some() {
            self.finish.borrow_mut().get_or_insert_with(|| o.clone());
        }
    }

    fn record_gradient(&mut self, record: &SideObservation, gradient: RecordGradient<'_>) {
        self.delivery.borrow_mut().record_gradient(record, gradient);
    }
}

impl Session {
    /// The transient of the request over the session's circuit, everything the host said before it given, and what records it:
    /// it has not begun.
    pub(super) fn begin_transient(&mut self) -> Result<LiveRun, Failure> {
        let RequestAnalysis::Transient { stop, max_step, print_step, from } = self.spec.analysis else {
            return Err(Failure::Backend(format!("a `{}` run has no transient to begin", self.spec.analysis.name())));
        };
        let circuit = self.circuit.take().ok_or_else(Session::ran)?;
        let mut options = Session::bounded(Session::transient_options(stop, max_step), &self.spec.options);
        let gradients = self.gradient_columns(&circuit)?;
        if let Some(columns) = &gradients {
            options = options.with_gradients(self.gradient_request(columns, &circuit)?);
            self.begin_gradients(columns.names().to_vec(), columns.column_params());
        }
        let options = LiveOptions { options, context: self.context.clone(), policy: Policy::default() };
        let mut transient = LiveTransient::new(circuit, options).map_err(|error| Failure::from_fault("transient", error, None, self.design.ir()))?;
        let changes = self.hand_actions(&mut transient)?;
        // every printed signal finds its place in a step before the first one is taken
        let held = self.held_params(transient.digital_plan(), &changes)?;
        let columns = self.probes.iter().map(|probe| probe.column_with(transient.circuit(), &held)).collect::<Result<Vec<_>, Failure>>()?;
        let window = self.fourier_window(&columns);
        let recorder = self.recorder(columns, gradients, stop, print_step, from)?;
        let lines = self.spec.options.record_file.as_deref().map(RecordLines::create).transpose()?;
        let mut external = ExternalDelivery::new(self.streams.external_read(), transient.digital_plan().resolution.seconds_per_tick);
        external.stop_at(stop);
        let state = SessionState::Suspended(Instant { time: transient.at().time, microstep: 0 });
        Ok(LiveRun { transient, state, stop, stop_moved: false, finish: None, recorder, window, external, lines, gradients: self.gradient_entries(), held, held_changed: false, before_set: None })
    }

    /// The steps a Fourier table of the request is computed from, of the printed analog signals among `columns`.
    fn fourier_window(&self, columns: &[Column]) -> Option<FourierWindow> {
        self.spec.fourier.map(|request| {
            let analog = self.probes.iter().zip(columns).filter(|(probe, _)| probe.is_analog_signal());
            let (signals, names): (Vec<_>, Vec<_>) = analog.map(|(probe, column)| (column.clone(), probe.label())).unzip();
            FourierWindow::new(request, signals, names)
        })
    }

    /// The recorder of `columns` up to `stop`, of the rows at or after `from`, on the grid `print_step` when given. The table
    /// file of the options is written as the run goes, when every column is one value. The derivatives of the signals come after
    /// them.
    fn recorder(&self, columns: Vec<Column>, gradients: Option<GradientColumns>, stop: f64, print_step: Option<f64>, from: Option<f64>) -> Result<Recorder, Failure> {
        let mut recorder = Recorder::new(columns, self.probes.iter().map(Probe::label).collect(), from.unwrap_or(0.0));
        if let Some(gradients) = gradients {
            recorder = recorder.with_gradients(GradientRows::new(gradients));
        }
        if let Some(step) = print_step {
            recorder = recorder.with_grid(step, stop);
        }
        match &self.spec.options.table_file {
            Some(path) if recorder.can_stream() => recorder.with_file(path),
            _ => Ok(recorder),
        }
    }
}

impl LiveRun {
    /// One call: runs as far as `call` says, the records, the rows and the progress to `sink` and the records to the file of
    /// the run. An error is a run that did not come back.
    pub(super) fn advance(mut self, call: TransientCall, sink: &mut dyn RunSink) -> Result<CallReport, Failure> {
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
    fn step_through(mut self, call: TransientCall, sink: &mut dyn RunSink) -> Result<CallReport, Failure> {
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
            gradients: self.gradients.clone(),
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
    fn taken_back<T>(lent: Rc<RefCell<T>>) -> Result<T, Failure> {
        Rc::try_unwrap(lent).map(RefCell::into_inner).map_err(|_| Failure::Backend("what records the run is still held after the call".into()))
    }

    /// How a call `ended`, read with the `traces` it left; the last rows of a run that got to its end go to `host`.
    fn call_end(&mut self, ended: Result<LiveStop, AnalogError>, traces: CallTraces<'_>, host: &mut LentSink<'_>) -> Result<(Stop, Option<u64>), CallEnd> {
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
    fn stopped(&mut self, stop: LiveStop, finish: Option<SideObservation>, streams: &Streams, host: &mut LentSink<'_>) -> Result<(Stop, Option<u64>), Failure> {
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
    fn waited(&mut self, observed: &SideObservation, streams: &Streams) -> Result<Record, Failure> {
        match self.external.first_on(&observed.path) {
            Some(record) => Ok(record),
            None => LiveRun::decoded(observed, streams),
        }
    }

    /// `observed` as a record, whether or not the run keeps its stream.
    fn decoded(observed: &SideObservation, streams: &Streams) -> Result<Record, Failure> {
        streams.decode_any(observed).unwrap_or_else(|| Err(Failure::Backend(format!("the observation on `{}` is no record", observed.path))))
    }

    /// Makes the last rows of a run at its end. A run that stopped short of the tick of its stop has no table to give: how far
    /// it got is the last step the observer saw, which a design with no analog unknown reaches too. A model that wrote
    /// `finish` ended the run at that instant: it is the run's end, and the grid stops there.
    fn close_rows(&mut self) -> Result<Option<u64>, Failure> {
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
