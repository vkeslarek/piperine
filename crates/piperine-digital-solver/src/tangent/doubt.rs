//! How long a doubt lasts. A net is in doubt when its whole value may be another one after any move of a param. A commit ends that
//! only when it certainly lands after every commit that may have been made; when that is not known, nothing ends it, so that what
//! has no derivative is lost and never taken for a derivative of 0.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::tick::DigitalTick;

use super::{CarrierTangents, TangentCause};

/// What ends a doubt over a net.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DoubtSpan {
    /// The next commit: the one that left it lands there whatever the param does, and only what it holds has no derivative.
    Replaced,
    /// A commit made after this tick: every commit that may have been made lands before those.
    Through(DigitalTick),
    /// No commit: one that may have been made has a delay nobody knows, and may land after any other.
    Unknown,
}

/// Why the value of a net may be another one, and what ends that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Doubt {
    /// Why.
    pub(crate) cause: TangentCause,
    /// What ends it.
    pub(crate) span: DoubtSpan,
}

impl Doubt {
    /// Whether the net may have been written at another moment too, and not only hold what has no derivative.
    pub(crate) fn is_of_the_commit(self) -> bool {
        self.span != DoubtSpan::Replaced
    }

    /// Whether a write of the whole net ends it: a commit made at tick `made`, or a definition (`None`), which gives the net anew from
    /// what it reads.
    pub(crate) fn ends_with(self, made: Option<DigitalTick>) -> bool {
        match (self.span, made) {
            (DoubtSpan::Replaced, _) | (_, None) => true,
            (DoubtSpan::Through(last), Some(made)) => made > last,
            (DoubtSpan::Unknown, Some(_)) => false,
        }
    }

    /// Both doubts over one net: the one that lasts longer, `newer` when they last alike.
    pub(crate) fn joined(older: Option<Doubt>, newer: Option<Doubt>) -> Option<Doubt> {
        match (older, newer) {
            (Some(older), Some(newer)) if older.span > newer.span => Some(older),
            (_, Some(newer)) => Some(newer),
            (older, None) => older,
        }
    }
}

/// A change of a net, or a firing of an event, that did not happen and may after any move of a param.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MissedChange {
    /// Why; `None` for a net given the bytes it had, where the cause is that of what reads the change.
    pub(crate) cause: Option<TangentCause>,
    /// How long it may still happen: through a tick, or for ever.
    pub(crate) span: DoubtSpan,
}

impl MissedChange {
    /// Whether it may happen at tick `at`.
    pub(crate) fn may_be_at(self, at: DigitalTick) -> bool {
        match self.span {
            DoubtSpan::Replaced => false,
            DoubtSpan::Through(last) => at <= last,
            DoubtSpan::Unknown => true,
        }
    }
}

/// A statement of a reaction whose commits have no delay, in any call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImmediateStatement {
    /// The position of the instance in the plan.
    pub instance: u32,
    /// The reaction's index in the instance's shape.
    pub reaction: u32,
    /// The statement's index in the reaction's writes.
    pub statement: u32,
}

impl CarrierTangents {
    /// The tangents of a design whose statements `statements` never delay a commit, which the owner knows from the compiler of the
    /// device: no shape says it. Of any other statement a commit that may have been made may land after any other, and leaves its net
    /// with no derivative to the end of the run.
    pub fn with_immediate(mut self, statements: impl IntoIterator<Item = ImmediateStatement>) -> CarrierTangents {
        self.state.immediate = Arc::new(statements.into_iter().collect::<BTreeSet<_>>());
        self
    }

    /// How long a commit that `statement` may have made at tick `made` may still land.
    pub(super) fn span_of(&self, statement: ImmediateStatement, made: DigitalTick) -> DoubtSpan {
        if self.state.immediate.contains(&statement) { DoubtSpan::Through(made) } else { DoubtSpan::Unknown }
    }
}
