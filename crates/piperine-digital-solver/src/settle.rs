//! The commits a reaction makes in the settle phase with no delay that advances time (`docs/spec`
//! part V §15 S1, S6, S7): held until the owner lands them at the next time point or drops them.

use crate::change_measure::ChangeMeasures;
use crate::net::DigitalNetId;
use crate::plan::DigitalPlan;
use crate::queue::{Pending, Queue};
use crate::settle_motion::{SettleMotion, SettledChange};
use crate::store::Store;
use crate::tick::DigitalTick;

/// One held commit: the commit as the queue will take it, and whether it replaces its statement's
/// pending commits (ABI §9.2) when it lands.
#[derive(Clone, Debug, PartialEq)]
struct SettleHeld {
    /// The commit; its `due` is the instant it was made at until it lands.
    pending: Pending,
    /// The statement is `REPLACE`.
    replace: bool,
}

/// The commits a reaction made in the settle phase with no delay that advances time: held until
/// the next time point is accepted (§15 S1), then due at its microstep 0 (ABI Annex D). A
/// commit with an advancing delay never comes here: it is an ordinary delayed commit (S7).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettleCommits {
    /// Each held commit, in the order the reactions made them (§12.1.2).
    held: Vec<SettleHeld>,
    /// What the last settle phases changed: whether the held commits continue a motion (§15 S3).
    motion: SettleMotion,
}

impl SettleCommits {
    /// Holds `pending`, a commit made in the settle phase with no advancing delay (§15 S1).
    pub(crate) fn hold(&mut self, pending: Pending, replace: bool) {
        self.held.push(SettleHeld { pending, replace });
    }

    /// Whether a commit is held.
    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// The held commits, in the order the reactions made them.
    pub(crate) fn commits(&self) -> impl Iterator<Item = &Pending> {
        self.held.iter().map(|held| &held.pending)
    }

    /// Forgets how the held commits move: the request they moved for ended.
    pub(crate) fn drop_tangents(&mut self) {
        self.held.iter_mut().for_each(|held| held.pending.tangent = None);
    }

    /// Makes every held commit due at microstep 0 of `tick`, the next time point (§15 S1; §15 S6
    /// where time does not advance, the next sweep point). They go to `queue` in the order they
    /// were made, and the queue applies them in the order of §12.1.2.
    pub(crate) fn land(&mut self, tick: DigitalTick, queue: &mut Queue) {
        for held in self.held.drain(..) {
            let mut pending = held.pending;
            pending.due = (tick, 0);
            queue.push(pending, held.replace);
        }
        self.motion.end_commits();
    }

    /// Forgets every held commit: the stop time was reached, or the sweep's last point (§15 S6).
    pub(crate) fn drop_all(&mut self) {
        self.held.clear();
        self.motion.end_commits();
    }

    /// Records that a settle phase of `at` ended, `boundary` being what its commits will change ([`Self::boundary`]): in an
    /// equilibrium (`is_static`) no commit continues a motion.
    pub(crate) fn end_phase(&mut self, at: DigitalTick, is_static: bool, boundary: &[(DigitalNetId, Vec<u8>)], plan: &DigitalPlan, store: &Store, measures: &mut ChangeMeasures) {
        if is_static {
            self.motion.restart(at);
            return;
        }
        let held = boundary.iter().map(|(net, next)| (*net, store.analog_value(*net, &plan.nets[net.0 as usize]), next));
        let changed = held.filter(|(_, held, next)| held != *next);
        let changes = changed.map(|(net, held, next)| SettledChange { net, size: measures.change(plan, net, &held, next) }).collect();
        self.motion.record(at, changes);
    }

    /// Whether the held commits continue the motion of the time points before (§15 S3): the step that reads them reads no jump.
    pub(crate) fn continues_a_motion(&self) -> bool {
        self.motion.continues()
    }

    /// The nets the analog side reads and the bytes the held commits will give them, in the order
    /// of each net's first commit: what the solve that arrives at the next time point reads (§15 S2). The commits to one
    /// net are laid over it in the order the queue applies them in (§12.1.2), whatever order they were made in.
    /// `store` holds the nets as the settle phase left them. A commit to a net the host forces lands under the force, so
    /// it is not one of them.
    pub(crate) fn boundary(&self, specs: &[crate::net::DigitalNetSpec], store: &Store) -> Vec<(DigitalNetId, Vec<u8>)> {
        let mut nets: Vec<(DigitalNetId, Vec<u8>)> = Vec::new();
        let mut commits: Vec<(usize, &Pending)> = Vec::new();
        for pending in self.held.iter().map(|held| &held.pending) {
            let net = pending.net;
            if !specs[net.0 as usize].analog_reads || store.under_force(net, pending.element).is_some() {
                continue;
            }
            let at = nets.iter().position(|(n, _)| *n == net).unwrap_or(nets.len());
            if at == nets.len() {
                nets.push((net, store.analog_value(net, &specs[net.0 as usize])));
            }
            commits.push((at, pending));
        }
        commits.sort_by_key(|(_, pending)| pending.application_order());
        for (at, pending) in commits {
            let spec = &specs[pending.net.0 as usize];
            let offset = u64::from(pending.offset) + pending.element.map_or(0, |element| element * u64::from(spec.size));
            store.patch_analog(pending.net, spec, offset, &pending.bytes, &mut nets[at].1);
        }
        nets
    }
}

#[cfg(test)]
mod tests {
    use super::SettleCommits;
    use crate::commit_bytes::CommitBytes;
    use crate::net::{DigitalNetId, DigitalNetSpec};
    use crate::queue::{Pending, PendingKind, Queue, QueueWriter};
    use crate::store::Store;
    use crate::tick::DigitalTick;

    /// Commits of one byte to one net that the analog side reads, made in the settle phase of instant 0.
    struct SettledByte;

    impl SettledByte {
        /// The net.
        const NET: DigitalNetId = DigitalNetId(0);

        /// The commit of `value` that reaction `reaction` made through its statement `statement` as the call `call`.
        fn commit(value: u8, reaction: u32, statement: u32, call: u32) -> Pending {
            Pending {
                kind: PendingKind::Commit,
                net: Self::NET,
                element: None,
                offset: 0,
                bytes: CommitBytes::copied(&[value]),
                writer: QueueWriter::Reaction { instance: 0, reaction },
                statement,
                made: (DigitalTick(0), 0),
                call,
                due: (DigitalTick(0), 0),
                tangent: None,
            }
        }

        /// What the next solve reads of the net, and what the net's last commit leaves once `commits`, held in this
        /// order, land.
        fn read_and_landed(commits: Vec<Pending>) -> (u8, u8) {
            let specs = [DigitalNetSpec { analog_reads: true, ..DigitalNetSpec::discrete("x", 1, 1) }];
            let store = Store::new(&specs);
            let mut settled = SettleCommits::default();
            commits.into_iter().for_each(|commit| settled.hold(commit, false));
            let boundary = settled.boundary(&specs, &store);
            assert_eq!(boundary.len(), 1, "one net");
            let mut queue = Queue::new();
            settled.land(DigitalTick(5), &mut queue);
            let due = queue.take_due((DigitalTick(5), 0));
            (boundary[0].1[0], due.last().map_or(0, |last| last.bytes[0]))
        }
    }

    #[test]
    fn the_next_solve_reads_what_the_held_commits_leave() {
        // a loop runs statement 1, then statement 0: statement 1 is later in source, so its 2 is the value (§12.1.2)
        assert_eq!(SettledByte::read_and_landed(vec![SettledByte::commit(2, 0, 1, 1), SettledByte::commit(1, 0, 0, 2)]), (2, 2));
        // two reactions: the later one wins, though it commits through an earlier statement
        assert_eq!(SettledByte::read_and_landed(vec![SettledByte::commit(1, 0, 1, 1), SettledByte::commit(2, 1, 0, 2)]), (2, 2));
        // one statement run twice: the later run wins
        assert_eq!(SettledByte::read_and_landed(vec![SettledByte::commit(1, 0, 0, 1), SettledByte::commit(2, 0, 0, 2)]), (2, 2));
    }
}
