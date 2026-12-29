//! Pending commits (ABI §8.6): ordered by due instant, ordered within an
//! instant (C2) and transported (C3).
//!
//! The commits live in a slab of slots with a free list; the commits due at one instant are a list of slots in push
//! order, the instants pending a vector sorted latest first (the earliest is its last entry), and the pending commits
//! of each target a list indexed by net id. Once the queue has grown, a push, a transport and a take allocate nothing;
//! the bytes of a commit too long to be held inline come from the queue's `SpareBytes` and go back to it.

use std::collections::BTreeMap;

use crate::commit_bytes::{CommitBytes, SpareBytes};
use crate::journal::Journal;
use crate::net::DigitalNetId;
use crate::tangent::commit::CommitTangents;
use crate::tick::DigitalTick;

/// An instant: a tick and a microstep inside it.
pub type Instant = (DigitalTick, u32);

/// Who made a commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueWriter {
    /// A commit supplied by the host.
    Host,
    /// A commit made by a reaction of an instance.
    Reaction {
        /// The instance index in the plan.
        instance: u32,
        /// The reaction index in the instance's shape.
        reaction: u32,
    },
}

impl QueueWriter {
    /// Where the writer stands among the writers of one instant (ABI §9.2): the host first, then the reactions in
    /// the order their body declares them, which is source order.
    fn source_order(self) -> u64 {
        match self {
            QueueWriter::Host => 0,
            QueueWriter::Reaction { reaction, .. } => u64::from(reaction) + 1,
        }
    }
}

/// What a queue entry does to its net at its instant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PendingKind {
    /// A commit: the net's writer gives it the bytes.
    #[default]
    Commit,
    /// The host forces the net to the bytes, after the commits of the microstep.
    Force,
    /// The host releases the net from its force, after the commits of the microstep; it holds no bytes.
    Release,
}

/// One commit waiting for its instant, or a force or a release of the host's.
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    /// What it does to its net.
    pub kind: PendingKind,
    /// The destination net.
    pub net: DigitalNetId,
    /// The element of an array net the commit is to; `None` for a net of one carrier.
    pub element: Option<u64>,
    /// The byte offset within the destination net or element.
    pub offset: u32,
    /// The bytes to write at the destination, inline when they are few.
    pub bytes: CommitBytes,
    /// The host or reaction that made the commit.
    pub writer: QueueWriter,
    /// The statement's index in the calling reaction's `writes`.
    pub statement: u32,
    /// The instant at which the commit was made.
    pub made: Instant,
    /// The order of the call within the microstep that made it.
    pub call: u32,
    /// The instant at which the commit is applied.
    pub due: Instant,
    /// How its reals and its time move with the params of a run with gradients: held here, they are transported, taken,
    /// put back and dropped with the commit. `None` in any other run, and for a commit that does not move.
    pub tangent: Option<Box<CommitTangents>>,
}

impl Pending {
    /// A copy of this commit whose bytes, when they are held on the heap, are in a buffer of `spares`.
    fn copied(&self, spares: &mut SpareBytes) -> Pending {
        Pending { bytes: spares.copy(&self.bytes), tangent: self.tangent.clone(), ..*self }
    }

    /// Its place among the commits that apply at one instant, of which the last wins a byte (§12.1.2, ABI §9.2): the
    /// instant it was made, the reaction that made it, the statement, the call.
    pub(crate) fn application_order(&self) -> (Instant, u64, u32, u32) {
        (self.made, self.writer.source_order(), self.statement, self.call)
    }

    /// Whether this commit does what `other` does: the same bytes to the same place, by the same statement.
    pub fn repeats(&self, other: &Pending) -> bool {
        self.kind == other.kind && self.same_statement(other) && self.offset == other.offset && self.bytes == other.bytes
    }

    /// Whether both commits come from the same writer and statement for the same net element.
    fn same_statement(&self, other: &Pending) -> bool {
        self.writer == other.writer && self.statement == other.statement && self.net == other.net && self.element == other.element
    }

    /// Whether `new`, pushed to be due at `new.due`, removes this commit, which is due at `due`
    /// (C3): the same statement and, unless `replace`, an overlapping range due at or after it.
    fn removed_by(&self, new: &Pending, due: Instant, replace: bool) -> bool {
        self.same_statement(new) && (replace || (due >= new.due && self.overlaps(new)))
    }

    /// Whether the two commits touch a common byte. Two commits of no byte (an
    /// event pin's statement, `len = 0`) touch the same thing.
    fn overlaps(&self, other: &Pending) -> bool {
        let (a, b) = (self.offset as usize, other.offset as usize);
        if self.bytes.is_empty() && other.bytes.is_empty() {
            return true;
        }
        a < b + other.bytes.len() && b < a + self.bytes.len()
    }
}

/// The target of a commit: its net, and the element of an array net.
type CommitTarget = (DigitalNetId, Option<u64>);

/// A pending commit as an index holds it: its due instant, its order number and its slot.
type Placed = (Instant, u64, u32);

/// One change of the queue, kept to undo it.
#[derive(Debug)]
enum Undo {
    /// A commit was inserted due at this instant, under this order number.
    Inserted(Instant, u64),
    /// Commits left the queue: each with its due instant and order number.
    Removed(Vec<(Instant, u64, Pending)>),
    /// One commit of the list due at this instant was taken, with its order number. A take logs its commits newest
    /// order first, so a rewind, which undoes newest entry first, puts them back in push order.
    Taken(Instant, u64, Pending),
}

/// Where a queue stood when it was marked: the length of its log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueMark {
    len: usize,
}

/// The pending commits of each target, as the due instant, order number and slot of each: what transport (C3)
/// visits, so a push examines the commits of its own net and element and no other. A net's list is found by its id;
/// the elements of array nets, which are few, by an ordered map. A target with none left keeps its empty list, so the
/// next commit to it allocates nothing.
#[derive(Clone, Debug, Default)]
struct PendingByTarget {
    /// Per net id, the pending commits to the whole net.
    nets: Vec<Vec<Placed>>,
    /// The pending commits to each element of an array net.
    elements: BTreeMap<(DigitalNetId, u64), Vec<Placed>>,
}

impl PendingByTarget {
    /// The list of `target`, made empty when it has none.
    fn list(&mut self, target: CommitTarget) -> &mut Vec<Placed> {
        match target {
            (net, None) => {
                let at = net.0 as usize;
                if self.nets.len() <= at {
                    self.nets.resize_with(at + 1, Vec::new);
                }
                &mut self.nets[at]
            }
            (net, Some(element)) => self.elements.entry((net, element)).or_default(),
        }
    }

    /// The pending commits of `target`; none for one that never had any.
    fn of(&self, target: CommitTarget) -> &[Placed] {
        match target {
            (net, None) => self.nets.get(net.0 as usize).map_or(&[], Vec::as_slice),
            (net, Some(element)) => self.elements.get(&(net, element)).map_or(&[], Vec::as_slice),
        }
    }

    /// Notes the commit `order` of `target`, due at `due`, in `slot`.
    fn add(&mut self, target: CommitTarget, placed: Placed) {
        self.list(target).push(placed);
    }

    /// Forgets the commit `order` of `target`.
    fn remove(&mut self, target: CommitTarget, order: u64) {
        let list = self.list(target);
        if let Some(at) = list.iter().position(|entry| entry.1 == order) {
            list.swap_remove(at);
        }
    }

    /// Takes the list of `target` out, to visit it while the queue changes; `put_back` returns it.
    fn take(&mut self, target: CommitTarget) -> Vec<Placed> {
        std::mem::take(self.list(target))
    }

    /// Returns the list `take` took out of `target`.
    fn put_back(&mut self, target: CommitTarget, list: Vec<Placed>) {
        *self.list(target) = list;
    }
}

/// The commits due at one instant: their order numbers and slots, in push order.
#[derive(Clone, Debug)]
struct DueList {
    /// The instant they are due at.
    due: Instant,
    /// Each commit's order number and slot, by increasing order number.
    entries: Vec<(u64, u32)>,
}

/// The commits not yet applied: by due instant, each list in the order its commits were pushed
/// (an order number per commit), and by target for transport.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    /// The commits, by slot; a free slot holds none.
    slots: Vec<Option<Pending>>,
    /// The free slots.
    free: Vec<u32>,
    /// The instants something is due at, latest first, each with its list.
    by_due: Vec<DueList>,
    /// Emptied lists of entries, for the next instant.
    spare: Vec<Vec<(u64, u32)>>,
    by_target: PendingByTarget,
    /// The order number of the next commit pushed.
    next_order: u64,
    /// How many pending commits the last push examined (a diagnostic).
    visited: usize,
    journal: Journal<Undo>,
    /// The order numbers of the commits a take logs, each with its place in the take's output: reused from take to take.
    taken: Vec<(u64, usize)>,
    /// The buffers of the commits held on the heap that left the queue, for the next ones.
    spare_bytes: SpareBytes,
}

/// Two queues are equal when they hold the same commits due at the same instants, in the same
/// order; the order numbers, the slots, the index and the log are how a queue keeps them, not what it holds.
impl PartialEq for Queue {
    fn eq(&self, other: &Queue) -> bool {
        self.by_due.len() == other.by_due.len()
            && self.by_due.iter().zip(&other.by_due).all(|(list, other_list)| {
                list.due == other_list.due && list.entries.len() == other_list.entries.len() && self.commits(list).eq(other.commits(other_list))
            })
    }
}

impl Queue {
    /// An empty queue with no open marks.
    pub fn new() -> Queue {
        Queue::default()
    }

    /// Forgets how the pending commits move: the request they moved for ended.
    pub(crate) fn drop_tangents(&mut self) {
        self.slots.iter_mut().flatten().for_each(|pending| pending.tangent = None);
    }

    /// The commits of `list`, in push order.
    fn commits<'q>(&'q self, list: &'q DueList) -> impl Iterator<Item = &'q Pending> + 'q {
        list.entries.iter().filter_map(|(_, slot)| self.slots[*slot as usize].as_ref())
    }

    /// Where the list due at `due` is in `by_due`, or where it would go.
    fn find(&self, due: Instant) -> Result<usize, usize> {
        self.by_due.binary_search_by(|list| due.cmp(&list.due))
    }

    /// Puts `pending` in a free slot.
    fn store(&mut self, pending: Pending) -> u32 {
        match self.free.pop() {
            Some(slot) => {
                self.slots[slot as usize] = Some(pending);
                slot
            }
            None => {
                self.slots.push(Some(pending));
                (self.slots.len() - 1) as u32
            }
        }
    }

    /// Frees `slot` and gives back the commit it held.
    fn release_slot(&mut self, slot: u32) -> Option<Pending> {
        let pending = self.slots[slot as usize].take();
        self.free.push(slot);
        pending
    }

    /// Inserts the entry `(order, slot)` into the list due at `due`, made when there is none, at its order.
    fn insert_entry(&mut self, due: Instant, order: u64, slot: u32) {
        let at = match self.find(due) {
            Ok(at) => at,
            Err(at) => {
                let entries = self.spare.pop().unwrap_or_default();
                self.by_due.insert(at, DueList { due, entries });
                at
            }
        };
        let entries = &mut self.by_due[at].entries;
        match entries.last() {
            Some((last, _)) if *last > order => {
                let position = entries.partition_point(|(entry, _)| *entry < order);
                entries.insert(position, (order, slot));
            }
            _ => entries.push((order, slot)),
        }
    }

    /// Removes the entry of `order` from the list due at `due`, the list too when it empties; the entry's slot.
    fn remove_entry(&mut self, due: Instant, order: u64) -> Option<u32> {
        let at = self.find(due).ok()?;
        let entries = &mut self.by_due[at].entries;
        let position = entries.binary_search_by_key(&order, |(entry, _)| *entry).ok()?;
        let (_, slot) = entries.remove(position);
        if entries.is_empty() {
            let list = self.by_due.remove(at);
            self.spare.push(list.entries);
        }
        Some(slot)
    }

    /// Inserts `pending` under `order`, due at `due`, in a slot and in both indexes.
    fn insert(&mut self, due: Instant, order: u64, pending: Pending) {
        let target = (pending.net, pending.element);
        let slot = self.store(pending);
        self.insert_entry(due, order, slot);
        self.by_target.add(target, (due, order, slot));
    }

    /// C3: removes the pending commits of the same statement and byte range
    /// due at or after this one (every one of the statement when `replace`),
    /// then inserts it. A host commit is never transported. Only the pending
    /// commits of the new commit's own net and element are examined.
    pub fn push(&mut self, pending: Pending, replace: bool) {
        self.visited = 0;
        if pending.writer != QueueWriter::Host {
            self.transport(&pending, |old, due| old.removed_by(&pending, due, replace));
        }
        let (due, order) = (pending.due, self.next_order);
        self.next_order += 1;
        self.journal.push(Undo::Inserted(due, order));
        self.insert(due, order, pending);
    }

    /// Removes each pending commit of `pending`'s target that `removed` holds to, given its due
    /// instant; the removals are journaled together.
    fn transport(&mut self, pending: &Pending, removed: impl Fn(&Pending, Instant) -> bool) {
        let target = (pending.net, pending.element);
        let mut list = self.by_target.take(target);
        self.visited = list.len();
        let journaling = self.journal.is_open();
        let mut gone = Vec::new();
        list.retain(|&(due, order, slot)| {
            if !self.slots[slot as usize].as_ref().is_some_and(|old| removed(old, due)) {
                return true;
            }
            self.remove_entry(due, order);
            match self.release_slot(slot) {
                Some(old) if journaling => gone.push((due, order, old)),
                Some(old) => self.spare_bytes.give_back(old.bytes),
                None => {}
            }
            false
        });
        self.by_target.put_back(target, list);
        if !gone.is_empty() {
            self.journal.push(Undo::Removed(gone));
        }
    }

    /// How many pending commits the last push examined for transport: the pending commits of its
    /// own target, whatever else the queue holds (a diagnostic, as `journal_len` is).
    pub fn visited_by_last_push(&self) -> usize {
        self.visited
    }

    /// Starts journaling: from here to the matching `release`, every push, removal and take is
    /// kept so `rewind` can undo it without a copy of the queue. Marks nest.
    pub fn mark(&mut self) -> QueueMark {
        QueueMark { len: self.journal.open() }
    }

    /// Undoes, newest first, what the queue did since `mark`. The mark stays open.
    pub fn rewind(&mut self, mark: &QueueMark) {
        while let Some(undo) = self.journal.pop_above(mark.len) {
            match undo {
                Undo::Inserted(due, order) => self.undo_insert(due, order),
                Undo::Removed(items) => {
                    for (due, order, pending) in items {
                        self.insert(due, order, pending);
                    }
                }
                Undo::Taken(due, order, pending) => self.insert(due, order, pending),
            }
        }
    }

    /// Takes back the commit `order` inserted due at `due`.
    fn undo_insert(&mut self, due: Instant, order: u64) {
        let Some(slot) = self.remove_entry(due, order) else { return };
        if let Some(pending) = self.release_slot(slot) {
            self.by_target.remove((pending.net, pending.element), order);
            self.spare_bytes.give_back(pending.bytes);
        }
    }

    /// Ends the newest open mark; the log empties with the outermost, and the bytes of the commits it kept go back to
    /// the spares.
    pub fn release(&mut self, _mark: QueueMark) {
        let spare_bytes = &mut self.spare_bytes;
        self.journal.close_each(|undo| match undo {
            Undo::Inserted(..) => {}
            Undo::Removed(items) => items.into_iter().for_each(|(_, _, pending)| spare_bytes.give_back(pending.bytes)),
            Undo::Taken(_, _, pending) => spare_bytes.give_back(pending.bytes),
        });
    }

    /// The buffers the bytes of a commit too long to be held inline are copied into: `copy` for a commit made for this
    /// queue, `give_back` for one applied or dropped.
    pub fn spare_bytes(&mut self) -> &mut SpareBytes {
        &mut self.spare_bytes
    }

    /// The number of operations in the log (a diagnostic).
    pub fn journal_len(&self) -> usize {
        self.journal.len()
    }

    /// The room the queue's slots, lists and indexes hold (a diagnostic): once the queue has grown to what a run
    /// keeps pending, a push and a take grow none of it.
    pub fn capacity(&self) -> usize {
        let lists: usize = self.by_due.iter().map(|list| list.entries.capacity()).sum::<usize>() + self.spare.iter().map(Vec::capacity).sum::<usize>();
        let targets: usize = self.by_target.nets.iter().map(Vec::capacity).sum::<usize>() + self.by_target.elements.values().map(Vec::capacity).sum::<usize>();
        self.slots.capacity() + self.free.capacity() + self.by_due.capacity() + self.spare.capacity() + lists + self.by_target.nets.capacity() + targets
    }

    /// A `REPLACE` commit that never comes due: removes every pending commit of its statement and
    /// inserts nothing (ABI §9.2). A host commit removes nothing.
    pub fn cancel(&mut self, pending: &Pending) {
        self.visited = 0;
        if pending.writer == QueueWriter::Host {
            return;
        }
        self.transport(pending, |old, _| old.same_statement(pending));
    }

    /// The earliest instant something is due at.
    pub fn next_due(&self) -> Option<Instant> {
        self.by_due.last().map(|list| list.due)
    }

    /// Removes and returns the commits due at exactly `at`, in C2 order:
    /// (instant made, the reaction that made it, statement index, call order), then the order they were
    /// pushed in. A host commit comes before every reaction's of its instant.
    pub fn take_due(&mut self, at: Instant) -> Vec<Pending> {
        let mut due = Vec::new();
        self.take_due_into(at, &mut due);
        due
    }

    /// `take_due` into `out`, which it empties first: once `out` and the queue have grown, a take allocates nothing
    /// (while a mark is open the log keeps a copy, whose bytes, when long, are in a spare buffer). The caller gives the
    /// bytes of each commit back (`spare_bytes`) once it has applied it.
    pub fn take_due_into(&mut self, at: Instant, out: &mut Vec<Pending>) {
        for left in out.drain(..) {
            self.spare_bytes.give_back(left.bytes);
        }
        let Ok(position) = self.find(at) else { return };
        let mut list = self.by_due.remove(position);
        let slots = &self.slots;
        let key = |(order, slot): &(u64, u32)| slots[*slot as usize].as_ref().map(|p| (p.application_order(), *order));
        list.entries.sort_unstable_by_key(key);
        let journaling = self.journal.is_open();
        let mut taken = std::mem::take(&mut self.taken);
        taken.clear();
        for &(order, slot) in &list.entries {
            let Some(pending) = self.release_slot(slot) else { continue };
            self.by_target.remove((pending.net, pending.element), order);
            if journaling {
                taken.push((order, out.len()));
            }
            out.push(pending);
        }
        // a rewind undoes the newest entry first: logged newest order first, the commits go back in push order
        taken.sort_unstable_by_key(|(order, _)| std::cmp::Reverse(*order));
        for &(order, index) in &taken {
            self.journal.push(Undo::Taken(at, order, out[index].copied(&mut self.spare_bytes)));
        }
        self.taken = taken;
        list.entries.clear();
        self.spare.push(list.entries);
    }

    /// The commits due at exactly `at`, in the order they were pushed.
    pub fn due_at(&self, at: Instant) -> impl Iterator<Item = &Pending> {
        let list = self.find(at).ok().map(|position| &self.by_due[position]);
        list.into_iter().flat_map(|list| self.commits(list))
    }

    /// The last force or release of `net`, or of its `element`, due at or before `by`: what the host has asked of the
    /// place by then. `None` when it asked for nothing.
    pub fn last_force(&self, net: DigitalNetId, element: Option<u64>, by: Instant) -> Option<PendingKind> {
        let asked = self.by_target.of((net, element)).iter().filter(|(due, ..)| *due <= by);
        asked
            .filter_map(|&(due, order, slot)| self.slots[slot as usize].as_ref().filter(|pending| pending.kind != PendingKind::Commit).map(|pending| (due, order, pending.kind)))
            .max_by_key(|&(due, order, _)| (due, order))
            .map(|(_, _, kind)| kind)
    }

    /// Whether a reaction committed to `net`, or to its `element` (any of them, for `None`), at the instant `made`, and
    /// the commit is still pending.
    pub fn holds_made_at(&self, net: DigitalNetId, element: Option<u64>, made: Instant) -> bool {
        let made_then = |&(_, _, slot): &Placed| self.slots[slot as usize].as_ref().is_some_and(|pending| pending.made == made && pending.writer != QueueWriter::Host);
        self.by_target.of((net, element)).iter().any(made_then)
            || (element.is_none() && self.by_target.elements.range((net, 0)..=(net, u64::MAX)).any(|(_, placed)| placed.iter().any(made_then)))
    }

    /// The number of pending commits.
    pub fn len(&self) -> usize {
        self.by_due.iter().map(|list| list.entries.len()).sum()
    }

    /// Every pending commit, the earliest due first, each instant's in push order.
    pub(crate) fn all(&self) -> impl Iterator<Item = &Pending> {
        self.by_due.iter().rev().flat_map(|list| self.commits(list))
    }

    /// Whether there are no pending commits.
    pub fn is_empty(&self) -> bool {
        self.by_due.is_empty()
    }
}
