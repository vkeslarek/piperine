//! What a value depends on, for the written partials ([`Dependence`]): the lanes of each of its float parts. A lane is one
//! column of the code being written: a read of the body in the body, and in a function one of the columns its caller passes a
//! tangent for.

use std::collections::BTreeSet;

/// The lanes the float parts of a value depend on. A struct and a tuple are followed field by field; an array, an enum and
/// what is read out of them have one set for all their parts.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Dependence {
    /// No part depends on any lane.
    #[default]
    Still,
    /// Every float part depends on these lanes, never none.
    Whole(BTreeSet<u32>),
    /// The fields of a struct or a tuple, one by one.
    Parts(Vec<Dependence>),
}

impl Dependence {
    /// Every float part depending on `lanes`.
    pub(crate) fn whole(lanes: BTreeSet<u32>) -> Self {
        if lanes.is_empty() { Dependence::Still } else { Dependence::Whole(lanes) }
    }

    /// The lanes some part depends on.
    pub(crate) fn lanes(&self) -> BTreeSet<u32> {
        match self {
            Dependence::Still => BTreeSet::new(),
            Dependence::Whole(lanes) => lanes.clone(),
            Dependence::Parts(parts) => parts.iter().flat_map(Dependence::lanes).collect(),
        }
    }

    /// Whether no part depends on a lane.
    pub(crate) fn is_still(&self) -> bool {
        match self {
            Dependence::Still => true,
            Dependence::Whole(_) => false,
            Dependence::Parts(parts) => parts.iter().all(Dependence::is_still),
        }
    }

    /// What field `index` depends on.
    pub(crate) fn part(&self, index: u32) -> Dependence {
        match self {
            Dependence::Parts(parts) => parts.get(index as usize).cloned().unwrap_or_default(),
            other => other.clone(),
        }
    }

    /// What the part at `path` depends on, a step `None` being an element of an array.
    pub(crate) fn at(&self, path: &[Option<u32>]) -> Dependence {
        match path.split_first() {
            None => self.clone(),
            Some((Some(field), rest)) => self.part(*field).at(rest),
            Some((None, _)) => Dependence::whole(self.lanes()),
        }
    }

    /// Adds what `other` depends on.
    pub(crate) fn join(&mut self, other: &Dependence) {
        match (&mut *self, other) {
            (_, Dependence::Still) => {}
            (Dependence::Still, _) => *self = other.clone(),
            (Dependence::Whole(lanes), Dependence::Whole(more)) => lanes.extend(more.iter().copied()),
            (Dependence::Parts(parts), Dependence::Parts(more)) => {
                if parts.len() < more.len() {
                    parts.resize(more.len(), Dependence::Still);
                }
                for (part, more) in parts.iter_mut().zip(more) {
                    part.join(more);
                }
            }
            (Dependence::Parts(parts), Dependence::Whole(_)) => parts.iter_mut().for_each(|part| part.join(other)),
            (Dependence::Whole(_), Dependence::Parts(_)) => {
                let mut joined = other.clone();
                joined.join(self);
                *self = joined;
            }
        }
    }

    /// Adds `value` to the part at `path`; a part of an array, or of a value not followed field by field, adds to the whole.
    pub(crate) fn join_at(&mut self, path: &[Option<u32>], value: &Dependence) {
        let Some((step, rest)) = path.split_first() else { return self.join(value) };
        let Some(field) = step else { return self.join(&Dependence::whole(value.lanes())) };
        if value.is_still() {
            return;
        }
        let field = *field as usize;
        match self {
            Dependence::Whole(_) => self.join(&Dependence::whole(value.lanes())),
            Dependence::Still => {
                let mut parts = vec![Dependence::Still; field + 1];
                parts[field].join_at(rest, value);
                *self = Dependence::Parts(parts);
            }
            Dependence::Parts(parts) => {
                if parts.len() <= field {
                    parts.resize(field + 1, Dependence::Still);
                }
                parts[field].join_at(rest, value);
            }
        }
    }

    /// The same parts with every lane `lane` renamed `rename(lane)`.
    pub(crate) fn renamed(&self, rename: &impl Fn(u32) -> u32) -> Dependence {
        match self {
            Dependence::Still => Dependence::Still,
            Dependence::Whole(lanes) => Dependence::whole(lanes.iter().map(|lane| rename(*lane)).collect()),
            Dependence::Parts(parts) => Dependence::Parts(parts.iter().map(|part| part.renamed(rename)).collect()),
        }
    }
}

/// The arguments of one call as their callee sees them: its lanes are numbered by first use, so calls whose arguments depend
/// on different columns in the same pattern share one function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LanePattern {
    /// What each argument depends on, in the callee's lanes.
    pub(crate) arguments: Vec<Dependence>,
    /// The caller's lane of each lane of the callee.
    pub(crate) callers: Vec<u32>,
}

impl LanePattern {
    /// The pattern of the arguments that depend on `arguments` in the caller's lanes.
    pub(crate) fn of(arguments: &[Dependence]) -> Self {
        let mut callers: Vec<u32> = Vec::new();
        for argument in arguments {
            Self::first_uses(argument, &mut callers);
        }
        let arguments = arguments.iter().map(|argument| argument.renamed(&|lane| callers.iter().position(|of| *of == lane).map_or(lane, |at| at as u32))).collect();
        LanePattern { arguments, callers }
    }

    /// Whether no argument depends on a lane.
    pub(crate) fn is_still(&self) -> bool {
        self.callers.is_empty()
    }

    /// Adds to `met` the lanes of `dependence` it does not hold, in the order of its parts.
    fn first_uses(dependence: &Dependence, met: &mut Vec<u32>) {
        match dependence {
            Dependence::Still => {}
            Dependence::Whole(lanes) => {
                for lane in lanes {
                    if !met.contains(lane) {
                        met.push(*lane);
                    }
                }
            }
            Dependence::Parts(parts) => parts.iter().for_each(|part| Self::first_uses(part, met)),
        }
    }
}
