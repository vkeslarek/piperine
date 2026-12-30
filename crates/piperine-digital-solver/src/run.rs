//! Calling the devices (ABI §7 functions, §8.5 reactions): the discrete
//! functions to a fixed point over the levelized order (D), and the reactions
//! of one microstep on one snapshot with the commit path (R).
//!
//! Both read and write through `Store` and call devices only through
//! `piperine_abi::caller::DeviceHandle`.

use piperine_abi::seconds::Seconds;
use std::collections::BTreeSet;
use piperine_abi::caller::{CallError, ElementSource, RequestedCommit, ViewHandle};
use piperine_abi::device::ReactionOutcome;
use piperine_abi::raw::{aspect, status};
use piperine_abi::shape::specification::Aspect;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::reading::{CellReading, CellSource, InstanceReading, PinAspect, PinReading, ReactionReading, StatementReading};

use crate::dag::DagStep;
use crate::net::{DigitalNetId, DigitalNetKind, DigitalNetSpec};
use crate::observe::{ObservationBuffer, RecordOrigin};
use crate::plan::{PlanAnalysis, DigitalBinding, DigitalPlan, DigitalInstancePlan};
use crate::pin_tables::{PinPlace, PinTables};
use crate::call_plan::{CallPlan, CallScratch, DeviceCalls, ReadPlace, WritePlace};
use crate::commit_bytes::{CommitBytes, SpareBytes};
use crate::queue::{Instant, Pending, PendingKind, Queue, QueueWriter};
use crate::settle::SettleCommits;
use crate::store::Store;
use crate::tangent::commit::CommitTangents;
use crate::tick::{Due, TickResolution, DigitalTick};
use crate::error::DigitalError;
use crate::fused::{FusedMemberPlace, FusedUnit, HeldObservation};
use crate::replay::{ReplayCall, UnfusedReplay};

/// The values a call reads that are not pins: time, `STATIC`, `TICK`, `HORIZON`, and the
/// continuation values `GMIN` and `SOURCE_SCALE` (ABI §7.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstantEnvironment {
    /// The current evaluation tick.
    pub tick: DigitalTick,
    /// Seconds: the tick times the resolution.
    pub time: f64,
    /// Whether the evaluation is static.
    pub is_static: bool,
    /// The horizon passed to ordinary reactions.
    pub horizon: DigitalTick,
    /// The `HORIZON` of a reaction a `CROSS` watch can reach.
    pub crossing_horizon: DigitalTick,
    /// `GMIN` and `SOURCE_SCALE`: the values the owner set (`Digital::set_continuation`).
    pub gmin: f64,
    /// The source scaling continuation value set by the owner.
    pub source_scale: f64,
}

impl InstantEnvironment {
    /// The ambient of an instant at `tick`, with `HORIZON` the tick itself, `GMIN` 0 and
    /// `SOURCE_SCALE` 1.
    pub fn at(tick: DigitalTick, seconds_per_tick: f64) -> InstantEnvironment {
        InstantEnvironment {
            tick,
            time: tick.0 as f64 * seconds_per_tick,
            is_static: false,
            horizon: tick,
            crossing_horizon: tick,
            gmin: 0.0,
            source_scale: 1.0,
        }
    }
}

/// The steps of the dag's order whose functions run in the next walk, as positions of the order: a membership bit per
/// position, a count, and a min-heap of the dirty positions a walk still reaches. A walk pops them in increasing
/// position, the order the flag walk visited them in. A step that dirties a later one pushes it into the heap; one
/// that dirties itself or an earlier one leaves it for the next walk, as the flag walk did. A relax step is one
/// position, holding its functions.
#[derive(Clone, Debug)]
pub struct DirtyOrder {
    /// Per position of the order: whether it is dirty.
    member: Vec<bool>,
    /// How many positions are dirty.
    count: usize,
    /// Dirty positions ahead of the walk, smallest first; an entry whose bit was cleared since is skipped.
    ahead: BinaryHeap<Reverse<u32>>,
    /// Dirty positions at or behind the walk's: the next walk's.
    behind: Vec<u32>,
    /// The position the walk is at, while one runs.
    cursor: Option<u32>,
    /// How many positions walks have popped (a diagnostic).
    visited: u64,
    /// What the walk ran and changed, while a run with gradients asks for it (`log_walk`); `None` in any other run.
    log: Option<WalkLog>,
}

/// What a walk over the functions did, in the order it did it: what the derivatives of the definitions follow.
#[derive(Clone, Debug, Default)]
pub(crate) struct WalkLog {
    /// The positions of the order it ran.
    pub(crate) ran: Vec<u32>,
    /// The nets it changed, each with the element of an array net.
    pub(crate) changed: Vec<(DigitalNetId, Option<u64>)>,
}

/// The dirty positions of a `DirtyOrder`, in increasing order: what a mark or a checkpoint saves of it, in the size of
/// what is dirty, not of the order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirtyContent(Vec<u32>);

impl DirtyContent {
    /// How many positions are saved.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether no position is saved.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl DirtyOrder {
    /// Every step dirty: the first instant of a run (F3).
    pub fn all(plan: &DigitalPlan) -> DirtyOrder {
        let steps = plan.dag().order().len();
        DirtyOrder {
            member: vec![true; steps],
            count: steps,
            ahead: (0..steps as u32).map(Reverse).collect(),
            behind: Vec::new(),
            cursor: None,
            visited: 0,
            log: None,
        }
    }

    /// No step dirty: an instant whose writes mark the steps they reach.
    pub fn none(plan: &DigitalPlan) -> DirtyOrder {
        let steps = plan.dag().order().len();
        DirtyOrder { member: vec![false; steps], count: 0, ahead: BinaryHeap::new(), behind: Vec::new(), cursor: None, visited: 0, log: None }
    }

    /// Starts to log what the next walk does, until `take_log`.
    pub(crate) fn log_walk(&mut self) {
        self.log = Some(WalkLog::default());
    }

    /// Ends the log `log_walk` started: what the walk did.
    pub(crate) fn take_log(&mut self) -> WalkLog {
        self.log.take().unwrap_or_default()
    }

    /// Notes in the log, when there is one, that the walk ran the step at `position`.
    fn note_run(&mut self, position: u32) {
        if let Some(log) = &mut self.log {
            log.ran.push(position);
        }
    }

    /// Notes in the log, when there is one, that a write changed `net`, or its `element`.
    fn note_change(&mut self, net: DigitalNetId, element: Option<u64>) {
        if let Some(log) = &mut self.log {
            log.changed.push((net, element));
        }
    }

    /// Marks the step of every function that reads `net`.
    pub fn mark_net(&mut self, plan: &DigitalPlan, net: DigitalNetId) {
        for f in plan.dag().readers(net) {
            self.mark(plan.dag().position(*f) as u32);
        }
    }

    /// Marks the step at `position`: ahead of a running walk it joins this walk, otherwise the next.
    fn mark(&mut self, position: u32) {
        if self.member[position as usize] {
            return;
        }
        self.member[position as usize] = true;
        self.count += 1;
        match self.cursor {
            Some(cursor) if position <= cursor => self.behind.push(position),
            _ => self.ahead.push(Reverse(position)),
        }
    }

    /// The step at `position` is no longer dirty.
    fn clear(&mut self, position: u32) {
        if self.member[position as usize] {
            self.member[position as usize] = false;
            self.count -= 1;
        }
    }

    /// Whether no step is dirty, in O(1).
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// How many steps are dirty.
    pub fn len(&self) -> usize {
        self.count
    }

    /// How many positions the walks have popped since the order was made (a diagnostic): the dirty steps they reached,
    /// whatever the size of the order.
    pub fn visited(&self) -> u64 {
        self.visited
    }

    /// The next dirty position of the walk, past the last one it returned, if any.
    fn next_step(&mut self) -> Option<u32> {
        while let Some(Reverse(position)) = self.ahead.pop() {
            self.visited += 1;
            let passed = self.cursor.is_some_and(|cursor| position <= cursor);
            if self.member[position as usize] && !passed {
                self.cursor = Some(position);
                return Some(position);
            }
        }
        None
    }

    /// The dirty positions still ahead of the running walk, in increasing order.
    fn pending(&self) -> Vec<u32> {
        let ahead = |position: &u32| self.member[*position as usize] && self.cursor.is_none_or(|cursor| *position > cursor);
        let mut positions: Vec<u32> = self.ahead.iter().map(|Reverse(position)| *position).filter(ahead).collect();
        positions.sort_unstable();
        positions.dedup();
        positions
    }

    /// Leaves the dirty step at `position`, which the walk passes, to the next walk.
    fn defer(&mut self, position: u32) {
        self.behind.push(position);
    }

    /// Ends a walk: what it left behind is the next walk's.
    fn end_walk(&mut self) {
        self.cursor = None;
        let behind = std::mem::take(&mut self.behind);
        self.ahead.extend(behind.iter().map(|position| Reverse(*position)));
        self.behind = behind;
        self.behind.clear();
    }

    /// The dirty positions, saved in the size of what is dirty.
    pub fn content(&self) -> DirtyContent {
        let mut positions: Vec<u32> = self.ahead.iter().map(|Reverse(position)| *position).chain(self.behind.iter().copied()).filter(|position| self.member[*position as usize]).collect();
        positions.sort_unstable();
        positions.dedup();
        DirtyContent(positions)
    }

    /// Makes `content` the dirty positions, in the size of what is dirty now and of `content`.
    pub fn restore(&mut self, content: &DirtyContent) {
        for Reverse(position) in self.ahead.drain() {
            self.member[position as usize] = false;
        }
        for position in self.behind.drain(..) {
            self.member[position as usize] = false;
        }
        self.count = 0;
        self.cursor = None;
        for position in &content.0 {
            self.mark(*position);
        }
    }
}

/// A call of a function that failed.
pub(crate) struct FailedFunction {
    /// What the run stops with if this failure is its first.
    pub(crate) stop: RunStop,
    /// Whether the function is a unit's and a definition of a member faulted.
    pub(crate) by_definition: bool,
}

/// Why a walk over the functions stopped.
pub(crate) enum RunStop {
    Error(DigitalError),
    /// A function of the cone returned `RESHAPE`: the instance's path.
    Reshape(String),
}

impl From<DigitalError> for RunStop {
    fn from(e: DigitalError) -> RunStop {
        RunStop::Error(e)
    }
}

/// The bytes of one element of an array net a cell reads.
struct RunElementPart;

impl RunElementPart {
    /// Hands `fill` the bytes of `aspect` of `element` of array net `net` as of the microstep the store is in.
    fn fill(store: &Store, net: DigitalNetId, element: u64, aspect: PinAspect, fill: impl FnOnce(&[u8])) {
        match aspect {
            PinAspect::Value => fill(store.element_value(net, element)),
            PinAspect::Previous => fill(store.element_previous(net, element)),
            PinAspect::Changed => fill(&[store.element_changed(net, element) as u8]),
        }
    }
}

/// An array pin's elements as a reaction's `WHOLE_ARRAY` read sees them: a window of an array net at the snapshot (R2).
struct WindowView<'a> {
    store: &'a Store,
    net: DigitalNetId,
    /// The array net's element the pin's element 0 is.
    first: u64,
    length: u64,
    size: u32,
}

impl ElementSource for WindowView<'_> {
    fn element_count(&self) -> u64 {
        self.length
    }

    fn element_size(&self) -> u32 {
        self.size
    }

    fn element(&self, element: u64, aspect: u32) -> &[u8] {
        let at = self.first + element;
        match aspect {
            aspect::DISCRETE_PIN_VALUE => self.store.element_value(self.net, at),
            aspect::DISCRETE_PIN_PREVIOUS => self.store.element_previous(self.net, at),
            _ if self.store.element_changed(self.net, at) => &[1],
            _ => &[0],
        }
    }
}

/// The `WHOLE` reads of one reaction.
struct WholeReads;

impl WholeReads {
    /// The windows of reaction `reaction`'s `WHOLE` reads, in the order the reads are listed: each is the array net an
    /// array pin is bound to, or the run of elements of it (R2: the store is the microstep's snapshot).
    fn windows<'s>(store: &'s Store, reading: &InstanceReading, reaction: usize, pins: &PinTables<DigitalBinding>) -> Vec<WindowView<'s>> {
        let Some(reaction) = reading.reactions.get(reaction) else { return Vec::new() };
        Self::windows_of(store, reading, &reaction.reads, pins)
    }

    /// The windows of the `WHOLE` reads among `reads`, in their order.
    fn windows_of<'s>(store: &'s Store, reading: &InstanceReading, reads: &[CellReading], pins: &PinTables<DigitalBinding>) -> Vec<WindowView<'s>> {
        let mut windows = Vec::new();
        for c in reads.iter().filter(|c| c.is_whole()) {
            let Some(pin) = c.pin() else { continue };
            let size = reading.pins.get(pin).map_or(0, |pin| pin.size);
            match pins[pin] {
                DigitalBinding::Net(net) => {
                    let length = store.array(net).map_or(0, |array| array.count());
                    windows.push(WindowView { store, net, first: 0, length, size });
                }
                DigitalBinding::ArrayWindow { net, first, length } => windows.push(WindowView { store, net, first, length, size }),
                _ => {}
            }
        }
        windows
    }
}

/// What one call reads: the pins' bindings, the store's bytes, the ambient values and the analog samples.
struct CellReader<'r> {
    /// The bindings of the instance's pins.
    pins: &'r PinTables<DigitalBinding>,
    /// The microstep's snapshot.
    store: &'r Store,
    /// The ambient values (time, horizon, `STATIC`).
    ambient: &'r InstantEnvironment,
    /// The continuous values the analog side sampled.
    samples: &'r [f64],
}

impl<'r> CellReader<'r> {
    /// The store's own bytes for a read at `place`, when they serve: the value or the previous value of a net of one
    /// carrier the pin is bound to, at least `length` long, cut to `length`.
    fn in_place(&self, place: ReadPlace, length: usize) -> Option<&'r [u8]> {
        let ReadPlace::Store { pin, previous } = place else { return None };
        if let DigitalBinding::Field { net, offset } = self.pins[pin] {
            // no read of a param net is of what it held before its last change
            return if previous { None } else { self.store.value(net).get(offset as usize..offset as usize + length) };
        }
        let DigitalBinding::Net(id) = self.pins[pin] else { return None };
        if self.store.array(id).is_some() {
            return None;
        }
        let bytes = if previous { self.store.previous(id) } else { self.store.value(id) };
        bytes.get(..length)
    }

    /// Fills the scratch `region` with every read of `plan` the store's own bytes do not serve: a whole array with the
    /// view of the next of `views` (which must outlive the call: the view points into it), any other read with what
    /// its cell names.
    fn fill_reads(&self, plan: &CallPlan<'_>, views: &[ViewHandle<'_>], region: &mut [u8]) {
        let mut whole = views.iter();
        for cell in plan.reads {
            let c = &cell.reading;
            let out = &mut region[cell.range()];
            match cell.place {
                ReadPlace::Whole => {
                    let view = whole.next().expect("one view per WHOLE_ARRAY read").view();
                    out.copy_from_slice(&view.as_bytes()[..cell.length]);
                }
                place if self.in_place(place, cell.length).is_some() => {}
                _ => self.fill(c, c.element, out),
            }
        }
    }

    /// Fills `out`, the buffer a function writes through `c`, with what the writers of the cell's net last gave it: under
    /// a force of the host, the bytes under it, so that a function that writes a part of the net never hands forced
    /// bytes back as its own.
    fn fill_write(&self, c: &CellReading, out: &mut [u8]) {
        if !self.store.is_forcing() {
            return self.fill(c, 0, out);
        }
        let CellSource::Pin { pin, aspect: PinAspect::Value } = c.source else { return self.fill(c, 0, out) };
        let under = match self.pins[pin] {
            DigitalBinding::Net(net) => self.store.under_force(net, self.store.array(net).map(|_| 0)),
            DigitalBinding::ArrayElement { net, element } => self.store.under_force(net, Some(element)),
            DigitalBinding::ArrayWindow { net, first, .. } => self.store.under_force(net, Some(first)),
            DigitalBinding::Sample(_) | DigitalBinding::Absent | DigitalBinding::Field { .. } => None,
        };
        match under {
            Some(under) => {
                let length = under.len().min(out.len());
                out.fill(0);
                out[..length].copy_from_slice(&under[..length]);
            }
            None => self.fill(c, 0, out),
        }
    }

    /// Fills `out` with what `c` names at `element`: its first bytes, the rest zero.
    fn fill(&self, c: &CellReading, element: u64, out: &mut [u8]) {
        let (store, ambient) = (self.store, self.ambient);
        out.fill(0);
        let len = out.len();
        let buf = out;
        let fill = |buf: &mut [u8], src: &[u8]| {
            let n = src.len().min(len);
            buf[..n].copy_from_slice(&src[..n]);
        };
        match c.source {
            CellSource::Pin { pin, aspect } => match self.pins[pin] {
                DigitalBinding::Net(id) if store.array(id).is_none() => match aspect {
                    PinAspect::Value => fill(&mut *buf, store.value(id)),
                    PinAspect::Previous => fill(&mut *buf, store.previous(id)),
                    PinAspect::Changed => fill(&mut *buf, &[store.changed(id) as u8]),
                },
                // an array pin read at a constant element, or a scalar pin on one element of an array net (a window)
                DigitalBinding::Net(id) => RunElementPart::fill(store, id, element, aspect, |bytes| fill(&mut *buf, bytes)),
                DigitalBinding::ArrayElement { net, element: first } => RunElementPart::fill(store, net, first, aspect, |bytes| fill(&mut *buf, bytes)),
                DigitalBinding::ArrayWindow { net, first, .. } => RunElementPart::fill(store, net, first + element, aspect, |bytes| fill(&mut *buf, bytes)),
                DigitalBinding::Field { net, offset } => match aspect {
                    PinAspect::Value => fill(&mut *buf, &store.value(net)[offset as usize..]),
                    // a pin whose change is read has a net of its own
                    PinAspect::Previous | PinAspect::Changed => {}
                },
                DigitalBinding::Sample(i) => fill(&mut *buf, &self.samples.get(i as usize).copied().unwrap_or(0.0).to_le_bytes()),
                DigitalBinding::Absent => {}
            },
            CellSource::Ambient(read) => match read {
                Aspect::Time => fill(&mut *buf, &ambient.time.to_le_bytes()),
                Aspect::Equilibrium => fill(&mut *buf, &[ambient.is_static as u8]),
                Aspect::Tick => fill(&mut *buf, &ambient.tick.0.to_le_bytes()),
                Aspect::Horizon => fill(&mut *buf, &ambient.horizon.0.to_le_bytes()),
                Aspect::MinimumConductance => fill(&mut *buf, &ambient.gmin.to_le_bytes()),
                Aspect::SourceScale => fill(&mut *buf, &ambient.source_scale.to_le_bytes()),
                // No sweep runs on the digital side: the frequency it reads is zero.
                _ => {}
            },
            CellSource::Nothing => {}
        }
    }
}

/// Where the writes of a function call land.
enum Landing<'f> {
    /// Observed, as a microstep sees them: a change dirties the readers, an event fires.
    Observed,
    /// In the store unobserved, the events they fire gathered once each (a pass of a relaxing cycle).
    Pass(&'f mut Vec<DigitalNetId>),
}

/// One relaxing cycle (ABI §9.1) as its passes run it.
pub(crate) struct RelaxGroup<'g> {
    /// The functions of the cycle: first those that write no `RELAX` net, then the drives.
    pub(crate) functions: Vec<usize>,
    /// The cycle's `RELAX` nets.
    pub(crate) nets: &'g [DigitalNetId],
    /// Every net a function of the cycle writes, once each, in the order the functions write them.
    pub(crate) written: Vec<DigitalNetId>,
}

impl<'g> RelaxGroup<'g> {
    /// The cycle of `functions` through `nets`, its functions ordered so that the first pass reads what `resolve` of
    /// the absent drives gives and not what an earlier relaxation left on those nets (§8.2.3 steps 1 and 2).
    pub(crate) fn new(plan: &DigitalPlan, functions: &[usize], nets: &'g [DigitalNetId]) -> RelaxGroup<'g> {
        let writes_relax = |f: &usize| plan.dag().function(*f).writes.iter().any(|w| nets.contains(w));
        let functions: Vec<usize> =
            functions.iter().copied().filter(|f| !writes_relax(f)).chain(functions.iter().copied().filter(|f| writes_relax(f))).collect();
        let mut written: Vec<DigitalNetId> = Vec::new();
        for f in &functions {
            for w in &plan.dag().function(*f).writes {
                if !written.contains(w) {
                    written.push(*w);
                }
            }
        }
        RelaxGroup { functions, nets, written }
    }

    /// The bytes of every written net, in `written` order, as the functions of the cycle read them: a net the host forces
    /// does not move, so a pass that moves nothing here has read what the cycle settles on.
    pub(crate) fn snapshot(&self, store: &Store) -> Vec<Vec<u8>> {
        self.written.iter().map(|n| store.value(*n).to_vec()).collect()
    }

    /// The bytes the functions of the cycle last gave every written net, in `written` order: `snapshot`, but for a net
    /// the host forces, whose bytes lie under the force.
    fn given(&self, store: &Store) -> Vec<Vec<u8>> {
        self.written.iter().map(|n| store.written(*n, None).to_vec()).collect()
    }

    /// `E0511`: the cycle still moved after its bounded passes; the loop's drives in name order (spec §8.2.3 step 4).
    pub(crate) fn unsettled(&self, plan: &DigitalPlan, at: Instant) -> DigitalError {
        let mut drives: Vec<String> = self.nets.iter().map(|n| plan.nets[n.0 as usize].name.clone()).collect();
        drives.sort();
        DigitalError::Unsettled { code: "E0511", tick: at.0.0, drives }
    }
}

/// What the passes of a relaxing cycle settled on.
struct SettledCycle {
    /// The settled bytes of every written net, in the group's `written` order.
    after: Vec<Vec<u8>>,
    /// The event nets the cycle's functions fired, once each.
    fires: Vec<DigitalNetId>,
}

/// D, the discrete functions (ABI §7): the plan, the store they read and write, the functions still to run, and
/// what the run observes. Every write through it observes a change and dirties the functions that read the net.
pub struct FunctionRun<'a> {
    /// The plan whose functions run.
    plan: &'a DigitalPlan,
    /// The nets the functions read and write.
    store: &'a mut Store,
    /// The functions still to run: a write dirties the readers of its net.
    dirty: &'a mut DirtyOrder,
    /// What the run observes: every change a write makes.
    observer: &'a mut ObservationBuffer,
}

impl<'a> FunctionRun<'a> {
    /// A run of `plan`'s functions over `store`, with `dirty` the functions to run and `observer` what it observes.
    pub fn new(plan: &'a DigitalPlan, store: &'a mut Store, dirty: &'a mut DirtyOrder, observer: &'a mut ObservationBuffer) -> FunctionRun<'a> {
        FunctionRun { plan, store, dirty, observer }
    }

    /// Writes `bytes` at `offset` of `net`: observes and dirties the readers on a change.
    /// A write of a state net of a fused unit observes each watched slice in it as its member net (design.md §8.5).
    pub fn write_net(&mut self, net: DigitalNetId, offset: u32, bytes: &[u8], at: Instant) -> bool {
        let slices = self.observer.watches_slices_in(&self.plan.fused, net, self.store.value(net));
        let first = slices && self.store.is_first(net);
        let block = self.plan.param_blocks().of_net(net).filter(|_| self.observer.watches_block(net));
        let before = block.map(|block| (block, self.store.value(net).to_vec()));
        let changed = self.store.write(net, offset, bytes);
        if changed && let Some((block, before)) = &before {
            self.observer.observe_params(&self.plan.names, block, before, self.store.value(net), at);
        }
        if changed && slices {
            self.observer.observe_slices(&self.plan.names, net, first, self.store.value(net), at);
        }
        if changed {
            // the pin of a record stream delivers the record (`ObserveObservation::Record`), not a value of a net: it may share its path
            // with a signal of the same size, and a host could not tell the two apart
            if !self.plan.nets[net.0 as usize].record && self.plan.nets[net.0 as usize].block.is_none() {
                self.observer.observe_change(&self.plan.names, net, None, at, self.store.value(net));
            }
            self.dirty.mark_net(self.plan, net);
            self.dirty.note_change(net, None);
        }
        changed
    }

    /// Writes `bytes` at `offset` of `element` of array net `net`: observes and dirties the readers on a change.
    pub fn write_element(&mut self, net: DigitalNetId, element: u64, offset: u32, bytes: &[u8], at: Instant) -> bool {
        let changed = self.store.write_element(net, element, offset, bytes);
        if changed {
            self.observer.observe_change(&self.plan.names, net, Some(element), at, self.store.element_value(net, element));
            self.dirty.mark_net(self.plan, net);
            self.dirty.note_change(net, Some(element));
        }
        changed
    }

    /// Writes `bytes` over the whole of `net`, or of its `element`: `write_net` or `write_element`.
    fn write_place(&mut self, net: DigitalNetId, element: Option<u64>, bytes: &[u8], at: Instant) -> bool {
        match element {
            Some(element) => self.write_element(net, element, 0, bytes, at),
            None => self.write_net(net, 0, bytes, at),
        }
    }

    /// Forces `net`, or its `element`, to `bytes`: a change it makes is observed and dirties the readers as any write's,
    /// and what the writers gave stays under the force.
    pub fn force(&mut self, net: DigitalNetId, element: Option<u64>, bytes: &[u8], at: Instant) {
        let under = self.store.lift_force(net, element).unwrap_or_else(|| self.store.value_at(net, element).to_vec());
        self.write_place(net, element, bytes, at);
        self.store.lay_force(net, element, under);
    }

    /// Releases `net`, or its `element`, from its force: it takes what its writers last gave it, a change like any other.
    /// Whether it was forced.
    pub fn release(&mut self, net: DigitalNetId, element: Option<u64>, at: Instant) -> bool {
        let Some(under) = self.store.lift_force(net, element) else { return false };
        self.write_place(net, element, &under, at);
        true
    }

    /// Fires event net `net`: observes it and dirties the functions that read its `CHANGED`.
    pub fn fire_net(&mut self, net: DigitalNetId, at: Instant) {
        self.store.fire(net);
        self.observer.observe_fire(&self.plan.names, net, at);
        self.dirty.mark_net(self.plan, net);
    }

    /// D: runs the dirty functions in the dag's order, relaxing the cycles through `RELAX` nets,
    /// until the order is done (ABI §4.2, §9.1). A fault, or a `RESHAPE` (which a committed
    /// store never produces, P6), is a `Fault`.
    pub fn run(&mut self, at: Instant, ambient: &InstantEnvironment) -> Result<(), DigitalError> {
        match self.walk(at, ambient, None, &mut BTreeSet::new()) {
            Ok(()) => Ok(()),
            Err(RunStop::Error(e)) => Err(e),
            Err(RunStop::Reshape(instance)) => unreachable!("a walk without a cone filter turns RESHAPE into a fault: {instance}"),
        }
    }

    /// D restricted to the parameter cone, for a shadow of the store (ABI §9.3, §9.4): the path of the instance
    /// whose function returned `RESHAPE`, if one did. A fault does not end the walk: the nets no function could compute
    /// are added to `unjudged`, and the first fault is the error.
    pub fn run_cone(&mut self, at: Instant, ambient: &InstantEnvironment, unjudged: &mut BTreeSet<DigitalNetId>) -> Result<Option<String>, DigitalError> {
        let plan = self.plan;
        match self.walk(at, ambient, Some(plan.cone()), unjudged) {
            Ok(()) => Ok(None),
            Err(RunStop::Error(e)) => Err(e),
            Err(RunStop::Reshape(instance)) => Ok(Some(instance)),
        }
    }

    /// Runs the dirty functions the dag orders, those of `cone` only when it is given: a `RESHAPE` is a `RunStop::Reshape`
    /// inside a cone and a fault outside it.
    fn walk(&mut self, at: Instant, ambient: &InstantEnvironment, cone: Option<&[bool]>, unjudged: &mut BTreeSet<DigitalNetId>) -> Result<(), RunStop> {
        let walked = self.walk_steps(at, ambient, cone, unjudged);
        self.dirty.end_walk();
        walked
    }

    /// The steps of `walk`, popped from the dirty order: a step outside `cone` stays dirty for the next walk.
    fn walk_steps(
        &mut self,
        at: Instant,
        ambient: &InstantEnvironment,
        cone: Option<&[bool]>,
        unjudged: &mut BTreeSet<DigitalNetId>,
    ) -> Result<(), RunStop> {
        let allowed = |f: &usize| cone.is_none_or(|c| c[*f]);
        let plan = self.plan;
        let mut failed = None;
        while let Some(position) = self.dirty.next_step() {
            let step = &plan.dag().order()[position as usize];
            let runs = match step {
                DagStep::Run(f) => allowed(f),
                DagStep::Relax { functions, .. } => functions.iter().all(allowed),
            };
            if !runs {
                self.dirty.defer(position);
                continue;
            }
            self.dirty.clear(position);
            self.dirty.note_run(position);
            let members = match step {
                DagStep::Run(f) => std::slice::from_ref(f),
                DagStep::Relax { functions, .. } => functions.as_slice(),
            };
            // what reads a net a faulted function writes is not run: it would judge bytes that are not of these params
            if members.iter().any(|f| plan.dag().function(*f).reads.iter().any(|net| unjudged.contains(net))) {
                Self::add_written_nets(plan, members, unjudged);
                continue;
            }
            let stepped = match step {
                DagStep::Run(f) => self.call_function(at, ambient, *f, cone.is_some(), Landing::Observed),
                DagStep::Relax { functions: fns, nets } => self.relax(at, ambient, fns, nets, cone.is_some()),
            };
            match stepped {
                Ok(()) => {}
                // a cone goes on past a fault: a `where` that refuses the params the fault came from is computed by a
                // function of its own, and it is the refusal to report
                Err(fault @ RunStop::Error(_)) if cone.is_some() => {
                    Self::add_written_nets(plan, members, unjudged);
                    failed = failed.or(Some(fault));
                }
                Err(stop) => return Err(stop),
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// Adds to `unjudged` the nets `members` write.
    fn add_written_nets(plan: &DigitalPlan, members: &[usize], unjudged: &mut BTreeSet<DigitalNetId>) {
        unjudged.extend(members.iter().flat_map(|f| plan.dag().function(*f).writes.iter().copied()));
    }

    /// Calls function `f` of the dag on the store's current bytes and lands what it wrote as `landing` says. The call
    /// borrows the engine's scratch: a read of a net's own bytes is the store's slice, every other buffer a place of
    /// the scratch the function's `CallPlan` gives it.
    fn call_function(&mut self, at: Instant, ambient: &InstantEnvironment, f: usize, cone: bool, landing: Landing<'_>) -> Result<(), RunStop> {
        let plan = self.plan;
        let mut scratch = plan.call_scratch.borrow();
        let called = self.call_into(&mut scratch, at, ambient, f, cone);
        if called.is_ok() {
            self.land(&scratch, at, f, landing);
        }
        called
    }

    /// Calls function `f` over `scratch`, and names its failure: a definition of a unit's member that faulted is
    /// reported as the per-instance run reports it (`first_function_failure`).
    fn call_into(&self, scratch: &mut CallScratch, at: Instant, ambient: &InstantEnvironment, f: usize, cone: bool) -> Result<(), RunStop> {
        let Err(error) = Self::invoke(self.plan, self.store, scratch, ambient, f) else { return Ok(()) };
        let failed = Self::failed_function(self.plan, scratch, at, f, cone, error);
        Err(self.first_function_failure(scratch, at, ambient, f, cone, failed))
    }

    /// Why the call of function `f` of `plan` stopped the run, `error` its answer and its writes in `scratch`: a
    /// `RESHAPE` in a cone, or a fault named by the instance, or, when the function is a unit's and a definition of it
    /// faulted, by the definition's member.
    pub(crate) fn failed_function(plan: &DigitalPlan, scratch: &CallScratch, at: Instant, f: usize, cone: bool, error: CallError) -> FailedFunction {
        let node = plan.dag().function(f);
        let inst = &plan.instances[node.instance as usize];
        if error.status == status::RESHAPE && cone {
            return FailedFunction { stop: RunStop::Reshape(inst.path.clone()), by_definition: false };
        }
        let call_plan = plan.call_plans.plan(node.instance as usize, node.function_index as usize);
        // a unit's function whose definition faulted wrote the definition into `evaluate_fault`: the fault is its member's
        let defining = plan.fused.defining(node.instance as usize, call_plan.writes, &inst.pins, scratch.writes.region(call_plan.write_bytes));
        let stop = RunStop::Error(Self::evaluate_fault(error, at, defining.map_or(inst.path.as_str(), |(_, member)| member), &node.name));
        FailedFunction { stop, by_definition: defining.is_some() }
    }

    /// The failure the per-instance run reports when function `f` failed as `failed` says. An instance's own failure is
    /// its own. When a definition of a unit's member faulted, the unit ran its members' definitions as one function in
    /// its static order, where the per-instance run interleaves them with the functions outside the unit: the
    /// evaluation is replayed from the state before the call in the order unfused (`UnfusedReplay`), and its first
    /// failure is the run's. The replay runs on a copy of the store, so it leaves nothing behind; nothing of it is
    /// built on a call that does not fail.
    fn first_function_failure(&self, scratch: &mut CallScratch, at: Instant, ambient: &InstantEnvironment, f: usize, cone: bool, failed: FailedFunction) -> RunStop {
        if !failed.by_definition {
            return failed.stop;
        }
        let call = ReplayCall { at, ambient, cone };
        // the order is built from the plan's own dag and the plan's definitions, which close no loop (the fusion plan
        // left out every member of one): with no order, or a replay that meets no failure, the unit's own is the one known
        UnfusedReplay::of(self.plan, self.store, &self.dirty.pending(), f).and_then(|replay| replay.first_failure(scratch, &call)).unwrap_or(failed.stop)
    }

    /// Calls function `f` of `plan` over `scratch` and `store`: fills the reads the store does not serve and the writes
    /// with their nets' bytes, lends every buffer and runs the function.
    pub(crate) fn invoke(plan: &DigitalPlan, store: &Store, scratch: &mut CallScratch, ambient: &InstantEnvironment, f: usize) -> Result<(), CallError> {
        let node = plan.dag().function(f);
        let (instance, function) = (node.instance as usize, node.function_index as usize);
        let inst = &plan.instances[instance];
        let call_plan = plan.call_plans.plan(instance, function);
        let reader = CellReader { pins: &inst.pins, store: store, ambient, samples: &[] };
        // a function reads an array at a run-time element through its view (R2), as a reaction does
        let windows = match call_plan.whole {
            true => {
                let func = plan.readings[instance].functions.get(function).expect("bind took this function from the shape");
                WholeReads::windows_of(store, &plan.readings[instance], &func.reads, &inst.pins)
            }
            false => Vec::new(),
        };
        let views: Vec<ViewHandle<'_>> = windows.iter().map(|window| ViewHandle::new(window)).collect();
        let CallScratch { reads, writes, wanted, partials, devices } = scratch;
        reader.fill_reads(&call_plan, &views, reads.region_mut(call_plan.read_bytes));
        let written = writes.region_mut(call_plan.write_bytes);
        for cell in call_plan.writes {
            reader.fill_write(&cell.reading, &mut written[cell.range()]);
        }
        if wanted.len() < call_plan.partials {
            wanted.resize(call_plan.partials, 0);
            partials.resize(call_plan.partials, 0.0);
        }
        let (wanted, partials) = (&mut wanted[..call_plan.partials], &mut partials[..call_plan.partials]);
        wanted.fill(0);
        partials.fill(0.0);
        let read = reads.region(call_plan.read_bytes);
        let DeviceCalls { frames, handles } = devices;
        frames.function_call(&mut handles[instance], call_plan.frame).and_then(|mut call| {
            for (position, cell) in call_plan.reads.iter().enumerate() {
                call.read(position, reader.in_place(cell.place, cell.length).unwrap_or(&read[cell.range()]));
            }
            let mut rest: &mut [u8] = written;
            let mut consumed = 0;
            for (position, cell) in call_plan.writes.iter().enumerate() {
                let (_, tail) = std::mem::take(&mut rest).split_at_mut(cell.offset - consumed);
                let (buffer, tail) = tail.split_at_mut(cell.length);
                call.write(position, buffer);
                rest = tail;
                consumed = cell.offset + cell.length;
            }
            call.run(wanted, partials)
        })
    }

    /// Lands what function `f` wrote into `scratch`, in the order of its writes: a write to an event net fires it when
    /// its first byte is set, any other is written to its net or its element; a write whose pin is bound to no net
    /// of the run is dropped.
    fn land(&mut self, scratch: &CallScratch, at: Instant, f: usize, mut landing: Landing<'_>) {
        let plan = self.plan;
        let node = plan.dag().function(f);
        let inst = &plan.instances[node.instance as usize];
        let call_plan = plan.call_plans.plan(node.instance as usize, node.function_index as usize);
        let written = scratch.writes.region(call_plan.write_bytes);
        for cell in call_plan.writes {
            let WritePlace::Pin(pin) = cell.place else { continue };
            let (net, element) = match inst.pins[pin] {
                DigitalBinding::Net(net) => (net, None),
                DigitalBinding::ArrayElement { net, element } => (net, Some(element)),
                _ => continue,
            };
            let event = plan.nets[net.0 as usize].kind == DigitalNetKind::Event;
            let bytes = &written[cell.range()];
            match &mut landing {
                Landing::Observed => self.land_observed(net, element, event, bytes, at),
                Landing::Pass(fires) => self.land_in_pass(net, element, event, bytes, fires),
            }
        }
    }

    /// Lands one write the way a microstep sees it.
    fn land_observed(&mut self, net: DigitalNetId, element: Option<u64>, event: bool, bytes: &[u8], at: Instant) {
        if event {
            if bytes[0] != 0 {
                self.fire_net(net, at);
            }
        } else if let Some(element) = element {
            self.write_element(net, element, 0, bytes, at);
        } else {
            self.write_net(net, 0, bytes, at);
        }
    }

    /// Lands one write of a pass of a relaxing cycle: in the store with no observation, an event it fires gathered
    /// into `fires` once.
    fn land_in_pass(&mut self, net: DigitalNetId, element: Option<u64>, event: bool, bytes: &[u8], fires: &mut Vec<DigitalNetId>) {
        if event {
            if bytes[0] != 0 && !fires.contains(&net) {
                fires.push(net);
            }
            return;
        }
        match element {
            Some(element) => self.store.write_element(net, element, 0, bytes),
            None => self.store.write(net, 0, bytes),
        };
    }

    /// The fault of function `function` of the instance at `instance` answering `error`; a `RESHAPE` here is outside
    /// the parameter cone or off the shadow store (ABI §9.3), and the fault names the function.
    fn evaluate_fault(error: CallError, at: Instant, instance: &str, function: &str) -> DigitalError {
        let reshape = error.status == status::RESHAPE;
        let mut fault = DigitalError::device_fault(error, at.0, instance);
        if let (true, DigitalError::Fault { message, .. }) = (reshape, &mut fault) {
            *message = format!("function `{function}` answered RESHAPE outside the parameter cone or off the shadow store: {message}");
        }
        fault
    }

    /// The cycle of `fns` through the `RELAX` nets `nets` (ABI §9.1): those nets start at zero
    /// bytes (every drive absent: `driving` 0), the functions run in order until no byte changes, at
    /// most `nets.len() + 1` passes. A cycle that still moves after them is `E0511`, naming the loop's
    /// drives in name order (spec §8.2.3 step 4). Each pass runs first the functions that write no `RELAX` net (the
    /// resolvers and what derives from them), then the drives, so the first pass of a loop reads what `resolve` of the
    /// absent drives gives and not what an earlier relaxation left on those nets (§8.2.3 steps 1 and 2).
    fn relax(&mut self, at: Instant, ambient: &InstantEnvironment, fns: &[usize], nets: &[DigitalNetId], cone: bool) -> Result<(), RunStop> {
        let group = RelaxGroup::new(self.plan, fns, nets);
        let saved: Vec<_> = group.written.iter().map(|n| self.store.save_net(*n)).collect();
        for n in nets {
            let zeros = vec![0u8; self.store.value(*n).len()];
            self.store.write(*n, 0, &zeros);
        }
        let relaxed = self.relax_passes(&group, at, ambient, cone)?;
        // the run sees one change per net: from the value it had before the group, to the settled one
        for (i, net) in group.written.iter().enumerate() {
            self.store.restore_net(*net, &saved[i]);
            self.write_net(*net, 0, &relaxed.after[i], at);
        }
        // the group has just settled on what its closing writes show: they are no reason to run it again
        if let Some(first) = group.functions.first() {
            self.dirty.clear(self.plan.dag().position(*first) as u32);
        }
        for net in relaxed.fires {
            self.fire_net(net, at);
        }
        Ok(())
    }

    /// The passes of `group`, unobserved, until no written byte changes, at most `nets.len() + 1` of them.
    fn relax_passes(&mut self, group: &RelaxGroup<'_>, at: Instant, ambient: &InstantEnvironment, cone: bool) -> Result<SettledCycle, RunStop> {
        let mut fires: Vec<DigitalNetId> = Vec::new();
        for _ in 0..group.nets.len() + 1 {
            let before = group.snapshot(self.store);
            for f in &group.functions {
                self.call_function(at, ambient, *f, cone, Landing::Pass(&mut fires))?;
            }
            let after = group.snapshot(self.store);
            if before == after {
                let after = if self.store.is_forcing() { group.given(self.store) } else { after };
                return Ok(SettledCycle { after, fires });
            }
        }
        Err(RunStop::Error(group.unsettled(self.plan, at)))
    }
}

/// Where in an instant a microstep runs (§15): an ordinary microstep, or the settle phase that
/// closes the instant of a time point (§15 step 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// A microstep of the loop.
    Microstep,
    /// The settle phase, after the loop is quiet.
    Settle,
}

/// A reaction that runs in the current microstep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Firing {
    /// The instance index in the plan.
    pub instance: usize,
    /// The reaction index in the instance's shape.
    pub reaction: usize,
    /// It runs in the settle phase: §13 rule 14 says the phase decides, whatever event its head
    /// names, so its commits with no advancing delay are settle commits (§15 S1).
    pub on_settle: bool,
}

impl Firing {
    /// R1: the reactions of `plan` with an event pin in `on` on a net that fired in this microstep of `store`, in
    /// (instance, reaction) order and each once, as the engine lists them: for a caller that keeps no list.
    pub fn fired(plan: &DigitalPlan, phase: Phase, store: &Store) -> Vec<Firing> {
        let mut out = Vec::new();
        Firing::fired_into(plan, phase, store, &mut out);
        out
    }

    /// R1: the reactions with an event pin in `on` on a net that fired in this microstep, in (instance, reaction)
    /// order and each once, into `out`, which it empties first: the readers (`EventReaders`) of the nets the store
    /// lists as fired, so no instance that did not fire is looked at. Returns how many readers it visited.
    pub(crate) fn fired_into(plan: &DigitalPlan, phase: Phase, store: &Store, out: &mut Vec<Firing>) -> usize {
        out.clear();
        let readers = plan.analysis().event_readers();
        let on_settle = phase == Phase::Settle;
        let mut nets = 0;
        for net in store.fired_nets() {
            nets += 1;
            out.extend(readers.of_net(net).iter().map(|&(instance, reaction)| Firing { instance: instance as usize, reaction: reaction as usize, on_settle }));
        }
        let visited = out.len();
        // the readers of one net are already in order and each once
        if nets > 1 {
            out.sort_unstable_by_key(|firing| (firing.instance, firing.reaction));
            out.dedup();
        }
        visited
    }
}

/// What the reactions of one microstep asked for beyond their commits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fired {
    /// A reaction returned `FINISH`.
    pub finish: bool,
    /// A reaction that ran is flagged `IRREVERSIBLE`.
    pub irreversible: bool,
    /// How many reactions ran.
    pub ran: u32,
}

/// One commit a reaction made, validated and waiting to be applied to the queue.
pub(crate) struct Planned {
    /// The statement's index in the reaction's writes.
    pub(crate) statement: u32,
    /// The first byte written.
    pub(crate) offset: u32,
    /// The bytes.
    pub(crate) bytes: CommitBytes,
    /// The net it is to; `None` for a pin bound to none.
    pub(crate) net: Option<DigitalNetId>,
    /// The element of an array net the commit is to.
    pub(crate) element: Option<u64>,
    /// The delay it was made with, seconds.
    pub(crate) after: f64,
    /// `None`: it never comes due, or (a settle commit) has no instant until it lands.
    pub(crate) due: Option<Instant>,
    replace: bool,
    /// The pin of the instance the record stream is, for a commit to a `RECORD` net.
    pub(crate) record: Option<PinPlace>,
    /// A settle commit (§15 S1): made in the settle phase with no advancing delay, held by
    /// `SettleCommits` instead of queued.
    pub(crate) settle: bool,
    /// The group of a fused unit's call the commit belongs to (design.md §8.4); 0 for a device that is no unit.
    group: u32,
    /// The instant it was made at: the microstep of its group's pass.
    pub(crate) made: Instant,
    /// How it moves, in a run with gradients; `None` when it does not.
    pub(crate) tangent: Option<Box<CommitTangents>>,
    /// A zero-length commit through a unit's statement 0: it opens a group of no register and is never queued.
    marker: bool,
}

/// What one call of a reaction made.
struct Ran {
    plan: Vec<Planned>,
    finish: bool,
}

impl Ran {
    /// The list of commits, emptied, for another call.
    fn emptied(mut self) -> Vec<Planned> {
        self.plan.clear();
        self.plan
    }
}

/// What each reaction of a microstep made on its latest call: one slot per job, empty until the job runs.
#[derive(Default)]
struct LatestCalls(Vec<Option<Ran>>);

impl LatestCalls {
    /// `count` empty slots; the lists of commits the slots held go to `spare`.
    fn reset(&mut self, count: usize, spare: &mut Vec<Vec<Planned>>) {
        for ran in self.0.drain(..).flatten() {
            spare.push(ran.emptied());
        }
        self.0.resize_with(count, || None);
    }

    /// `ran` in the slot of `job`; the list of commits of the call it replaces goes to `spare`.
    fn set(&mut self, job: usize, ran: Ran, spare: &mut Vec<Vec<Planned>>) {
        if let Some(replaced) = self.0[job].replace(ran) {
            spare.push(replaced.emptied());
        }
    }
}

/// The lists the calls of a microstep's reactions use, kept from microstep to microstep.
#[derive(Default)]
struct CallLists {
    /// The jobs that are not `IRREVERSIBLE`.
    reversible: Vec<usize>,
    /// The `IRREVERSIBLE` jobs.
    irreversible: Vec<usize>,
    /// The reversible jobs that read `HORIZON`.
    readers: Vec<usize>,
    /// The `HORIZON` of each job.
    horizons: Vec<DigitalTick>,
    /// What each job made on its latest call.
    latest: LatestCalls,
    /// Empty lists of commits, for the next calls.
    spare: Vec<Vec<Planned>>,
}

/// The lists of a microstep's reactions, kept by the plan and reused from microstep to microstep: the firings, the
/// jobs, and the lists of their calls.
#[derive(Default)]
pub(crate) struct MicrostepScratch {
    /// The reactions that fired, listed once per microstep for the landing test and the run.
    firings: Vec<Firing>,
    /// How many readers of fired nets the last listing visited (a diagnostic).
    readers_visited: usize,
    /// The jobs of the microstep.
    jobs: Vec<Job>,
    /// The lists of the calls.
    lists: CallLists,
}

impl MicrostepScratch {
    /// Lists the reactions of `plan` that fire in `phase` on `store`, for the landing test and the run.
    pub(crate) fn list_firings(&mut self, plan: &DigitalPlan, phase: Phase, store: &Store) {
        self.readers_visited = Firing::fired_into(plan, phase, store, &mut self.firings);
    }

    /// The reactions the last listing found.
    pub(crate) fn firings(&self) -> &[Firing] {
        &self.firings
    }

    /// How many readers of fired nets the last listing visited.
    pub(crate) fn readers_visited(&self) -> usize {
        self.readers_visited
    }

    /// Each reaction called in the microstep, with the `HORIZON` of its last call and the commits it made.
    pub(crate) fn calls_mut(&mut self) -> impl Iterator<Item = (&Job, DigitalTick, &mut Vec<Planned>)> {
        let CallLists { horizons, latest, .. } = &mut self.lists;
        let made = self.jobs.iter().zip(horizons.iter()).zip(latest.0.iter_mut());
        made.filter_map(|((job, horizon), ran)| ran.as_mut().map(|ran| (job, *horizon, &mut ran.plan)))
    }

    /// The room the lists hold, in entries, the spare lists of commits included (a diagnostic).
    pub(crate) fn capacity(&self) -> usize {
        let lists = &self.lists;
        let spare: usize = lists.spare.iter().map(Vec::capacity).sum();
        self.firings.capacity()
            + self.jobs.capacity()
            + lists.reversible.capacity()
            + lists.irreversible.capacity()
            + lists.readers.capacity()
            + lists.horizons.capacity()
            + lists.latest.0.capacity()
            + lists.spare.capacity()
            + spare
    }
}

impl std::fmt::Debug for MicrostepScratch {
    /// The room the lists hold: their entries are the microstep's, not the plan's.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("MicrostepScratch").field("capacity", &self.capacity()).finish()
    }
}

/// The two earliest due ticks of the commits the reactions of a microstep made, and the job of the earliest: what
/// `LatestCalls` answers "the earliest tick any job but this one is due at" from, without a scan per question.
struct EarliestDues {
    /// The earliest tick any job's commit is due at, and the job that holds it.
    first: Option<(DigitalTick, usize)>,
    /// The earliest tick a job but the one of `first` is due at.
    second: Option<DigitalTick>,
}

impl EarliestDues {
    /// The two earliest of `calls`, one pass over their commits.
    fn scan(calls: &LatestCalls) -> EarliestDues {
        let mut dues = EarliestDues { first: None, second: None };
        for (job, ran) in calls.0.iter().enumerate() {
            let earliest = ran.iter().flat_map(|r| r.plan.iter().filter_map(|p| p.due.map(|d| d.0))).min();
            if let Some(tick) = earliest {
                dues.take(job, tick);
            }
        }
        dues
    }

    /// Takes in the earliest tick `tick` of `job`.
    fn take(&mut self, job: usize, tick: DigitalTick) {
        match self.first {
            Some((first, _)) if tick < first => {
                self.second = Some(first);
                self.first = Some((tick, job));
            }
            None => self.first = Some((tick, job)),
            Some(_) if self.second.is_none_or(|second| tick < second) => self.second = Some(tick),
            Some(_) => {}
        }
    }

    /// The earliest tick a commit of any job but `except` is due at.
    fn other_than(&self, except: usize) -> Option<DigitalTick> {
        match self.first {
            Some((_, job)) if job == except => self.second,
            Some((tick, _)) => Some(tick),
            None => None,
        }
    }
}

/// Where the member of a unit whose code failed stands among the instances when nothing is fused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MemberStanding {
    /// The instances at a position below this one stand before the member.
    before: usize,
    /// The member's ordinal among the members of every unit, in instance order.
    order: u32,
}

impl MemberStanding {
    /// The standing of the member at `place` of the unit at instance position `unit`.
    fn of(unit: usize, place: FusedMemberPlace) -> MemberStanding {
        MemberStanding { before: unit + 1 + place.passed as usize, order: place.order }
    }
}

/// A call of a reaction that failed.
#[derive(Debug)]
struct FailedCall {
    /// What the run reports if this failure is its first.
    error: DigitalError,
    /// Where the code that failed stands, when it is a member's of a unit; `None` for an instance's own failure,
    /// which stands where the instance does.
    member: Option<MemberStanding>,
}

impl From<DigitalError> for FailedCall {
    /// The failure of an instance that stands where it is called.
    fn from(error: DigitalError) -> FailedCall {
        FailedCall { error, member: None }
    }
}

impl From<FailedCall> for DigitalError {
    /// The error of a failure nothing stands before.
    fn from(failed: FailedCall) -> DigitalError {
        failed.error
    }
}

/// A reaction of the microstep.
pub(crate) struct Job {
    /// The instance index in the plan.
    pub(crate) instance: usize,
    /// The reaction index in the instance's shape.
    pub(crate) reaction: usize,
    /// Whether it runs in the settle phase.
    pub(crate) on_settle: bool,
    crossing: bool,
    /// Whether it may be called once only.
    pub(crate) irreversible: bool,
    /// Whether the reaction reads `HORIZON`.
    reads_horizon: bool,
}

impl Job {
    /// The reactions of `firings` as jobs of `plan` into `jobs`, each with its reach of a `CROSS` watch and its
    /// `IRREVERSIBLE` flag.
    fn list_into(plan: &DigitalPlan, firings: &[Firing], jobs: &mut Vec<Job>) {
        jobs.clear();
        jobs.extend(firings.iter().map(|f| Job {
                instance: f.instance,
                reaction: f.reaction,
                on_settle: f.on_settle,
                crossing: plan.analysis().crossing_reach(f.instance as u32, f.reaction as u32),
                irreversible: plan.readings[f.instance].reactions.get(f.reaction).is_some_and(|r| r.irreversible),
                reads_horizon: plan.readings[f.instance].reactions.get(f.reaction).is_some_and(|r| r.reads_horizon),
            }));
    }
}

/// The commits of one call of a reaction as the engine checks them (statement range, `LATER` bound,
/// `TickResolution::due`, the element a pin has, P1 per element), each kept as a `Planned` commit. The first
/// commit it refuses is the call's failure: every later one is refused too.
struct CommitCheck<'c> {
    /// The reaction call whose commits are checked.
    job: &'c Job,
    /// The instant of the microstep the call runs in.
    at: Instant,
    /// The instance's path, for the faults.
    path: &'c str,
    /// The bindings of the instance's pins.
    pins: &'c PinTables<DigitalBinding>,
    /// The statements the reaction declares.
    statements: &'c [StatementReading],
    /// The instance's pins as its shape reads them: each one's name, and its number of elements (0 for a single
    /// value or an event pin).
    reading_pins: &'c PinTables<PinReading>,
    /// Every net's spec.
    nets: &'c [DigitalNetSpec],
    /// The analyzed plan: which nets have writers.
    analysis: &'c PlanAnalysis,
    /// The session resolution: seconds per tick.
    resolution: &'c TickResolution,
    /// Whether the instance is a fused unit, whose commits come in groups (design.md §8.4).
    fused: bool,
    /// The group of the unit's call the commits now belong to: one more at each commit through statement 0.
    group: u32,
    /// The commits that passed, in call order.
    made: Vec<Planned>,
    /// The first commit refused, if any.
    failure: Option<DigitalError>,
    /// The store the call reads: a site's promise is read from it.
    store: &'c Store,
    /// Whether a `LATER` bound is held: not in a call whose reads were moved to take a difference.
    keeps_bounds: bool,
    /// The queue's buffers, which the bytes of a commit too long to be held inline are copied into.
    spare_bytes: &'c mut SpareBytes,
}

impl CommitCheck<'_> {
    /// The status the call's commit callback returns for `commit`: `OK` when it is kept, `FAULT` when refused.
    fn accept(&mut self, commit: RequestedCommit<'_>) -> u32 {
        if self.failure.is_some() {
            return status::FAULT;
        }
        if self.fused && commit.commit_site == FusedUnit::REGISTERS {
            self.group += 1;
        }
        match self.plan_commit(&commit) {
            Ok(planned) => {
                self.made.push(planned);
                status::OK
            }
            Err(e) => {
                self.failure = Some(e);
                status::FAULT
            }
        }
    }

    /// The fault of the instance that names `message`.
    fn reject(&self, message: String) -> DigitalError {
        DigitalError::Fault { code: 0, message, tick: self.at.0.0, instance: self.path.to_string() }
    }

    /// `commit` checked and planned: its due instant, its net and element, its record stream, whether it settles.
    fn plan_commit(&mut self, c: &RequestedCommit<'_>) -> Result<Planned, DigitalError> {
        let s = self.statement(c)?;
        let due = self.due(c, s)?;
        let (net, element) = self.target(c, s)?;
        let record = net.filter(|n| self.nets[n.0 as usize].record).map(|_| s.pin);
        let made = self.made_at(c.commit_site)?;
        // a record is observed where it is made, `(t, n)` (§19 rules 7, 8): it is no settle commit,
        // which is a change of state due at the next time point (§15 S1); a commit with an advancing
        // delay is an ordinary one (S7)
        let settle = self.job.on_settle && due == Due::NextMicrostep && record.is_none();
        let due = match due {
            // a settle commit has no instant until the owner lands it
            Due::NextMicrostep if settle => None,
            // group g of a unit's call is what its members commit at microstep n + g - 1: due one later
            Due::NextMicrostep => Some((made.0, made.1 + 1)),
            Due::At(t) => Some((t, 0)),
            Due::Never => None,
        };
        let replace = s.replaces_pending;
        let marker = self.fused && c.commit_site == FusedUnit::REGISTERS && c.bytes.is_empty();
        let group = self.group;
        let bytes = self.spare_bytes.copy(c.bytes);
        Ok(Planned { statement: c.commit_site, offset: c.offset, bytes, net, element, after: c.after, due, replace, record, settle, group, made, tangent: None, marker })
    }

    /// The instant a commit of the call is made at: the call's, or for a unit the microstep of the pass of its group.
    /// A unit's commit before any group opened (but its `fault` commit, which a fault in the first pass makes first), or
    /// of a later group in the settle phase (whose passes have no microsteps of their own), is refused by name.
    fn made_at(&self, statement: u32) -> Result<Instant, DigitalError> {
        if !self.fused {
            return Ok(self.at);
        }
        // a fault in the first pass commits the member's ordinal through `fault` before any group opens (§8.6)
        if self.group == 0 && statement == FusedUnit::FAULT {
            return Ok(self.at);
        }
        if self.group == 0 {
            return Err(self.reject(format!("reaction {} of the fused unit committed before the statement-0 commit that opens its first group", self.job.reaction)));
        }
        if self.job.on_settle && self.group > 1 {
            return Err(self.reject(format!("reaction {} of the fused unit made a second pass in the settle phase, which has no microstep of its own", self.job.reaction)));
        }
        Ok((self.at.0, self.at.1 + self.group - 1))
    }

    /// The statement `c` commits through, which must exist, hold the committed bytes, and keep a `LATER` bound.
    fn statement(&self, c: &RequestedCommit<'_>) -> Result<&StatementReading, DigitalError> {
        let reaction = self.job.reaction;
        let Some(s) = self.statements.get(c.commit_site as usize) else {
            return Err(self.reject(format!("reaction {reaction} committed through statement {}, which it does not have", c.commit_site)));
        };
        let end = c.offset as u64 + c.bytes.len() as u64;
        if c.offset < s.offset || end > s.offset as u64 + s.length as u64 {
            return Err(self.reject(format!(
                "reaction {reaction} statement {} committed bytes {}..{} outside its declared range {}..{}",
                c.commit_site,
                c.offset,
                end,
                s.offset,
                s.offset as u64 + s.length as u64
            )));
        }
        // the promise is the one of the snapshot the call reads
        let bound = self.analysis.bound(self.job.instance as u32, reaction as u32, c.commit_site).and_then(|bound| bound.kept(self.store, self.resolution));
        if let Some(seconds) = bound
            && self.keeps_bounds
            && c.after < seconds
        {
            let [bound, after] = Seconds::apart(seconds, c.after);
            return Err(self.reject(format!("reaction {reaction} statement {} is LATER with a bound of {bound} and committed after {after}", c.commit_site)));
        }
        Ok(s)
    }

    /// When `c` is due, a NaN delay or one outside the tick range naming the instance and statement.
    fn due(&self, c: &RequestedCommit<'_>, statement: &StatementReading) -> Result<Due, DigitalError> {
        match self.resolution.due(self.at.0, c.after) {
            Ok(d) => Ok(d),
            Err(DigitalError::NanDelay { code, .. }) => Err(DigitalError::NanDelay { code, instance: self.path.to_string(), statement: c.commit_site }),
            Err(DigitalError::TickRange { code, seconds, .. }) => Err(DigitalError::TickRange {
                code,
                seconds,
                instance: self.path.to_string(),
                statement: c.commit_site,
                tick: self.at.0.0,
                // an `at` arms its pin with a commit that carries no bytes and replaces the one before it
                arms: statement.replaces_pending && statement.length == 0,
            }),
            Err(e) => Err(e),
        }
    }

    /// The element a commit names: the element index for an array pin; `None` for a single value or an event pin,
    /// whose commits name element 0, so that any other element is one the pin does not have.
    fn element(&self, c: &RequestedCommit<'_>, s: &StatementReading) -> Option<u64> {
        let is_array = self.reading_pins[s.pin].count > 0;
        (is_array || c.element != 0).then_some(c.element)
    }

    /// The net and element `c` lands on through statement `s`'s pin (none for a sample or an absent pin): an
    /// element the pin has, and not one a function writes.
    fn target(&self, c: &RequestedCommit<'_>, s: &StatementReading) -> Result<(Option<DigitalNetId>, Option<u64>), DigitalError> {
        let nets = self.nets;
        let (net, element) = match (self.pins[s.pin], self.element(c, s)) {
            (DigitalBinding::Net(n), None) if nets[n.0 as usize].count == 0 => (Some(n), None),
            (DigitalBinding::Net(n), Some(e)) if e < nets[n.0 as usize].count => (Some(n), Some(e)),
            (DigitalBinding::ArrayElement { net, element }, None) => (Some(net), Some(element)),
            (DigitalBinding::ArrayWindow { net, first, length }, Some(e)) if e < length => (Some(net), Some(first + e)),
            (DigitalBinding::Sample(_) | DigitalBinding::Absent, _) => (None, None),
            (binding, element) => {
                return Err(self.reject(format!(
                    "reaction {} statement {} committed to pin {} ({binding:?}) with element {element:?}, which is not an element it has",
                    self.job.reaction, c.commit_site, self.reading_pins[s.pin].name
                )));
            }
        };
        // P1 per element: a statement landing on an element a function writes is that element's second writer
        if let (Some(n), Some(e)) = (net, element)
            && self.analysis.function_writes(n, e)
        {
            return Err(self.reject(format!(
                "reaction {} statement {} committed element {e} of array net `{}`, which a function writes (P1: one writer per element)",
                self.job.reaction, c.commit_site, nets[n.0 as usize].name
            )));
        }
        Ok((net, element))
    }
}

/// R, the reactions of one microstep (ABI §8.5, Annex D): the plan whose devices react, the snapshot they all read, the
/// microstep's ambient values and analog samples, and where their commits go: the queue, the settle commits, and what
/// the run observes. `call` numbers the commits of the microstep (C2).
pub struct ReactionRun<'a> {
    /// The plan whose devices react.
    pub plan: &'a mut DigitalPlan,
    /// The microstep's snapshot (R2).
    pub store: &'a Store,
    /// The continuous values the analog side sampled.
    pub samples: &'a [f64],
    /// The microstep's ambient values.
    pub ambient: &'a InstantEnvironment,
    /// The instant of the microstep.
    pub at: Instant,
    /// Where the commits are queued.
    pub queue: &'a mut Queue,
    /// What the run observes.
    pub observer: &'a mut ObservationBuffer,
    /// The commit counter of the microstep (C2).
    pub call: &'a mut u32,
    /// The settle commits the reactions hold for the settle phase.
    pub settle_commits: &'a mut SettleCommits,
}

impl ReactionRun<'_> {
    /// R: runs, once each, the reactions with an event pin in `on` that fired in this microstep.
    /// Every one reads the same snapshot (R2). `HORIZON` is bounded by what the other reactions of the
    /// microstep commit (ABI §7.1, Annex D: "other than as a consequence of the commits this call makes"): a
    /// reaction is called again with a smaller horizon while another's commits are due before it (a
    /// reaction has no memory, R3, so that is sound); an `IRREVERSIBLE` one runs last and once, with
    /// the horizon the others leave it (the instant itself when several are irreversible). Each commit
    /// then goes through the queue and is observed. The lists of the microstep are the plan's, reused.
    pub fn run(&mut self, phase: Phase) -> Result<Fired, DigitalError> {
        self.plan.list_firings(phase, self.store);
        self.run_listed()
    }

    /// `run` over the reactions the plan listed last (`DigitalPlan::list_firings`), on this run's store.
    pub(crate) fn run_listed(&mut self) -> Result<Fired, DigitalError> {
        let mut scratch = std::mem::take(&mut self.plan.microstep);
        let fired = self.run_over(&mut scratch);
        self.plan.microstep = scratch;
        fired
    }

    /// `run` over the lists of `scratch`.
    fn run_over(&mut self, scratch: &mut MicrostepScratch) -> Result<Fired, DigitalError> {
        self.call_listed(scratch)?;
        Ok(self.queue_listed(scratch))
    }

    /// Calls the reactions `scratch` lists and leaves what each made in it: nothing of the engine changes.
    pub(crate) fn call_listed(&mut self, scratch: &mut MicrostepScratch) -> Result<(), DigitalError> {
        let MicrostepScratch { firings, jobs, lists, .. } = scratch;
        Job::list_into(self.plan, firings, jobs);
        // a unit whose earlier call already ran this microstep's pass is not called again (design.md §8.4, the covered microsteps)
        if self.plan.holds_units() {
            let (passes, microstep) = (&self.plan.passes, self.at.1);
            jobs.retain(|job| !passes.covers(job.instance, microstep));
        }
        self.call_all(jobs, lists)
    }

    /// Observes and queues what the reactions called by `call_listed` made.
    pub(crate) fn queue_listed(&mut self, scratch: &mut MicrostepScratch) -> Fired {
        self.queue_commits(&scratch.jobs, &mut scratch.lists)
    }

    /// The commits of one more call of `job`, for a difference along its reads: they are only read, and reach no queue, no
    /// observer and no log. `None` when the call fails.
    pub(crate) fn call_displaced(&mut self, job: &Job, horizon: DigitalTick) -> Option<Vec<Planned>> {
        self.call_checked(job, horizon, &mut Vec::new(), false).ok().map(|ran| ran.plan)
    }

    /// The `HORIZON` a job starts from: the crossing horizon when a `CROSS` watch can reach it.
    fn base_horizon(&self, job: &Job) -> DigitalTick {
        if job.crossing { self.ambient.crossing_horizon } else { self.ambient.horizon }
    }

    /// Calls every job: the reversible ones until no other's commit cuts their horizon, then the irreversible ones.
    fn call_all(&mut self, jobs: &[Job], lists: &mut CallLists) -> Result<(), DigitalError> {
        let at = self.at;
        let CallLists { reversible, irreversible, horizons, latest, spare, .. } = lists;
        reversible.clear();
        reversible.extend((0..jobs.len()).filter(|j| !jobs[*j].irreversible));
        irreversible.clear();
        irreversible.extend((0..jobs.len()).filter(|j| jobs[*j].irreversible));
        // an IRREVERSIBLE reaction runs last and once, so what it commits cannot bound the others: when one
        // fires together with other reactions every reaction of the microstep gets the instant itself
        let pinned = !irreversible.is_empty() && jobs.len() > 1;
        horizons.clear();
        horizons.extend(jobs.iter().map(|j| if pinned { at.0 } else { self.base_horizon(j) }));
        latest.reset(jobs.len(), spare);
        for (called, j) in reversible.iter().enumerate() {
            match self.call_reaction(&jobs[*j], horizons[*j], spare) {
                Ok(ran) => latest.set(*j, ran, spare),
                Err(failed) => return Err(self.first_failure(failed, jobs, &reversible[called + 1..], horizons, spare)),
            }
        }
        self.cut_horizon(jobs, lists)?;
        let CallLists { irreversible, latest, spare, .. } = lists;
        for j in irreversible.iter() {
            let base = self.base_horizon(&jobs[*j]);
            let cap = match irreversible.len() {
                _ if pinned => at.0,
                1 => EarliestDues::scan(latest).other_than(*j).map_or(base, |e| base.min(DigitalTick(e.0.saturating_sub(1)).max(at.0))),
                _ => at.0,
            };
            let ran = self.call_reaction(&jobs[*j], cap, spare)?;
            latest.set(*j, ran, spare);
        }
        Ok(())
    }

    /// The failure the per-instance run reports when the call `failed`: the reactions of a microstep are called in
    /// instance order and the first failure ends the run, and a unit runs every member where its first member stands.
    /// When the code that failed is a member's, the jobs of `later` that stand before that member when nothing is
    /// fused are called too, and the failure of the one that stands first is the run's. A reaction has no memory
    /// (R3), and the run ends here, so the calls leave nothing behind.
    fn first_failure(&mut self, mut failed: FailedCall, jobs: &[Job], later: &[usize], horizons: &[DigitalTick], spare: &mut Vec<Vec<Planned>>) -> DigitalError {
        for j in later {
            let Some(member) = failed.member else { break };
            if jobs[*j].instance >= member.before {
                break;
            }
            match self.call_reaction(&jobs[*j], horizons[*j], spare) {
                Err(other) if other.member.is_none_or(|place| place.order < member.order) => failed = other,
                Ok(_) | Err(_) => {}
            }
        }
        failed.error
    }

    /// Another reaction's commit due before a horizon cuts it down; a cut can move a commit, so it repeats, at most
    /// once per reversible job and then the instant itself, which is always sound. Only a reaction that reads
    /// `HORIZON` is called again: one that does not returns the same commits (R3), so with no reader nothing runs.
    fn cut_horizon(&mut self, jobs: &[Job], lists: &mut CallLists) -> Result<(), DigitalError> {
        let at = self.at;
        let CallLists { reversible, readers, horizons, latest, spare, .. } = lists;
        readers.clear();
        readers.extend(reversible.iter().copied().filter(|j| jobs[*j].reads_horizon));
        if readers.is_empty() {
            return Ok(());
        }
        let mut dues = EarliestDues::scan(latest);
        for _ in 0..=reversible.len() {
            let mut changed = false;
            for j in readers.iter() {
                let Some(e) = dues.other_than(*j) else { continue };
                let cap = DigitalTick(e.0.saturating_sub(1)).max(at.0);
                if cap < horizons[*j] {
                    horizons[*j] = cap;
                    let ran = self.call_reaction(&jobs[*j], cap, spare)?;
                    latest.set(*j, ran, spare);
                    dues = EarliestDues::scan(latest);
                    changed = true;
                }
            }
            if !changed {
                return Ok(());
            }
        }
        // no fixed point within the bound: the instant itself is always sound
        for j in readers.iter() {
            if horizons[*j] > at.0 {
                horizons[*j] = at.0;
                let ran = self.call_reaction(&jobs[*j], at.0, spare)?;
                latest.set(*j, ran, spare);
            }
        }
        Ok(())
    }

    /// Calls reaction `job` once with `HORIZON` `horizon`, checking each commit it makes (`CommitCheck`) into a list
    /// taken from `spare`. The call borrows its instance's path, bindings and reading, and reads the store in place
    /// where its `CallPlan` allows. Nothing of the engine changes.
    fn call_reaction(&mut self, job: &Job, horizon: DigitalTick, spare: &mut Vec<Vec<Planned>>) -> Result<Ran, FailedCall> {
        self.call_checked(job, horizon, spare, true)
    }

    /// `call_reaction`, holding the `LATER` bounds when `keeps_bounds`.
    fn call_checked(&mut self, job: &Job, horizon: DigitalTick, spare: &mut Vec<Vec<Planned>>, keeps_bounds: bool) -> Result<Ran, FailedCall> {
        let ambient = InstantEnvironment { horizon, ..*self.ambient };
        let (store, at, samples) = (self.store, self.at, self.samples);
        let DigitalPlan { nets, instances, resolution, analysis, readings, call_plans, call_scratch, fused: table, .. } = &mut *self.plan;
        let fused = table.unit(job.instance).is_some();
        let DigitalInstancePlan { path, pins, .. } = &instances[job.instance];
        let (path, pins): (&str, &PinTables<DigitalBinding>) = (path, pins);
        let reading = &readings[job.instance];
        let reaction: &ReactionReading = reading.reactions.get(job.reaction).expect("listed from this shape");
        let call_plan = call_plans.reaction_plan(job.instance, job.reaction);
        let CallScratch { reads, devices, .. } = call_scratch.get_mut();
        let reader = CellReader { pins, store, ambient: &ambient, samples };
        let windows = if call_plan.whole { WholeReads::windows(store, reading, job.reaction, pins) } else { Vec::new() };
        let views: Vec<ViewHandle<'_>> = windows.iter().map(|window| ViewHandle::new(window)).collect();
        reader.fill_reads(&call_plan, &views, reads.region_mut(call_plan.read_bytes));
        let read = reads.region(call_plan.read_bytes);
        let made = spare.pop().unwrap_or_default();
        let spare_bytes = self.queue.spare_bytes();
        let mut check = CommitCheck { job, at, path, pins, statements: &reaction.statements, reading_pins: &reading.pins, nets, analysis, resolution, fused, group: 0, made, failure: None, store, keeps_bounds, spare_bytes };
        let DeviceCalls { frames, handles } = devices;
        let result = frames.reaction_call(&mut handles[job.instance], call_plan.frame).and_then(|mut call| {
            for (position, cell) in call_plan.reads.iter().enumerate() {
                call.read(position, reader.in_place(cell.place, cell.length).unwrap_or(&read[cell.range()]));
            }
            call.run(&mut |commit| check.accept(commit))
        });
        let finish = match result {
            Ok(ReactionOutcome::Finish) => true,
            Ok(ReactionOutcome::Continue) => false,
            Err(e) => {
                // a unit's code that faulted committed its member's ordinal through `fault` last: the fault is the member's
                let member = check.made.last().and_then(|last| table.faulting_member(job.instance, last.statement, &last.bytes));
                let Some(refused) = check.failure.take() else {
                    let error = DigitalError::device_fault(e, at.0, member.map_or(path, |(member, _)| member));
                    return Err(FailedCall { error, member: member.map(|(_, place)| MemberStanding::of(job.instance, place)) });
                };
                return Err(FailedCall::from(refused));
            }
        };
        if let Some(e) = check.failure.take() {
            return Err(FailedCall::from(e));
        }
        Ok(Ran { plan: check.made, finish })
    }

    /// Observes every commit of the microstep, then queues it, holds it as a settle commit or cancels with it; each
    /// emptied list of commits goes back to `lists`' spares.
    fn queue_commits(&mut self, jobs: &[Job], lists: &mut CallLists) -> Fired {
        let mut fired = Fired::default();
        for (job, slot) in jobs.iter().zip(lists.latest.0.iter_mut()) {
            let mut result = slot.take().expect("every job ran");
            fired.ran += 1;
            fired.irreversible |= job.irreversible;
            fired.finish |= result.finish;
            let groups = result.plan.iter().map(|p| p.group).max().unwrap_or(0);
            self.plan.passes.called(job.instance, self.at.1, groups);
            for p in result.plan.drain(..) {
                self.queue_commit(job, p);
            }
            lists.spare.push(result.plan);
        }
        fired
    }

    /// Observes commit `p` of `job` and its record, then queues it, holds it as a settle commit, or cancels the
    /// pending commit it replaces.
    /// A unit's commit of a later group is made at its pass's microstep, and it and its record are observed there
    /// (`HeldObservations`); the zero-length commit that opens a group of no register is neither observed nor queued.
    fn queue_commit(&mut self, job: &Job, p: Planned) {
        if p.marker {
            self.queue.spare_bytes().give_back(p.bytes);
            return;
        }
        let at = p.made;
        let (instance, reaction, held) = (job.instance as u32, job.reaction as u32, p.group > 1);
        if held {
            self.plan.passes.hold(HeldObservation::Commit { instance, reaction, statement: p.statement, made: at, due: p.due });
        } else {
            self.observer.observe_commit(&self.plan.names, instance, reaction, p.statement, at, p.due);
        }
        let Some(net) = p.net else {
            self.queue.spare_bytes().give_back(p.bytes);
            return;
        };
        if let Some(pin) = p.record {
            // a unit's record is the member's: its reaction and statement are the member's site's
            let site = self.plan.fused.unit(job.instance).and_then(|unit| unit.site(p.statement));
            let (reaction, statement) = site.map_or((reaction, p.statement), |site| (site.reaction, site.member_statement));
            let origin = RecordOrigin { instance, pin, reaction, statement };
            if held {
                self.plan.passes.hold(HeldObservation::Record { origin, at, bytes: p.bytes.to_vec() });
            } else {
                self.observer.observe_record(&self.plan.names, origin, at, &p.bytes);
            }
        }
        *self.call += 1;
        let mut pending = Pending {
            kind: PendingKind::Commit,
            net,
            element: p.element,
            offset: p.offset,
            bytes: p.bytes,
            writer: QueueWriter::Reaction { instance: job.instance as u32, reaction: job.reaction as u32 },
            statement: p.statement,
            made: at,
            call: *self.call,
            due: (at.0, 0),
            tangent: p.tangent,
        };
        if p.settle {
            self.settle_commits.hold(pending, p.replace);
            return;
        }
        match p.due {
            Some(due) => {
                pending.due = due;
                self.queue.push(pending, p.replace);
            }
            None => {
                if p.replace {
                    self.queue.cancel(&pending);
                }
                self.queue.spare_bytes().give_back(pending.bytes);
            }
        }
    }
}
