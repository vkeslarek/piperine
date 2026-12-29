//! The bytes of every net (ABI §4, §7.1): the value, the `PREVIOUS`
//! bytes, and the microstep stamps behind `CHANGED` and a fired event.
//!
//! A device reads a cell through a typed lens that refuses a misaligned
//! buffer, so each net is stored over-aligned to 16 bytes. The alignment is
//! found, not assumed, so the store needs no `unsafe`.

use std::collections::{BTreeMap, BTreeSet};

use crate::array::{ArrayInitialValue, ElementUndo, SparseArray};
use crate::force_overlay::ForceOverlay;
use crate::journal::Journal;
use crate::net::{DigitalNetId, DigitalNetKind, DigitalNetSpec};
use crate::shared_bytes::{EqualBytes, SharedBytes};
use crate::tangent::leaves::{RealBytes, RealPlace};

/// The over-alignment of every buffer (the largest leaf is 8 bytes).
const ALIGN: usize = 16;

/// `len` bytes starting on a 16-byte boundary inside a larger allocation.
#[derive(Debug)]
pub(crate) struct Aligned {
    buffer: Vec<u8>,
    start: usize,
    len: usize,
}

impl Aligned {
    /// Allocates zeroed net bytes on a 16-byte boundary.
    pub(crate) fn zeroed(len: usize) -> Aligned {
        let buffer = vec![0u8; len + ALIGN];
        let start = buffer.as_ptr().align_offset(ALIGN);
        Aligned { buffer, start, len }
    }

    /// The aligned bytes available to a device's typed lens.
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.buffer[self.start..self.start + self.len]
    }

    /// The aligned bytes available for updating the net value.
    pub(crate) fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.buffer[self.start..self.start + self.len]
    }
}

impl Clone for Aligned {
    /// A new allocation has its own alignment offset: the bytes are copied, not the buffer.
    fn clone(&self) -> Aligned {
        let mut c = Aligned::zeroed(self.len);
        c.bytes_mut().copy_from_slice(self.bytes());
        c
    }
}

impl PartialEq for Aligned {
    fn eq(&self, other: &Aligned) -> bool {
        self.bytes() == other.bytes()
    }
}

/// A net's place in the store's bytes, and its microstep stamps.
#[derive(Clone, Debug, PartialEq)]
struct NetBytes {
    kind: DigitalNetKind,
    quiet: bool,
    /// The first byte of the value in the store's bytes, a multiple of 16; the previous value follows at the next.
    at: usize,
    /// The length of the value.
    len: usize,
    /// The length of the previous value: the value's, or 0 for a `QUIET` net.
    previous_len: usize,
    /// The microstep of the last change (0: never).
    changed_at: u64,
    /// The microstep of the last firing (0: never).
    fired_at: u64,
    /// Of a param net, where its bytes are among `Store::blocks`: it takes none of the store's buffer.
    block: Option<u32>,
    /// The next write is the net's initial value: it is a change whatever it holds, and `PREVIOUS` takes its bytes
    /// (part II 5.3, D8).
    first: bool,
    /// A commit site's least delay is read from the net: a change of it is noted (`Store::take_delay_moves`).
    bounds_delay: bool,
}

impl NetBytes {
    /// Where the value sits in the store's bytes.
    fn value(&self) -> std::ops::Range<usize> {
        self.at..self.at + self.len
    }

    /// Where the previous value sits in the store's bytes: right after the value, on the next 16-byte boundary.
    fn previous(&self) -> std::ops::Range<usize> {
        let start = self.at + self.len.next_multiple_of(ALIGN);
        start..start + self.previous_len
    }

    /// The bytes the value and the previous value take, padding included.
    fn span(len: usize, previous_len: usize) -> usize {
        len.next_multiple_of(ALIGN) + previous_len.next_multiple_of(ALIGN)
    }
}

/// One net's bytes and stamps, saved to put it back (the relaxation of a cycle writes
/// intermediate values the run must not see).
#[derive(Clone, Debug, PartialEq)]
pub struct NetState {
    /// The stamps and the place of the bytes.
    net: NetBytes,
    /// The value, then the previous value.
    bytes: Vec<u8>,
    /// Of a param net, its value, which `bytes` then leaves out.
    block: Option<SharedBytes>,
}

/// One net's state before its first change under a mark: the stamps and where its bytes sit in
/// the journal's arena (value, then previous). The buffers keep their size, so a rewind copies
/// the bytes back in place.
#[derive(Debug)]
struct Saved {
    net: usize,
    changed_at: u64,
    fired_at: u64,
    first: bool,
    at: usize,
    /// Of a param net, its value, which the arena then leaves out.
    block: Option<SharedBytes>,
}

/// The first previous state of each net written since a mark. The bytes live in one
/// arena, so journaling a net allocates nothing once the arena has grown.
#[derive(Debug)]
struct NetJournal {
    log: Journal<Saved>,
    arena: Vec<u8>,
    /// Bumped by every mark and rewind: a net stamped with the current epoch is already in the
    /// log for the innermost mark.
    epoch: u32,
    stamped: Vec<u32>,
}

impl Clone for NetJournal {
    /// A copy of a store carries no work in progress: an empty, closed log.
    fn clone(&self) -> NetJournal {
        NetJournal { log: Journal::default(), arena: Vec::new(), epoch: 1, stamped: vec![0; self.stamped.len()] }
    }
}

impl PartialEq for NetJournal {
    fn eq(&self, _: &NetJournal) -> bool {
        true
    }
}

/// Nets stamped in a microstep, each with that microstep, in the order they were stamped: those of the current
/// microstep are the tail of the list. Without an open mark the list holds the current microstep's alone; under a
/// mark it keeps every stamp since the outermost one, so a rewind truncates it to the mark's length and the stamps of
/// the mark's own microstep are its tail again. A net is listed when its stamp moves to the microstep, so it is listed
/// once per microstep (a `restore_net` that moves a stamp back may list it again; a reader deduplicates).
#[derive(Clone, Debug, Default)]
struct MovedNets(Vec<(u64, DigitalNetId)>);

impl PartialEq for MovedNets {
    /// The list is an index of the nets' own stamps, which the stores compare: it adds nothing to compare.
    fn eq(&self, _: &MovedNets) -> bool {
        true
    }
}

impl MovedNets {
    /// The nets listed in microstep `step`, newest first.
    fn at(&self, step: u64) -> impl Iterator<Item = DigitalNetId> + '_ {
        self.0.iter().rev().take_while(move |(stamped, _)| *stamped == step).map(|(_, net)| *net)
    }

    /// Forgets every entry of a microstep before `step`: once no mark is open, no rewind can return to them.
    fn keep_only(&mut self, step: u64) {
        let kept = self.at(step).count();
        self.0.drain(..self.0.len() - kept);
    }
}

/// Whether a net a least delay is read from was written, rewound or replaced since it was last asked: what bind worked
/// out from those nets is then worked out again.
#[derive(Clone, Copy, Debug, Default)]
struct DelayMoves(bool);

impl PartialEq for DelayMoves {
    /// A note for the engine, not part of what the store holds.
    fn eq(&self, _: &DelayMoves) -> bool {
        true
    }
}

/// Where a store stood when it was marked: the length of its log and its microstep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreMark {
    len: usize,
    /// The length of the list of fired nets.
    fired: usize,
    /// The length of the list of changed nets.
    changed: usize,
    /// The length of the log of element writes.
    elements: usize,
    /// The length of the log of the forces.
    forces: usize,
    arena: usize,
    step: u64,
}

/// Every net's bytes at one point of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct Store {
    nets: Vec<NetBytes>,
    /// Every net's value and previous value, net after net in id order, each on a 16-byte boundary: one allocation,
    /// so the nets the instances of a design read and write sit together.
    bytes: Aligned,
    /// The value of each param net, which param nets with equal values share: a write gives the net written a copy of
    /// its own, or the one another net already holds with the same bytes.
    blocks: Vec<SharedBytes>,
    /// The distinct values among `blocks`.
    equal: EqualBytes,
    /// The array nets, by net index: an array net's `NetBytes` holds no bytes, its elements live here.
    arrays: BTreeMap<u32, SparseArray>,
    /// What each element write replaced, for `rewind`.
    elements: Journal<ElementUndo>,
    /// The forces of the host, with what the writers of each forced place last gave it.
    forces: ForceOverlay,
    /// The current microstep; starts at 1 so a stamp of 0 means "never".
    step: u64,
    journal: NetJournal,
    /// The event nets fired, the current microstep's last.
    fired: MovedNets,
    /// The nets whose `changed_at` stamp moved, the current microstep's last.
    changed: MovedNets,
    /// Whether a net a least delay is read from moved.
    delays: DelayMoves,
}

impl Store {
    /// A store with every net at zero bytes.
    pub fn new(specs: &[DigitalNetSpec]) -> Store {
        let arrays: BTreeMap<u32, SparseArray> = specs
            .iter()
            .enumerate()
            .filter(|(_, s)| s.count > 0)
            .map(|(i, s)| (i as u32, SparseArray::new(s.count, s.size, ArrayInitialValue::of(&s.initial_value, s.size), s.element_runs.clone())))
            .collect();
        let mut end = 0;
        let (mut blocks, mut equal) = (Vec::new(), EqualBytes::default());
        let nets: Vec<NetBytes> = specs
            .iter()
            .map(|s| {
                let quiet = s.is_quiet();
                let len = if s.count > 0 || s.block.is_some() { 0 } else { s.size as usize };
                let previous_len = if quiet { 0 } else { len };
                let block = s.block.clone().map(|mut held| {
                    equal.join(&mut held);
                    blocks.push(held);
                    blocks.len() as u32 - 1
                });
                let at = end;
                end += NetBytes::span(len, previous_len);
                NetBytes { kind: s.kind, quiet, at, len, previous_len, changed_at: 0, fired_at: 0, block, first: false, bounds_delay: s.bounds_delay }
            })
            .collect();
        let journal = NetJournal { log: Journal::default(), arena: Vec::new(), epoch: 1, stamped: vec![0; nets.len()] };
        let mut store = Store { nets, bytes: Aligned::zeroed(end), blocks, equal, arrays, elements: Journal::default(), forces: ForceOverlay::default(), step: 1, journal, fired: MovedNets::default(), changed: MovedNets::default(), delays: DelayMoves(true) };
        // a least delay no function computes is the value its pin starts with, from the start: no change
        for (net, spec) in specs.iter().enumerate().filter(|(_, spec)| spec.bounds_delay && spec.count == 0 && !spec.initial_value.is_empty()) {
            store.seed(DigitalNetId(net as u32), &spec.initial_value);
        }
        store
    }

    /// Whether a net a least delay is read from was written, rewound or replaced since the last call.
    pub(crate) fn take_delay_moves(&mut self) -> bool {
        std::mem::take(&mut self.delays.0)
    }

    /// Notes that the whole of the store was replaced, by a checkpoint's or by one set aside.
    pub(crate) fn note_replaced(&mut self) {
        self.delays.0 = true;
    }

    /// Starts journaling: from here to the matching `release`, the first previous state of each
    /// net written is kept, so `rewind` can put the store back without a copy of every net.
    /// Marks nest.
    pub fn mark(&mut self) -> StoreMark {
        self.journal.epoch += 1;
        StoreMark { len: self.journal.log.open(), fired: self.fired.0.len(), changed: self.changed.0.len(), elements: self.elements.open(), forces: self.forces.mark(), arena: self.journal.arena.len(), step: self.step }
    }

    /// Puts every net written since `mark` back, and the microstep. The mark stays open.
    pub fn rewind(&mut self, mark: &StoreMark) {
        while let Some(saved) = self.journal.log.pop_above(mark.len) {
            let net = &mut self.nets[saved.net];
            if let (Some(at), Some(held)) = (net.block, saved.block) {
                self.blocks[at as usize] = held;
            }
            let (value, previous) = (net.value(), net.previous());
            let bytes = &self.journal.arena[saved.at..saved.at + value.len() + previous.len()];
            let into = self.bytes.bytes_mut();
            into[value.clone()].copy_from_slice(&bytes[..value.len()]);
            into[previous].copy_from_slice(&bytes[value.len()..]);
            net.changed_at = saved.changed_at;
            net.fired_at = saved.fired_at;
            net.first = saved.first;
            self.delays.0 |= net.bounds_delay;
        }
        while let Some(undo) = self.elements.pop_above(mark.elements) {
            if let Some(array) = self.arrays.get_mut(&undo.net) {
                array.undo(undo);
            }
        }
        self.forces.rewind(mark.forces);
        self.journal.arena.truncate(mark.arena);
        self.fired.0.truncate(mark.fired);
        self.changed.0.truncate(mark.changed);
        self.step = mark.step;
        self.journal.epoch += 1;
    }

    /// Ends the newest open mark; the log empties with the outermost.
    pub fn release(&mut self, _mark: StoreMark) {
        self.elements.close();
        self.forces.release();
        self.journal.log.close();
        if !self.journal.log.is_open() {
            self.journal.arena.clear();
            self.fired.keep_only(self.step);
            self.changed.keep_only(self.step);
        }
    }

    /// How many entries the lists of fired and changed nets hold (a diagnostic): with no mark open, those of the
    /// current microstep alone.
    pub fn listed_nets(&self) -> usize {
        self.fired.0.len() + self.changed.0.len()
    }

    /// The number of nets the log holds a previous state of (a diagnostic).
    pub fn journal_len(&self) -> usize {
        self.journal.log.len()
    }

    /// Keeps `net`'s state before its first change under the innermost mark.
    fn journal_net(&mut self, net: usize) {
        self.delays.0 |= self.nets[net].bounds_delay;
        if self.journal.log.is_open() && self.journal.stamped[net] != self.journal.epoch {
            self.journal.stamped[net] = self.journal.epoch;
            let n = &self.nets[net];
            let block = n.block.map(|at| self.blocks[at as usize].clone());
            let saved = Saved { net, changed_at: n.changed_at, fired_at: n.fired_at, first: n.first, at: self.journal.arena.len(), block };
            self.journal.arena.extend_from_slice(&self.bytes.bytes()[n.value()]);
            self.journal.arena.extend_from_slice(&self.bytes.bytes()[n.previous()]);
            self.journal.log.push(saved);
        }
    }

    /// The stored state for the given net identifier.
    fn net(&self, net: DigitalNetId) -> &NetBytes {
        &self.nets[net.0 as usize]
    }

    /// The bytes of `net` (`VALUE`).
    pub fn value(&self, net: DigitalNetId) -> &[u8] {
        let held = self.net(net);
        match held.block {
            Some(at) => &self.blocks[at as usize],
            None => &self.bytes.bytes()[held.value()],
        }
    }

    /// The value of the param net `net`; `None` for any other net.
    pub(crate) fn block(&self, net: DigitalNetId) -> Option<&SharedBytes> {
        self.net(net).block.map(|at| &self.blocks[at as usize])
    }

    /// How many copies of bytes the param nets hold between them.
    pub fn distinct_blocks(&self) -> usize {
        self.blocks.iter().map(SharedBytes::address).collect::<BTreeSet<_>>().len()
    }

    /// Writes `bytes` at `at` of the param net `net`, whose value is `block` among `blocks`; whether they differ from
    /// those it held. The other holders of its bytes keep theirs.
    fn write_block(&mut self, net: DigitalNetId, block: u32, at: usize, bytes: &[u8]) -> bool {
        let held = &mut self.blocks[block as usize];
        if held[at..at + bytes.len()] == *bytes {
            return false;
        }
        self.journal_net(net.0 as usize);
        let held = &mut self.blocks[block as usize];
        held.bytes_mut()[at..at + bytes.len()].copy_from_slice(bytes);
        self.equal.join(held);
        true
    }

    /// The bytes of `net`, or of its `element` (`VALUE`).
    pub fn value_at(&self, net: DigitalNetId, element: Option<u64>) -> &[u8] {
        match element {
            Some(element) => self.element_value(net, element),
            None => self.value(net),
        }
    }

    /// Whether `net` (some element of it, for an array net), or its `element`, changed in this microstep, or an event net
    /// fired in it. False for a `QUIET` net of one carrier, which keeps no stamp.
    pub fn changed_at(&self, net: DigitalNetId, element: Option<u64>) -> bool {
        match (element, self.array(net)) {
            (Some(element), _) => self.element_changed(net, element),
            (None, Some(array)) => array.any_changed(self.step),
            (None, None) => self.changed(net),
        }
    }

    /// Whether `net`, or its `element`, holds exactly `bytes`: for the whole of an array net, its elements one after
    /// another.
    pub fn holds(&self, net: DigitalNetId, element: Option<u64>, bytes: &[u8]) -> bool {
        match (element, self.array(net)) {
            (None, Some(array)) => {
                let size = array.size().max(1) as usize;
                bytes.len() as u64 == array.count() * size as u64 && bytes.chunks(size).enumerate().all(|(element, bytes)| array.value(element as u64) == bytes)
            }
            _ => self.value_at(net, element) == bytes,
        }
    }

    /// The bytes the writers of `net`, or of its `element`, last gave it: those under a force of the host, or the value.
    /// What a write of a part of the place is laid over.
    pub fn written(&self, net: DigitalNetId, element: Option<u64>) -> &[u8] {
        self.under_force(net, element).unwrap_or_else(|| self.value_at(net, element))
    }

    /// Whether the host forces any net.
    pub fn is_forcing(&self) -> bool {
        !self.forces.is_empty()
    }

    /// The bytes under the force on `net`, or on its `element`; `None` when it is not forced.
    pub fn under_force(&self, net: DigitalNetId, element: Option<u64>) -> Option<&[u8]> {
        if self.is_forcing() { self.forces.under((net, element)) } else { None }
    }

    /// Lays a force of the host over `net`, or over its `element`, with `under` the bytes its writers last gave it: from
    /// here a write of the place goes under the force and changes nothing that is read. The value stays as it is: the
    /// forced bytes are written before the force is laid.
    pub fn lay_force(&mut self, net: DigitalNetId, element: Option<u64>, under: Vec<u8>) {
        self.forces.lay((net, element), under);
    }

    /// Lifts the force from `net`, or from its `element`: the bytes its writers last gave it, `None` when it was not
    /// forced. The value stays as it is: a release writes those bytes next.
    pub fn lift_force(&mut self, net: DigitalNetId, element: Option<u64>) -> Option<Vec<u8>> {
        self.forces.lift((net, element))
    }

    /// The bytes of `net` as the analog side reads them: a net's value, or, of an array net, the elements of each window the analog
    /// copy holds (`spec.analog_windows`) one after the other, in that order. An array no analog function reads gives none: only
    /// the windows are cut from the sparse array, never the array.
    pub fn analog_value(&self, net: DigitalNetId, spec: &DigitalNetSpec) -> Vec<u8> {
        match self.arrays.get(&net.0) {
            Some(array) => spec.analog_windows.iter().flat_map(|&(first, length)| (first..first + length).flat_map(move |element| array.value(element).iter().copied())).collect(),
            None => self.value(net).to_vec(),
        }
    }

    /// Whether the bytes [`Store::analog_value`] gives changed in this microstep: an element of one of an array net's windows
    /// changed (an element outside them is no change the analog side sees), or a scalar net changed.
    pub fn analog_changed(&self, net: DigitalNetId, spec: &DigitalNetSpec) -> bool {
        match self.arrays.contains_key(&net.0) {
            true => spec.analog_windows.iter().any(|&(first, length)| (first..first + length).any(|element| self.element_changed(net, element))),
            false => self.changed(net),
        }
    }

    /// Writes `bytes` at byte `offset` of `net`'s whole elements into `packed`, the bytes [`Store::analog_value`] gave: into every
    /// window that holds those bytes (an array net's windows may overlap), or at `offset` of a scalar net.
    pub fn patch_analog(&self, net: DigitalNetId, spec: &DigitalNetSpec, offset: u64, bytes: &[u8], packed: &mut [u8]) {
        if !self.arrays.contains_key(&net.0) {
            packed[offset as usize..offset as usize + bytes.len()].copy_from_slice(bytes);
            return;
        }
        let size = u64::from(spec.size);
        let (from, to) = (offset, offset + bytes.len() as u64);
        let mut base = 0u64;
        for &(first, length) in &spec.analog_windows {
            let (low, high) = ((first * size).max(from), ((first + length) * size).min(to));
            if low < high {
                let at = (base + low - first * size) as usize;
                packed[at..at + (high - low) as usize].copy_from_slice(&bytes[(low - from) as usize..(high - from) as usize]);
            }
            base += length * size;
        }
    }

    /// The bytes before the most recent change (`PREVIOUS`); empty for a `QUIET` net.
    pub fn previous(&self, net: DigitalNetId) -> &[u8] {
        &self.bytes.bytes()[self.net(net).previous()]
    }

    /// `CHANGED`: the net changed in this microstep, or an event net fired in it.
    /// Always false for a `QUIET` net.
    pub fn changed(&self, net: DigitalNetId) -> bool {
        let n = self.net(net);
        match n.kind {
            DigitalNetKind::Event => n.fired_at == self.step,
            DigitalNetKind::Discrete => !n.quiet && n.changed_at == self.step,
        }
    }

    /// Whether `net` changed in a microstep after `mark` was taken. Always false for a `QUIET` net.
    pub fn changed_since(&self, net: DigitalNetId, mark: &StoreMark) -> bool {
        let n = self.net(net);
        !n.quiet && n.changed_at > mark.step
    }

    /// Whether an event net fired in this microstep.
    pub fn fired(&self, net: DigitalNetId) -> bool {
        let n = self.net(net);
        n.kind == DigitalNetKind::Event && n.fired_at == self.step
    }

    /// Writes `bytes` at `offset`; returns whether the net's bytes differ
    /// afterwards. A change keeps the old bytes as `PREVIOUS` (unless `QUIET`)
    /// and stamps the current microstep. A write of a forced net goes under the force and is no change.
    /// Panics when the range leaves the net.
    pub fn write(&mut self, net: DigitalNetId, offset: u32, bytes: &[u8]) -> bool {
        if self.is_forcing() && self.forces.write((net, None), offset, bytes) {
            return false;
        }
        let step = self.step;
        let at = offset as usize;
        if let Some(block) = self.nets[net.0 as usize].block {
            // a param net is never first: it holds its params' values from the start
            let changed = self.write_block(net, block, at, bytes);
            if changed && !self.nets[net.0 as usize].quiet {
                self.stamp_change(net, step);
            }
            return changed;
        }
        if self.nets[net.0 as usize].first {
            self.journal_net(net.0 as usize);
            let n = &mut self.nets[net.0 as usize];
            n.first = false;
            let (value, previous, quiet) = (n.value(), n.previous(), n.quiet);
            self.bytes.bytes_mut()[value.start + at..value.start + at + bytes.len()].copy_from_slice(bytes);
            if !quiet {
                if !previous.is_empty() {
                    self.bytes.bytes_mut().copy_within(value, previous.start);
                }
                self.stamp_change(net, step);
            }
            return true;
        }
        let (value, previous, quiet) = { let n = &self.nets[net.0 as usize]; (n.value(), n.previous(), n.quiet) };
        let target = value.start + at..value.start + at + bytes.len();
        if self.bytes.bytes()[target.clone()] == *bytes {
            return false;
        }
        self.journal_net(net.0 as usize);
        if !quiet && !previous.is_empty() {
            self.bytes.bytes_mut().copy_within(value, previous.start);
        }
        self.bytes.bytes_mut()[target].copy_from_slice(bytes);
        if !quiet {
            self.stamp_change(net, step);
        }
        true
    }

    /// Moves the real at `place`, or the one before its net's last change when `previous`, by `change`: the bytes a call reads
    /// and nothing else, so no change is stamped and no reader is dirtied. Only under a mark, whose `rewind` takes it back.
    pub(crate) fn displace(&mut self, place: RealPlace, previous: bool, change: f64) {
        let net = place.net.0;
        if let Some(array) = self.arrays.get_mut(&net) {
            let undo = array.displace(net, place.element, place.leaf, previous, change);
            self.elements.push(undo);
            return;
        }
        self.journal_net(net as usize);
        let held = &self.nets[net as usize];
        if let (Some(at), false) = (held.block, previous) {
            RealBytes::displace(self.blocks[at as usize].bytes_mut(), place.leaf, change);
            return;
        }
        let range = if previous { held.previous() } else { held.value() };
        RealBytes::displace(&mut self.bytes.bytes_mut()[range], place.leaf, change);
    }

    /// The real at `place`, or the one before its net's last change when `previous`; 0 where the net keeps none.
    pub(crate) fn real(&self, place: RealPlace, previous: bool) -> f64 {
        let bytes = match (self.arrays.contains_key(&place.net.0), previous) {
            (true, false) => self.element_value(place.net, place.element),
            (true, true) => self.element_previous(place.net, place.element),
            (false, false) => self.value(place.net),
            (false, true) => self.previous(place.net),
        };
        RealBytes::at(bytes, place.leaf).unwrap_or(0.0)
    }

    /// Marks `net` changed in microstep `step`, listing it the first time in that microstep.
    fn stamp_change(&mut self, net: DigitalNetId, step: u64) {
        let n = &mut self.nets[net.0 as usize];
        if n.changed_at != step {
            self.changed.0.push((step, net));
        }
        n.changed_at = step;
    }

    /// Gives `net` the value `bytes` as the value it had from the start: `PREVIOUS` is the same
    /// bytes and nothing is stamped as a change. For the initial value of a param, which is no change.
    pub fn seed(&mut self, net: DigitalNetId, bytes: &[u8]) {
        self.seed_at(net, 0, bytes);
    }

    /// [`Store::seed`] of the bytes from `offset` on: one param of a param net.
    pub fn seed_at(&mut self, net: DigitalNetId, offset: u32, bytes: &[u8]) {
        self.journal_net(net.0 as usize);
        let n = &self.nets[net.0 as usize];
        let at = offset as usize;
        if let Some(block) = n.block {
            self.write_block(net, block, at, bytes);
            return;
        }
        let (value, previous, quiet) = (n.value(), n.previous(), n.quiet);
        self.bytes.bytes_mut()[value.start + at..value.start + at + bytes.len()].copy_from_slice(bytes);
        if !quiet && !previous.is_empty() {
            self.bytes.bytes_mut()[previous.start + at..previous.start + at + bytes.len()].copy_from_slice(bytes);
        }
    }

    /// Marks `net` as holding no value yet: its next write is its initial value, a change whatever the bytes, with
    /// `PREVIOUS` the same bytes, so `prev()` reads the initial value until a later change (part II 5.3, D8).
    pub fn expect_initial(&mut self, net: DigitalNetId) {
        self.journal_net(net.0 as usize);
        self.nets[net.0 as usize].first = true;
    }

    /// Whether `net` holds no value yet: its next write is its initial value (`expect_initial`).
    pub fn is_first(&self, net: DigitalNetId) -> bool {
        self.nets[net.0 as usize].first
    }

    /// The saved state of `net`.
    pub fn save_net(&self, net: DigitalNetId) -> NetState {
        let n = self.net(net);
        let mut bytes = self.bytes.bytes()[n.value()].to_vec();
        bytes.extend_from_slice(&self.bytes.bytes()[n.previous()]);
        NetState { net: n.clone(), bytes, block: n.block.map(|at| self.blocks[at as usize].clone()) }
    }

    /// Puts `net` back as `state` saved it.
    pub fn restore_net(&mut self, net: DigitalNetId, state: &NetState) {
        self.journal_net(net.0 as usize);
        let n = &state.net;
        if let (Some(at), Some(held)) = (n.block, &state.block) {
            self.blocks[at as usize] = held.clone();
        }
        let (value, previous) = (n.value(), n.previous());
        let into = self.bytes.bytes_mut();
        into[value.clone()].copy_from_slice(&state.bytes[..value.len()]);
        into[previous].copy_from_slice(&state.bytes[value.len()..]);
        self.nets[net.0 as usize] = n.clone();
    }

    /// The array net `net`, or `None` when it is no array.
    pub fn array(&self, net: DigitalNetId) -> Option<&SparseArray> {
        self.arrays.get(&net.0)
    }

    /// The array net `net`: a net the plan made an array is one (every element accessor of the store).
    fn array_of(&self, net: DigitalNetId) -> &SparseArray {
        self.arrays.get(&net.0).unwrap_or_else(|| panic!("net {} is no array net", net.0))
    }

    /// The bytes of `element` of array net `net` (`VALUE`).
    pub fn element_value(&self, net: DigitalNetId, element: u64) -> &[u8] {
        self.array_of(net).value(element)
    }

    /// `PREVIOUS` of `element` of array net `net`.
    pub fn element_previous(&self, net: DigitalNetId, element: u64) -> &[u8] {
        self.array_of(net).previous(element)
    }

    /// `CHANGED` of `element` of array net `net`: it changed in this microstep.
    pub fn element_changed(&self, net: DigitalNetId, element: u64) -> bool {
        self.array_of(net).changed(element, self.step)
    }

    /// Writes `bytes` at `offset` of `element` of array net `net`; returns whether the element's bytes differ
    /// afterwards. The net's own stamp records that some element changed. A write of a forced element goes under the
    /// force and is no change. Panics when the range leaves the element or the element is not below the array's `count`.
    pub fn write_element(&mut self, net: DigitalNetId, element: u64, offset: u32, bytes: &[u8]) -> bool {
        if self.is_forcing() && self.forces.write((net, Some(element)), offset, bytes) {
            return false;
        }
        let step = self.step;
        let Some(array) = self.arrays.get_mut(&net.0) else { panic!("net {} is no array net", net.0) };
        let Some(undo) = array.write(net.0, element, offset, bytes, step) else { return false };
        self.elements.push(undo);
        // the net's stamp is journaled, so a rewind takes it back with the element
        self.journal_net(net.0 as usize);
        self.stamp_change(net, step);
        true
    }

    /// Records that the initial commit of array net `net` lands in the next microstep, where every element not
    /// written by then reads as changed (part IV §13 rule 6).
    pub fn stamp_initial_array(&mut self, net: DigitalNetId) {
        let landing = self.step + 1;
        if let Some(array) = self.arrays.get_mut(&net.0) {
            array.stamp_initial(landing);
        }
    }

    /// Fires an event net in this microstep.
    pub fn fire(&mut self, net: DigitalNetId) {
        self.journal_net(net.0 as usize);
        let step = self.step;
        if self.nets[net.0 as usize].fired_at != step {
            self.fired.0.push((step, net));
        }
        self.nets[net.0 as usize].fired_at = step;
    }

    /// The event nets fired in this microstep, each a net [`Store::fired`] holds to; newest first. Found in the
    /// list of firings, so the cost is the number fired, not the number of nets.
    pub fn fired_nets(&self) -> impl Iterator<Item = DigitalNetId> + '_ {
        self.fired.at(self.step).filter(|net| self.fired(*net))
    }

    /// The nets that changed or fired in this microstep (each a net [`Store::changed`] holds to, or an array net an
    /// element of which changed), in increasing id order and each once, into `out`, which it empties first. Found in
    /// the lists of stamps, so the cost is the number that moved, not the number of nets.
    pub fn changed_nets_into(&self, out: &mut Vec<DigitalNetId>) {
        out.clear();
        out.extend(self.fired_nets());
        out.extend(self.changed.at(self.step).filter(|net| self.nets[net.0 as usize].changed_at == self.step));
        out.sort_unstable();
        out.dedup();
    }

    /// Starts the next microstep: every `CHANGED` and every firing of the last one reads 0. Without an open mark
    /// the firings of the last microstep are forgotten.
    pub fn begin_microstep(&mut self) {
        self.step += 1;
        if !self.journal.log.is_open() {
            self.fired.0.clear();
            self.changed.0.clear();
        }
    }
}
