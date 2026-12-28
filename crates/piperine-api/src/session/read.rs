//! Reading a session: the value of any path at the instant the run is at, whether or not the run prints it. Where the run
//! is suspended or finished, a value is read by the reader a printed column has (`Probe`, `Column`, `Tap::cell`) over
//! `LiveTransient::view`, so a read and a cell are the same value; before the run only the params and the carriers have one.

use std::ops::Range;

use piperine_plan::PinLayout;
use piperine_solver::prelude::{CircuitInstance, LiveTransient};

use super::Session;
use super::live::RunStage;
use crate::composite::ArrayPart;
use crate::failure::Failure;
use crate::held::Held;
use crate::params::Params;
use crate::probe::Probe;
use crate::request::RequestAnalysis;
use crate::recorder::Tap;
use crate::run_control::SessionCall;
use crate::table::TableCell;

impl Session {
    /// The value of `path`, any entry a run prints (a carrier, a param, a node, `i(<instance>)`), at the instant the session
    /// is at, as the cell a column of it holds. What the host said there with `At::Now` is of the next microstep: it shows once
    /// the run went on. Before the run a param or a carrier has a value and a node has none
    /// (`P0012`). A `let` the run does not print is computed by no one: `E0801`, saying to print it.
    /// One that panicked there fails this read with `E0105`, and nothing else of the run (§21 rule 6).
    pub fn read(&self, path: &str) -> Result<TableCell, Failure> {
        self.admit(SessionCall::Read)?;
        let probe = self.read_probe(path)?;
        if matches!(probe, Probe::Empty { .. }) {
            return Ok(Probe::empty_array());
        }
        match &self.stage {
            RunStage::Live(run) => self.read_instant(&run.transient, &probe),
            RunStage::Ready => self.read_before_run(&probe),
            // an analysis that is no transient leaves the params' table and nothing else
            RunStage::Over | RunStage::Failed(_) => self.table_param(&self.params, &probe).unwrap_or_else(|| {
                let message = format!("`{}` cannot be read: the analysis kept nothing but its params; its values are in its table", probe.label());
                Err(Failure::Host { code: "P0012", message })
            }),
        }
    }

    /// The one probe `path` names.
    fn read_probe(&self, path: &str) -> Result<Probe, Failure> {
        let mut probes = Probe::resolve_all(self.ir(), self.ir().top().path(), path)?;
        let (Some(probe), true) = (probes.pop(), probes.is_empty()) else {
            let message = format!("`{path}` does not name one value: read each element by its own path");
            return Err(Failure::Host { code: "E0801", message });
        };
        self.require_computed(path, &probe)?;
        Ok(probe)
    }

    /// `E0801` when `probe`, which `path` names, is a `let` the run does not print: the design was built to compute the
    /// ones it prints and no other (§21 rule 6).
    pub(crate) fn require_computed(&self, path: &str, probe: &Probe) -> Result<(), Failure> {
        match probe {
            Probe::OperatingPointVariable { instance, name, .. } => self.require_printed(path, instance, name),
            Probe::Flow { .. } | Probe::Current { .. } => self.require_accurate(probe),
            _ => Ok(()),
        }
    }

    /// `E0512` when the flow `probe` reads holds the derivative of a derivative: a transient that does not print it runs, and
    /// the number is no solution of it (§17.2 Resolution "a derivative of a derivative").
    fn require_accurate(&self, probe: &Probe) -> Result<(), Failure> {
        let (RequestAnalysis::Transient { .. }, Some(circuit)) = (&self.spec.analysis, self.bound_circuit()) else { return Ok(()) };
        let reads = Probe::host_reads(self.probes.iter().chain([probe]), circuit)?;
        match circuit.bound().analog.chain_refusal(&reads) {
            Some(message) => Err(Failure::Host { code: "E0512", message }),
            None => Ok(()),
        }
    }

    /// `E0801` when the run does not print the operating-point variable `name` of `instance`, which `path` names.
    pub(crate) fn require_printed(&self, path: &str, instance: &str, name: &str) -> Result<(), Failure> {
        if self.probes.iter().any(|printed| matches!(printed, Probe::OperatingPointVariable { instance: i, name: n, .. } if i == instance && n == name)) {
            return Ok(());
        }
        let message = format!("`{path}` is a `let`, or a signal the solver holds no unknown for, that the run does not print, so it was not compiled and its value is not computed: ask for it before the session opens, in the run's `print` (`--print {path}` on the command line, `RunSpec::print` in Rust, `print=` in Python)");
        Err(Failure::Host { code: "E0801", message })
    }

    /// The value of `probe` at the instant of `transient`.
    fn read_instant(&self, transient: &LiveTransient, probe: &Probe) -> Result<TableCell, Failure> {
        let view = transient.view();
        let table = self.params_there();
        let plan = transient.digital_plan();
        let held = self.held_in(std::slice::from_ref(probe), table, plan, &[])?;
        // a param of a number width no device pin holds has no net and no `f64`: the table holds its bytes
        if let Probe::Param { path, .. } = probe
            && plan.net_by_name(path).is_none()
            && let Some(cell) = self.table_param(table, probe)
        {
            return cell;
        }
        if let Probe::OperatingPointVariable { instance, name, .. } = probe
            && let Some(Err(message)) = view.variable_value(instance, name)
        {
            return Err(Failure::from_let(&probe.label(), message, view.time()));
        }
        let column = probe.column_with_in(transient.circuit(), plan, &held)?;
        Tap::cell(&column, &view)?.ok_or_else(|| Failure::Backend(format!("the instant holds no value for `{}`", probe.label())))
    }

    /// The value of `probe` before the run.
    fn read_before_run(&self, probe: &Probe) -> Result<TableCell, Failure> {
        if let Some(cell) = self.table_param(&self.params, probe) {
            return cell;
        }
        let unknown = || {
            let message = format!("`{}` has no value before the run: it comes from the operating point, which has not run", probe.label());
            Failure::Host { code: "P0012", message }
        };
        let circuit = self.circuit.as_ref().ok_or_else(unknown)?;
        match probe {
            Probe::Net { path, value_type, .. } => {
                let bytes = Session::bytes_before_run(circuit, path, None).or_else(|| self.declared_bytes(path)).ok_or_else(unknown)?;
                TableCell::decode(value_type, &bytes)
            }
            Probe::Shaped { path, shape, leaf, .. } => {
                let part = ArrayPart::of(shape, leaf.as_deref());
                let bytes = Session::bytes_before_run(circuit, path, Some(part.range())).ok_or_else(unknown)?;
                Probe::shown(&part.shape, part.leaf.as_deref(), &bytes)
            }
            _ => Err(unknown()),
        }
    }

    /// The bytes `range` (all for none) the carrier at `path` starts the run with: what the host wrote, else its initial
    /// value; `None` when it has neither.
    fn bytes_before_run(circuit: &CircuitInstance, path: &str, range: Option<Range<u64>>) -> Option<Vec<u8>> {
        let bound = circuit.bound();
        let id = bound.digital.plan().net_by_name(path)?;
        if let Some((_, bytes)) = bound.host_writes.iter().find(|(net, _)| *net == id) {
            return Session::part_of(bytes.clone(), range);
        }
        let plan = bound.digital.plan();
        // the elements of an array may start at bytes of their own alone, each given by the `out` port that holds it
        if plan.initial_value(id).is_empty() && plan.nets.get(id.0 as usize).is_none_or(|net| net.element_runs.is_empty()) {
            return None;
        }
        Session::discrete(circuit, path, range)
    }

    /// The initial value the design declares for the single carrier at `path`, in its pin's bytes: a fused unit keeps a
    /// carrier only it reads in its own block, so the net of the circuit holds none before the run (§5.3.8). `None` for a
    /// resolved net, whose value comes from its drives, and for a carrier no instance starts.
    fn declared_bytes(&self, path: &str) -> Option<Vec<u8>> {
        let ir = self.ir();
        let net = ir.net_at(path).filter(|net| net.resolution().is_none())?;
        for instance in ir.instances() {
            for (place, carrier) in instance.body().carriers().iter().enumerate() {
                let holds = carrier.count.is_none() && instance.net(place).is_some_and(|held| held.id() == net.id());
                if let Some(value) = carrier.initial_value.filter(|_| holds) {
                    return PinLayout::bytes_in(ir, &carrier.value_type, value);
                }
            }
        }
        None
    }

    /// The value `table` gives `probe` when it is a param or part of one, and the value of one fixed at elaboration; `None` for anything else.
    fn table_param(&self, table: &Params, probe: &Probe) -> Option<Result<TableCell, Failure>> {
        match probe {
            Probe::Param { path, value_type } => {
                let (instance, param) = path.rsplit_once('.')?;
                if let Some(bytes) = table.exact_bytes(instance, param) {
                    return Some(TableCell::of_param(path, value_type, bytes));
                }
                let value = table.get(instance, param);
                Some(Ok(value.map_or(TableCell::Absent, |value| Held::new(path.clone(), value_type.clone(), value, Vec::new()).cell_at(0.0))))
            }
            // fixed at elaboration: no run changes it
            Probe::Constant { cell, .. } => Some(Ok(cell.clone())),
            Probe::Shaped { path, shape, leaf, .. } => {
                let (instance, param) = path.rsplit_once('.')?;
                let bytes = table.composite_bytes(instance, param)?;
                Some(Probe::shown(shape, leaf.as_deref(), bytes))
            }
            _ => None,
        }
    }
}
