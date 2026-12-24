//! The tangents the nets hold, for one param: of what each net holds and of what it held before its last change, which `prev()`
//! reads.

use std::collections::BTreeMap;
use std::ops::Range;

use piperine_abi::difference::CentralDifference;

use crate::net::DigitalNetId;
use crate::tick::DigitalTick;

use super::doubt::{Doubt, MissedChange};
use super::leaves::RealPlace;
use super::{RealTangent, TangentCause};

/// The bytes one write gave a net.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WrittenPlace {
    /// The net.
    pub(crate) net: DigitalNetId,
    /// The element of an array net; `None` for a net of one carrier.
    pub(crate) element: Option<u64>,
    /// The bytes written, in the value or in the element.
    pub(crate) bytes: Range<u32>,
    /// Whether they are all of it: what the place held before is gone.
    pub(crate) whole: bool,
}

/// The derivatives of the values of the nets with respect to one param.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HeldReals {
    /// The reals that move. One that is not here does not.
    reals: BTreeMap<RealPlace, RealTangent>,
    /// The nets (or the elements of an array net) whose whole value may be another one after any move of the param, and why.
    /// `None` is a net of one carrier, or every element of an array net.
    uncertain: BTreeMap<(DigitalNetId, Option<u64>), Doubt>,
}

impl HeldReals {
    /// Gives the real at `place` the derivative `tangent`.
    pub(crate) fn set(&mut self, place: RealPlace, tangent: RealTangent) {
        if tangent.is_zero() {
            self.reals.remove(&place);
        } else {
            self.reals.insert(place, tangent);
        }
    }

    /// Why the value of `net`, or of its `element`, may be another one; `None` when it is not in doubt.
    pub(crate) fn cause(&self, net: DigitalNetId, element: Option<u64>) -> Option<TangentCause> {
        self.doubt_of(net, element).map(|doubt| doubt.cause)
    }

    /// The doubt over `net`, or over its `element`.
    pub(crate) fn doubt_of(&self, net: DigitalNetId, element: Option<u64>) -> Option<Doubt> {
        self.uncertain.get(&(net, element)).or_else(|| self.uncertain.get(&(net, None))).copied()
    }

    /// The doubt over `net`, or the longest over an element of it in `elements`; element 0 is all of a net of one carrier.
    pub(crate) fn doubt_within(&self, net: DigitalNetId, elements: &Range<u64>) -> Option<Doubt> {
        let last = elements.end.max(elements.start);
        let of_elements = self.uncertain.range((net, Some(elements.start))..(net, Some(last))).map(|(_, doubt)| Some(*doubt));
        of_elements.fold(self.uncertain.get(&(net, None)).copied(), Doubt::joined)
    }

    /// The derivative of the real at `place`.
    pub(crate) fn real(&self, place: RealPlace) -> RealTangent {
        match self.cause(place.net, Some(place.element)) {
            Some(cause) => RealTangent::Missing(cause),
            None => self.reals.get(&place).copied().unwrap_or(RealTangent::Known(0.0)),
        }
    }

    /// The reals of the elements `elements` of `net` that move, in order; element 0 of a net of one carrier.
    pub(crate) fn moving(&self, net: DigitalNetId, elements: Range<u64>) -> impl Iterator<Item = (RealPlace, RealTangent)> + '_ {
        let from = RealPlace { net, element: elements.start, leaf: 0 };
        let to = RealPlace { net, element: elements.end.max(elements.start), leaf: 0 };
        self.reals.range(from..to).map(|(place, tangent)| (*place, *tangent))
    }

    /// Writes `place` by a commit made at tick `made`, or by a definition (`None`): of its reals those of `leaves` move and no other
    /// does, and the value has the doubt `doubt` beside the one it had, unless the write ends that. Whether anything of it differs from
    /// before.
    pub(crate) fn write(&mut self, place: &WrittenPlace, leaves: impl Iterator<Item = (u32, RealTangent)>, (doubt, made): (Option<Doubt>, Option<DigitalTick>)) -> bool {
        let (net, element) = (place.net, place.element.unwrap_or(0));
        let from = RealPlace { net, element, leaf: place.bytes.start };
        let to = RealPlace { net, element, leaf: place.bytes.end };
        let before: Vec<(RealPlace, RealTangent)> = self.reals.range(from..to).map(|(place, tangent)| (*place, *tangent)).collect();
        for (real, _) in &before {
            self.reals.remove(real);
        }
        if doubt.is_none() {
            leaves.for_each(|(leaf, tangent)| self.set(RealPlace { net, element, leaf }, tangent));
        }
        let moved = !self.reals.range(from..to).map(|(place, tangent)| (*place, *tangent)).eq(before.iter().copied());
        self.settle_doubt(place, doubt, made) || moved
    }

    /// Leaves `place`, written as [`write`](Self::write) says, with the doubt that lasts of the one it had and `doubt`. Whether that
    /// differs from before.
    fn settle_doubt(&mut self, place: &WrittenPlace, doubt: Option<Doubt>, made: Option<DigitalTick>) -> bool {
        let key = (place.net, place.element);
        let before = self.uncertain.get(&key).copied();
        let kept = before.filter(|before| !(place.whole && before.ends_with(made)));
        let after = Doubt::joined(kept, doubt);
        self.put_doubt(key, after);
        after != before
    }

    /// Leaves the place `key` with the doubt `doubt` and no other.
    pub(crate) fn put_doubt(&mut self, key: (DigitalNetId, Option<u64>), doubt: Option<Doubt>) {
        match doubt {
            Some(doubt) => self.uncertain.insert(key, doubt),
            None => self.uncertain.remove(&key),
        };
    }

    /// Puts the whole of `net` in the doubt `doubt`, unless it is in one that lasts as long. Whether it was not.
    pub(crate) fn doubt(&mut self, net: DigitalNetId, doubt: Doubt) -> bool {
        if self.uncertain.get(&(net, None)).is_some_and(|before| before.span >= doubt.span) {
            return false;
        }
        self.uncertain.insert((net, None), doubt);
        true
    }

    /// Takes what `from` holds of `net`, or of its `element`, a doubt over the whole net included.
    pub(crate) fn copy(&mut self, from: &HeldReals, net: DigitalNetId, element: Option<u64>) {
        let elements = element.map_or(0..1, |element| element..element + 1);
        let old: Vec<RealPlace> = self.moving(net, elements.clone()).map(|(place, _)| place).collect();
        for place in old {
            self.reals.remove(&place);
        }
        self.reals.extend(from.moving(net, elements));
        self.put_doubt((net, element), from.doubt_of(net, element));
    }
}

/// The derivatives the nets hold with respect to one param.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ParamTangents {
    /// Of what each net holds.
    pub(crate) now: HeldReals,
    /// Of what it held before its last change.
    pub(crate) previous: HeldReals,
    /// The nets (or the elements of an array net) that may have changed since where they did not, and the events that may have fired.
    pub(crate) missed: BTreeMap<(DigitalNetId, Option<u64>), MissedChange>,
}

impl ParamTangents {
    /// Before `net`, or its `element`, takes another value: what it holds is what it held before, and it does change.
    pub(crate) fn keep_previous(&mut self, net: DigitalNetId, element: Option<u64>) {
        self.previous.copy(&self.now, net, element);
        self.missed.remove(&(net, element));
    }

    /// Notes that the net, its element or the event `key` may have changed or fired where it did not: `change`, or the one noted before when
    /// that may happen for longer.
    pub(crate) fn miss(&mut self, key: (DigitalNetId, Option<u64>), change: MissedChange) {
        let noted = self.missed.entry(key).or_insert(change);
        if noted.span <= change.span {
            *noted = change;
        }
    }

    /// The changes of `net`, or of its elements `elements`, that did not happen and may.
    pub(crate) fn missed_within(&self, net: DigitalNetId, elements: &Range<u64>) -> impl Iterator<Item = MissedChange> + '_ {
        let whole = self.missed.get(&(net, None));
        whole.into_iter().chain(self.missed.range((net, Some(elements.start))..(net, Some(elements.end.max(elements.start)))).map(|(_, change)| change)).copied()
    }
}

/// When two derivatives that came by different ways are one: a difference carries the rounding of the values it subtracts, over
/// its step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DifferenceRounding {
    /// The smallest change of the param a difference takes.
    pub(crate) change: f64,
    /// The size of what was differentiated.
    pub(crate) magnitude: f64,
}

impl DifferenceRounding {
    /// The shortest step of a difference, over the scale of the param: the first, shrunk once for each pair of steps.
    pub(crate) const SHORTEST: f64 = CentralDifference::RELATIVE_STEP / (CentralDifference::SHRINK * CentralDifference::SHRINK * CentralDifference::SHRINK * CentralDifference::SHRINK);

    /// How many units in the last place of a value the arithmetic of two short expressions loses.
    pub(crate) const UNITS: f64 = 8.0;

    /// Whether `one` and `other` move the value to the same place, within the rounding of the value.
    pub(crate) fn same(&self, one: RealTangent, other: RealTangent) -> bool {
        match (one, other) {
            (RealTangent::Known(one), RealTangent::Known(other)) => {
                one == other || (one - other).abs() * self.change <= DifferenceRounding::UNITS * f64::EPSILON * self.magnitude.abs()
            }
            _ => one == other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tangent::doubt::DoubtSpan;

    /// A net of two reals and the cause of these tests.
    struct TwoReals;

    impl TwoReals {
        /// The net.
        const NET: DigitalNetId = DigitalNetId(3);
        /// Why something of it is missing.
        const CAUSE: TangentCause = TangentCause::Given(1);
        /// A write of a definition with no doubt.
        const GIVEN: (Option<Doubt>, Option<DigitalTick>) = (None, None);

        /// The bytes `bytes` of the net.
        fn bytes(bytes: Range<u32>) -> WrittenPlace {
            let whole = bytes == (0..16);
            WrittenPlace { net: TwoReals::NET, element: None, bytes, whole }
        }

        /// The doubt of these tests, which `span` ends.
        fn doubt(span: DoubtSpan) -> Doubt {
            Doubt { cause: TwoReals::CAUSE, span }
        }

        /// What `held` says of the two reals.
        fn of(held: &HeldReals) -> [RealTangent; 2] {
            [0, 8].map(|leaf| held.real(RealPlace { net: TwoReals::NET, element: 0, leaf }))
        }
    }

    #[test]
    fn a_write_takes_the_derivatives_of_what_it_writes_over() {
        let mut held = HeldReals::default();
        let both = [(0, RealTangent::Known(2.0)), (8, RealTangent::Known(3.0))];
        assert!(held.write(&TwoReals::bytes(0..16), both.into_iter(), TwoReals::GIVEN));
        assert!(!held.write(&TwoReals::bytes(0..16), both.into_iter(), TwoReals::GIVEN), "the same derivatives are no move");
        assert!(held.write(&TwoReals::bytes(8..16), std::iter::empty(), TwoReals::GIVEN), "a constant over the second real");
        assert_eq!(TwoReals::of(&held), [RealTangent::Known(2.0), RealTangent::Known(0.0)]);
    }

    #[test]
    fn a_doubt_lasts_until_the_whole_value_is_written() {
        let mut held = HeldReals::default();
        assert!(held.doubt(TwoReals::NET, TwoReals::doubt(DoubtSpan::Replaced)));
        held.write(&TwoReals::bytes(0..8), [(0, RealTangent::Known(2.0))].into_iter(), TwoReals::GIVEN);
        assert_eq!(TwoReals::of(&held), [RealTangent::Missing(TwoReals::CAUSE); 2], "half of the value was written");
        held.write(&TwoReals::bytes(0..16), [(8, RealTangent::Known(5.0))].into_iter(), TwoReals::GIVEN);
        assert_eq!(TwoReals::of(&held), [RealTangent::Known(0.0), RealTangent::Known(5.0)]);
    }

    #[test]
    fn a_copy_takes_the_doubt_too() {
        let (mut now, mut previous) = (HeldReals::default(), HeldReals::default());
        now.doubt(TwoReals::NET, TwoReals::doubt(DoubtSpan::Replaced));
        previous.copy(&now, TwoReals::NET, None);
        assert_eq!(previous, now);
        now.write(&TwoReals::bytes(0..16), [(0, RealTangent::Known(2.0))].into_iter(), TwoReals::GIVEN);
        previous.copy(&now, TwoReals::NET, None);
        assert_eq!(previous, now);
    }

    #[test]
    fn a_doubt_ends_by_a_commit_made_after_all_that_may_have_been() {
        let write = |held: &mut HeldReals, made| held.write(&TwoReals::bytes(0..16), std::iter::empty(), (None, Some(DigitalTick(made))));
        let mut held = HeldReals::default();
        held.doubt(TwoReals::NET, TwoReals::doubt(DoubtSpan::Through(DigitalTick(5))));
        write(&mut held, 5);
        assert_eq!(TwoReals::of(&held), [RealTangent::Missing(TwoReals::CAUSE); 2], "one made at tick 5 may land before");
        write(&mut held, 6);
        assert_eq!(TwoReals::of(&held), [RealTangent::Known(0.0); 2]);
        held.doubt(TwoReals::NET, TwoReals::doubt(DoubtSpan::Unknown));
        write(&mut held, i64::MAX);
        assert_eq!(TwoReals::of(&held), [RealTangent::Missing(TwoReals::CAUSE); 2], "a delay nobody knows may end later still");
    }

    #[test]
    fn an_element_takes_the_doubt_over_its_whole_array_to_its_previous_value() {
        let (mut now, mut previous) = (HeldReals::default(), HeldReals::default());
        now.doubt(TwoReals::NET, TwoReals::doubt(DoubtSpan::Unknown));
        previous.copy(&now, TwoReals::NET, Some(4));
        assert_eq!(previous.real(RealPlace { net: TwoReals::NET, element: 4, leaf: 0 }), RealTangent::Missing(TwoReals::CAUSE));
        assert_eq!(previous.real(RealPlace { net: TwoReals::NET, element: 5, leaf: 0 }), RealTangent::Known(0.0), "no other element was copied");
    }
}
