//! `Commits`: the commits and records of one reaction (MSL §13, §19).
//!
//! A reaction collects its commits and hands them to its commit sites in the order they were made, after
//! the body ran, so a fault makes none (design "Phase B: generated digital code"). Every
//! decision of the code is known, so the reaction has one path: the commits are those of the
//! statements it ran.

use piperine_abi::device::{Fault, ReactionOutcome};
use piperine_abi::lens::ReactionFrameLens;
use piperine_abi::shape::index::CommitSiteIndex;

use super::array::ElementIndex;
use super::pin::Carried;

/// One commit of a reaction.
#[derive(Clone, Debug)]
struct CommitEntry {
    /// The statement it goes through.
    statement: u32,
    /// The element of an array pin it commits to.
    element: Option<u64>,
    /// Where in the statement's declared range the bytes go.
    offset: u32,
    /// The bytes it commits: a pin, a record's layout, or none for an arming.
    bytes: Vec<u8>,
    /// Whether it fires an event pin (an arming) rather than committing bytes.
    fires: bool,
    /// The delay, in seconds.
    after: f64,
}

/// The commits and records of one reaction, in the order they were made.
#[derive(Debug, Default)]
pub struct Commits {
    entries: Vec<CommitEntry>,
    /// Whether a `finish` was reached (§19 Resolution).
    finished: bool,
}

impl Commits {
    /// The commits of a reaction, none made yet.
    pub fn new() -> Commits {
        Commits::default()
    }

    /// `carrier <- value after delay` through statement `statement`.
    pub fn commit<T: Carried>(&mut self, statement: u32, value: T, after: f64) {
        self.entries.push(CommitEntry { statement, element: None, offset: 0, bytes: value.pin(), fires: false, after });
    }

    /// `drive <- value after delay` through statement `statement`, a statement on the drive pin of a resolved carrier:
    /// the value's bytes, then the plain `driving` byte set to 1 (abi.md §9 D1).
    pub fn commit_drive<T: Carried>(&mut self, statement: u32, value: T, after: f64) {
        let mut bytes = value.pin();
        bytes.push(1);
        self.entries.push(CommitEntry { statement, element: None, offset: 0, bytes, fires: false, after });
    }

    /// `array[index] <- value after delay` through statement `statement`, `index` checked against the `count` elements
    /// of `carrier`: an element outside them is a panic naming both.
    pub fn commit_element<T: Carried>(&mut self, statement: u32, index: i128, count: u64, carrier: &str, value: T, after: f64) {
        let element = Some(ElementIndex::of(index, count, carrier));
        self.entries.push(CommitEntry { statement, element, offset: 0, bytes: value.pin(), fires: false, after });
    }

    /// `st.n <- value`, `word[i] <- value`: the value's bytes at `offset` inside the range statement `statement`
    /// declares, the levels of a field or of one element of a value array.
    /// Kept for the generated runtime of an array net, which commits a range.
    pub fn commit_range<T: Carried>(&mut self, statement: u32, offset: u32, value: T, after: f64) {
        self.entries.push(CommitEntry { statement, element: None, offset, bytes: value.pin(), fires: false, after });
    }

    /// A record through statement `statement`: `bytes`, the whole layout of its stream's `RECORD`
    /// pin, due at the next microstep (abi.md C5: a record is a commit to that pin).
    pub fn record(&mut self, statement: u32, bytes: &[u8]) {
        self.entries.push(CommitEntry { statement, element: None, offset: 0, bytes: bytes.to_vec(), fires: false, after: 0.0 });
    }

    /// Arms a timer through statement `statement`, a `REPLACE` statement on an event pin (abi.md
    /// R1, C3), for the time `at` seen at the instant `now`: a later time is due `at - now`
    /// from now, the time of the instant itself at the next microstep (a delay of 0, C1), and a
    /// past time never (`+inf`, C1). Since the statement is `REPLACE`, each arming removes the
    /// firing an earlier one left pending, so a timer never fires for a time it no longer holds.
    pub fn arm(&mut self, statement: u32, at: f64, now: f64) {
        let after = match at {
            at if at > now => at - now,
            at if at == now => 0.0,
            _ => f64::INFINITY,
        };
        self.entries.push(CommitEntry { statement, element: None, offset: 0, bytes: Vec::new(), fires: true, after });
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

    /// Hands every commit to its commit site of `cx`, in order: an arming fires its event pin, an element commit
    /// names its element. The first refusal is the fault.
    pub fn flush(self, cx: &ReactionFrameLens<'_>) -> Result<(), Fault> {
        for entry in &self.entries {
            let site = cx.commit_site(CommitSiteIndex::at(entry.statement));
            let site = match entry.element {
                Some(element) => site.element(element),
                None => site,
            };
            if entry.fires {
                site.fire(entry.after)?;
            } else {
                site.commit_bytes_at(entry.offset, &entry.bytes, entry.after)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use piperine_abi::device::{DeviceReact, ReactionOutcome};
    use piperine_abi::layout::LOW;
    use piperine_abi::lens::{CommitSiteTarget, CommitTargets, ReactionFrameLens};
    use piperine_abi::raw::status;

    use super::Commits;
    use crate::runtime::integer::UnsignedInteger;

    /// A reaction frame whose commits are recorded.
    pub struct RecordedReaction;

    impl RecordedReaction {
        /// A reaction frame over commit sites of `targets`, whose commits are recorded, as `(statement, bytes,
        /// after)`; a commit with flags is not one of them (see `flushed`).
        pub(crate) fn react_with(targets: Vec<CommitSiteTarget>, f: impl FnOnce(&mut ReactionFrameLens<'_>)) -> Vec<(u32, Vec<u8>, f64)> {
            let mut made = Vec::new();
            let targets = CommitTargets::new(targets);
            {
                let mut sink = |statement: u32, _offset: u32, bytes: &[u8], after: f64| {
                    made.push((statement, bytes.to_vec(), after));
                    status::OK
                };
                let mut cx = ReactionFrameLens::new(DeviceReact::new(vec![], &mut sink), &targets);
                f(&mut cx);
            }
            made
        }
    }

    /// Commits flushed to a host that records element commits: `(statement, element, offset, bytes, after)`.
    pub(crate) struct ElementsMade;

    impl ElementsMade {
        /// What `f` made through commit sites of `targets`, as the host saw it, element commits and plain ones alike.
        pub(crate) fn flushed(targets: Vec<CommitSiteTarget>, f: impl FnOnce(&mut Commits)) -> Vec<(u32, Option<u64>, u32, Vec<u8>, f64)> {
            let made = std::cell::RefCell::new(Vec::new());
            let targets = CommitTargets::new(targets);
            {
                let mut plain = |statement: u32, offset: u32, bytes: &[u8], after: f64| {
                    made.borrow_mut().push((statement, None, offset, bytes.to_vec(), after));
                    status::OK
                };
                let mut element = |statement: u32, element: u64, offset: u32, bytes: &[u8], after: f64| {
                    made.borrow_mut().push((statement, Some(element), offset, bytes.to_vec(), after));
                    status::OK
                };
                let cx = ReactionFrameLens::new(DeviceReact::with_elements(vec![], &mut plain, &mut element), &targets);
                let mut commits = Commits::new();
                f(&mut commits);
                commits.flush(&cx).expect("every commit accepted");
            }
            made.into_inner()
        }
    }

    #[test]
    fn every_commit_reaches_the_host_in_the_order_made() {
        // nothing reaches `DeviceReact` before `flush`; a record goes through its own statement as made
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
        // msl-digital A3 on abi.md C1, C4: an arming fires its event pin (no bytes) `t - now`
        // later, at the next microstep for `t == now`, and never (`+inf`) for a past time
        let made = RecordedReaction::react_with(vec![CommitSiteTarget::new(true, 0); 3], |cx| {
            let mut commits = Commits::new();
            commits.arm(0, 15e-9, 5e-9);
            commits.arm(1, 5e-9, 5e-9);
            commits.arm(2, 0.0, 5e-9);
            commits.flush(cx).expect("every arming accepted");
        });
        assert_eq!(made, [(0, vec![], 15e-9 - 5e-9), (1, vec![], 0.0), (2, vec![], f64::INFINITY)]);
    }
}
