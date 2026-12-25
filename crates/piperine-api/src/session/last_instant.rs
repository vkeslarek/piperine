//! An analysis at the last instant of a finished transient (§16.4 rule 2): the request's `op`, `dc`, `ac` or `noise` turned
//! into the solver's `InstantAnalysis`, and its result into the table that analysis gives run alone. Nothing of a solved
//! point is left once the solver returns, so the points of `op` and `dc` are read as they are observed, by the reader a
//! printed column has.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use piperine_solver::prelude::{CircuitInstance, FlowTerm, HostHands, InstantAnalysis, InstantResult, LiveTransient, ParamWrite, StepObserver, StepView, VariableValue, WriteRefusal};

use super::live::RunStage;
use super::{HostWrite, ParamTarget, Session};
use crate::failure::Failure;
use crate::host_value::HostValue;
use crate::noise::{NoiseOutput, NoiseProbe, NoiseReport};
use crate::params::Params;
use crate::pins::PinPins;
use crate::probe::{Column, Probe};
use crate::record::SweptPoint;
use crate::recorder::Tap;
use crate::request::{PointLimit, RequestAnalysis, RequestGrid};
use crate::run_control::SessionCall;
use crate::run_sink::RunSink;
use crate::run_stack::RunStack;
use crate::table::{TableCell, Table};
use crate::verdict::RunVerdict;

/// How the result of an analysis at an instant becomes its table.
enum InstantShape {
    /// `signal` and `value`.
    OperatingPoint,
    /// One row per value of the swept param.
    Sweep {
        /// The full path of the param.
        label: String,
        /// Its values, in order.
        values: Vec<f64>,
    },
    /// One row per frequency of an `ac` sweep.
    Frequency,
    /// One row per frequency of a noise run.
    Noise(NoiseProbe),
}

impl InstantShape {
    /// The points of a sweep, in order, as its records are stamped; none for another analysis.
    fn swept(&self) -> Vec<SweptPoint> {
        let InstantShape::Sweep { label, values } = self else { return Vec::new() };
        let name = Arc::<str>::from(label.as_str());
        values.iter().map(|value| SweptPoint { name: name.clone(), value: *value }).collect()
    }
}

/// An analysis ready to run at the instant.
struct InstantJob {
    /// What the solver is asked for.
    analysis: InstantAnalysis,
    /// How its result is shown.
    shape: InstantShape,
    /// The signals the table shows.
    probes: Vec<Probe>,
    /// The columns of each point the solver observes, in order: none for `ac` and `noise`, which observe none.
    points: Vec<Vec<Column>>,
}

/// The pins of a sweep point, collected instead of written: the solver writes them on the run's circuit and puts the run
/// back afterwards.
struct SweepPins<'t> {
    /// The run, which checks a value against a param's `where`.
    transient: &'t LiveTransient,
    /// What the point writes, in order.
    writes: Vec<ParamWrite>,
}

impl PinPins for SweepPins<'_> {
    fn holds(&self, instance: &str, param: &str) -> bool {
        self.transient.circuit().holds(instance, param)
    }

    fn check_together(&self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        self.transient.check_together(writes)
    }

    fn write_together(&mut self, writes: &[ParamWrite]) -> Result<(), WriteRefusal> {
        // refused here as the write of a `dc` run alone refuses it, before the solver is called
        self.check_together(writes)?;
        self.writes.extend_from_slice(writes);
        Ok(())
    }
}

/// The observer of the solved points: each is read into the cells of the printed signals.
struct PointReader {
    /// The columns of each point, in order.
    points: Vec<Vec<Column>>,
    /// The label of each column.
    labels: Vec<String>,
    /// The cells of each point observed so far.
    read: Rc<RefCell<Vec<Result<Vec<TableCell>, Failure>>>>,
    /// The points of a `dc` sweep, in order; none for another analysis.
    swept: Vec<SweptPoint>,
    /// The point the sweep is at, which stamps its records (§19 rule 1).
    at: Rc<RefCell<Option<SweptPoint>>>,
}

impl PointReader {
    /// The cells of the point `step`, the `at`-th observed.
    fn cells(&self, at: usize, step: &StepView<'_>) -> Result<Vec<TableCell>, Failure> {
        let columns = self.points.get(at).ok_or_else(|| Failure::Backend("the analysis solved more points than it was asked".into()))?;
        columns
            .iter()
            .zip(&self.labels)
            .map(|(column, label)| Tap::cell(column, step)?.ok_or_else(|| Failure::Backend(format!("the operating point holds no value for `{label}`"))))
            .collect()
    }
}

impl StepObserver for PointReader {
    fn step(&mut self, step: &StepView<'_>) {
        let at = self.read.borrow().len();
        let cells = self.cells(at, step);
        self.read.borrow_mut().push(cells);
        // the records of a point come before its solution is observed: the next ones are of the point after it
        *self.at.borrow_mut() = self.swept.get(at + 1).cloned();
    }
}

impl Session {
    /// Runs `analysis` (`op`, `dc`, `ac` or `noise`) from the state the transient reached and gives the table that analysis
    /// gives run alone; the transient, its table and its outcome stay as they were, whatever happened, so a noise run's
    /// totals are not in `outcome`. The records the analysis writes reach `sink`; the `record_file` and the `table_file`
    /// of the run are the transient's and are not written.
    ///
    /// `print` names the signals of the table, as the `print` of a request does, and an entry the analysis cannot give is
    /// refused by name, as when it runs alone: a discrete net or a param in `ac` (`E0801`), anything but an
    /// operating-point variable in `noise` (`P0010`). A `let` is given only when the run's own `print` names it
    /// (`E0801`). With an empty `print` the table takes the entries of the run's `print` that this analysis can give, and
    /// leaves out the others: all of them for `op` and `dc`, the nodes, flows and variables for `ac`, the variables for
    /// `noise`.
    ///
    /// `P0010` for any other analysis and in a run with `gradients`, `P0012` unless the transient is finished and nothing is still due at its last instant, as an action
    /// given there with `At::Now` is. A circuit with co-simulated firmware takes
    /// no `op` and no `dc`, and a structural param is not swept: each is refused with its reason.
    pub fn analyze_here(&mut self, analysis: RequestAnalysis, print: &[String], sink: &mut dyn RunSink) -> Result<Table, Failure> {
        RunStack::lent()?.observed(sink, |sink| self.analyze_instant(analysis, print, sink))
    }

    /// [`Session::analyze_here`], on the stack of the run.
    fn analyze_instant(&mut self, analysis: RequestAnalysis, print: &[String], sink: &mut dyn RunSink) -> Result<Table, Failure> {
        self.admit(SessionCall::AnalyzeHere)?;
        self.gradients.refuse(&format!("the `{}` at the last instant", analysis.name()), "no analysis computes a gradient at an instant of a transient")?;
        let time = self.suspended()?.at().time;
        let job = self.instant_job(&analysis, print)?;
        let design = self.design.ir().clone();
        let seconds_per_tick = self.suspended()?.digital_plan().resolution.seconds_per_tick;
        let broken_record = Rc::new(RefCell::new(None));
        let mut delivery = self.delivery(seconds_per_tick, sink, &broken_record);
        // the checks of this analysis are not the run's
        delivery.verdict = RunVerdict::default();
        let read = Rc::new(RefCell::new(Vec::new()));
        let labels = job.probes.iter().map(Probe::label).collect();
        let swept = job.shape.swept();
        *delivery.point.borrow_mut() = swept.first().cloned();
        let reader = PointReader { points: job.points, labels, read: Rc::clone(&read), swept, at: Rc::clone(&delivery.point) };
        let transient = self.transient_mut().ok_or_else(Session::no_transient)?;
        let result = transient.analyze(&job.analysis, HostHands { sink: delivery, observer: Box::new(reader) });
        // a record that could not be decoded is a defect the call reports first, as a run does
        if let Some(broken) = broken_record.borrow_mut().take() {
            return Err(broken);
        }
        let result = result.map_err(|error| Failure::from_fault(analysis.name(), error, Some(time), &design))?;
        let points = read.take().into_iter().collect::<Result<Vec<_>, Failure>>()?;
        self.instant_table(job.shape, &job.probes, result, points)
    }

    /// The finished transient an admitted call runs on.
    fn suspended(&self) -> Result<&LiveTransient, Failure> {
        self.transient().ok_or_else(Session::no_transient)
    }

    /// A state that admits an analysis and holds no transient: a defect.
    fn no_transient() -> Failure {
        Failure::Backend("the session holds no transient".into())
    }

    /// The signals of the table of `request`: the entries of `print`, each refused when the analysis cannot give it; with
    /// none, those of the run's `print` it can give.
    fn instant_probes(&self, request: &RequestAnalysis, print: &[String]) -> Result<Vec<Probe>, Failure> {
        if print.is_empty() {
            return Ok(Probe::printed_by_default(request, self.probes.clone()));
        }
        let mut probes = Vec::new();
        for entry in print {
            for probe in Probe::resolve_all(self.ir(), self.ir().top().path(), entry)? {
                if let Some(refused) = probe.outside(request, entry) {
                    return Err(refused);
                }
                self.require_computed(entry, &probe)?;
                probes.push(probe);
            }
        }
        Ok(probes)
    }

    /// `request` as the solver takes it at the instant the run is at; every name is resolved and every refusal of the request
    /// made before the solver is called.
    fn instant_job(&self, request: &RequestAnalysis, print: &[String]) -> Result<InstantJob, Failure> {
        Session::refuse_ends(request)?;
        let table = self.params_there().clone();
        let probes = self.instant_probes(request, print)?;
        Ok(match request {
            RequestAnalysis::Op => {
                let points = vec![self.instant_columns(&probes, &table)?];
                InstantJob { analysis: InstantAnalysis::OperatingPoint, shape: InstantShape::OperatingPoint, probes, points }
            }
            RequestAnalysis::Dc { sweep, from, to, step } => self.instant_sweep(probes, table, sweep, (*from, *to, *step))?,
            RequestAnalysis::Ac { from, to, grid } => {
                let options = grid.sweep(*from, *to);
                // the terms of each printed branch that is no potential branch and of each explicit node, whose phasors the sweep has
                // to be asked for
                let terms = Session::phasor_terms(&probes, self.suspended()?.circuit())?.concat();
                let analysis = match terms.is_empty() {
                    true => InstantAnalysis::Ac(options),
                    false => InstantAnalysis::AcWithTerms { options, terms },
                };
                InstantJob { analysis, shape: InstantShape::Frequency, probes, points: Vec::new() }
            }
            RequestAnalysis::Noise { output, input, from, to, grid } => {
                let probe = NoiseProbe::resolve(self.ir(), self.ir().top().path(), output, input.as_deref())?;
                // the design was built for the transient: it has the readout of an explicit node the transient prints, and no other
                if let NoiseOutput::Signal { instance, name } = &probe.output {
                    self.require_printed(output, instance, name)?;
                }
                let analysis = InstantAnalysis::Noise(probe.options(grid.sweep(*from, *to)));
                InstantJob { analysis, shape: InstantShape::Noise(probe), probes, points: Vec::new() }
            }
            RequestAnalysis::Transient { .. }
            | RequestAnalysis::Tf { .. }
            | RequestAnalysis::Pz { .. }
            | RequestAnalysis::Sensitivity { .. }
            | RequestAnalysis::Pss { .. }
            | RequestAnalysis::Sp { .. } => {
                let message = format!("a `{}` analysis is not run at a transient's last instant: `op`, `dc`, `ac` and `noise` are", request.name());
                return Err(Failure::Host { code: "P0010", message });
            }
        })
    }

    /// `P0010` for an end of the sweep `request` that a run of it alone refuses: one that is not finite, and for a sweep over
    /// frequency a `from` that is not greater than 0 or a `to` under it, or a grid with more frequencies than the limit.
    fn refuse_ends(request: &RequestAnalysis) -> Result<(), Failure> {
        let (from, to, over_frequency) = match request {
            RequestAnalysis::Dc { from, to, .. } => (*from, *to, false),
            RequestAnalysis::Ac { from, to, .. } | RequestAnalysis::Noise { from, to, .. } => (*from, *to, true),
            _ => return Ok(()),
        };
        let refused = |message: String| Err(Failure::Host { code: "P0010", message: format!("a `{}` analysis at the last instant: {message}", request.name()) });
        if let Some((key, value)) = [("from", from), ("to", to)].into_iter().find(|(_, value)| !value.is_finite()) {
            return refused(format!("`{key}` must be a finite number, found {value}"));
        }
        if over_frequency && !(from > 0.0) {
            return refused(format!("`from` must be greater than 0, found {from}"));
        }
        if over_frequency && to < from {
            return refused(format!("`to` ({to}) is less than `from` ({from})"));
        }
        if let RequestAnalysis::Ac { grid, .. } | RequestAnalysis::Noise { grid, .. } = request
            && PointLimit::frequencies(*grid, from, to).is_none()
        {
            let key = if matches!(grid, RequestGrid::PerDecade(_)) { "per_decade" } else { "points" };
            return refused(format!("`{key}` gives more than {} frequencies from {from} to {to} hertz", PointLimit::MOST));
        }
        Ok(())
    }

    /// The terms of each signal of `probes` that is a branch with no potential contribution or an explicit node, in their order.
    fn phasor_terms(probes: &[Probe], circuit: &CircuitInstance) -> Result<Vec<Vec<FlowTerm>>, Failure> {
        probes.iter().map(|probe| probe.phasor_outputs(circuit)).collect()
    }

    /// Where each signal of `probes` sits in a solved point, the params no net holds read from `table`.
    fn instant_columns(&self, probes: &[Probe], table: &Params) -> Result<Vec<Column>, Failure> {
        let transient = self.suspended()?;
        let plan = transient.digital_plan();
        let held = self.held_in(probes, table, plan, &[])?;
        probes.iter().map(|probe| probe.column_with_in(transient.circuit(), plan, &held)).collect()
    }

    /// A `dc` request: the writes of each point, derived params included, as a `dc` run alone makes them, over a copy of
    /// `table`.
    fn instant_sweep(&self, probes: Vec<Probe>, mut table: Params, sweep: &str, (from, to, step): (f64, f64, f64)) -> Result<InstantJob, Failure> {
        if step == 0.0 || !step.is_finite() || (to - from) * step < 0.0 {
            let message = format!("a `dc` sweep from {from} to {to} takes a step that is not 0 and points toward `to`, not {step}");
            return Err(Failure::Host { code: "P0010", message });
        }
        let ir = self.design.ir().clone();
        let target = ParamTarget::resolve(&ir, ir.top().path(), sweep)?;
        target.param.refuse_structural(&ir, self.design.compiled().external_structure())?;
        target.refuse_rounded_steps(&ir, from, to, step)?;
        // the points of a `dc` run (`DcSweepRunner`), counted the same way
        let count = PointLimit::sweep(from, to, step).ok_or_else(|| Failure::Host {
            code: "P0010",
            message: format!("`step` {step:e} from {from} to {to} gives more than {} points", PointLimit::MOST),
        })?;
        let values: Vec<f64> = (0..count).map(|k| from + k as f64 * step).collect();
        let mut writes = Vec::with_capacity(count);
        let mut points = Vec::with_capacity(count);
        for value in &values {
            let mut pins = SweepPins { transient: self.suspended()?, writes: Vec::new() };
            HostWrite::one(&mut table, self.design.compiled(), &mut pins, |write| Session::give_value(write, &ir, &target, &HostValue::Real(*value)))?;
            writes.push(pins.writes);
            points.push(self.instant_columns(&probes, &table)?);
        }
        Ok(InstantJob { analysis: InstantAnalysis::Sweep { points: writes }, shape: InstantShape::Sweep { label: target.label(), values }, probes, points })
    }

    /// The table of `result`, whose solved points were read into `points`.
    fn instant_table(&self, shape: InstantShape, probes: &[Probe], result: InstantResult, points: Vec<Vec<TableCell>>) -> Result<Table, Failure> {
        let other = || Failure::Backend("the analysis at the last instant gave another kind of result, or not every point".into());
        let transient = self.suspended()?;
        // `ac` and `noise` solve no point: an operating-point variable is the one of the instant (§21 rule 6)
        let view = transient.view();
        let variable = |instance: &str, name: &str| view.variable_value(instance, name).map(VariableValue::from);
        match (shape, result) {
            (InstantShape::OperatingPoint, InstantResult::OperatingPoint(_)) => {
                let cells = points.into_iter().next().ok_or_else(other)?;
                Ok(Table::signals(probes, cells))
            }
            // a `finish` ends the sweep at its point (§19 rule 5)
            (InstantShape::Sweep { label, values }, InstantResult::Dc(solved)) if solved.len() == points.len() => {
                Ok(Table::sweep(&label, probes, values.into_iter().zip(points).collect()))
            }
            (InstantShape::Frequency, InstantResult::Ac(result)) => Table::frequency(probes, &result, &Session::phasor_terms(probes, transient.circuit())?, &variable),
            (InstantShape::Noise(probe), InstantResult::Noise(result)) => {
                let report = NoiseReport::of(&result, probe.unit());
                Table::noise(&report).with_operating_point_variables(probes, &variable)
            }
            _ => Err(other()),
        }
    }

    /// The table of params at the instant the session is at. A stop took the sets that were due by then into the session's
    /// table (`Session::take_due_sets`), and one given where the run is suspended is of the microstep after it.
    pub(crate) fn params_there(&self) -> &Params {
        match &self.stage {
            RunStage::Live(run) => run.before_set.as_ref().unwrap_or(&self.params),
            RunStage::Ready | RunStage::Over | RunStage::Failed(_) => &self.params,
        }
    }
}
