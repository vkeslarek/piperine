//! The tangents of one commit: of each real it writes and of the time it is due at (LRM §23.3 rules 4a and 4d). They lie in the
//! commit itself, so they are transported, cancelled, journaled and put back with it.

use super::doubt::Doubt;
use super::{RealTangent, TangentCause};

/// How one commit moves with every param of a request.
#[derive(Clone, Debug, PartialEq)]
pub struct CommitTangents {
    /// By param: how its due time moves; `None` for a commit that moves with whichever instant it lands in.
    times: Option<Vec<RealTangent>>,
    /// The reals that move, each by param and by its byte in the value or in the element.
    leaves: Vec<(usize, u32, RealTangent)>,
    /// The params under which the commit itself may not exist, or not be this one, and why.
    uncertain: Vec<(usize, Doubt)>,
}

impl CommitTangents {
    /// A commit whose time moves as `times` says, by param, and no real of which moves; `None` for one that moves with the
    /// instant it lands in (a settle commit, the host's).
    pub(crate) fn at(times: Option<Vec<RealTangent>>) -> CommitTangents {
        CommitTangents { times, leaves: Vec::new(), uncertain: Vec::new() }
    }

    /// Adds the real at byte `leaf`, which moves by `tangent` with param `param`.
    pub(crate) fn carry(&mut self, param: usize, leaf: u32, tangent: RealTangent) {
        if !tangent.is_zero() {
            self.leaves.push((param, leaf, tangent));
        }
    }

    /// Says that a move of param `param` may leave no such commit, or another in its place: `doubt`.
    pub(crate) fn doubt(&mut self, param: usize, doubt: Doubt) {
        self.uncertain.push((param, doubt));
    }

    /// How its due time moves with param `param`; `None` for a commit that moves with the instant it lands in.
    pub(crate) fn time(&self, param: usize) -> Option<RealTangent> {
        self.times.as_ref().map(|times| times.get(param).copied().unwrap_or(RealTangent::Known(0.0)))
    }

    /// The reals that move with param `param`, by byte.
    pub(crate) fn leaves(&self, param: usize) -> impl Iterator<Item = (u32, RealTangent)> + '_ {
        self.leaves.iter().filter(move |(of, ..)| *of == param).map(|(_, leaf, tangent)| (*leaf, *tangent))
    }

    /// Why a move of param `param` may leave no such commit; `None` when it does not.
    pub(crate) fn cause(&self, param: usize) -> Option<TangentCause> {
        self.doubt_of(param).map(|doubt| doubt.cause)
    }

    /// The doubt it leaves over what it writes, with respect to param `param`.
    pub(crate) fn doubt_of(&self, param: usize) -> Option<Doubt> {
        self.uncertain.iter().find(|(of, _)| *of == param).map(|(_, doubt)| *doubt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::DigitalNetId;
    use crate::queue::{Pending, PendingKind, Queue, QueueWriter};
    use crate::tick::DigitalTick;

    /// Commits of one real to net 0 by one statement of one reaction.
    struct RealCommits;

    impl RealCommits {
        /// The commit due at tick `due` whose value moves by `value` and whose time moves by `time`.
        fn due_at(due: i64, value: f64, time: f64) -> Pending {
            let mut tangents = CommitTangents::at(Some(vec![RealTangent::Known(time)]));
            tangents.carry(0, 0, RealTangent::Known(value));
            Pending {
                kind: PendingKind::Commit,
                net: DigitalNetId(0),
                element: None,
                offset: 0,
                bytes: 1.0f64.to_le_bytes().to_vec().into(),
                writer: QueueWriter::Reaction { instance: 0, reaction: 0 },
                statement: 0,
                made: (DigitalTick(0), 0),
                call: 0,
                due: (DigitalTick(due), 0),
                tangent: Some(Box::new(tangents)),
            }
        }

        /// The derivatives of value and time of each commit due at tick `due`.
        fn tangents(queue: &Queue, due: i64) -> Vec<(Vec<(u32, RealTangent)>, Option<RealTangent>)> {
            let of = |pending: &Pending| pending.tangent.as_ref().map(|tangents| (tangents.leaves(0).collect(), tangents.time(0)));
            queue.due_at((DigitalTick(due), 0)).filter_map(of).collect()
        }
    }

    #[test]
    fn a_replaced_commit_leaves_no_tangent() {
        let mut queue = Queue::new();
        queue.push(RealCommits::due_at(10, 2.0, 3.0), true);
        queue.push(RealCommits::due_at(20, 5.0, 7.0), true);
        assert!(RealCommits::tangents(&queue, 10).is_empty(), "the replaced commit is gone, and its tangents with it");
        assert_eq!(RealCommits::tangents(&queue, 20), [(vec![(0, RealTangent::Known(5.0))], Some(RealTangent::Known(7.0)))]);
    }

    #[test]
    fn a_rewind_gives_a_pending_commit_its_tangents_back() {
        let mut queue = Queue::new();
        queue.push(RealCommits::due_at(10, 2.0, 3.0), true);
        let before = RealCommits::tangents(&queue, 10);
        let mark = queue.mark();
        queue.push(RealCommits::due_at(20, 5.0, 7.0), true);
        queue.rewind(&mark);
        queue.release(mark);
        assert_eq!(RealCommits::tangents(&queue, 10), before, "the replaced commit is back as it was");
        assert!(RealCommits::tangents(&queue, 20).is_empty());
        let mark = queue.mark();
        assert_eq!(queue.take_due((DigitalTick(10), 0)).len(), 1);
        queue.rewind(&mark);
        queue.release(mark);
        assert_eq!(RealCommits::tangents(&queue, 10), before, "so is one that was taken");
    }
}
