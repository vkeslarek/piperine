//! Pending commits (ABI §8.6): ordered by due instant, ordered within an
//! instant (C2) and transported (C3).

use std::collections::{BTreeMap, HashMap};

use crate::commit_bytes::CommitBytes;
use crate::journal::Journal;
use crate::net::DigitalNetId;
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

/// One commit waiting for its instant.
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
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
}

impl Pending {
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

/// One change of the queue, kept to undo it.
#[derive(Debug)]
enum Undo {
    /// A commit was inserted due at this instant, under this order number.
    Inserted(Instant, u64),
    /// Commits left the queue: each with its due instant and order number.
    Removed(Vec<(Instant, u64, Pending)>),
    /// The whole list due at this instant was taken, in its stored order.
    Taken(Instant, BTreeMap<u64, Pending>),
}

/// Where a queue stood when it was marked: the length of its log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueMark {
    len: usize,
}

/// The pending commits of each target, as the due instant and order number of each: what transport
/// (C3) visits, so a push examines the commits of its own net and element and no other.
#[derive(Clone, Debug, Default)]
struct PendingByTarget(HashMap<CommitTarget, Vec<(Instant, u64)>>);

impl PendingByTarget {
    /// Notes the commit `order` of `target`, due at `due`.
    fn add(&mut self, target: CommitTarget, due: Instant, order: u64) {
        self.0.entry(target).or_default().push((due, order));
    }

    /// Forgets the commit `order` of `target`, due at `due`. A target with none left keeps its
    /// empty list, so the next commit to it allocates nothing.
    fn remove(&mut self, target: CommitTarget, due: Instant, order: u64) {
        if let Some(list) = self.0.get_mut(&target)
            && let Some(at) = list.iter().position(|entry| *entry == (due, order))
        {
            list.swap_remove(at);
        }
    }
}

/// The commits not yet applied: by due instant, each list in the order its commits were pushed
/// (an order number per commit), and by target for transport.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    by_due: BTreeMap<Instant, BTreeMap<u64, Pending>>,
    by_target: PendingByTarget,
    /// The order number of the next commit pushed.
    next_order: u64,
    /// How many pending commits the last push examined (a diagnostic).
    visited: usize,
    journal: Journal<Undo>,
}

/// Two queues are equal when they hold the same commits due at the same instants, in the same
/// order; the order numbers, the index and the log are how a queue keeps them, not what it holds.
impl PartialEq for Queue {
    fn eq(&self, other: &Queue) -> bool {
        self.by_due.len() == other.by_due.len()
            && self.by_due.iter().zip(&other.by_due).all(|((due, list), (other_due, other_list))| {
                due == other_due && list.len() == other_list.len() && list.values().eq(other_list.values())
            })
    }
}

impl Queue {
    /// An empty queue with no open marks.
    pub fn new() -> Queue {
        Queue::default()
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
        self.by_target.add((pending.net, pending.element), due, order);
        self.by_due.entry(due).or_default().insert(order, pending);
    }

    /// Removes each pending commit of `pending`'s target that `removed` holds to, given its due
    /// instant; the removals are journaled together.
    fn transport(&mut self, pending: &Pending, removed: impl Fn(&Pending, Instant) -> bool) {
        let Some(list) = self.by_target.0.get_mut(&(pending.net, pending.element)) else { return };
        self.visited = list.len();
        let (by_due, journaling) = (&mut self.by_due, self.journal.is_open());
        let mut gone = Vec::new();
        list.retain(|&(due, order)| {
            let Some(commits) = by_due.get_mut(&due) else { return true };
            if !commits.get(&order).is_some_and(|old| removed(old, due)) {
                return true;
            }
            let Some(old) = commits.remove(&order) else { return true };
            if commits.is_empty() {
                by_due.remove(&due);
            }
            if journaling {
                gone.push((due, order, old));
            }
            false
        });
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
                        self.restore(due, order, pending);
                    }
                }
                Undo::Taken(due, list) => {
                    for (order, pending) in &list {
                        self.by_target.add((pending.net, pending.element), due, *order);
                    }
                    self.by_due.insert(due, list);
                }
            }
        }
    }

    /// Takes back the commit `order` inserted due at `due`.
    fn undo_insert(&mut self, due: Instant, order: u64) {
        let Some(list) = self.by_due.get_mut(&due) else { return };
        if let Some(pending) = list.remove(&order) {
            self.by_target.remove((pending.net, pending.element), due, order);
        }
        if list.is_empty() {
            self.by_due.remove(&due);
        }
    }

    /// Puts back a removed commit at its due instant, under its order number.
    fn restore(&mut self, due: Instant, order: u64, pending: Pending) {
        self.by_target.add((pending.net, pending.element), due, order);
        self.by_due.entry(due).or_default().insert(order, pending);
    }

    /// Ends the newest open mark; the log empties with the outermost.
    pub fn release(&mut self, _mark: QueueMark) {
        self.journal.close();
    }

    /// The number of operations in the log (a diagnostic).
    pub fn journal_len(&self) -> usize {
        self.journal.len()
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
        self.by_due.keys().next().copied()
    }

    /// Removes and returns the commits due at exactly `at`, in C2 order:
    /// (instant made, statement index, call order), then the order they were pushed in.
    pub fn take_due(&mut self, at: Instant) -> Vec<Pending> {
        let Some(list) = self.by_due.remove(&at) else { return Vec::new() };
        for (order, pending) in &list {
            self.by_target.remove((pending.net, pending.element), at, *order);
        }
        let mut due: Vec<Pending> = if self.journal.is_open() {
            let due = list.values().cloned().collect();
            self.journal.push(Undo::Taken(at, list));
            due
        } else {
            list.into_values().collect()
        };
        due.sort_by_key(|p| (p.made, p.statement, p.call));
        due
    }

    /// The commits due at exactly `at`, in the order they were pushed.
    pub fn due_at(&self, at: Instant) -> impl Iterator<Item = &Pending> {
        self.by_due.get(&at).into_iter().flat_map(BTreeMap::values)
    }

    /// The number of pending commits.
    pub fn len(&self) -> usize {
        self.by_due.values().map(BTreeMap::len).sum()
    }

    /// Whether there are no pending commits.
    pub fn is_empty(&self) -> bool {
        self.by_due.is_empty()
    }
}
