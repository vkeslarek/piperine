//! [`ReadFlow`]: which reads of a body a value follows, and in which of four ways. Only the first way has a derivative that
//! is carried; the others are kept apart because each has its own answer: a value lost in the levels of a float is refused by name, one
//! that ends in an integer or a logic value and one that only selects are a true 0.

use super::ParamWay;

/// Reads of one body, one bit each; the table that numbers them is [`super::walk::SourceTable`].
#[derive(Clone, Debug, Default)]
pub(super) struct SourceBits {
    /// The bits, 64 to a word; a word that is not there is 0.
    words: Vec<u64>,
}

impl SourceBits {
    /// The set of read `index` alone.
    pub(super) fn one(index: usize) -> SourceBits {
        let mut bits = SourceBits { words: vec![0; index / 64 + 1] };
        bits.words[index / 64] |= 1 << (index % 64);
        bits
    }

    /// Whether the set holds read `index`.
    pub(super) fn contains(&self, index: usize) -> bool {
        self.words.get(index / 64).is_some_and(|word| word >> (index % 64) & 1 == 1)
    }

    /// The reads the set holds, in order.
    pub(super) fn members(&self) -> impl Iterator<Item = usize> {
        let words = self.words.clone();
        words.into_iter().enumerate().filter(|(_, word)| *word != 0).flat_map(|(at, word)| (0..64).filter(move |bit| word >> bit & 1 == 1).map(move |bit| at * 64 + bit))
    }

    /// Whether the set holds a read numbered `first` or more.
    pub(super) fn holds_from(&self, first: usize) -> bool {
        let Some((word, later)) = self.words.get(first / 64..).and_then(<[u64]>::split_first) else { return false };
        word >> (first % 64) != 0 || later.iter().any(|word| *word != 0)
    }

    /// Adds `other`; whether that added anything.
    pub(super) fn join(&mut self, other: &SourceBits) -> bool {
        if self.words.len() < other.words.len() {
            self.words.resize(other.words.len(), 0);
        }
        let mut grew = false;
        for (word, more) in self.words.iter_mut().zip(&other.words) {
            grew |= more & !*word != 0;
            *word |= more;
        }
        grew
    }

    /// The words with no trailing 0: two sets are equal when these are.
    fn held(&self) -> &[u64] {
        let length = self.words.iter().rposition(|word| *word != 0).map_or(0, |last| last + 1);
        &self.words[..length]
    }
}

impl PartialEq for SourceBits {
    fn eq(&self, other: &SourceBits) -> bool {
        self.held() == other.held()
    }
}

impl Eq for SourceBits {}

impl std::hash::Hash for SourceBits {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.held().hash(state);
    }
}

impl SourceBits {
    /// The reads in both sets.
    pub(super) fn common(&self, other: &SourceBits) -> SourceBits {
        SourceBits { words: self.words.iter().zip(&other.words).map(|(one, two)| one & two).collect() }
    }
}

/// What a value of a type can carry of a derivative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CarriedKind {
    /// It holds an `f64`: a tangent passes.
    Real,
    /// It holds a float of another width and no `f64`: a tangent passes, and the value moves in steps, which a difference reads.
    OtherFloat,
    /// It holds no float: its derivative is 0.
    Discrete,
}

/// The reads a value follows. One read may be in more than one of the sets.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct ReadFlow {
    /// The reads whose tangent reaches the value: every step from the read to here is a float (§14.2.3).
    pub(super) carried: SourceBits,
    /// The reads that reach the value through the levels of a float or by the value they had before: they move it, and nothing carries how
    /// much.
    pub(super) lost: SourceBits,
    /// Those of `carried` and `lost` that reach the value through a float of another width: the value moves with them in steps, so no
    /// difference of the code says by how much, and only a tangent does.
    pub(super) rounded: SourceBits,
    /// The reads that reach it through an integer or a logic value.
    pub(super) discrete: SourceBits,
    /// The reads that only choose it: a condition, an index, the count of a loop.
    pub(super) selecting: SourceBits,
    /// The function values the value may be or hold, by their number in [`super::callables::CallableTable`]: no reads.
    pub(super) callables: SourceBits,
}

impl ReadFlow {
    /// The flow of the read `index`, itself.
    pub(super) fn read(index: usize) -> ReadFlow {
        ReadFlow { carried: SourceBits::one(index), ..ReadFlow::default() }
    }

    /// A value `chosen` decides and nothing else reaches.
    pub(super) fn chosen_by(chosen: SourceBits) -> ReadFlow {
        ReadFlow { selecting: chosen, ..ReadFlow::default() }
    }

    /// The function value `number`, which follows nothing until it is called.
    pub(super) fn function_value(number: usize) -> ReadFlow {
        ReadFlow { callables: SourceBits::one(number), ..ReadFlow::default() }
    }

    /// Adds what `other` follows; whether that added anything.
    pub(super) fn join(&mut self, other: &ReadFlow) -> bool {
        let grew = [self.carried.join(&other.carried), self.lost.join(&other.lost), self.rounded.join(&other.rounded), self.discrete.join(&other.discrete), self.selecting.join(&other.selecting), self.callables.join(&other.callables)];
        grew.contains(&true)
    }

    /// The reads that reach the value by themselves, in any way but by choosing it.
    pub(super) fn reaching(&self) -> SourceBits {
        let mut all = self.carried.clone();
        all.join(&self.lost);
        all.join(&self.discrete);
        all
    }

    /// Every read, in whatever way.
    pub(super) fn all(&self) -> SourceBits {
        let mut all = self.reaching();
        all.join(&self.selecting);
        all
    }

    /// The same value held as a type of `kind`.
    pub(super) fn held_as(mut self, kind: CarriedKind) -> ReadFlow {
        match kind {
            CarriedKind::Real => {}
            CarriedKind::OtherFloat => {
                self.rounded.join(&self.carried);
                self.rounded.join(&self.lost);
            }
            CarriedKind::Discrete => {
                self.discrete.join(&std::mem::take(&mut self.carried));
                self.discrete.join(&std::mem::take(&mut self.lost));
                self.rounded = SourceBits::default();
            }
        }
        self
    }

    /// The value as an argument of code that is not known, which may do anything with it: no tangent passes, and a difference may read steps.
    pub(super) fn given_to_unknown_code(self) -> ReadFlow {
        let mut value = self.held_as(CarriedKind::OtherFloat);
        value.lost.join(&std::mem::take(&mut value.carried));
        value
    }

    /// The levels of the value read as a value of `kind`: the bits of a float are no function a tangent follows, and an integer
    /// that holds them gives the float back, so what a float is made of from levels is lost, not discrete. What only chose them is lost
    /// too: an integer is put together from the levels of a float by a choice for each.
    pub(super) fn levels_as(mut self, kind: CarriedKind) -> ReadFlow {
        match kind {
            CarriedKind::Discrete => self.held_as(kind),
            CarriedKind::Real | CarriedKind::OtherFloat => {
                self.lost = self.all();
                (self.carried, self.discrete) = (SourceBits::default(), SourceBits::default());
                if kind == CarriedKind::OtherFloat {
                    // the integer between forgot that its levels were those of a rounded value; an `f64` keeps every digit
                    self.rounded.join(&self.lost);
                }
                self
            }
        }
    }

    /// The ways of the param `index`, which this value follows, through a param that has this value and the ways `given`.
    pub(super) fn way_through(&self, index: usize, given: ParamWay) -> ParamWay {
        let used = given.reaches || given.selects;
        ParamWay {
            reaches: given.reaches && (self.carried.contains(index) || self.lost.contains(index)),
            selects: (used && self.selecting.contains(index)) || (given.selects && self.all().contains(index)),
            starts: given.starts && self.all().contains(index),
        }
    }
}
