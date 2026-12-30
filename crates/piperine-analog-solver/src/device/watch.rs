//! Watches and the accept step (ABI §6.6, §7.1; design
//! Watches, `accept`). At an accepted solution: a `VAR` watch's bytes become
//! readable by instance path and name; a `CROSS` watch whose value went from
//! `≤ 0` at the previous accepted solution to `> 0` at this one reports its
//! event pin as fired; a `CROSS` value that is not finite fires nothing and is
//! the run warning `W0501`; the smallest `CAP` value bounds the next step. A
//! `TRACE` watch is recorded at every evaluation of its function that writes
//! it (anything but the all-zero canonical empty value of P3), stamped with
//! the Newton iteration, and is not part of a snapshot: a record survives a
//! restore.

use crate::tolerances::Tolerances;
use piperine_abi::shape::index::EventPinIndex;

use crate::error::AnalogError;

use super::assembly::{FnState, InstanceState};
use super::slot_view::SlotView;
use super::plan::{CrossingPlan, DeviceInstancePlan, FnPlan};

/// What an accepted solution reports.
#[derive(Clone, Debug, PartialEq)]
pub struct WatchAccepted {
    /// `(instance, event pin)` of each `CROSS` watch that fired here.
    pub fired: Vec<(usize, EventPinIndex)>,
    /// The longest step the accepted solution allows the next one: the smallest `CAP` value evaluated here and the smallest
    /// delay of a `DELAY` term whose value is moving; infinite when there is neither.
    pub cap: f64,
}

/// The session's tolerances a delayed value is found at rest or moving by (docs/spec §14.6.6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RestTolerances {
    /// `trtol`: how many tolerances of error the step test accepts.
    pub truncation: f64,
    /// `reltol`.
    pub relative: f64,
    /// The absolute tolerance of a value that reads no unknown of its own: `vntol`.
    pub potential: f64,
}

impl RestTolerances {
    /// The tolerances of a run that sets none.
    pub const RUN_DEFAULT: RestTolerances =
        RestTolerances { truncation: Tolerances::DEFAULT_TRTOL, relative: Tolerances::DEFAULT_RELTOL, potential: Tolerances::DEFAULT_VNTOL };
}

/// A warning the analog side raised at an accepted solution (§0.2): the host reads it as a record on `sim`.
#[derive(Clone, Debug, PartialEq)]
pub struct RunWarning {
    /// The warning's code, `Wppnn`, or `E0105` for a panic that fails the read of one value and not the run (§21 rule 6).
    pub code: &'static str,
    /// Path of the instance that raised it.
    pub instance: String,
    /// What happened.
    pub message: String,
}

/// What the host reads of an operating-point variable at an accepted solution (§21 rule 6).
#[derive(Debug, PartialEq, Eq)]
pub enum VariableValue {
    /// The bytes its function wrote.
    Bytes(Vec<u8>),
    /// Its function panicked with this message: the variable has no value there, and the run goes on.
    Panicked(String),
}

impl Clone for VariableValue {
    fn clone(&self) -> Self {
        match self {
            VariableValue::Bytes(bytes) => VariableValue::Bytes(bytes.clone()),
            VariableValue::Panicked(message) => VariableValue::Panicked(message.clone()),
        }
    }

    /// Copies into the buffer it has, when it holds a value of the same kind: a checkpoint is taken at every step.
    fn clone_from(&mut self, source: &Self) {
        match (self, source) {
            (VariableValue::Bytes(kept), VariableValue::Bytes(bytes)) => kept.clone_from(bytes),
            (VariableValue::Panicked(kept), VariableValue::Panicked(message)) => kept.clone_from(message),
            (kept, _) => *kept = source.clone(),
        }
    }
}

impl VariableValue {
    /// The bytes; `None` for a variable whose function panicked.
    pub fn bytes(&self) -> Option<&[u8]> {
        match self {
            VariableValue::Bytes(bytes) => Some(bytes),
            VariableValue::Panicked(_) => None,
        }
    }

    /// The bytes, or the message of the panic of its function: what the seam of the owner's protocol says of the variable.
    pub fn reading(&self) -> Result<&[u8], &str> {
        match self {
            VariableValue::Bytes(bytes) => Ok(bytes),
            VariableValue::Panicked(message) => Err(message),
        }
    }
}

impl From<Result<&[u8], &str>> for VariableValue {
    /// The value `reading` was read from.
    fn from(reading: Result<&[u8], &str>) -> VariableValue {
        match reading {
            Ok(bytes) => VariableValue::Bytes(bytes.to_vec()),
            Err(message) => VariableValue::Panicked(message.to_string()),
        }
    }
}

/// One `TRACE` record.
#[derive(Clone, Debug, PartialEq)]
pub struct TraceRecord {
    /// Path of the instance whose function wrote the record.
    pub instance: String,
    /// Name of the trace watch within the instance.
    pub watch: String,
    /// The Newton iteration of the evaluation that wrote it: the number of
    /// `end_iteration` calls since the last converged solve was recorded
    /// (`accept` or `push_stage`).
    pub iteration: u64,
    /// Bytes written to the trace watch.
    pub bytes: Vec<u8>,
}

/// What persists of the crossings and operating-point variables of one instance between accepted solutions.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Watched {
    /// Each crossing's value at the last accepted solution, by crossing index.
    pub crossings: Vec<Option<f64>>,
    /// Each operating-point variable's value at the last accepted solution, by variable index.
    pub variables: Vec<Option<VariableValue>>,
}

impl Clone for Watched {
    fn clone(&self) -> Self {
        let Self { crossings, variables } = self;
        Self { crossings: crossings.clone(), variables: variables.clone() }
    }

    /// Copies into the buffers it has: a checkpoint is taken at every step.
    fn clone_from(&mut self, source: &Self) {
        let Self { crossings, variables } = source;
        self.crossings.clone_from(crossings);
        self.variables.clone_from(variables);
    }
}

impl Watched {
    /// Nothing accepted yet for the crossings and variables of `instance`.
    pub fn of(instance: &DeviceInstancePlan) -> Watched {
        Watched { crossings: vec![None; instance.crossings.len()], variables: vec![None; instance.variables.len()] }
    }
}

/// The watches of one instance: the part of the plan the accept step reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Watches<'a> {
    /// The instance whose watches these are.
    instance: &'a DeviceInstancePlan,
}

impl<'a> Watches<'a> {
    /// The watches of `instance`.
    pub fn new(instance: &'a DeviceInstancePlan) -> Self {
        Self { instance }
    }

    /// The `ttol` or `etol` of crossing `w` (`which` names it) from its pin's slot: `None`
    /// for `DEFAULT`, and for a pin nothing has written yet, in a host that solves with no discrete side
    /// (the tolerance is unknown, §17.3 rule 5). A value that is not finite and positive is `E0510` (§17.3).
    pub fn tolerance(&self, w: &CrossingPlan, which: &str, slot: Option<usize>, slots: &SlotView<'_>) -> Result<Option<f64>, AnalogError> {
        let Some(v) = slot.and_then(|s| slots.written_real(s)) else { return Ok(None) };
        if !(v.is_finite() && v > 0.0) {
            return Err(AnalogError::device(format!(
                "E0510: instance `{}`: crossing watch `{}` ({}) has {which} = {v}, not finite and positive (§17.3)",
                self.instance.path, w.name, w.origin
            )));
        }
        Ok(Some(v))
    }

    /// Applies the accepted solution's watches of instance `index`: its crossings, then its step bounds, then its
    /// operating-point variables; `slots` are the assembly's discrete slots (a crossing's tolerances).
    pub fn accept(&self, index: usize, st: &mut InstanceState, slots: &SlotView<'_>, acc: &mut WatchAccepted, warnings: &mut Vec<RunWarning>) -> Result<(), AnalogError> {
        self.accept_crossings(index, st, slots, acc, warnings)?;
        self.accept_step_bounds(st, acc)?;
        self.accept_variables(st, warnings);
        Ok(())
    }

    /// The operating-point variables take the bytes their functions wrote last. One whose function panicked has no value, which is
    /// a warning where it begins (§21 rule 6).
    pub fn accept_variables(&self, st: &mut InstanceState, warnings: &mut Vec<RunWarning>) {
        for (variable, plan) in self.instance.variables.iter().enumerate() {
            let Some((fi, write)) = plan.value else { continue };
            let function = &st.functions[fi];
            let value = match &function.panicked {
                Some(message) => VariableValue::Panicked(message.clone()),
                None => VariableValue::Bytes(function.out[write].clone()),
            };
            let before = st.watched.variables[variable].replace(value);
            if let (Some(message), false) = (&function.panicked, matches!(before, Some(VariableValue::Panicked(_)))) {
                warnings.push(RunWarning {
                    code: "E0105",
                    instance: self.instance.path.clone(),
                    message: format!("the `let` `{}` ({}) panicked when it was evaluated for the host, so it has no value: {message}", plan.name, plan.origin),
                });
            }
        }
    }

    /// The crossings that rose through zero at the accepted solution fire their event pins.
    fn accept_crossings(&self, index: usize, st: &mut InstanceState, slots: &SlotView<'_>, acc: &mut WatchAccepted, warnings: &mut Vec<RunWarning>) -> Result<(), AnalogError> {
        let inst = self.instance;
        for (crossing, w) in inst.crossings.iter().enumerate() {
            let Some((fi, write)) = w.value else { continue };
            let v = st.functions[fi].f64(write);
            self.tolerance(w, "ttol", w.ttol, slots)?;
            self.tolerance(w, "etol", w.etol, slots)?;
            // docs/spec §17.3, ABI §9.5: a value that is not finite is no failure; it fires nothing at this solution
            // and, with no previous value kept, nothing at the next one.
            if !v.is_finite() {
                st.watched.crossings[crossing] = None;
                warnings.push(RunWarning {
                    code: "W0501",
                    instance: inst.path.clone(),
                    message: format!("watch `{}` ({}): the expression of a `cross` is not finite: {v}; the crossing does not fire (§17.3)", w.name, w.origin),
                });
                continue;
            }
            let before = st.watched.crossings[crossing].replace(v);
            if before.is_some_and(|b| b <= 0.0) && v > 0.0 {
                acc.fired.push((index, w.event));
            }
        }
        Ok(())
    }

    /// The smallest step bound written at the accepted solution caps the next step.
    fn accept_step_bounds(&self, st: &InstanceState, acc: &mut WatchAccepted) -> Result<(), AnalogError> {
        let inst = self.instance;
        for step_bound in &inst.step_bounds {
            let w = &step_bound.watch;
            let Some((fi, write)) = w.value else { continue };
            let v = st.functions[fi].f64(write);
            // A `bound_step` not executed at this solution writes +∞: it caps nothing (ABI §7.1, the
            // `STEP_BOUND` aspect; analog-structure AS-01 AC 5).
            if v == f64::INFINITY {
                continue;
            }
            // docs/spec §17.2 rule 5 and its resolution: any other cap that is not finite and
            // positive.
            if !(v.is_finite() && v > 0.0) {
                return Err(AnalogError::device(format!(
                    "E0509: instance `{}`: step cap watch `{}` of function `{}` ({}) is {v}, neither finite and positive nor +inf (§17.2)",
                    inst.path, w.name, inst.functions[fi].name, w.origin
                )));
            }
            acc.cap = acc.cap.min(v);
        }
        Ok(())
    }

    /// Appends the `TRACE` records function `f` wrote in the call just made.
    pub fn record_traces(&self, f: &FnPlan, fs: &FnState, iteration: u64, out: &mut Vec<TraceRecord>) {
        for (write, trace) in &f.traces {
            let bytes = &fs.out[*write];
            if bytes.iter().any(|b| *b != 0) {
                out.push(TraceRecord {
                    instance: self.instance.path.clone(),
                    watch: self.instance.traces[*trace].name.clone(),
                    iteration,
                    bytes: bytes.clone(),
                });
            }
        }
    }
}
