//! `Commits`: the commits and records of one reaction (MSL §13, §19).
//!
//! A reaction collects its commits and hands them to its commit sites in the order they were made, after
//! the body ran, so a fault makes none (design "Phase B: generated digital code"). Every
//! decision of the code is known, so the reaction has one path: the commits are those of the
//! statements it ran. The first eight commits are held in a run on the stack, each with up to sixteen bytes inline,
//! so a reaction that makes few small commits allocates nothing; the ninth and later spill to the heap, in order.

use std::cell::RefCell;
use std::rc::Rc;

use piperine_abi::device::{Fault, ReactionOutcome};
use piperine_abi::lens::ReactionFrameLens;
use piperine_abi::shape::index::CommitSiteIndex;

use super::array::ElementIndex;
use super::pin::Carried;

/// The most bytes a commit holds inline.
const INLINE_BYTES: usize = 16;

/// How many commits the run on the stack holds.
const COMMIT_RUN: usize = 8;

/// The bytes of one commit: up to sixteen inline, more on the heap.
#[derive(Clone, Debug, PartialEq)]
enum CommitPayload {
    /// The first `length` bytes of `bytes`.
    Inline {
        /// How many bytes are in use.
        length: u8,
        /// The bytes, the unused ones zero.
        bytes: [u8; INLINE_BYTES],
    },
    /// More than sixteen bytes.
    Heap(Vec<u8>),
}

impl CommitPayload {
    /// No bytes: what an arming commits.
    const EMPTY: CommitPayload = CommitPayload::Inline { length: 0, bytes: [0; INLINE_BYTES] };

    /// `length` bytes written by `fill`: inline when they fit, on the heap otherwise.
    fn filled(length: usize, fill: impl FnOnce(&mut [u8])) -> CommitPayload {
        if length <= INLINE_BYTES {
            let mut bytes = [0; INLINE_BYTES];
            fill(&mut bytes[..length]);
            return CommitPayload::Inline { length: length as u8, bytes };
        }
        let mut bytes = vec![0; length];
        fill(&mut bytes);
        CommitPayload::Heap(bytes)
    }

    /// A copy of `bytes`.
    fn copied(bytes: &[u8]) -> CommitPayload {
        Self::filled(bytes.len(), |out| out.copy_from_slice(bytes))
    }

    /// The bytes in use.
    fn bytes(&self) -> &[u8] {
        match self {
            CommitPayload::Inline { length, bytes } => &bytes[..*length as usize],
            CommitPayload::Heap(bytes) => bytes,
        }
    }
}

/// One commit of a reaction, its bytes held inline when they are few.
#[derive(Clone, Debug)]
struct InlineCommit {
    /// The statement it goes through.
    statement: u32,
    /// The element of an array pin it commits to.
    element: Option<u64>,
    /// Where in the statement's declared range the bytes go.
    offset: u32,
    /// The bytes it commits: a pin, a record's layout, or none for an arming.
    bytes: CommitPayload,
    /// Whether it fires an event pin (an arming) rather than committing bytes.
    fires: bool,
    /// The delay, in seconds.
    after: f64,
    /// Whether it is a record (`Commits::record`) rather than a commit to a carrier.
    record: bool,
}

impl InlineCommit {
    /// No commit: what the free places of the run hold.
    const EMPTY: InlineCommit = InlineCommit { statement: 0, element: None, offset: 0, bytes: CommitPayload::EMPTY, fires: false, after: 0.0, record: false };

    /// A commit of `bytes` through `statement` at `offset`, to `element` when one is named.
    fn of(statement: u32, element: Option<u64>, offset: u32, bytes: CommitPayload, after: f64) -> InlineCommit {
        InlineCommit { statement, element, offset, bytes, fires: false, after, record: false }
    }

    /// The commit of the value's pin bytes (`Carried::pin`), written straight into the entry; `driving` adds the plain
    /// `driving` byte set to 1 after them (ABI §9.1).
    fn pinned<T: Carried>(statement: u32, element: Option<u64>, value: T, driving: bool, after: f64) -> InlineCommit {
        let length = T::WIDTH + usize::from(driving);
        let bytes = CommitPayload::filled(length, |out| {
            value.encode(&mut out[..T::WIDTH]);
            if driving {
                out[T::WIDTH] = 1;
            }
        });
        InlineCommit::of(statement, element, 0, bytes, after)
    }
}

/// The instant an arming reaction runs at, as the timer it re-arms sees it.
#[derive(Clone, Copy, Debug)]
pub struct TimerClock {
    /// Whether the discrete side holds the design alone. With an analog side a timer is armed by the difference of the two
    /// times, which its runs are made of (GAPS V46).
    pub alone: bool,
    /// The tick of the instant.
    pub tick: i64,
    /// The time of the instant, in seconds: the number of that tick.
    pub now: f64,
    /// The seconds of a tick.
    pub resolution: f64,
    /// The time the timer last fired for, in seconds; before every instant until it fires.
    pub reached: f64,
}

impl TimerClock {
    /// The tick nearest the time `at`, a half-tick tie toward the later tick (§15 T2); a time outside the tick range is the
    /// end of the range. The count is `at / resolution`; past 2^50 ticks, where numbers are a quarter of a tick apart and
    /// more, it is the exact one of the number `at`, by the whole number of ticks in a second when the tick is such a part.
    fn nearest_tick(&self, at: f64) -> i64 {
        let quotient = at / self.resolution;
        let per_second = (1.0 / self.resolution).round();
        let far = quotient.abs() >= (1_i64 << 50) as f64 && 1.0 / per_second == self.resolution;
        let count = if far { at * per_second } else { quotient };
        // what the rounding of the product left out of it
        let rest = if far && count.is_finite() { at.mul_add(per_second, -count) } else { 0.0 };
        let below = count.floor();
        // past the tick range the rest says nothing
        if count.abs() >= i64::MAX as f64 {
            return below as i64;
        }
        (below as i64).saturating_add((count - below + rest + 0.5).floor() as i64)
    }

    /// Whether `at` is a time of this instant: its tick is the instant's. With an analog side the two are compared as the
    /// counts of their numbers.
    fn is_now(&self, at: f64) -> bool {
        if !self.alone {
            return (at / self.resolution).round() == (self.now / self.resolution).round();
        }
        at.is_finite() && self.nearest_tick(at) == self.tick
    }

    /// The delay a timer armed for `at` commits with: 0, the next microstep, for a time of this instant; never for a past
    /// one. Where the discrete side is alone it comes due at the tick nearest `at` (§15 T2): it is `at - now` where that
    /// rounds to the ticks between the two, as it does near time 0, and those ticks in seconds where the rounding of `now`
    /// and of the difference does not. With an analog side it is `at - now`.
    fn delay(&self, at: f64) -> f64 {
        if !self.alone || !at.is_finite() {
            return if self.is_now(at) { 0.0 } else if at > self.now { at - self.now } else { f64::INFINITY };
        }
        let ahead = self.nearest_tick(at).saturating_sub(self.tick);
        let difference = at - self.now;
        match ahead {
            0 => 0.0,
            ..0 => f64::INFINITY,
            // outside the tick range: the commit is refused with the delay as it is
            _ if difference / self.resolution >= i64::MAX as f64 => difference,
            _ if self.nearest_tick(difference) == ahead => difference,
            _ => {
                let per_second = (1.0 / self.resolution).round();
                if 1.0 / per_second == self.resolution { ahead as f64 / per_second } else { ahead as f64 * self.resolution }
            }
        }
    }
}

/// The commits and records of one reaction, in the order they were made: a run of eight on the stack, then the
/// spill.
#[derive(Debug)]
pub struct Commits {
    /// The first commits made, `held` of them in use.
    run: [InlineCommit; COMMIT_RUN],
    /// How many places of `run` are in use.
    held: usize,
    /// The commits made after the run was full, in order.
    spill: Vec<InlineCommit>,
    /// Whether a `finish` was reached (§19 Resolution).
    finished: bool,
    /// The time of an `at` that is no time of any run, `+inf` or NaN, which the flush refuses.
    refused_time: Option<f64>,
}

impl Default for Commits {
    fn default() -> Commits {
        Commits::new()
    }
}

impl Commits {
    /// The commits of a reaction, none made yet.
    pub fn new() -> Commits {
        Commits { run: [InlineCommit::EMPTY; COMMIT_RUN], held: 0, spill: Vec::new(), finished: false, refused_time: None }
    }

    /// Keeps `entry` after every commit made before it.
    fn keep(&mut self, entry: InlineCommit) {
        if self.held < COMMIT_RUN {
            self.run[self.held] = entry;
            self.held += 1;
        } else {
            self.spill.push(entry);
        }
    }

    /// Every commit made, in order.
    fn entries(&self) -> impl Iterator<Item = &InlineCommit> {
        self.run[..self.held].iter().chain(&self.spill)
    }

    /// `carrier <- value after delay` through statement `statement`.
    pub fn commit<T: Carried>(&mut self, statement: u32, value: T, after: f64) {
        self.keep(InlineCommit::pinned(statement, None, value, false, after));
    }

    /// `drive <- value after delay` through statement `statement`, a statement on the drive pin of a resolved carrier:
    /// the value's bytes, then the plain `driving` byte set to 1 (ABI §9.1).
    pub fn commit_drive<T: Carried>(&mut self, statement: u32, value: T, after: f64) {
        self.keep(InlineCommit::pinned(statement, None, value, true, after));
    }

    /// `array[index] <- value after delay` through statement `statement`, `index` checked against the `count` elements
    /// of `carrier`: an element outside them is a panic naming both.
    pub fn commit_element<T: Carried>(&mut self, statement: u32, index: i128, count: u64, carrier: &str, value: T, after: f64) {
        let element = Some(ElementIndex::of(index, count, carrier));
        self.keep(InlineCommit::pinned(statement, element, value, false, after));
    }

    /// `st.n <- value`, `word[i] <- value`: the value's bytes at `offset` inside the range statement `statement`
    /// declares, the levels of a field or of one element of a value array.
    /// Kept for the generated runtime of an array net, which commits a range.
    pub fn commit_range<T: Carried>(&mut self, statement: u32, offset: u32, value: T, after: f64) {
        let InlineCommit { bytes, .. } = InlineCommit::pinned(statement, None, value, false, after);
        self.keep(InlineCommit::of(statement, None, offset, bytes, after));
    }

    /// A record through statement `statement`: `bytes`, the whole layout of its stream's `RECORD`
    /// pin, due at the next microstep (ABI §4.2: a record is a commit to that pin).
    pub fn record(&mut self, statement: u32, bytes: &[u8]) {
        self.keep(InlineCommit { record: true, ..InlineCommit::of(statement, None, 0, CommitPayload::copied(bytes), 0.0) });
    }

    /// Arms a timer through statement `statement`, a `REPLACE` statement on an event pin (ABI
    /// §8.5, §9.2), for the time `at` seen at the instant of `clock`: a later time is due `at - now`
    /// from now, a time of the instant's own tick at the next microstep (a delay of 0, C1), and a
    /// past time never (`+inf`, C1); in an analysis without time (`timed` false) nothing is armed, which is `+inf`
    /// too (§16.1 rule 3). Since the statement is `REPLACE`, each arming removes the
    /// firing an earlier one left pending, so a timer never fires for a time it no longer holds.
    pub fn arm(&mut self, statement: u32, at: f64, clock: TimerClock, timed: bool) {
        let after = self.arming_delay(at, clock, timed);
        self.keep(InlineCommit { fires: true, ..InlineCommit::of(statement, None, 0, CommitPayload::EMPTY, after) });
    }

    /// Arms again, for the time `at`, a timer something moves: through statement 0 as [`arm`](Commits::arm) does, and through
    /// statement 1 the pin of the time it fires for, due with the firing. A time of the instant the timer fired for already is not
    /// armed again (§13 rule 4, §22.1.7), whichever value rounds to its tick, so no microstep repeats for it.
    pub fn rearm(&mut self, at: f64, clock: TimerClock, timed: bool) {
        if timed && clock.is_now(at) && clock.is_now(clock.reached) {
            return;
        }
        let after = self.arming_delay(at, clock, timed);
        self.keep(InlineCommit { fires: true, ..InlineCommit::of(0, None, 0, CommitPayload::EMPTY, after) });
        self.commit(1, at, after);
    }

    /// The delay an arming for `at` commits its event with: `+inf`, never, in an analysis without time and for a past
    /// time. An `at` of `+inf` or of a NaN is outside the tick range (§13 rule 4, §15 T2) and is noted for the flush.
    fn arming_delay(&mut self, at: f64, clock: TimerClock, timed: bool) -> f64 {
        if !timed {
            return f64::INFINITY;
        }
        if at.is_nan() || at == f64::INFINITY {
            self.refused_time = Some(at);
        }
        clock.delay(at)
    }

    /// `finish(value)` (§19 Resolution): the analysis ends when `value` is true.
    pub fn finish(&mut self, value: bool) {
        if value {
            self.finished = true;
        }
    }

    /// What the reaction asks of the analysis.
    pub fn outcome(&self) -> ReactionOutcome {
        if self.finished { ReactionOutcome::Finish } else { ReactionOutcome::Continue }
    }

    /// Hands every commit made, in order, to `visit` as `(statement, offset, bytes, after, record)`; a commit that fires an event pin
    /// or names an element of an array is not one a fused member makes, and is the error `Err(statement)`.
    pub fn each_plain_commit(&self, mut visit: impl FnMut(u32, u32, &[u8], f64, bool)) -> Result<(), u32> {
        for entry in self.entries() {
            if entry.fires || entry.element.is_some() {
                return Err(entry.statement);
            }
            visit(entry.statement, entry.offset, entry.bytes.bytes(), entry.after, entry.record);
        }
        Ok(())
    }

    /// Hands every commit to its commit site of `cx`, in order: an arming fires its event pin, an element commit
    /// names its element. The first refusal is the fault, and an `at` of no time of any run is `E0502` before any.
    pub fn flush(self, cx: &ReactionFrameLens<'_>) -> Result<(), Fault> {
        if let Some(at) = self.refused_time {
            return Err(Fault::new(502, format!("E0502: the time of an `at` is {at} s, outside the range of the tick count")));
        }
        for entry in self.entries() {
            let site = cx.commit_site(CommitSiteIndex::at(entry.statement));
            let site = match entry.element {
                Some(element) => site.element(element),
                None => site,
            };
            if entry.fires {
                site.fire(entry.after)?;
            } else {
                site.commit_bytes_at(entry.offset, entry.bytes.bytes(), entry.after)?;
            }
        }
        Ok(())
    }
}

/// The commits of one reaction that a closure can make: a handle that shares them, so a closure the reaction builds holds a copy
/// of it (`let commits_ = commits_.clone();`) and an `emit` in the closure body makes its record among the reaction's. A reaction
/// holds this and not `Commits` only when a closure in it makes commits, so the others keep the commits on the stack.
#[derive(Clone, Debug, Default)]
pub struct SharedCommits {
    /// The commits every handle makes.
    commits: Rc<RefCell<Commits>>,
}

impl SharedCommits {
    /// The commits of a reaction, none made yet.
    pub fn new() -> SharedCommits {
        SharedCommits::default()
    }

    /// `carrier <- value after delay` through statement `statement`.
    pub fn commit<T: Carried>(&self, statement: u32, value: T, after: f64) {
        self.commits.borrow_mut().commit(statement, value, after);
    }

    /// `drive <- value after delay` through statement `statement`, a statement on the drive pin of a resolved carrier.
    pub fn commit_drive<T: Carried>(&self, statement: u32, value: T, after: f64) {
        self.commits.borrow_mut().commit_drive(statement, value, after);
    }

    /// `array[index] <- value after delay` through statement `statement`.
    pub fn commit_element<T: Carried>(&self, statement: u32, index: i128, count: u64, carrier: &str, value: T, after: f64) {
        self.commits.borrow_mut().commit_element(statement, index, count, carrier, value, after);
    }

    /// `st.n <- value`, `word[i] <- value`: the value's bytes at `offset` inside the range statement `statement` declares.
    pub fn commit_range<T: Carried>(&self, statement: u32, offset: u32, value: T, after: f64) {
        self.commits.borrow_mut().commit_range(statement, offset, value, after);
    }

    /// A record through statement `statement`.
    pub fn record(&self, statement: u32, bytes: &[u8]) {
        self.commits.borrow_mut().record(statement, bytes);
    }

    /// Arms a timer through statement `statement`.
    pub fn arm(&self, statement: u32, at: f64, clock: TimerClock, timed: bool) {
        self.commits.borrow_mut().arm(statement, at, clock, timed);
    }

    /// Arms again a timer something moves (`Commits::rearm`).
    pub fn rearm(&self, at: f64, clock: TimerClock, timed: bool) {
        self.commits.borrow_mut().rearm(at, clock, timed);
    }

    /// `finish(value)` (§19 Resolution): the analysis ends when `value` is true.
    pub fn finish(&self, value: bool) {
        self.commits.borrow_mut().finish(value);
    }

    /// What the reaction asks of the analysis.
    pub fn outcome(&self) -> ReactionOutcome {
        self.commits.borrow().outcome()
    }

    /// Hands every commit made so far to its commit site of `cx`, in order, and leaves none.
    pub fn flush(&self, cx: &ReactionFrameLens<'_>) -> Result<(), Fault> {
        std::mem::take(&mut *self.commits.borrow_mut()).flush(cx)
    }

    /// Hands every commit made so far, in order, to `visit` (`Commits::each_plain_commit`).
    pub fn each_plain_commit(&self, visit: impl FnMut(u32, u32, &[u8], f64, bool)) -> Result<(), u32> {
        self.commits.borrow().each_plain_commit(visit)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use piperine_abi::device::ReactionOutcome;
    use piperine_abi::layout::LOW;
    use piperine_abi::lens::{CommitSiteTarget, CommitTargets, ReactionFrameLens};
    use piperine_abi::raw::status;

    use super::{Commits, SharedCommits, TimerClock};
    use crate::runtime::integer::UnsignedInteger;

    /// A reaction frame whose commits are recorded.
    pub struct RecordedReaction;

    impl RecordedReaction {
        /// A reaction frame over commit sites of `targets`, whose commits are recorded, as `(commit site, bytes,
        /// after)`; the element and the offset are not (see `flushed`).
        pub(crate) fn react_with(targets: Vec<CommitSiteTarget>, f: impl FnOnce(&mut ReactionFrameLens<'_>)) -> Vec<(u32, Vec<u8>, f64)> {
            let mut made = Vec::new();
            let targets = CommitTargets::new(targets);
            {
                let mut sink = |site: u32, _element: u64, _offset: u32, bytes: &[u8], after: f64| {
                    made.push((site, bytes.to_vec(), after));
                    status::OK
                };
                let mut cx = ReactionFrameLens::new(vec![], &mut sink, &targets);
                f(&mut cx);
            }
            made
        }
    }

    /// Commits flushed to a commit queue that records every commit: `(commit site, element, offset, bytes, after)`.
    pub(crate) struct ElementsMade;

    impl ElementsMade {
        /// What `f` made through commit sites of `targets`, as the commit queue saw it: element 0 for a single value,
        /// the element named for an array.
        pub(crate) fn flushed(targets: Vec<CommitSiteTarget>, f: impl FnOnce(&mut Commits)) -> Vec<(u32, u64, u32, Vec<u8>, f64)> {
            let mut made = Vec::new();
            let targets = CommitTargets::new(targets);
            {
                let mut queue = |site: u32, element: u64, offset: u32, bytes: &[u8], after: f64| {
                    made.push((site, element, offset, bytes.to_vec(), after));
                    status::OK
                };
                let cx = ReactionFrameLens::new(vec![], &mut queue, &targets);
                let mut commits = Commits::new();
                f(&mut commits);
                commits.flush(&cx).expect("every commit accepted");
            }
            made
        }
    }

    #[test]
    fn every_commit_reaches_the_host_in_the_order_made() {
        // nothing reaches the commit queue before `flush`; a record goes through its own commit site as made
        let single = CommitSiteTarget::new(false, 0);
        let made = RecordedReaction::react_with(vec![single; 5], |cx| {
            let mut commits = Commits::new();
            commits.commit(2, UnsignedInteger::<9>::new(300), 5e-9);
            commits.commit(0, true, 0.0);
            commits.record(4, &[7, 1, 1, 1]);
            commits.commit(0, false, 1e-9);
            commits.flush(cx).expect("every commit accepted");
        });
        assert_eq!(
            made,
            [(2, vec![44, 1], 5e-9), (0, vec![1], 0.0), (4, vec![7, 1, 1, 1], 0.0), (0, LOW.to_vec(), 1e-9)]
        );
        let made = RecordedReaction::react_with(vec![single], |_| {
            let mut commits = Commits::new();
            commits.commit(0, true, 0.0);
            drop(commits);
        });
        assert_eq!(made, [], "a dropped `Commits`, as after a fault, commits nothing");
    }

    #[test]
    fn a_finish_ends_the_run_when_true() {
        // §19 Resolution: `finish(true)` ends the analysis, `finish(false)` does not
        let flow = |value: Option<bool>| {
            let mut commits = Commits::new();
            if let Some(value) = value {
                commits.finish(value);
            }
            commits.outcome()
        };
        assert_eq!(flow(None), ReactionOutcome::Continue);
        assert_eq!(flow(Some(true)), ReactionOutcome::Finish);
        assert_eq!(flow(Some(false)), ReactionOutcome::Continue);
    }

    #[test]
    fn a_timer_is_armed_for_a_later_time_only() {
        // msl-digital A3 on ABI §8.6, §4.3: an arming fires its event pin (no bytes) `t - now`
        // later, at the next microstep for `t == now`, and never (`+inf`) for a past time or in an analysis without time
        let made = RecordedReaction::react_with(vec![CommitSiteTarget::new(true, 0); 4], |cx| {
            let mut commits = Commits::new();
            let clock = TimerClock { alone: true, tick: 5_000_000, now: 5e-9, resolution: 1e-15, reached: f64::NEG_INFINITY };
            commits.arm(0, 15e-9, clock, true);
            commits.arm(1, 5e-9, clock, true);
            commits.arm(2, 0.0, clock, true);
            commits.arm(3, 15e-9, clock, false);
            commits.flush(cx).expect("every arming accepted");
        });
        assert_eq!(made, [(0, vec![], 15e-9 - 5e-9), (1, vec![], 0.0), (2, vec![], f64::INFINITY), (3, vec![], f64::INFINITY)]);
        // a time is told from the instant's by its tick (§15 T2): 0.4 ticks before is the instant, 0.6 ticks before is past
        let rounded = RecordedReaction::react_with(vec![CommitSiteTarget::new(true, 0); 2], |cx| {
            let mut commits = Commits::new();
            let clock = TimerClock { alone: true, tick: 0, now: 0.0, resolution: 1e-9, reached: f64::NEG_INFINITY };
            commits.arm(0, -0.4e-9, clock, true);
            commits.arm(1, -0.6e-9, clock, true);
            commits.flush(cx).expect("every arming accepted");
        });
        assert_eq!(rounded, [(0, vec![], 0.0), (1, vec![], f64::INFINITY)]);
    }

    #[test]
    fn a_timer_for_no_time_of_any_run_is_refused() {
        // §13 rule 4 and §15 T2: `+inf` and NaN are outside the tick range, `E0502`; without time nothing is armed
        let clock = TimerClock { alone: true, tick: 0, now: 0.0, resolution: 1e-15, reached: f64::NEG_INFINITY };
        for at in [f64::INFINITY, f64::NAN] {
            RecordedReaction::react_with(vec![CommitSiteTarget::new(true, 0)], |cx| {
                let mut commits = Commits::new();
                commits.arm(0, at, clock, true);
                let fault = commits.flush(cx).expect_err("no time of any run");
                assert!(format!("{fault:?}").contains("E0502"), "{fault:?}");
            });
            let made = RecordedReaction::react_with(vec![CommitSiteTarget::new(true, 0)], |cx| {
                let mut commits = Commits::new();
                commits.arm(0, at, clock, false);
                commits.flush(cx).expect("nothing is armed without time");
            });
            assert_eq!(made, [(0, vec![], f64::INFINITY)]);
        }
    }

    #[test]
    fn a_timer_is_armed_again_for_no_time_of_the_instant_it_fired_for() {
        // §13 rule 4 and §22.1.7: after the firing at 4 ns the same time is not armed again, nor one that rounds to its tick of
        // 1 fs; a time of the instant it did not fire for is due at the next microstep, one tick later in 1 fs, a past one never
        let made = |at: f64, reached: f64| {
            let targets = vec![CommitSiteTarget::new(true, 0), CommitSiteTarget::new(false, 0)];
            RecordedReaction::react_with(targets, |cx| {
                let mut commits = Commits::new();
                commits.rearm(at, TimerClock { alone: true, tick: 4_000_000, now: 4e-9, resolution: 1e-15, reached }, true);
                commits.flush(cx).expect("every arming accepted");
            })
        };
        let armed = |at: f64, after: f64| vec![(0, vec![], after), (1, at.to_le_bytes().to_vec(), after)];
        assert_eq!(made(4e-9, 4e-9), []);
        assert_eq!(made(4e-9 + 1e-17, 4e-9), []);
        assert_eq!(made(4e-9, f64::NEG_INFINITY), armed(4e-9, 0.0));
        let next = 4e-9 + 1e-15;
        assert_eq!(made(next, 4e-9), armed(next, next - 4e-9));
        assert_eq!(made(3e-9, f64::NEG_INFINITY), armed(3e-9, f64::INFINITY));
    }

    #[test]
    fn the_ninth_commit_spills_and_keeps_its_order() {
        // the run holds eight commits; the ninth and tenth go to the spill and still reach the host after them
        let made = RecordedReaction::react_with(vec![CommitSiteTarget::new(false, 0); 10], |cx| {
            let mut commits = Commits::new();
            for statement in 0..10u32 {
                commits.commit(statement, statement % 2 == 0, f64::from(statement) * 1e-9);
            }
            commits.flush(cx).expect("every commit accepted");
        });
        let expected: Vec<(u32, Vec<u8>, f64)> =
            (0..10u32).map(|statement| (statement, vec![u8::from(statement % 2 == 0)], f64::from(statement) * 1e-9)).collect();
        assert_eq!(made, expected);
    }

    #[test]
    fn a_commit_of_seventeen_bytes_goes_to_the_heap() {
        // sixteen bytes fit inline, seventeen do not: both reach the host whole and in order
        let sixteen: Vec<u8> = (1..=16).collect();
        let seventeen: Vec<u8> = (1..=17).collect();
        let made = RecordedReaction::react_with(vec![CommitSiteTarget::new(false, 0); 2], |cx| {
            let mut commits = Commits::new();
            commits.record(0, &sixteen);
            commits.record(1, &seventeen);
            commits.flush(cx).expect("every commit accepted");
        });
        assert_eq!(made, [(0, sixteen.clone(), 0.0), (1, seventeen.clone(), 0.0)]);
    }

    #[test]
    fn a_body_that_faults_commits_nothing() {
        // a body that panics after ten commits (eight in the run, two spilled) never flushes: the host sees none
        let made = RecordedReaction::react_with(vec![CommitSiteTarget::new(false, 0); 10], |cx| {
            let faults = std::hint::black_box(true);
            let body = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut commits = Commits::new();
                for statement in 0..10u32 {
                    commits.commit(statement, true, 0.0);
                }
                if faults {
                    panic!("the body faults before its commits are flushed");
                }
                commits.flush(cx)
            }));
            assert!(body.is_err(), "the body faulted");
        });
        assert_eq!(made, [], "a faulting body commits nothing");
    }

    #[test]
    fn a_copy_of_a_shared_handle_makes_commits_among_the_others_in_order() {
        // a closure holds a copy of the reaction's handle: a record it makes lands between the commits before and after it
        let made = RecordedReaction::react_with(vec![CommitSiteTarget::new(false, 0); 3], |cx| {
            let commits = SharedCommits::new();
            commits.commit(0, true, 0.0);
            let held = commits.clone();
            held.record(1, &[7]);
            commits.commit(2, false, 0.0);
            commits.flush(cx).expect("every commit accepted");
        });
        assert_eq!(made, [(0, vec![1], 0.0), (1, vec![7], 0.0), (2, LOW.to_vec(), 0.0)]);
    }
}
