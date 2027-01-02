//! What a value depends on, for the written partials ([`LaneDependence`]): the lanes of each of its float parts. A lane is one
//! column of the code being written: a read of the body in the body, and in a function one of the columns its caller passes a
//! tangent for.


/// A set of lanes, as bits: the analysis copies and unites one at every expression it walks, so a set of the first 128
/// lanes allocates nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Lanes {
    /// Lanes 0 to 127.
    low: u128,
    /// The lanes from 128 on, 64 a word, the last word never 0.
    high: Vec<u64>,
}

impl Lanes {
    /// Adds `lane`.
    pub(crate) fn insert(&mut self, lane: u32) {
        let Some(beyond) = lane.checked_sub(128) else {
            self.low |= 1 << lane;
            return;
        };
        let word = (beyond / 64) as usize;
        if self.high.len() <= word {
            self.high.resize(word + 1, 0);
        }
        self.high[word] |= 1 << (beyond % 64);
    }

    /// Adds every lane of `other`.
    pub(crate) fn add(&mut self, other: &Lanes) {
        self.low |= other.low;
        if self.high.len() < other.high.len() {
            self.high.resize(other.high.len(), 0);
        }
        for (word, more) in self.high.iter_mut().zip(&other.high) {
            *word |= more;
        }
    }

    /// Whether `lane` is one.
    pub(crate) fn contains(&self, lane: u32) -> bool {
        match lane.checked_sub(128) {
            None => self.low & (1 << lane) != 0,
            Some(beyond) => self.high.get((beyond / 64) as usize).is_some_and(|word| word & (1 << (beyond % 64)) != 0),
        }
    }

    /// Whether every lane is one of `other`.
    pub(crate) fn is_within(&self, other: &Lanes) -> bool {
        self.low & !other.low == 0 && self.high.len() <= other.high.len() && self.high.iter().zip(&other.high).all(|(own, others)| own & !others == 0)
    }

    /// Whether there is none.
    pub(crate) fn is_empty(&self) -> bool {
        self.low == 0 && self.high.is_empty()
    }

    /// The lanes, in order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = u32> + '_ {
        let low = (0..128 - self.low.leading_zeros()).filter(|lane| self.low & (1 << lane) != 0);
        let high = self.high.iter().enumerate().flat_map(|(at, word)| (0..64u32).filter(move |bit| word & (1 << bit) != 0).map(move |bit| 128 + 64 * at as u32 + bit));
        low.chain(high)
    }
}

impl IntoIterator for Lanes {
    type Item = u32;
    type IntoIter = std::vec::IntoIter<u32>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter().collect::<Vec<_>>().into_iter()
    }
}

impl FromIterator<u32> for Lanes {
    fn from_iter<I: IntoIterator<Item = u32>>(lanes: I) -> Self {
        let mut set = Lanes::default();
        for lane in lanes {
            set.insert(lane);
        }
        set
    }
}

/// The lanes the float parts of a value depend on. A struct and a tuple are followed field by field; an array, an enum and
/// what is read out of them have one set for all their parts.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum LaneDependence {
    /// No part depends on any lane.
    #[default]
    Still,
    /// Every float part depends on these lanes, never none.
    Whole(Lanes),
    /// The fields of a struct or a tuple, one by one.
    Parts(Vec<LaneDependence>),
}

impl LaneDependence {
    /// Every float part depending on `lanes`.
    pub(crate) fn whole(lanes: Lanes) -> Self {
        if lanes.is_empty() { LaneDependence::Still } else { LaneDependence::Whole(lanes) }
    }

    /// The lanes some part depends on.
    pub(crate) fn lanes(&self) -> Lanes {
        match self {
            LaneDependence::Still => Lanes::default(),
            LaneDependence::Whole(lanes) => lanes.clone(),
            LaneDependence::Parts(parts) => parts.iter().fold(Lanes::default(), |mut lanes, part| {
                lanes.add(&part.lanes());
                lanes
            }),
        }
    }

    /// Whether no part depends on a lane.
    pub(crate) fn is_still(&self) -> bool {
        match self {
            LaneDependence::Still => true,
            LaneDependence::Whole(_) => false,
            LaneDependence::Parts(parts) => parts.iter().all(LaneDependence::is_still),
        }
    }

    /// What field `index` depends on.
    pub(crate) fn part(&self, index: u32) -> LaneDependence {
        match self {
            LaneDependence::Parts(parts) => parts.get(index as usize).cloned().unwrap_or_default(),
            other => other.clone(),
        }
    }

    /// What the part at `path` depends on, a step `None` being an element of an array.
    pub(crate) fn at(&self, path: &[Option<u32>]) -> LaneDependence {
        match path.split_first() {
            None => self.clone(),
            Some((Some(field), rest)) => self.part(*field).at(rest),
            Some((None, _)) => LaneDependence::whole(self.lanes()),
        }
    }

    /// Adds what `other` depends on.
    pub(crate) fn join(&mut self, other: &LaneDependence) {
        match (&mut *self, other) {
            (_, LaneDependence::Still) => {}
            (LaneDependence::Still, _) => *self = other.clone(),
            (LaneDependence::Whole(lanes), LaneDependence::Whole(more)) => lanes.add(more),
            (LaneDependence::Parts(parts), LaneDependence::Parts(more)) => {
                if parts.len() < more.len() {
                    parts.resize(more.len(), LaneDependence::Still);
                }
                for (part, more) in parts.iter_mut().zip(more) {
                    part.join(more);
                }
            }
            (LaneDependence::Parts(parts), LaneDependence::Whole(_)) => parts.iter_mut().for_each(|part| part.join(other)),
            (LaneDependence::Whole(_), LaneDependence::Parts(_)) => {
                let mut joined = other.clone();
                joined.join(self);
                *self = joined;
            }
        }
    }

    /// Adds `value` to the part at `path`; a part of an array, or of a value not followed field by field, adds to the whole.
    /// Whether it added one.
    pub(crate) fn join_at(&mut self, path: &[Option<u32>], value: &LaneDependence) -> bool {
        // the part held already takes `value` in: nothing to add, nothing copied
        if value.is_still() || self.at(path).covers(value) {
            return false;
        }
        self.add_at(path, value);
        true
    }

    /// Whether every part of `value` depends on no lane this value does not.
    fn covers(&self, value: &LaneDependence) -> bool {
        match (self, value) {
            (_, LaneDependence::Still) => true,
            (LaneDependence::Parts(parts), LaneDependence::Parts(more)) => more.iter().enumerate().all(|(at, more)| parts.get(at).unwrap_or(&LaneDependence::Still).covers(more)),
            (LaneDependence::Parts(parts), LaneDependence::Whole(_)) => !parts.is_empty() && parts.iter().all(|part| part.covers(value)),
            (LaneDependence::Whole(lanes), value) => value.lanes().is_within(lanes),
            (LaneDependence::Still, value) => value.is_still(),
        }
    }

    /// [`Self::join_at`], for a value that adds.
    fn add_at(&mut self, path: &[Option<u32>], value: &LaneDependence) {
        let Some((step, rest)) = path.split_first() else { return self.join(value) };
        let Some(field) = step else { return self.join(&LaneDependence::whole(value.lanes())) };
        let field = *field as usize;
        match self {
            LaneDependence::Whole(_) => self.join(&LaneDependence::whole(value.lanes())),
            LaneDependence::Still => {
                let mut parts = vec![LaneDependence::Still; field + 1];
                parts[field].add_at(rest, value);
                *self = LaneDependence::Parts(parts);
            }
            LaneDependence::Parts(parts) => {
                if parts.len() <= field {
                    parts.resize(field + 1, LaneDependence::Still);
                }
                parts[field].add_at(rest, value);
            }
        }
    }

    /// The same parts with every lane `lane` renamed `rename(lane)`.
    pub(crate) fn renamed(&self, rename: &impl Fn(u32) -> u32) -> LaneDependence {
        match self {
            LaneDependence::Still => LaneDependence::Still,
            LaneDependence::Whole(lanes) => LaneDependence::whole(lanes.iter().map(rename).collect()),
            LaneDependence::Parts(parts) => LaneDependence::Parts(parts.iter().map(|part| part.renamed(rename)).collect()),
        }
    }
}

/// The arguments of one call as their callee sees them: its lanes are numbered by first use, so calls whose arguments depend
/// on different columns in the same pattern share one function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LanePattern {
    /// What each argument depends on, in the callee's lanes.
    pub(crate) arguments: Vec<LaneDependence>,
    /// The caller's lane of each lane of the callee.
    pub(crate) callers: Vec<u32>,
}

impl LanePattern {
    /// The pattern of the arguments that depend on `arguments` in the caller's lanes.
    pub(crate) fn of(arguments: &[LaneDependence]) -> Self {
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
    fn first_uses(dependence: &LaneDependence, met: &mut Vec<u32>) {
        match dependence {
            LaneDependence::Still => {}
            LaneDependence::Whole(lanes) => {
                for lane in lanes.iter() {
                    if !met.contains(&lane) {
                        met.push(lane);
                    }
                }
            }
            LaneDependence::Parts(parts) => parts.iter().for_each(|part| Self::first_uses(part, met)),
        }
    }
}
