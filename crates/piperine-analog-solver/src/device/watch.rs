//! Watches and the accept step (abi.md §4.3 watch table, A5; design
//! Watches, `accept`). At an accepted solution: a `VAR` watch's bytes become
//! readable by instance path and name; a `CROSS` watch whose value went from
//! `≤ 0` at the previous accepted solution to `> 0` at this one reports its
//! event pin as fired; the smallest `CAP` value bounds the next step. A
//! `TRACE` watch is recorded at every evaluation of its function that writes
//! it (anything but the all-zero canonical empty value of P3), stamped with
//! the Newton iteration, and is not part of a snapshot: a record survives a
//! restore.

use piperine_abi::raw::watch;
use piperine_abi::shape::index::EventPinIndex;

use crate::error::AnalogError;

use super::assembly::{FnState, InstanceState};
use super::slot_view::SlotView;
use super::plan::{FnPlan, DeviceInstancePlan, WatchPlan};

/// What an accepted solution reports.
#[derive(Clone, Debug, PartialEq)]
pub struct WatchAccepted {
    /// `(instance, event pin)` of each `CROSS` watch that fired here.
    pub fired: Vec<(usize, EventPinIndex)>,
    /// The smallest `CAP` value evaluated here; infinite when there is none.
    pub cap: f64,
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

/// What persists of one watch between accepted solutions.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Watched {
    /// A `VAR`'s bytes at the last accepted solution.
    pub var: Option<Vec<u8>>,
    /// A `CROSS`'s value at the last accepted solution.
    pub cross: Option<f64>,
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

    /// The `ttol` or `etol` of `CROSS` watch `w` (`which` names it) from its pin's slot: `None`
    /// for `DEFAULT`, and for a pin the discrete side has not written yet (the operating point's
    /// first solve comes before the parameter cone's first run: the tolerance is unknown, §17.3
    /// rule 5). A value that is not finite and positive is `E0510` (§17.3).
    pub fn tolerance(&self, w: &WatchPlan, which: &str, slot: Option<usize>, slots: &SlotView<'_>) -> Result<Option<f64>, AnalogError> {
        let Some(v) = slot.and_then(|s| slots.written_real(s)) else { return Ok(None) };
        if !(v.is_finite() && v > 0.0) {
            return Err(AnalogError::device(format!(
                "E0510: instance `{}`: crossing watch `{}` ({}) has {which} = {v}, not finite and positive (§17.3)",
                self.instance.path, w.name, w.origin
            )));
        }
        Ok(Some(v))
    }

    /// Applies the accepted solution's watches of instance `index`; `slots` are the assembly's
    /// discrete slots (a `CROSS` watch's tolerances).
    pub fn accept(&self, index: usize, st: &mut InstanceState, slots: &SlotView<'_>, acc: &mut WatchAccepted) -> Result<(), AnalogError> {
        let inst = self.instance;
        for (wi, w) in inst.watches.iter().enumerate() {
            let Some((fi, slot)) = w.value else { continue };
            let fs = &st.functions[fi];
            if w.kind == watch::VAR {
                st.watched[wi].var = Some(fs.out[slot].clone());
                continue;
            }
            if w.kind != watch::CROSS && w.kind != watch::CAP {
                continue;
            }
            let v = fs.f64(slot);
            if w.kind == watch::CAP {
                // A `bound_step` not executed at this solution writes +∞: it caps nothing (abi.md, the
                // `CAP` row; analog-structure AS-01 AC 5).
                if v == f64::INFINITY {
                    continue;
                }
                // docs/spec §17.2 rule 5 and its resolution: any other cap that is not finite and
                // positive.
                if !(v.is_finite() && v > 0.0) {
                    return Err(AnalogError::device(format!(
                        "E0509: instance `{}`: step cap watch `{}` ({}) is {v}, neither finite and positive nor +inf (§17.2)",
                        inst.path, w.name, w.origin
                    )));
                }
                acc.cap = acc.cap.min(v);
                continue;
            }
            // abi.md A4: NaN is an unknown value, not a failure; it fires nothing at this solution
            // and, with no previous value kept, nothing at the next one. Only an infinity fails.
            if v.is_infinite() {
                return Err(AnalogError::device(format!(
                    "instance `{}`: watch `{}` ({}) is not finite: {v} (abi.md A4)",
                    inst.path, w.name, w.origin
                )));
            }
            self.tolerance(w, "ttol", w.ttol, slots)?;
            self.tolerance(w, "etol", w.etol, slots)?;
            if v.is_nan() {
                st.watched[wi].cross = None;
                continue;
            }
            let before = st.watched[wi].cross.replace(v);
            if before.is_some_and(|b| b <= 0.0) && v > 0.0 {
                acc.fired.push((index, w.event));
            }
        }
        Ok(())
    }

    /// Appends the `TRACE` records function `f` wrote in the call just made.
    pub fn record_traces(&self, f: &FnPlan, fs: &FnState, iteration: u64, out: &mut Vec<TraceRecord>) {
        for (slot, wi) in &f.traces {
            let bytes = &fs.out[*slot];
            if bytes.iter().any(|b| *b != 0) {
                out.push(TraceRecord {
                    instance: self.instance.path.clone(),
                    watch: self.instance.watches[*wi].name.clone(),
                    iteration,
                    bytes: bytes.clone(),
                });
            }
        }
    }
}
