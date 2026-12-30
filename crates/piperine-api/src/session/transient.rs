//! The transient, one call at a time: `LiveRun` is what it keeps between two calls of the host, and `LiveRun::advance` one
//! call, which records it step by step. A run made in one call and one made in many take this one path.

use piperine_digital_solver::tick::TickResolution;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use piperine_ir::Ir;
use piperine_solver::prelude::{LiveOptions, LiveTransient, Until};
use piperine_solver::protocol::{RecordGradient, SideObservation, Sink, SinkInterest};

use super::Session;
use super::fourier_window::FourierWindow;
use super::live::LiveRun;
use crate::external_records::{ExternalDelivery, ExternalRecords};
use crate::failure::Failure;
use crate::gradients::{GradientColumns, GradientRows};
use crate::probe::{Column, Probe};
use crate::record::{RecordDelivery, Streams};
use crate::record_file::RecordLines;
use crate::recorder::Recorder;
use crate::request::RequestAnalysis;
use crate::run_control::{Instant, SessionState, Stop};
use crate::run_timing::StepStamps;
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
pub(in crate::session) struct CallTraces<'c> {
    /// The first record that could not be decoded.
    pub(in crate::session) broken: Option<Failure>,
    /// The record the model finished the run with.
    pub(in crate::session) finish: Option<SideObservation>,
    /// The record streams of the design.
    pub(in crate::session) streams: &'c Streams,
    /// The design.
    pub(in crate::session) design: &'c Ir,
}

/// The sink of one call: the delivery of the records, and the `finish` record of the model, kept whole.
pub(in crate::session) struct CallSink<'s> {
    /// The delivery, which the call takes back when it is over.
    pub(in crate::session) delivery: Rc<RefCell<RecordDelivery<'s>>>,
    /// The record whose `finish` is true.
    pub(in crate::session) finish: Rc<RefCell<Option<SideObservation>>>,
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
        options.fast_step = self.spec.options.fast_step_for(stop);
        let fast_step = options.truncation_floor();
        let fast_step = (fast_step > 0.0).then_some(fast_step);
        let gradients = self.gradient_columns(&circuit)?;
        if let Some(columns) = &gradients {
            options = options.with_gradients(self.gradient_request(columns, &circuit)?);
            self.begin_gradients(columns.names().to_vec(), columns.column_params());
        }
        let options = LiveOptions { options, context: self.context.clone() };
        let mut transient = LiveTransient::new(circuit, options).map_err(|error| Failure::from_fault("transient", error, None, self.design.ir(), self.tick_resolution()))?;
        let changes = self.hand_actions(&mut transient)?;
        // every printed signal finds its place in a step before the first one is taken
        let held = self.held_params(transient.digital_plan(), &changes)?;
        let columns = self.probes.iter().map(|probe| probe.column_with(transient.circuit(), &held)).collect::<Result<Vec<_>, Failure>>()?;
        let window = self.fourier_window(&columns);
        let resolution = transient.digital_plan().resolution;
        let mut recorder = self.recorder(columns, gradients, resolution, stop, (print_step, from))?;
        recorder.mark_fast(fast_step);
        let lines = self.spec.options.record_file.as_deref().map(RecordLines::create).transpose()?;
        let mut external = ExternalDelivery::new(self.streams.external_read(), transient.digital_plan().resolution.seconds_per_tick);
        external.stop_at(stop);
        let state = SessionState::Suspended(Instant { time: transient.at().time, microstep: 0 });
        Ok(LiveRun { transient, state, stop, stop_moved: false, ended_here: false, finish: None, recorder, window, external, lines, gradients: self.gradient_entries(), held, held_changed: false, before_set: None, fast_step })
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
    fn recorder(&self, columns: Vec<Column>, gradients: Option<GradientColumns>, resolution: TickResolution, stop: f64, (print_step, from): (Option<f64>, Option<f64>)) -> Result<Recorder, Failure> {
        let labels = self.probes.iter().map(Probe::label).collect();
        let mut recorder = Recorder::new(columns, labels, from.unwrap_or(0.0)).with_resolution(resolution);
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
