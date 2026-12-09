//! The replay of a failed evaluation of a fused unit in the order the functions run when nothing is fused
//! (`digital-performance` design.md §8.9, review R11, `GAPS.md` V27 closed).
//!
//! A unit runs its members' definitions as one function, `evaluate`, in their static order, where the per-instance run
//! interleaves them with the functions outside the unit in the order of its `Dag`, and stops at the first fault. When
//! a call of `evaluate` fails, the engine replays the evaluation from the state before the call, on a copy of the
//! store: every dirty step still ahead of the walk, and every definition of the failed unit, in the order unfused
//! (`UnfusedOrder`), each definition run alone through the unit's `replay` pin, each function seeing what it sees
//! unfused. The first failure of the replay is the run's.
//!
//! A definition runs alone with the definitions of its unit that stand before it unfused: the replay has run each of
//! them without a fault, or none of their reads moved since their last call (a function is pure, ABI §8.4), so only
//! the definition itself can fault, and it reads its unit's slots as they are unfused. Only its own writes land.

use std::collections::{BTreeMap, BTreeSet};

use crate::call_plan::{CallScratch, WritePlace};
use crate::dag::DagStep;
use crate::fused::{UnfusedFunction, UnfusedOrder};
use crate::net::{DigitalNetId, DigitalNetKind};
use crate::plan::{DigitalBinding, DigitalPlan};
use crate::queue::Instant;
use crate::run::{FunctionRun, InstantEnvironment, RelaxGroup, RunStop};
use crate::store::Store;

/// The call a replay stands in for: its instant, its ambient values, and whether it runs in the parameter cone.
pub(crate) struct ReplayCall<'c> {
    /// The instant of the failed call.
    pub(crate) at: Instant,
    /// The ambient values of the failed call.
    pub(crate) ambient: &'c InstantEnvironment,
    /// Whether the walk ran the parameter cone only, on the shadow store.
    pub(crate) cone: bool,
}

/// How one step of a replay ended.
enum ReplayStep {
    /// It ran, or had nothing to run.
    Passed,
    /// It failed: the run stops with this.
    Failed(RunStop),
    /// It cannot be replayed (a relaxing cycle through a definition of a unit, which the fusion plan never makes).
    Unsupported,
}

/// A replay of a failed evaluation: the order unfused, a copy of the store, and the steps of that order still to run.
pub(crate) struct UnfusedReplay<'r> {
    /// The plan whose evaluation failed.
    plan: &'r DigitalPlan,
    /// The functions in the order they run unfused.
    order: UnfusedOrder,
    /// A copy of the store, as the failed call found it; the replay writes only here.
    store: Store,
    /// The positions of `order` still to run, in increasing order.
    dirty: BTreeSet<u32>,
    /// Per unit with definitions, by instance position: its function `evaluate` in the plan's dag.
    evaluates: BTreeMap<usize, usize>,
}

impl<'r> UnfusedReplay<'r> {
    /// The replay of the evaluation of `plan` over `store` whose call of function `failed` (a unit's `evaluate`)
    /// failed, with the dirty positions `pending` of the plan's order still ahead of the walk; `None` when the
    /// functions have no order unfused (a cycle the fused dag did not have).
    pub(crate) fn of(plan: &'r DigitalPlan, store: &Store, pending: &[u32], failed: usize) -> Option<UnfusedReplay<'r>> {
        let order = UnfusedOrder::of(plan.dag(), &plan.nets, &plan.fused).ok()?;
        let dag = plan.dag();
        let evaluates = (0..dag.len())
            .filter_map(|f| {
                let node = dag.function(f);
                let unit = plan.fused.unit(node.instance as usize)?;
                unit.evaluate_fault.is_some_and(|net| node.writes.contains(&net)).then_some((node.instance as usize, f))
            })
            .collect();
        let mut replay = UnfusedReplay { plan, order, store: store.clone(), dirty: BTreeSet::new(), evaluates };
        replay.mark_function(failed);
        for position in pending {
            match &dag.order()[*position as usize] {
                DagStep::Run(f) => replay.mark_function(*f),
                DagStep::Relax { functions, .. } => functions.iter().for_each(|f| replay.mark_function(*f)),
            }
        }
        Some(replay)
    }

    /// Marks the steps unfused of function `f` of the plan's dag: its own, or, for a unit's `evaluate`, every one of its
    /// definitions (a definition whose reads did not move runs as its last call did, without a fault). A unit's
    /// `events` writes only its own trigger, which no function reads: it has no step.
    fn mark_function(&mut self, f: usize) {
        let instance = self.plan.dag().function(f).instance as usize;
        if self.plan.fused.unit(instance).is_none() {
            self.dirty.extend(self.order.outside_position(f).map(|position| position as u32));
        } else if self.evaluates.get(&instance) == Some(&f) {
            self.dirty.extend(self.order.definition_positions(instance).map(|position| position as u32));
        }
    }

    /// Marks the step of every function unfused that reads `net`, after the step at `position`.
    fn mark_readers(&mut self, net: DigitalNetId, position: u32) {
        let dag = self.order.dag();
        self.dirty.extend(dag.readers(net).iter().map(|reader| dag.position(*reader) as u32).filter(|reader| *reader > position));
    }

    /// Runs the steps in the order unfused until one fails: its failure; `None` when none fails, or one cannot be
    /// replayed.
    pub(crate) fn first_failure(mut self, scratch: &mut CallScratch, call: &ReplayCall<'_>) -> Option<RunStop> {
        while let Some(position) = self.dirty.pop_first() {
            let step = self.order.dag().order()[position as usize].clone();
            let ended = match step {
                DagStep::Run(i) => match self.order.function(i) {
                    UnfusedFunction::Outside(f) => self.outside(scratch, call, position, f),
                    UnfusedFunction::Definition { unit, definition } => self.definition(scratch, call, position, (unit, definition)),
                },
                DagStep::Relax { functions, nets } => self.relax(scratch, call, position, &functions, &nets),
            };
            match ended {
                ReplayStep::Passed => {}
                ReplayStep::Failed(stop) => return Some(stop),
                ReplayStep::Unsupported => return None,
            }
        }
        None
    }

    /// Whether function `f` of the plan's dag runs in this walk: every one, or in a cone walk the cone's only.
    fn runs(&self, call: &ReplayCall<'_>, f: usize) -> bool {
        !call.cone || self.plan.cone()[f]
    }

    /// Calls function `f` of the plan's dag over the copy: `Err` with the run's stop when it fails.
    fn call(&self, scratch: &mut CallScratch, call: &ReplayCall<'_>, f: usize) -> Result<(), RunStop> {
        FunctionRun::invoke(self.plan, &self.store, scratch, call.ambient, f).map_err(|error| FunctionRun::failed_function(self.plan, scratch, call.at, f, call.cone, error).stop)
    }

    /// Runs the function `f` of an instance that is no unit, at `position`: its writes land, and a change marks the
    /// functions that read it.
    fn outside(&mut self, scratch: &mut CallScratch, call: &ReplayCall<'_>, position: u32, f: usize) -> ReplayStep {
        if !self.runs(call, f) {
            return ReplayStep::Passed;
        }
        if let Err(stop) = self.call(scratch, call, f) {
            return ReplayStep::Failed(stop);
        }
        for net in self.land(scratch, f, |_| true, None) {
            self.mark_readers(net, position);
        }
        ReplayStep::Passed
    }

    /// Runs definition `definition` of the unit at instance position `unit` alone, at `position`: the unit's `replay`
    /// marks it and the definitions of the unit that stand before it unfused. Its writes to a port's net land and mark
    /// their readers on a change; a write to a slot of the unit lands nowhere (only the unit's own definitions read it,
    /// and each runs with those before it), and marks its readers.
    fn definition(&mut self, scratch: &mut CallScratch, call: &ReplayCall<'_>, position: u32, (unit, definition): (usize, usize)) -> ReplayStep {
        let plan = self.plan;
        let (Some(&f), Some(table)) = (self.evaluates.get(&unit), plan.fused.unit(unit)) else { return ReplayStep::Unsupported };
        let (Some(net), Some(written)) = (table.replay, table.definitions.get(definition)) else { return ReplayStep::Unsupported };
        if !self.runs(call, f) {
            return ReplayStep::Passed;
        }
        let positions: Vec<usize> = self.order.definition_positions(unit).collect();
        let marks = table.replay_marks(self.store.value(net).len(), |other| positions[other] <= position as usize);
        self.store.write(net, 0, &marks);
        if let Err(stop) = self.call(scratch, call, f) {
            return ReplayStep::Failed(stop);
        }
        let landed = self.land(scratch, f, |net| written.writes.contains(&net), None);
        for net in written.writes.iter().filter(|net| landed.contains(net) || !Self::is_bound(plan, f, **net)) {
            self.mark_readers(*net, position);
        }
        ReplayStep::Passed
    }

    /// Whether a write of function `f` of the plan's dag is bound to `net`.
    fn is_bound(plan: &DigitalPlan, f: usize, net: DigitalNetId) -> bool {
        let node = plan.dag().function(f);
        let inst = &plan.instances[node.instance as usize];
        let call_plan = plan.call_plans.plan(node.instance as usize, node.function_index as usize);
        call_plan.writes.iter().any(|cell| matches!(cell.place, WritePlace::Pin(pin) if inst.pins[pin].net() == Some(net)))
    }

    /// Runs the relaxing cycle of `functions` through `nets` at `position` as the walk does (`FunctionRun::relax`):
    /// the `RELAX` nets at zero bytes, passes until no written byte moves, at most `nets.len() + 1`, `E0511` after
    /// them; then each written net that moved, and each event the passes fired, marks its readers.
    fn relax(&mut self, scratch: &mut CallScratch, call: &ReplayCall<'_>, position: u32, functions: &[usize], nets: &[DigitalNetId]) -> ReplayStep {
        let outside: Option<Vec<usize>> = functions.iter().map(|i| if let UnfusedFunction::Outside(f) = self.order.function(*i) { Some(f) } else { None }).collect();
        let Some(outside) = outside else { return ReplayStep::Unsupported };
        if outside.iter().any(|f| !self.runs(call, *f)) {
            return ReplayStep::Passed;
        }
        let group = RelaxGroup::new(self.plan, &outside, nets);
        let before = group.snapshot(&self.store);
        for net in nets {
            let zeros = vec![0u8; self.store.value(*net).len()];
            self.store.write(*net, 0, &zeros);
        }
        let mut fires = Vec::new();
        for _ in 0..nets.len() + 1 {
            let passed = group.snapshot(&self.store);
            for f in &group.functions {
                if let Err(stop) = self.call(scratch, call, *f) {
                    return ReplayStep::Failed(stop);
                }
                self.land(scratch, *f, |_| true, Some(&mut fires));
            }
            if passed == group.snapshot(&self.store) {
                let moved: Vec<DigitalNetId> = group.written.iter().zip(&before).filter(|(net, bytes)| self.store.value(**net) != bytes.as_slice()).map(|(net, _)| *net).collect();
                for net in &fires {
                    self.store.fire(*net);
                }
                for net in moved.into_iter().chain(fires) {
                    self.mark_readers(net, position);
                }
                return ReplayStep::Passed;
            }
        }
        ReplayStep::Failed(RunStop::Error(group.unsettled(self.plan, call.at)))
    }

    /// Lands the writes of function `f` of the plan's dag whose net `lands` admits, in the order of its writes, on the
    /// copy: an event fires (gathered into `fires`, when given, as a pass of a relaxing cycle gathers them), any other
    /// write is written to its net or its element. The nets that moved or fired, outside a pass.
    fn land(&mut self, scratch: &CallScratch, f: usize, lands: impl Fn(DigitalNetId) -> bool, mut fires: Option<&mut Vec<DigitalNetId>>) -> Vec<DigitalNetId> {
        let plan = self.plan;
        let node = plan.dag().function(f);
        let inst = &plan.instances[node.instance as usize];
        let call_plan = plan.call_plans.plan(node.instance as usize, node.function_index as usize);
        let written = scratch.writes.region(call_plan.write_bytes);
        let mut moved = Vec::new();
        for cell in call_plan.writes {
            let WritePlace::Pin(pin) = cell.place else { continue };
            let (net, element) = match inst.pins[pin] {
                DigitalBinding::Net(net) => (net, None),
                DigitalBinding::ArrayElement { net, element } => (net, Some(element)),
                _ => continue,
            };
            if !lands(net) {
                continue;
            }
            let bytes = &written[cell.range()];
            let changed = match (plan.nets[net.0 as usize].kind == DigitalNetKind::Event, element, fires.as_deref_mut()) {
                (true, _, Some(fires)) => {
                    if bytes[0] != 0 && !fires.contains(&net) {
                        fires.push(net);
                    }
                    false
                }
                (true, _, None) => {
                    if bytes[0] != 0 {
                        self.store.fire(net);
                    }
                    bytes[0] != 0
                }
                (false, Some(element), _) => self.store.write_element(net, element, 0, bytes),
                (false, None, _) => self.store.write(net, 0, bytes),
            };
            if changed && fires.is_none() {
                moved.push(net);
            }
        }
        moved
    }
}

