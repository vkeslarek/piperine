//! The input contract of the engine and the discrete half of bind (ABI §9.2, §10, §8.6, §8.2, §8.3): which net each pin is on, who writes each net,
//! which functions the engine runs and which statements keep `LATER`.
//!
//! The rules need shapes, not devices, so `DigitalPlan::analyze` takes bare shapes;
//! `DigitalPlan::bind` adds the live instances.

use piperine_abi::caller::{CallError, DeviceHandle};
use piperine_abi::raw::{ShapeLayout, RawShape};
use piperine_abi::shape::specification::{Aspect, LinkageKind};
use piperine_abi::shape::view::ShapeView;
use piperine_abi::validate::Validator;

use std::cmp::Ordering;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::call_plan::{CallPlans, DeviceCalls, SharedScratch};
use crate::change_measure::ChangeMeasure;
use crate::dag::Dag;
use crate::engine::crossing_gate::CrossingGate;
use crate::run::{MicrostepScratch, Phase};
use crate::store::Store;
use crate::observe::{ObservationNames, ObservedEvent};
use crate::net::{DigitalNetId, DigitalNetKind, DigitalNetSpec};
use crate::param_block::ParamBlocks;
use crate::tick::TickResolution;
use crate::error::DigitalError;
use crate::fused::{FusedPasses, FusedTable, FusedUnit, NetSlice};
use crate::pin_tables::{PinPlace, PinTables};
use crate::reading::{CellReading, InstanceReading, PinKind, StatementReading};
use crate::writers::NetWriters;

/// What one pin of an instance is bound to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigitalBinding {
    /// A discrete or event pin on this net; an array pin bound to a whole array net of equal `count` (P4).
    Net(DigitalNetId),
    /// A scalar discrete pin on one element of an array net (a window of one element).
    ArrayElement {
        /// The array net containing the element.
        net: DigitalNetId,
        /// The element index within the net.
        element: u64,
    },
    /// An array pin on `length` consecutive elements of an array net from `first` (a sub-array window).
    ArrayWindow {
        /// The array net containing the window.
        net: DigitalNetId,
        /// The index of the first element in the window.
        first: u64,
        /// The number of elements in the window.
        length: u64,
    },
    /// A scalar discrete pin on a param of its instance's param net: the bytes of the pin's size from `offset`.
    Field {
        /// The param net.
        net: DigitalNetId,
        /// The first byte of the param.
        offset: u32,
    },
    /// A continuous pin a reaction reads: an index into the owner's sample vector.
    Sample(u32),
    /// An unbound `OPTIONAL` pin: it reads as zero bytes.
    Absent,
}

impl DigitalBinding {
    /// The net a pin is on, whatever part of it.
    pub fn net(&self) -> Option<DigitalNetId> {
        match self {
            DigitalBinding::Net(net) | DigitalBinding::ArrayElement { net, .. } | DigitalBinding::ArrayWindow { net, .. } | DigitalBinding::Field { net, .. } => Some(*net),
            DigitalBinding::Sample(_) | DigitalBinding::Absent => None,
        }
    }

    /// The elements of its array net a pin covers: `(first, length)` for a window or an element, `None` otherwise
    /// (a whole net is every element).
    pub fn elements(&self) -> Option<(u64, u64)> {
        match self {
            DigitalBinding::ArrayElement { element, .. } => Some((*element, 1)),
            DigitalBinding::ArrayWindow { first, length, .. } => Some((*first, *length)),
            _ => None,
        }
    }
}

/// An instance as the rules see it: its path, its shape, its pin bindings.
#[derive(Clone, Copy, Debug)]
pub struct ShapeInput<'a> {
    /// The instance path used to identify pins in diagnostics.
    pub path: &'a str,
    /// The device shape whose pins and functions are analyzed.
    pub shape: &'a RawShape<'a>,
    /// The binding of each pin, by table.
    pub pins: &'a PinTables<DigitalBinding>,
}

/// An instance as the bind rules read it: its path, its bindings and what the view says of its shape.
#[derive(Clone, Copy)]
pub(crate) struct BoundShape<'a> {
    /// The instance path used to identify pins in diagnostics.
    pub path: &'a str,
    /// The binding of each pin, by table.
    pub pins: &'a PinTables<DigitalBinding>,
    /// What the view says of the instance's shape.
    pub reading: &'a InstanceReading,
}

impl BoundShape<'_> {
    /// The text naming the pin at `place` of an instance.
    pub(crate) fn pin_name(&self, place: PinPlace) -> String {
        let name = self.reading.pins.get(place).map(|p| p.name.as_str()).unwrap_or("?");
        format!("{}.{}", self.path, name)
    }

    /// The nets a list of cells names, each once, in first-use order.
    pub(crate) fn nets_of(&self, cells: &[CellReading]) -> Vec<DigitalNetId> {
        let mut out = Vec::new();
        for pin in cells.iter().filter_map(CellReading::pin) {
            if let Some(id) = self.pins.get(pin).and_then(DigitalBinding::net)
                && !out.contains(&id)
            {
                out.push(id);
            }
        }
        out
    }
}

/// Who writes a net (P1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NetWriter {
    /// Nobody in the design: the host (also `START` and `SETTLE`, written by the owner).
    Host,
    /// The function whose `writes` names the net.
    Function {
        /// The instance index in the plan.
        instance: u32,
        /// The function index in the instance's shape.
        function_index: u32,
    },
    /// The instance whose reaction statements name the net.
    Statements {
        /// The index of the instance whose statements write the net.
        instance: u32,
    },
}

impl FnNode {
    /// A function named `name`, function `k` of `instance`, that reads and writes the nets `reads` and `writes` whole.
    /// Kept for the DAG tests and the plan shape tests, which ask whether a function reads whole nets.
    pub fn over_whole_nets(name: &str, instance: u32, function_index: u32, reads: Vec<DigitalNetId>, writes: Vec<DigitalNetId>) -> FnNode {
        let read_parts = reads.iter().copied().map(NetPart::whole).collect();
        let write_parts = writes.iter().copied().map(NetPart::whole).collect();
        FnNode { name: name.to_string(), instance, function_index, reads, writes, read_parts, write_parts }
    }
}

/// The part of a net a function reads or writes: the whole net, or a run of elements of an array net.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetPart {
    /// The net containing the part.
    pub net: DigitalNetId,
    /// `(first, length)` of the elements of an array net; `None` is the whole net.
    pub elements: Option<(u64, u64)>,
}

impl NetPart {
    /// The whole of `net`.
    pub fn whole(net: DigitalNetId) -> NetPart {
        NetPart { net, elements: None }
    }

    /// Whether this part and `other` share a byte: the same net and, on an array net, a common element.
    pub fn overlaps(&self, other: &NetPart) -> bool {
        self.net == other.net
            && match (self.elements, other.elements) {
                (Some((first, length)), Some((other_first, other_length))) => first < other_first + other_length && other_first < first + length,
                _ => true,
            }
    }

    /// The parts of their nets the pins `cells` of `input` name; `with_elements` reads the element each cell names (`WHOLE_ARRAY`
    /// for a whole array; 0 when none is written), `false` for the writes, whose cells name a whole net or a pin bound to its
    /// element or window.
    fn of(input: &BoundShape<'_>, nets: &[DigitalNetSpec], cells: &[CellReading], with_elements: bool) -> Vec<NetPart> {
        let mut out = Vec::new();
        for cell in cells {
            let Some(pin) = cell.pin() else { continue };
            let element = with_elements.then_some(cell.element).filter(|e| *e != piperine_abi::raw::WHOLE_ARRAY);
            let part = match input.pins.get(pin) {
                Some(DigitalBinding::Net(net)) if nets.get(net.0 as usize).is_some_and(|n| n.count >= 1) => NetPart { net: *net, elements: element.map(|e| (e, 1)) },
                Some(DigitalBinding::Net(net) | DigitalBinding::Field { net, .. }) => NetPart::whole(*net),
                Some(DigitalBinding::ArrayElement { net, element: at }) => NetPart { net: *net, elements: Some((*at, 1)) },
                Some(DigitalBinding::ArrayWindow { net, first, length }) => NetPart { net: *net, elements: Some(element.map_or((*first, *length), |e| (first + e, 1))) },
                _ => continue,
            };
            if !out.contains(&part) {
                out.push(part);
            }
        }
        out
    }
}

/// A discrete function and the nets it depends on and produces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FnNode {
    /// `<instance path>.<function name>`, for the errors that name it.
    pub name: String,
    /// The instance index in the plan.
    pub instance: u32,
    /// The function index in the instance's shape.
    pub function_index: u32,
    /// The nets read by the function.
    pub reads: Vec<DigitalNetId>,
    /// The nets written by the function.
    pub writes: Vec<DigitalNetId>,
    /// The part of each net in `reads` it reads, for the order (ABI §9.1): a function after the writers of the
    /// elements it reads, so definitions of different elements of one array net chain without a cycle.
    pub read_parts: Vec<NetPart>,
    /// The part of each net in `writes` it writes.
    pub write_parts: Vec<NetPart>,
}

/// The result of the discrete bind rules.
#[derive(Clone, Debug)]
pub struct PlanAnalysis {
    writers: Vec<NetWriter>,
    /// Per net: the `(first, length)` runs of elements a function writes (the whole net for a pin not in a window).
    function_runs: Vec<Vec<(u64, u64)>>,
    functions: Vec<FnNode>,
    /// `[instance][reaction][statement]`: where the promised least delay of the statement is read from.
    bounds: Vec<Vec<Vec<Option<DelayBound>>>>,
    /// `[instance][reaction][statement]`: whether the statement keeps `LATER`, by the values the pins of `bounds` hold.
    later: Vec<Vec<Vec<bool>>>,
    /// The session's tick: a promise under it promises nothing.
    resolution: TickResolution,
    start_nets: Vec<DigitalNetId>,
    settle_nets: Vec<DigitalNetId>,
    /// Per net: some pin on it has role `PARAM` or `GLOBAL`.
    param_nets: Vec<bool>,
    /// `[instance][reaction]`: running it makes the instant a time point (ABI Annex D).
    probes: Vec<Vec<bool>>,
    /// `[instance][reaction]`: the reaction reads a continuous pin itself (R4, second clause).
    samples: Vec<Vec<bool>>,
    /// `[instance][reaction]`: a `CROSS` watch can reach what the reaction listens to or reads.
    crossing: Vec<Vec<bool>>,
    /// Per event net, the reactions it triggers.
    event_readers: EventReaders,
    /// The crossings under a guard made only of discrete carriers.
    crossing_gates: Vec<CrossingGate>,
    /// The nets only a variable of the host reads on the analog side.
    observed_nets: Vec<DigitalNetId>,
    /// The nets with those marked as the ones the analog side reads, so that the held settle commits are read for them as they are
    /// for the others; empty when there is none.
    observed_specifications: Vec<DigitalNetSpec>,
}

/// Per event net, the `(instance, reaction)` pairs with an event pin on it in their head (`on`), in
/// `(instance, reaction)` order and each once: the reactions a firing of that net calls. The lists sit one
/// after the other in one vector, so the readers of a net are one slice.
#[derive(Clone, Debug, Default)]
pub struct EventReaders {
    /// Per net, where its readers start in `readers`; one more entry closes the last net's.
    starts: Vec<u32>,
    /// The readers of every net, net after net.
    readers: Vec<(u32, u32)>,
}

impl EventReaders {
    /// The readers of every event net of `nets` among the reactions of `inputs`.
    fn of(nets: &[DigitalNetSpec], inputs: &[BoundShape<'_>]) -> EventReaders {
        let mut lists: Vec<Vec<(u32, u32)>> = vec![Vec::new(); nets.len()];
        for (instance, input) in inputs.iter().enumerate() {
            for (reaction, head) in input.reading.reactions.iter().enumerate() {
                for place in &head.on {
                    if let DigitalBinding::Net(net) = input.pins[*place]
                        && nets[net.0 as usize].kind == DigitalNetKind::Event
                        && lists[net.0 as usize].last() != Some(&(instance as u32, reaction as u32))
                    {
                        lists[net.0 as usize].push((instance as u32, reaction as u32));
                    }
                }
            }
        }
        let mut starts = Vec::with_capacity(nets.len() + 1);
        let mut readers = Vec::with_capacity(lists.iter().map(Vec::len).sum());
        for list in lists {
            starts.push(readers.len() as u32);
            readers.extend(list);
        }
        starts.push(readers.len() as u32);
        EventReaders { starts, readers }
    }

    /// The `(instance, reaction)` pairs a firing of `net` calls, in order; none for a net that is no event net.
    pub fn of_net(&self, net: DigitalNetId) -> &[(u32, u32)] {
        let at = net.0 as usize;
        match (self.starts.get(at), self.starts.get(at + 1)) {
            (Some(&first), Some(&end)) => &self.readers[first as usize..end as usize],
            _ => &[],
        }
    }
}

impl PlanAnalysis {
    /// Whether a `CROSS` watch can reach reaction `reaction` of `instance` (ABI §7.1, Annex D): its
    /// `HORIZON` is then bounded by the owner's `crossing` limit.
    pub fn crossing_reach(&self, instance: u32, reaction: u32) -> bool {
        self.crossing[instance as usize][reaction as usize]
    }

    /// Whether reaction `reaction` of `instance` reads a continuous pin, or has a statement without
    /// `LATER` whose net reaches, through reads and writes, the analog side or such a reaction.
    pub fn probes(&self, instance: u32, reaction: u32) -> bool {
        self.probes[instance as usize][reaction as usize]
    }

    /// Whether reaction `reaction` of `instance` reads a continuous pin itself, apart from the
    /// reach of its statements.
    pub fn samples(&self, instance: u32, reaction: u32) -> bool {
        self.samples[instance as usize][reaction as usize]
    }

    /// Whether a `PARAM` or `GLOBAL` pin is bound to `net`; a param of a param net is one.
    pub fn is_param_net(&self, net: DigitalNetId) -> bool {
        net.is_param_field() || self.param_nets[net.0 as usize]
    }

    /// The nets of the global event `START`.
    pub fn start_nets(&self) -> &[DigitalNetId] {
        &self.start_nets
    }

    /// The nets of the global event `SETTLE`.
    pub fn settle_nets(&self) -> &[DigitalNetId] {
        &self.settle_nets
    }

    /// Whether a function writes `element` of array net `net`: a reaction's statement landing there would be the second
    /// writer of that element (P1), which no bind rule proves for a run-time element.
    pub fn function_writes(&self, net: DigitalNetId, element: u64) -> bool {
        self.function_runs[net.0 as usize].iter().any(|(first, length)| element >= *first && element - *first < *length)
    }

    /// The writer of `net`.
    pub fn writer(&self, net: DigitalNetId) -> NetWriter {
        self.writers[net.0 as usize]
    }

    /// The discrete functions, in (instance, function) order.
    pub fn functions(&self) -> &[FnNode] {
        &self.functions
    }

    /// Per event net, the reactions a firing of it calls.
    pub fn event_readers(&self) -> &EventReaders {
        &self.event_readers
    }

    /// The crossings under a guard made only of discrete carriers (docs/spec §13 rule 5).
    pub(crate) fn crossing_gates(&self) -> &[CrossingGate] {
        &self.crossing_gates
    }

    /// The nets only a variable of the host reads on the analog side, in id order.
    pub(crate) fn observed_nets(&self) -> &[DigitalNetId] {
        &self.observed_nets
    }

    /// The nets of the design with the ones only a variable of the host reads marked as the ones the analog side reads: empty when
    /// there is none.
    pub(crate) fn observed_specifications(&self) -> &[DigitalNetSpec] {
        &self.observed_specifications
    }

    /// `nets` as `observed_specifications` gives them.
    fn as_observed(nets: &[DigitalNetSpec]) -> Vec<DigitalNetSpec> {
        if !nets.iter().any(DigitalNetSpec::is_only_observed) {
            return Vec::new();
        }
        nets.iter().map(|net| DigitalNetSpec { analog_reads: net.is_only_observed(), ..net.clone() }).collect()
    }

    /// Where the promised least delay of a statement is read from, when its site promises one.
    pub(crate) fn bound(&self, instance: u32, reaction: u32, statement: u32) -> Option<DelayBound> {
        *self.bounds.get(instance as usize)?.get(reaction as usize)?.get(statement as usize)?
    }

    /// Whether a statement carries `LATER` (C1, C18): its promise is a tick or more now.
    pub fn later(&self, instance: u32, reaction: u32, statement: u32) -> bool {
        self.later
            .get(instance as usize)
            .and_then(|r| r.get(reaction as usize))
            .and_then(|s| s.get(statement as usize))
            .copied()
            .unwrap_or(false)
    }
}

/// The net a commit site's promised least delay is read from, a real at byte 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DelayBound {
    /// The net.
    pub net: DigitalNetId,
    /// The element of an array net the pin is bound to.
    pub element: Option<u64>,
}

impl DelayBound {
    /// The bound of the pin bound as `binding`, when it is one carrier or one element.
    fn of(binding: DigitalBinding, nets: &[DigitalNetSpec]) -> Option<DelayBound> {
        match binding {
            DigitalBinding::Net(net) if nets[net.0 as usize].count == 0 => Some(DelayBound { net, element: None }),
            DigitalBinding::ArrayElement { net, element } => Some(DelayBound { net, element: Some(element) }),
            _ => None,
        }
    }

    /// The least delay `bytes` promise at `resolution`: none under one tick, zero and NaN included (ABI §7.5).
    fn promised(bytes: &[u8], resolution: &TickResolution) -> Option<f64> {
        let seconds = f64::from_le_bytes(bytes.get(..8)?.try_into().ok()?);
        (seconds > 0.0 && seconds >= resolution.seconds_per_tick).then_some(seconds)
    }

    /// The least delay `store` promises at `resolution`.
    pub(crate) fn kept(&self, store: &Store, resolution: &TickResolution) -> Option<f64> {
        Self::promised(store.value_at(self.net, self.element), resolution)
    }
}

/// The nets, shapes and functions the two reachability analyses (R4, R5) fix points over.
#[derive(Clone, Copy)]
struct Reachability<'a> {
    /// The design's nets.
    nets: &'a [DigitalNetSpec],
    /// The instances' shapes and bindings.
    inputs: &'a [BoundShape<'a>],
    /// The discrete functions.
    functions: &'a [FnNode],
}

impl Reachability<'_> {
    /// R4, static half: which reactions touch the analog side. A net reaches the analog side when the
    /// analog side reads it, when a function that reads it writes a net that does, or when a reaction
    /// that listens to or reads it touches the analog side; a reaction touches it when it reads a
    /// continuous pin or has a statement without `LATER` on a net that reaches it (a `LATER` commit is
    /// due at another instant, which is tested on its own). Least fixed point.
    pub(crate) fn probes(&self, later: &[Vec<Vec<bool>>], samples: &[Vec<bool>]) -> Vec<Vec<bool>> {
        let Self { nets, inputs, functions } = *self;
        let mut reach: Vec<bool> = nets.iter().map(|n| n.analog_reads).collect();
        let mut probes: Vec<Vec<bool>> = inputs.iter().map(|i| vec![false; i.reading.reactions.len()]).collect();
        let net_of = |input: &BoundShape<'_>, pin: PinPlace| input.pins.get(pin).and_then(DigitalBinding::net);
        loop {
            let mut changed = false;
            for f in functions {
                if f.writes.iter().any(|w| reach[w.0 as usize]) {
                    for r in &f.reads {
                        if !reach[r.0 as usize] {
                            reach[r.0 as usize] = true;
                            changed = true;
                        }
                    }
                }
            }
            for (i, input) in inputs.iter().enumerate() {
                for (r, reaction) in input.reading.reactions.iter().enumerate() {
                    let writes_reaching = reaction.statements.iter().enumerate().any(|(s, st)| {
                        !later[i][r][s] && net_of(input, st.pin).is_some_and(|n| reach[n.0 as usize])
                    });
                    if !(samples[i][r] || writes_reaching) {
                        continue;
                    }
                    probes[i][r] = true;
                    let listened = reaction.on.iter().copied();
                    let read = reaction.reads.iter().filter_map(CellReading::pin);
                    for pin in listened.chain(read) {
                        if let Some(n) = net_of(input, pin)
                            && !reach[n.0 as usize]
                        {
                            reach[n.0 as usize] = true;
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                return probes;
            }
        }
    }

    /// R5: which reactions a `CROSS` watch can reach. Forward from the nets the watches fire: through a
    /// function that reads a reached net to the nets it writes, through a reaction that listens to or
    /// reads one to the nets its statements name. Least fixed point.
    pub(crate) fn crossing(&self) -> Vec<Vec<bool>> {
        let Self { nets, inputs, functions } = *self;
        let mut reached: Vec<bool> = nets.iter().map(|n| n.crossing).collect();
        let mut out: Vec<Vec<bool>> = inputs.iter().map(|i| vec![false; i.reading.reactions.len()]).collect();
        let net_of = |input: &BoundShape<'_>, pin: PinPlace| input.pins.get(pin).and_then(DigitalBinding::net);
        loop {
            let mut changed = false;
            for f in functions {
                if f.reads.iter().any(|r| reached[r.0 as usize]) {
                    for w in &f.writes {
                        if !reached[w.0 as usize] {
                            reached[w.0 as usize] = true;
                            changed = true;
                        }
                    }
                }
            }
            for (i, input) in inputs.iter().enumerate() {
                for (r, reaction) in input.reading.reactions.iter().enumerate() {
                    let listened = reaction.on.iter().copied();
                    let read = reaction.reads.iter().filter_map(CellReading::pin);
                    if !listened.chain(read).any(|p| net_of(input, p).is_some_and(|n| reached[n.0 as usize])) {
                        continue;
                    }
                    out[i][r] = true;
                    for st in reaction.statements.iter() {
                        if let Some(n) = net_of(input, st.pin)
                            && !reached[n.0 as usize]
                        {
                            reached[n.0 as usize] = true;
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                return out;
            }
        }
    }
}

/// The terms whose output the reactions of a shape read (ABI §6.1.3), in the order of their first read: the plan binds each as
/// a continuous pin after those of the shape, a [`DigitalBinding::Sample`] of the owner's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutputPins {
    /// The index of each term.
    terms: Vec<usize>,
}

impl OutputPins {
    /// Those of the shape `view`.
    pub fn of(view: &ShapeView<'_>) -> OutputPins {
        let mut terms: Vec<usize> = Vec::new();
        let reads = view.reactions().flat_map(|(_, reaction)| &reaction.reads).filter(|typed| typed.read.aspect() == Aspect::TermOutput);
        for term in reads.map(|typed| typed.read.index() as usize) {
            if !terms.contains(&term) {
                terms.push(term);
            }
        }
        OutputPins { terms }
    }

    /// The index of each term, in the order of the pins.
    pub fn terms(&self) -> &[usize] {
        &self.terms
    }

    /// The place of `term` among them.
    pub fn position(&self, term: usize) -> Option<usize> {
        self.terms.iter().position(|held| *held == term)
    }
}

/// One instance of the plan: a live device and where its pins are.
#[derive(Debug)]
pub struct DigitalInstancePlan {
    /// The instance path used in observations and diagnostics.
    pub path: String,
    /// The live device instance.
    pub handle: DeviceHandle,
    /// The binding of each pin, by table: one vector per pin table, indexed by the table's typed index.
    pub pins: PinTables<DigitalBinding>,
}

impl DigitalInstancePlan {
    /// Takes the share the engine calls the instance through, leaving a shape share of it in `handle`: it calls the
    /// instance alone when no other share calls it (the analog side holds a shape share).
    fn take_caller(&mut self) -> DeviceHandle {
        let shape = self.handle.share_shape();
        std::mem::replace(&mut self.handle, shape).calling_alone()
    }
}

/// The order of hierarchical paths (§4 rule 2): segment by segment, names by code point and indexes as numbers, so
/// `cells[2]` comes before `cells[10]` and an instance before those in it.
pub(crate) struct PathOrder;

impl PathOrder {
    /// `a` against `b`, segment by segment; two paths that differ are never equal.
    pub(crate) fn compare(a: &str, b: &str) -> Ordering {
        // the segments before the one that holds the first differing byte are the same
        let common = a.bytes().zip(b.bytes()).take_while(|(mine, theirs)| mine == theirs).count();
        let start = a.as_bytes()[..common].iter().rposition(|byte| *byte == b'.').map_or(0, |dot| dot + 1);
        let (mine, theirs) = (a[start..].split('.').map(PathOrder::segment), b[start..].split('.').map(PathOrder::segment));
        mine.cmp(theirs).then_with(|| a.cmp(b))
    }

    /// The name of `segment`, the subscripts after it, and what follows them.
    fn segment(segment: &str) -> (&str, Vec<u64>, &str) {
        let (name, mut rest) = segment.split_at(segment.find('[').unwrap_or(segment.len()));
        let mut indexes = Vec::new();
        while let Some((index, after)) = rest.strip_prefix('[').and_then(|open| open.split_once(']')) {
            let Ok(index) = index.parse() else { break };
            indexes.push(index);
            rest = after;
        }
        (name, indexes, rest)
    }
}

/// A record stream of a fused unit, named by the net its pin is bound to: the member's stream, as the member's own pin would
/// name it.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitStream {
    /// The position of the unit among the instances.
    pub instance: u32,
    /// The unit's pin.
    pub pin: PinPlace,
    /// The member's stream, `<member path>.<pin>`.
    pub name: String,
    /// The length of the member's path in `name`.
    pub site: usize,
}

/// The rank of every name an observation is ordered by, computed once at bind: each net name and each instance path in the
/// order of `PathOrder::compare`, and each record stream (for every pin of every instance) by the path of the instance that
/// writes it, so that the records of one instance keep the order they were written in (§19 rules 3 and 8). Equal names of
/// one kind have equal ranks, so comparing ranks is comparing names.
#[derive(Debug, Default)]
pub struct NameRanks {
    /// The rank of each net's name, by id.
    nets: Vec<u32>,
    /// The rank of each instance's path, by position.
    instances: Vec<u32>,
    /// The rank of the path that writes each stream, by instance position and pin place.
    streams: Vec<PinTables<u32>>,
}

impl NameRanks {
    /// The ranks of the names of `nets`, of `instances` and of the streams of their `pins`, a stream of `renamed` by the
    /// path of its member.
    pub fn of(nets: &[String], instances: &[String], pins: &[PinTables<String>], renamed: &[UnitStream]) -> NameRanks {
        let mut streams: Vec<PinTables<&str>> = instances.iter().zip(pins).map(|(path, table)| table.map(|_| path.as_str())).collect();
        for stream in renamed {
            if let Some(site) = streams.get_mut(stream.instance as usize).and_then(|table| table.get_mut(stream.pin)) {
                *site = &stream.name[..stream.site];
            }
        }
        let sites = streams.iter().flat_map(|table| table.continuous.iter().chain(&table.discrete).chain(&table.event)).copied();
        // the streams name the path of their instance once for each of its pins, so each name is taken once before the
        // names are ordered, and a rank is looked up by the name and not searched for by comparing paths
        let paths = NameRanks::sorted(nets.iter().chain(instances).map(String::as_str).chain(sites));
        let rank = |name: &str| paths.get(name).copied().unwrap_or(u32::MAX);
        NameRanks {
            nets: nets.iter().map(|name| rank(name)).collect(),
            instances: instances.iter().map(|path| rank(path)).collect(),
            streams: streams.iter().map(|table| table.map(|site| rank(site))).collect(),
        }
    }

    /// The place of each of `names` among them all, each taken once, in the order of `PathOrder::compare`.
    fn sorted<'n>(names: impl Iterator<Item = &'n str>) -> HashMap<&'n str, u32> {
        let mut unique: Vec<&str> = names.collect::<HashSet<&str>>().into_iter().collect();
        unique.sort_unstable_by(|a, b| PathOrder::compare(a, b));
        unique.into_iter().zip(0..).collect()
    }

    /// The rank of the name `event` is ordered by; none for a change, a force or a release of an element of an array net (`name[element]`).
    pub(crate) fn of_event<Bytes>(&self, event: &ObservedEvent<Bytes>) -> Option<u32> {
        match event {
            ObservedEvent::Change { net, element: None, .. }
            | ObservedEvent::Fire { net, .. }
            | ObservedEvent::Force { net, element: None, .. }
            | ObservedEvent::Release { net, element: None, .. } => self.nets.get(net.0 as usize).copied(),
            ObservedEvent::Change { element: Some(_), .. } | ObservedEvent::Force { element: Some(_), .. } | ObservedEvent::Release { element: Some(_), .. } => None,
            ObservedEvent::Commit { instance, .. } => self.instances.get(*instance as usize).copied(),
            ObservedEvent::Record { instance, pin, .. } => self.streams.get(*instance as usize).and_then(|table| table.get(*pin)).copied(),
        }
    }
}

/// A bound design: nets, instances and everything bind derived.
#[derive(Debug)]
pub struct DigitalPlan {
    /// The nets of the bound design, in identifier order.
    pub nets: Vec<DigitalNetSpec>,
    /// The bound device instances.
    pub instances: Vec<DigitalInstancePlan>,
    /// The duration of a digital tick.
    pub resolution: TickResolution,
    /// Whether the analog side computes with some device of the design too: the times of a run of it are then all counted
    /// as that side counts them ([`Self::time_of`]).
    pub analog: bool,
    pub(crate) analysis: PlanAnalysis,
    pub(crate) dag: Dag,
    /// What the view says of each instance's shape, in instance order.
    pub(crate) readings: Vec<Arc<InstanceReading>>,
    cone: Vec<bool>,
    /// The names an observation is named and ordered by, taken once at bind.
    pub(crate) names: Arc<ObservationNames>,
    /// The net of each name, taken once at bind.
    net_names: NetNames,
    /// The param nets of the instances and where each param lies.
    params: Arc<ParamBlocks>,
    /// Where the layout of each net is read from, taken once at bind.
    net_layouts: NetLayouts,
    /// The measures the circuit declares for nets whose layout does not tell their type (§15 S3).
    change_measures: HashMap<DigitalNetId, Arc<ChangeMeasure>>,
    /// The plan of each function's call, taken once at bind.
    pub(crate) call_plans: CallPlans,
    /// The buffers of a function call, reused from call to call, and the shares the engine calls the instances
    /// through, with their frames: an instance's `handle` in `instances` is a shape share, which makes no call.
    pub(crate) call_scratch: SharedScratch,
    /// The lists of a microstep's reactions, reused from microstep to microstep.
    pub(crate) microstep: MicrostepScratch,
    /// The fused units among the instances, and the member net each of their slices stands for.
    pub(crate) fused: FusedTable,
    /// What the calls of the fused units in the instant being run left for its later microsteps.
    pub(crate) passes: FusedPasses,
    /// P6: per net, whether its value derives from parameters only: a net the host writes that
    /// carries a `PARAM` or `GLOBAL` pin and no `PORT` pin, or one a function of the cone writes.
    parameter_nets: Vec<bool>,
}

/// The id of each net by its name: a host write finds its net without scanning the nets.
#[derive(Clone, Debug, Default)]
pub struct NetNames {
    by_name: std::collections::HashMap<String, DigitalNetId>,
}

impl NetNames {
    /// Indexes `nets` by name; of two nets of one name the first is the one found, as a scan finds it, except that a
    /// record stream's net yields to a net of the design of its name (a stream `q` of the instance `Top` beside the
    /// signal `Top.q`), wherever the two were bound.
    pub fn new(nets: &[DigitalNetSpec]) -> NetNames {
        let mut by_name: std::collections::HashMap<String, DigitalNetId> = std::collections::HashMap::with_capacity(nets.len());
        for (at, net) in nets.iter().enumerate() {
            let found = by_name.entry(net.name.clone()).or_insert(DigitalNetId(at as u32));
            if nets[found.0 as usize].record && !net.record {
                *found = DigitalNetId(at as u32);
            }
        }
        NetNames { by_name }
    }

    /// The net named `name`.
    pub fn net(&self, name: &str) -> Option<DigitalNetId> {
        self.by_name.get(name).copied()
    }
}

/// Where the layout of a net is read from: the first pin on it, in instance order.
#[derive(Clone, Copy, Debug)]
enum LayoutSource {
    /// The discrete pin at `position` of the shape of instance `instance`.
    Pin { instance: u32, position: u32 },
    /// A pin that is not discrete (an event pin): no bytes.
    Empty,
}

/// The layout of each net by its id, as the place it is read from: `net_layout` does not scan the instances.
#[derive(Clone, Debug, Default)]
pub struct NetLayouts {
    sources: Vec<Option<LayoutSource>>,
}

impl NetLayouts {
    /// Finds, for each net of `net_count`, the first pin of `instances` bound to it.
    pub fn new(net_count: usize, instances: &[DigitalInstancePlan]) -> NetLayouts {
        let mut sources: Vec<Option<LayoutSource>> = vec![None; net_count];
        for (instance, plan) in instances.iter().enumerate() {
            for (place, binding) in plan.pins.iter() {
                // a param net has no layout of its own: each param's is read by its id
                let (DigitalBinding::Net(net) | DigitalBinding::ArrayElement { net, .. } | DigitalBinding::ArrayWindow { net, .. }) = binding else { continue };
                let source = match place {
                    PinPlace::Discrete(pin) => LayoutSource::Pin { instance: instance as u32, position: pin.position() },
                    _ => LayoutSource::Empty,
                };
                if let Some(slot) = sources.get_mut(net.0 as usize) {
                    slot.get_or_insert(source);
                }
            }
        }
        NetLayouts { sources }
    }
}

impl DigitalPlan {
    /// The time of the tick `tick` as this design's runs count it, seconds: what a reaction reads with `now()` and what a
    /// record of it is told at. A design the discrete side holds alone takes the nearest number
    /// (`TickResolution::seconds_of`); one with a device the analog side computes with takes the product
    /// `tick * resolution`, one bit off for half of all ticks, as that side does: its step sizes are differences of these
    /// times, so another rounding moves its numbers, and one instant of a run has one number. Not to be united with
    /// `TickResolution::seconds_of`.
    pub fn time_of(&self, tick: i64) -> f64 {
        if self.analog { tick as f64 * self.resolution.seconds_per_tick } else { self.resolution.seconds_of(tick) }
    }

    /// Checks and binds `instances` over `nets`.
    pub fn bind(nets: Vec<DigitalNetSpec>, instances: Vec<DigitalInstancePlan>, resolution: TickResolution) -> Result<DigitalPlan, DigitalError> {
        DigitalPlan::bind_fused(nets, instances, resolution, Vec::new())
    }

    /// `bind`, with the table of each fused unit among `instances` (`units`: the instance's position and its table),
    /// each checked against the instance's shape (`FusedTable::bind`).
    pub fn bind_fused(mut nets: Vec<DigitalNetSpec>, mut instances: Vec<DigitalInstancePlan>, resolution: TickResolution, units: Vec<(usize, FusedUnit)>) -> Result<DigitalPlan, DigitalError> {
        let inputs: Vec<ShapeInput<'_>> =
            instances.iter().map(|i| ShapeInput { path: &i.path, shape: i.handle.shape(), pins: &i.pins }).collect();
        let readings = Self::read_shapes(&inputs)?;
        let analog = readings.iter().any(|reading| !reading.pins.continuous.is_empty());
        let resolution = TickResolution { discrete_alone: !analog, ..resolution };
        let analysis = Self::analyze_readings(&nets, &inputs, &readings, resolution)?;
        let fused = FusedTable::bind(&nets, &instances, &readings, units)?;
        let dag = Dag::build(analysis.functions(), &nets)?;
        let (cone, parameter_nets) = Self::parameter_cone(&nets, &instances, &readings, &analysis, &dag);
        for bound in analysis.bounds.iter().flatten().flatten().flatten() {
            nets[bound.net.0 as usize].bounds_delay = true;
        }
        let names = Arc::new(ObservationNames::with_streams(
            nets.iter().map(|net| net.name.clone()).collect(),
            instances.iter().map(|instance| instance.path.clone()).collect(),
            readings.iter().map(|reading| reading.pins.map(|pin| pin.name.clone())).collect(),
            Self::unit_streams(&nets, &instances, &fused),
        ));
        let net_names = NetNames::new(&nets);
        let net_layouts = NetLayouts::new(nets.len(), &instances);
        let callers: Vec<DeviceHandle> = instances.iter_mut().map(DigitalInstancePlan::take_caller).collect();
        let (call_plans, frames) = CallPlans::of(&readings, callers.iter())
            .map_err(|(instance, refusal)| Self::bind_error("frames", vec![format!("{}: {}", instances[instance].path, refusal.message)]))?;
        let call_scratch = SharedScratch::new(call_plans.scratch(DeviceCalls { frames, handles: callers }));
        let plan = DigitalPlan {
            nets,
            instances,
            resolution, analog,
            analysis,
            dag,
            readings,
            cone,
            names,
            net_names,
            params: Arc::default(),
            net_layouts,
            change_measures: HashMap::new(),
            call_plans,
            call_scratch,
            microstep: MicrostepScratch::default(),
            fused,
            passes: FusedPasses::default(),
            parameter_nets,
        };
        plan.refuse_moving_delays(&plan.readings, &plan.instances, &plan.parameter_nets)?;
        Ok(plan)
    }

    /// The record streams of the fused units, each named by the record net its port is bound to: the member's stream,
    /// as the member's own pin would name it (design.md §8.5).
    fn unit_streams(nets: &[DigitalNetSpec], instances: &[DigitalInstancePlan], fused: &FusedTable) -> Vec<UnitStream> {
        let mut streams = Vec::new();
        for (position, unit) in fused.units() {
            for (pin, binding) in instances[position].pins.iter() {
                if let DigitalBinding::Net(net) = binding
                    && nets[net.0 as usize].record
                {
                    let name = nets[net.0 as usize].name.clone();
                    let site = Self::member_path(&unit.members, &name).len();
                    streams.push(UnitStream { instance: position as u32, pin, name, site });
                }
            }
        }
        streams
    }

    /// The path of the innermost of `members` the net `name` is of; empty for none.
    fn member_path<'a>(members: &'a [String], name: &str) -> &'a str {
        let holds = |member: &&String| name.strip_prefix(member.as_str()).is_some_and(|rest| rest.starts_with('.'));
        members.iter().filter(holds).max_by_key(|member| member.len()).map_or("", String::as_str)
    }

    /// The table of the fused unit at instance position `instance`, if the instance is one.
    pub fn fused_unit(&self, instance: usize) -> Option<&FusedUnit> {
        self.fused.unit(instance)
    }

    /// The slice the member net `net` of a fused unit is read through, if `net` is one.
    pub fn slice(&self, net: DigitalNetId) -> Option<&NetSlice> {
        self.fused.slice(net)
    }

    /// Whether some instance of the plan is a fused unit.
    pub fn holds_units(&self) -> bool {
        self.fused.holds_units()
    }

    /// Whether a pin of some instance is on `net`, or `net` is a member's of a fused unit. The analog side alone reads one
    /// that is neither.
    pub fn is_on_a_pin(&self, net: DigitalNetId) -> bool {
        let on_a_pin = |instance: &DigitalInstancePlan| instance.pins.discrete.iter().chain(&instance.pins.event).any(|binding| binding.net() == Some(net));
        self.slice(net).is_some() || self.instances.iter().any(on_a_pin)
    }

    /// The names an observation of this plan is named and ordered by.
    pub fn observation_names(&self) -> &Arc<ObservationNames> {
        &self.names
    }

    /// The net or param named `name`, found by index; a record stream's net yields to a param of its name, as to a net.
    pub fn net_by_name(&self, name: &str) -> Option<DigitalNetId> {
        match self.net_names.net(name) {
            Some(net) if !self.nets[net.0 as usize].record => Some(net),
            found => self.params.find_named(name).or(found),
        }
    }

    /// This plan with the measures `declared` by the names of their nets; a name no net has is one the circuit left out.
    pub fn with_change_measures(self, declared: &HashMap<String, Arc<ChangeMeasure>>) -> DigitalPlan {
        if declared.is_empty() {
            return self;
        }
        // the only nets a settle commit is measured on
        let nets = self.nets.iter().enumerate().filter(|(_, spec)| spec.analog_reads);
        let change_measures = nets.filter_map(|(net, spec)| Some((DigitalNetId(net as u32), declared.get(&spec.name)?.clone()))).collect();
        DigitalPlan { change_measures, ..self }
    }

    /// The measure the circuit declares for `net`.
    pub(crate) fn change_measure(&self, net: DigitalNetId) -> Option<&Arc<ChangeMeasure>> {
        self.change_measures.get(&net)
    }

    /// The layout of the pins on `net` (P4 made them equal): the first pin's. Of a param of a param net, its pin's.
    pub fn net_layout(&self, net: DigitalNetId) -> Option<&ShapeLayout<'_>> {
        if let Some(place) = self.params.param(net) {
            return self.pin_layout(place.block.instance, place.field.pin);
        }
        match self.net_layouts.sources.get(net.0 as usize).copied().flatten()? {
            LayoutSource::Pin { instance, position } => self.pin_layout(instance, position),
            LayoutSource::Empty => Some(&piperine_abi::layout::NONE),
        }
    }

    /// The layout of the discrete pin at `position` of instance `instance`.
    pub(crate) fn pin_layout(&self, instance: u32, position: u32) -> Option<&ShapeLayout<'_>> {
        let shape = self.instances.get(instance as usize)?.handle.shape();
        ShapeView::of(shape).ok()?.discrete_pins().nth(position as usize).map(|(_, spec)| spec.layout)
    }

    /// This plan with the param nets `params`, which its pins on a `Field` are bound to: they are named and observed
    /// by the names of their params.
    pub fn with_params(mut self, params: Arc<ParamBlocks>) -> DigitalPlan {
        match Arc::get_mut(&mut self.names) {
            Some(names) => names.take_params(Arc::clone(&params)),
            None => debug_assert!(params.is_empty(), "a plan just bound shares its names with no one"),
        }
        DigitalPlan { params, ..self }
    }

    /// The param nets of the instances.
    pub fn param_blocks(&self) -> &Arc<ParamBlocks> {
        &self.params
    }

    /// The net, the first byte and the length that `id` stands for: a param's run of its param net, else the whole net.
    pub fn place_of(&self, id: DigitalNetId) -> (DigitalNetId, u32, u32) {
        match self.params.param(id) {
            Some(place) => (place.block.net, place.field.offset, place.field.size),
            None => (id, 0, self.nets.get(id.0 as usize).map_or(0, |spec| spec.size)),
        }
    }

    /// Whether `id` names a param: a param of a param net, or a net that is one.
    pub fn is_param(&self, id: DigitalNetId) -> bool {
        id.is_param_field() || self.nets.get(id.0 as usize).is_some_and(|spec| spec.param)
    }

    /// Whether `id` names a net a host write during a run is refused for (P5); no param of a param net is one.
    pub fn is_structural(&self, id: DigitalNetId) -> bool {
        self.nets.get(id.0 as usize).is_some_and(|spec| spec.structural)
    }

    /// The elements of the array net `id` names; 0 for one carrier.
    pub fn element_count(&self, id: DigitalNetId) -> u64 {
        self.nets.get(id.0 as usize).map_or(0, |spec| spec.count)
    }

    /// The name of the net or param `id` names, `#id` for one the plan does not have.
    pub fn net_name(&self, id: DigitalNetId) -> String {
        self.params.name(id).or_else(|| self.nets.get(id.0 as usize).map(|spec| spec.name.clone())).unwrap_or_else(|| format!("#{}", id.0))
    }

    /// The bytes the net or param `id` names starts with, empty for none.
    pub fn initial_value(&self, id: DigitalNetId) -> Vec<u8> {
        match self.params.param(id) {
            Some(place) if place.block.is_seeded(place.position) => self.nets[place.block.net.0 as usize].initial()[place.field.range()].to_vec(),
            Some(_) => Vec::new(),
            None => self.nets.get(id.0 as usize).map_or_else(Vec::new, |spec| spec.initial().to_vec()),
        }
    }

    /// P6: per function of the dag, whether it is in the parameter cone.
    pub fn cone(&self) -> &[bool] {
        &self.cone
    }

    /// P6: whether the value of `net` derives from parameters only (a net the host writes that carries
    /// a `PARAM` or `GLOBAL` pin and no `PORT` pin, or one a function of the cone writes): constant
    /// during an analysis.
    pub fn is_parameter_net(&self, net: DigitalNetId) -> bool {
        self.parameter_nets.get(net.0 as usize).copied().unwrap_or(false)
    }

    /// Whether function `k` of `instance` is in the parameter cone.
    pub fn in_cone(&self, instance: u32, k: u32) -> bool {
        (0..self.dag.len()).any(|f| {
            let node = self.dag.function(f);
            node.instance == instance && node.function_index == k && self.cone[f]
        })
    }

    /// The order the discrete functions run in.
    pub fn dag(&self) -> &Dag {
        &self.dag
    }

    /// Runs function `function` of instance `instance` through the share the engine calls it by, as
    /// [`DeviceHandle::evaluate`] runs it: an analysis that evaluates one function outside a run (the instance's
    /// `handle` is a shape share, which makes no call).
    pub fn evaluate(&self, instance: usize, function: u32, reads: &[&[u8]], writes: &mut [&mut [u8]], wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        self.call_scratch.borrow().devices.handles[instance].evaluate(function, reads, writes, wanted, partials)
    }

    /// How many function readings of the shapes bind took into call plans (a diagnostic): one per function, and no
    /// run takes another.
    pub fn shape_readings(&self) -> usize {
        self.call_plans.readings_taken()
    }

    /// The room the lists of a microstep's reactions hold between microsteps (a diagnostic): a reaction call grows none.
    pub fn microstep_scratch_capacity(&self) -> usize {
        self.microstep.capacity()
    }

    /// Lists the reactions that fire in `phase` on `store`: the readers of its fired nets, kept for the microstep's
    /// landing test and its run.
    pub(crate) fn list_firings(&mut self, phase: Phase, store: &Store) {
        let mut scratch = std::mem::take(&mut self.microstep);
        scratch.list_firings(self, phase, store);
        self.microstep = scratch;
    }

    /// How many readers of fired nets the last listing of a microstep's reactions visited (a diagnostic): the
    /// readers of the nets that fired, whatever the number of instances.
    pub fn readers_visited(&self) -> usize {
        self.microstep.readers_visited()
    }

    /// The bytes and values the engine's function-call scratch holds between calls (a diagnostic): a call grows none.
    pub fn call_scratch_capacity(&self) -> usize {
        self.call_scratch.capacity()
    }

    /// What the bind rules derived.
    pub fn analysis(&self) -> &PlanAnalysis {
        &self.analysis
    }

    /// Runs the discrete bind rules over `inputs`: shape validation, the bindings
    /// themselves, P4 and P1, and reads off the function list and the surviving
    /// `LATER` flags.
    pub fn analyze(nets: &[DigitalNetSpec], inputs: &[ShapeInput<'_>], resolution: TickResolution) -> Result<PlanAnalysis, DigitalError> {
        // bare shapes, which no caller has validated: the handles `bind` takes were at their `create` (ABI §8.2)
        for input in inputs {
            Validator::check(input.shape).map_err(|e| Self::bind_error("validate", vec![format!("{}: {e}", input.path)]))?;
        }
        let readings = Self::read_shapes(inputs)?;
        Self::analyze_readings(nets, inputs, &readings, resolution)
    }

    /// Reads every shape, each already validated, through the view: the reading of each instance, in order. A shape is
    /// read once, and the instances that have it share the reading.
    fn read_shapes(inputs: &[ShapeInput<'_>]) -> Result<Vec<Arc<InstanceReading>>, DigitalError> {
        let mut readings = Vec::with_capacity(inputs.len());
        let mut read: HashMap<usize, Arc<InstanceReading>> = HashMap::new();
        for input in inputs {
            let reading = match read.entry(std::ptr::from_ref(input.shape).addr()) {
                Entry::Occupied(known) => Arc::clone(known.get()),
                Entry::Vacant(new) => {
                    let reading = InstanceReading::of(input.shape).map_err(|e| Self::bind_error("validate", vec![format!("{}: {e}", input.path)]))?;
                    Arc::clone(new.insert(Arc::new(reading)))
                }
            };
            if !input.pins.has_the_rows_of(&reading.pins) {
                let rows = |tables: (usize, usize, usize)| format!("{} continuous, {} discrete and {} event", tables.0, tables.1, tables.2);
                let pins = rows((reading.pins.continuous.len(), reading.pins.discrete.len(), reading.pins.event.len()));
                let bindings = rows((input.pins.continuous.len(), input.pins.discrete.len(), input.pins.event.len()));
                return Err(Self::bind_error("bindings", vec![format!("{} has {pins} pins and {bindings} bindings", input.path)]));
            }
            readings.push(reading);
        }
        Ok(readings)
    }

    /// The bind rules over shapes already read.
    fn analyze_readings(nets: &[DigitalNetSpec], inputs: &[ShapeInput<'_>], readings: &[Arc<InstanceReading>], resolution: TickResolution) -> Result<PlanAnalysis, DigitalError> {
        let bound: Vec<BoundShape<'_>> = inputs.iter().zip(readings).map(|(input, reading)| BoundShape { path: input.path, pins: input.pins, reading }).collect();
        Self::check_bindings(nets, &bound)?;
        Self::check_layouts(nets, &bound)?;
        let (writers, function_runs) = Self::find_writers(nets, &bound)?;
        let functions = Self::function_nodes(nets, &bound);
        let bounds = Self::delay_bounds(nets, &bound)?;
        let later = Self::initial_flags(nets, &bounds, resolution);
        let samples = Self::sample_reads(&bound);
        let reachability = Reachability { nets, inputs: &bound, functions: &functions };
        let probes = reachability.probes(&later, &samples);
        let crossing = reachability.crossing();
        Ok(PlanAnalysis {
            writers,
            function_runs,
            functions,
            bounds,
            later,
            resolution,
            start_nets: Self::global_nets(&bound, LinkageKind::Start),
            settle_nets: Self::global_nets(&bound, LinkageKind::Settle),
            param_nets: Self::param_nets(nets, &bound),
            probes,
            samples,
            crossing,
            event_readers: EventReaders::of(nets, &bound),
            crossing_gates: CrossingGate::of(nets, &bound),
            observed_nets: (0..nets.len() as u32).map(DigitalNetId).filter(|net| nets[net.0 as usize].is_only_observed()).collect(),
            observed_specifications: PlanAnalysis::as_observed(nets),
        })
    }

    /// The discrete functions of `inputs` (those that write only pins), in (instance, function) order.
    fn function_nodes(nets: &[DigitalNetSpec], inputs: &[BoundShape<'_>]) -> Vec<FnNode> {
        let mut functions = Vec::new();
        for (n, input) in inputs.iter().enumerate() {
            for (k, f) in input.reading.functions.iter().enumerate() {
                if f.discrete {
                    functions.push(FnNode {
                        name: format!("{}.{}", input.path, f.name),
                        instance: n as u32,
                        function_index: k as u32,
                        reads: input.nets_of(&f.reads),
                        writes: input.nets_of(&f.writes),
                        read_parts: NetPart::of(input, nets, &f.reads, true),
                        write_parts: NetPart::of(input, nets, &f.writes, false),
                    });
                }
            }
        }
        functions
    }

    /// `[instance][reaction][statement]`: where each statement's promised least delay is read from. A site may name one
    /// carrier or one element, on a net.
    fn delay_bounds(nets: &[DigitalNetSpec], inputs: &[BoundShape<'_>]) -> Result<Vec<Vec<Vec<Option<DelayBound>>>>, DigitalError> {
        let of_site = |input: &BoundShape<'_>, statement: &StatementReading| {
            let Some(pin) = statement.minimum_delay else { return Ok(None) };
            let found = DelayBound::of(input.pins[pin], nets);
            found.map(Some).ok_or_else(|| Self::bind_error("delay", vec![format!("{}: a least delay is read from a pin on one value of a net", input.pin_name(pin))]))
        };
        let of_instance = |input: &BoundShape<'_>| input.reading.reactions.iter().map(|reaction| reaction.statements.iter().map(|statement| of_site(input, statement)).collect()).collect();
        inputs.iter().map(of_instance).collect()
    }

    /// The `LATER` flags by the values the nets start with: a constant least delay is known at bind, a computed one is not
    /// yet.
    fn initial_flags(nets: &[DigitalNetSpec], bounds: &[Vec<Vec<Option<DelayBound>>>], resolution: TickResolution) -> Vec<Vec<Vec<bool>>> {
        let initial = |bound: &Option<DelayBound>| {
            bound.is_some_and(|bound| {
                let net = &nets[bound.net.0 as usize];
                bound.element.is_none() && DelayBound::promised(&net.initial_value, &resolution).is_some()
            })
        };
        bounds.iter().map(|reactions| reactions.iter().map(|sites| sites.iter().map(initial).collect()).collect()).collect()
    }

    /// Refuses a site whose least delay is read from a net that may change during an analysis: it must be a parameter net,
    /// a session net or one a function of the parameter cone writes, or be written by nothing and linked by no port (ABI
    /// §7.5, Annex D).
    fn refuse_moving_delays(&self, readings: &[Arc<InstanceReading>], instances: &[DigitalInstancePlan], parameter_nets: &[bool]) -> Result<(), DigitalError> {
        let ports: std::collections::HashSet<DigitalNetId> = instances
            .iter()
            .zip(readings)
            .flat_map(|(instance, reading)| reading.pins.iter().filter(|(_, pin)| pin.is_port()).filter_map(|(place, _)| instance.pins[place].net()))
            .collect();
        for (instance, reactions) in self.analysis.bounds.iter().enumerate() {
            for (reaction, sites) in reactions.iter().enumerate() {
                for (statement, bound) in sites.iter().enumerate() {
                    let Some(bound) = bound else { continue };
                    let constant = parameter_nets[bound.net.0 as usize] || (self.analysis.writer(bound.net) == NetWriter::Host && !ports.contains(&bound.net));
                    if !constant {
                        let name = &readings[instance].reactions[reaction].name;
                        return Err(Self::bind_error("delay", vec![format!(
                            "{}: commit site {statement} of reaction `{name}` reads its least delay from net `{}`, which is no parameter, session net or \
                             net of the parameter cone (ABI §7.5)",
                            instances[instance].path, self.nets[bound.net.0 as usize].name
                        )]));
                    }
                }
            }
        }
        Ok(())
    }

    /// Takes the `LATER` flags from the values `store` holds now and, when one changed, works out again which reactions
    /// touch the analog side (R4). A commit already pending keeps its due time.
    pub(crate) fn follow_delays(&mut self, store: &Store) {
        let mut changed = false;
        for ((bounds, later), _) in self.analysis.bounds.iter().zip(&mut self.analysis.later).zip(&self.instances) {
            for (bounds, later) in bounds.iter().zip(later) {
                for (bound, later) in bounds.iter().zip(later) {
                    let holds = bound.is_some_and(|bound| bound.kept(store, &self.analysis.resolution).is_some());
                    changed |= std::mem::replace(later, holds) != holds;
                }
            }
        }
        if !changed {
            return;
        }
        let inputs: Vec<BoundShape<'_>> = self.instances.iter().zip(&self.readings).map(|(instance, reading)| BoundShape { path: &instance.path, pins: &instance.pins, reading }).collect();
        let reachability = Reachability { nets: &self.nets, inputs: &inputs, functions: &self.analysis.functions };
        self.analysis.probes = reachability.probes(&self.analysis.later, &self.analysis.samples);
    }

    /// The nets of the global event `which`, each once.
    fn global_nets(inputs: &[BoundShape<'_>], which: LinkageKind) -> Vec<DigitalNetId> {
        let mut found: Vec<DigitalNetId> = Vec::new();
        for input in inputs {
            for (place, pin) in input.reading.pins.iter() {
                if let Some(id) = input.pins[place].net()
                    && pin.linkage.kind() == which
                    && !found.contains(&id)
                {
                    found.push(id);
                }
            }
        }
        found
    }

    /// Per net: some pin on it has role `PARAM` or `GLOBAL`.
    fn param_nets(nets: &[DigitalNetSpec], inputs: &[BoundShape<'_>]) -> Vec<bool> {
        let mut param_nets = vec![false; nets.len()];
        for input in inputs {
            for (place, pin) in input.reading.pins.iter() {
                if let Some(id) = input.pins[place].net()
                    && pin.is_parameter_or_global()
                {
                    param_nets[id.0 as usize] = true;
                }
            }
        }
        param_nets
    }

    /// `[instance][reaction]`: the reaction reads a continuous pin itself.
    fn sample_reads(inputs: &[BoundShape<'_>]) -> Vec<Vec<bool>> {
        inputs.iter().map(|input| input.reading.reactions.iter().map(|reaction| reaction.reads_a_continuous_pin()).collect()).collect()
    }

    /// The bind error of `rule` naming `what`.
    fn bind_error(rule: &'static str, what: Vec<String>) -> DigitalError {
        DigitalError::Bind { rule, what }
    }

    /// The array net `net` an element or a window names.
    fn array_net<'a>(nets: &'a [DigitalNetSpec], net: DigitalNetId, name: &str) -> Result<&'a DigitalNetSpec, DigitalError> {
        match nets.get(net.0 as usize) {
            Some(spec) if spec.count > 0 && spec.kind == DigitalNetKind::Discrete => Ok(spec),
            Some(spec) => Err(Self::bind_error("P4", vec![format!("{name}: net `{}` is no array net", spec.name)])),
            None => Err(Self::bind_error("net", vec![format!("{name}: net {} does not exist", net.0)])),
        }
    }

    /// Every pin is bound as its kind allows, to a net that exists and has its kind.
    fn check_bindings(nets: &[DigitalNetSpec], inputs: &[BoundShape<'_>]) -> Result<(), DigitalError> {
        for input in inputs {
            for (place, pin) in input.reading.pins.iter() {
                let name = input.pin_name(place);
                match (input.pins[place], pin.kind) {
                    (DigitalBinding::Absent, _) if pin.linkage.is_optional() => {}
                    (DigitalBinding::Absent, _) => {
                        let what = if pin.is_global() { "a global with no net and not OPTIONAL" } else { "no net" };
                        return Err(Self::bind_error("unbound", vec![format!("{name}: {what}")]));
                    }
                    (DigitalBinding::Sample(_), PinKind::Continuous) => {}
                    (DigitalBinding::Field { net, offset }, PinKind::Discrete) => {
                        let held = nets.get(net.0 as usize).filter(|spec| spec.block.is_some());
                        if pin.count != 0 || held.is_none_or(|spec| offset + pin.size > spec.size || offset % pin.align.max(1) != 0) {
                            return Err(Self::bind_error("P4", vec![format!("{name}: bytes {offset}..+{} are no param of net {}", pin.size, net.0)]));
                        }
                    }
                    (DigitalBinding::Net(id), PinKind::Discrete | PinKind::Event) => {
                        let Some(spec) = nets.get(id.0 as usize) else {
                            return Err(Self::bind_error("net", vec![format!("{name}: net {} does not exist", id.0)]));
                        };
                        let want = if pin.kind == PinKind::Event { DigitalNetKind::Event } else { DigitalNetKind::Discrete };
                        if spec.kind != want {
                            return Err(Self::bind_error("P4", vec![format!("{name}: bound to net `{}` of another kind", spec.name)]));
                        }
                        // P4: an array pin and its net have equal `count` (0 on both for one carrier)
                        if pin.count != spec.count {
                            return Err(Self::bind_error(
                                "P4",
                                vec![format!("{name}: an array of {} elements on net `{}` of {}", pin.count, spec.name, spec.count)],
                            ));
                        }
                    }
                    (DigitalBinding::ArrayElement { net, element }, PinKind::Discrete) => {
                        let spec = Self::array_net(nets, net, &name)?;
                        if pin.count != 0 || element >= spec.count {
                            return Err(Self::bind_error(
                                "P4",
                                vec![format!("{name}: element {element} of net `{}` of {} elements, on a pin of count {}", spec.name, spec.count, pin.count)],
                            ));
                        }
                    }
                    (DigitalBinding::ArrayWindow { net, first, length }, PinKind::Discrete) => {
                        let spec = Self::array_net(nets, net, &name)?;
                        if pin.count != length || length == 0 || first.checked_add(length).is_none_or(|end| end > spec.count) {
                            return Err(Self::bind_error(
                                "P4",
                                vec![format!(
                                    "{name}: a window of {length} elements from {first} on net `{}` of {} elements, for a pin of count {}",
                                    spec.name, spec.count, pin.count
                                )],
                            ));
                        }
                    }
                    (_, _) => return Err(Self::bind_error("net", vec![format!("{name}: a binding its kind cannot take")])),
                }
            }
        }
        Ok(())
    }

    /// P4: the pins on one net have equal layouts, and the net holds what they say.
    fn check_layouts(nets: &[DigitalNetSpec], inputs: &[BoundShape<'_>]) -> Result<(), DigitalError> {
        let mut first: Vec<Option<(usize, PinPlace)>> = vec![None; nets.len()];
        for (n, input) in inputs.iter().enumerate() {
            for (i, pin) in input.reading.pins.iter() {
                let Some(id) = input.pins[i].net().filter(|_| !matches!(input.pins[i], DigitalBinding::Field { .. })) else { continue };
                match first[id.0 as usize] {
                    None => first[id.0 as usize] = Some((n, i)),
                    Some((m, j)) => {
                        let other = inputs[m].reading.pins.get(j).expect("recorded from this shape");
                        if !other.same_layout(pin) {
                            return Err(Self::bind_error(
                                "P4",
                                vec![format!(
                                    "unequal layouts on net `{}`: {} and {}",
                                    nets[id.0 as usize].name,
                                    inputs[m].pin_name(j),
                                    input.pin_name(i)
                                )],
                            ));
                        }
                    }
                }
            }
        }
        for (n, input) in inputs.iter().enumerate() {
            for (i, pin) in input.reading.pins.iter() {
                let Some(id) = input.pins[i].net().filter(|_| !matches!(input.pins[i], DigitalBinding::Field { .. })) else { continue };
                let spec = &nets[id.0 as usize];
                if pin.size != spec.size || pin.align != spec.align {
                    return Err(Self::bind_error(
                        "P4",
                        vec![format!(
                            "{} has a layout of {} bytes aligned to {}; net `{}` holds {} aligned to {}",
                            inputs[n].pin_name(i),
                            pin.size,
                            pin.align,
                            spec.name,
                            spec.size,
                            spec.align
                        )],
                    ));
                }
            }
        }
        Ok(())
    }

    /// P1: one writer per net (per element of an array net), derived from the shapes; the host when none.
    fn find_writers(nets: &[DigitalNetSpec], inputs: &[BoundShape<'_>]) -> Result<(Vec<NetWriter>, Vec<Vec<(u64, u64)>>), DigitalError> {
        let mut found: Vec<NetWriters> = (0..nets.len()).map(|_| NetWriters::default()).collect();
        let mut note = |binding: DigitalBinding, writer: NetWriter, who: &dyn Fn() -> String| {
            let Some(net) = binding.net() else { return };
            found[net.0 as usize].note(writer, who, binding.elements());
        };
        for (n, input) in inputs.iter().enumerate() {
            let instance = n as u32;
            for (k, f) in input.reading.functions.iter().enumerate() {
                for pin in f.writes.iter().filter_map(CellReading::pin) {
                    if let Some(binding) = input.pins.get(pin) {
                        note(*binding, NetWriter::Function { instance, function_index: k as u32 }, &|| format!("{} (function {})", input.pin_name(pin), f.name));
                    }
                }
            }
            for r in input.reading.reactions.iter() {
                for s in r.statements.iter() {
                    if let Some(binding) = input.pins.get(s.pin) {
                        note(*binding, NetWriter::Statements { instance }, &|| format!("{} (statement of reaction {})", input.pin_name(s.pin), r.name));
                    }
                }
            }
        }
        let mut writers = Vec::with_capacity(nets.len());
        let mut function_runs = Vec::with_capacity(nets.len());
        for (i, list) in found.iter().enumerate() {
            let entries = list.entries();
            function_runs.push(
                entries
                    .iter()
                    .filter(|entry| matches!(entry.writer, NetWriter::Function { .. }))
                    .map(|entry| entry.elements.unwrap_or((0, nets[i].count)))
                    .collect(),
            );
            if let Some((first, second)) = list.first_clash(nets[i].count) {
                return Err(Self::bind_error("P1", vec![format!("net `{}` has two writers: {} and {}", nets[i].name, first.who, second.who)]));
            }
            writers.push(entries.first().map_or(NetWriter::Host, |e| e.writer));
        }
        Ok((writers, function_runs))
    }

    /// P6: the discrete functions all of whose inputs derive, through functions only, from nets the host
    /// writes that carry a `PARAM` or `GLOBAL` pin and no `PORT` pin. A function fed by a reaction's
    /// statement, or by a port, is outside it. Least fixed point over the dag's functions. Also returns,
    /// per net, whether it derives from parameters only.
    fn parameter_cone(nets: &[DigitalNetSpec], instances: &[DigitalInstancePlan], readings: &[Arc<InstanceReading>], analysis: &PlanAnalysis, dag: &Dag) -> (Vec<bool>, Vec<bool>) {
        let mut derived = vec![false; nets.len()];
        let mut param = vec![false; nets.len()];
        let mut port = vec![false; nets.len()];
        for (inst, reading) in instances.iter().zip(readings) {
            for (place, pin) in reading.pins.iter() {
                if let Some(id) = inst.pins[place].net() {
                    param[id.0 as usize] |= pin.is_parameter_or_global();
                    port[id.0 as usize] |= pin.is_port();
                }
            }
        }
        for (i, d) in derived.iter_mut().enumerate() {
            *d = param[i] && !port[i] && analysis.writer(DigitalNetId(i as u32)) == NetWriter::Host;
        }
        let mut cone = vec![false; dag.len()];
        loop {
            let mut changed = false;
            for (f, in_cone) in cone.iter_mut().enumerate() {
                let node = dag.function(f);
                if !*in_cone && node.reads.iter().all(|r| derived[r.0 as usize]) {
                    *in_cone = true;
                    changed = true;
                    for w in &node.writes {
                        derived[w.0 as usize] = true;
                    }
                }
            }
            if !changed {
                return (cone, derived);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PathOrder;

    #[test]
    fn a_name_that_extends_past_a_subscript_is_ordered_with_the_others_of_its_element() {
        // §19 rule 8: subscripts in numeric order; a name with more after its subscripts comes after the element's own, so
        // any three names compare one way round
        let ordered = ["a", "a[1]", "a[1].x", "a[1]#x", "a[2]", "a[10]", "a[10].x", "b"];
        for (at, one) in ordered.iter().enumerate() {
            for (other_at, other) in ordered.iter().enumerate() {
                assert_eq!(PathOrder::compare(one, other), at.cmp(&other_at), "{one} against {other}");
            }
        }
    }
}
