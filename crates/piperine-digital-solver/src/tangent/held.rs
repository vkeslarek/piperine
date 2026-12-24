//! The tangents the nets hold, for one param: of what each net holds and of what it held before its last change, which `prev()`
//! reads.

use std::collections::BTreeMap;
use std::ops::Range;

use piperine_abi::difference::CentralDifference;

use crate::net::DigitalNetId;

use super::leaves::RealPlace;
use super::{Tangent, TangentCause};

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
    reals: BTreeMap<RealPlace, Tangent>,
    /// The nets (or the elements of an array net) whose whole value may be another one after any move of the param, and why.
    /// `None` is a net of one carrier, or every element of an array net.
    uncertain: BTreeMap<(DigitalNetId, Option<u64>), TangentCause>,
}

impl HeldReals {
    /// Gives the real at `place` the derivative `tangent`.
    pub(crate) fn set(&mut self, place: RealPlace, tangent: Tangent) {
        if tangent.is_zero() {
            self.reals.remove(&place);
        } else {
            self.reals.insert(place, tangent);
        }
    }

    /// Why the value of `net`, or of its `element`, may be another one; `None` when it is not in doubt.
    pub(crate) fn cause(&self, net: DigitalNetId, element: Option<u64>) -> Option<TangentCause> {
        self.uncertain.get(&(net, element)).or_else(|| self.uncertain.get(&(net, None))).copied()
    }

    /// Why the value of array net `net`, or of an element of it in `elements`, may be another one; `None` when it is not in doubt.
    pub(crate) fn cause_within(&self, net: DigitalNetId, elements: &Range<u64>) -> Option<TangentCause> {
        let last = elements.end.max(elements.start);
        let of_an_element = self.uncertain.range((net, Some(elements.start))..(net, Some(last))).next().map(|(_, cause)| *cause);
        self.uncertain.get(&(net, None)).copied().or(of_an_element)
    }

    /// The derivative of the real at `place`.
    pub(crate) fn real(&self, place: RealPlace) -> Tangent {
        match self.cause(place.net, Some(place.element)) {
            Some(cause) => Tangent::Missing(cause),
            None => self.reals.get(&place).copied().unwrap_or(Tangent::Known(0.0)),
        }
    }

    /// The reals of the elements `elements` of `net` that move, in order; element 0 of a net of one carrier.
    pub(crate) fn moving(&self, net: DigitalNetId, elements: Range<u64>) -> impl Iterator<Item = (RealPlace, Tangent)> + '_ {
        let from = RealPlace { net, element: elements.start, leaf: 0 };
        let to = RealPlace { net, element: elements.end.max(elements.start), leaf: 0 };
        self.reals.range(from..to).map(|(place, tangent)| (*place, *tangent))
    }

    /// Writes `place`: of its reals those of `leaves` move and no other does, and the value is in doubt for `cause` or, when all of
    /// it was written, no more. Whether anything of it differs from before.
    pub(crate) fn write(&mut self, place: &WrittenPlace, leaves: impl Iterator<Item = (u32, Tangent)>, cause: Option<TangentCause>) -> bool {
        let (net, element) = (place.net, place.element.unwrap_or(0));
        let from = RealPlace { net, element, leaf: place.bytes.start };
        let to = RealPlace { net, element, leaf: place.bytes.end };
        let before: Vec<(RealPlace, Tangent)> = self.reals.range(from..to).map(|(place, tangent)| (*place, *tangent)).collect();
        for (real, _) in &before {
            self.reals.remove(real);
        }
        if cause.is_none() {
            leaves.for_each(|(leaf, tangent)| self.set(RealPlace { net, element, leaf }, tangent));
        }
        let moved = !self.reals.range(from..to).map(|(place, tangent)| (*place, *tangent)).eq(before.iter().copied());
        self.settle_doubt(place, cause) || moved
    }

    /// Puts `place` in doubt for `cause`, or ends its doubt when all of it was written. Whether that differs from before.
    fn settle_doubt(&mut self, place: &WrittenPlace, cause: Option<TangentCause>) -> bool {
        let key = (place.net, place.element);
        match cause {
            Some(cause) => self.uncertain.insert(key, cause) != Some(cause),
            None if place.whole => self.uncertain.remove(&key).is_some(),
            None => false,
        }
    }

    /// Puts the whole of `net` in doubt for `cause` until it is written again. Whether it was not yet.
    pub(crate) fn doubt(&mut self, net: DigitalNetId, cause: TangentCause) -> bool {
        if self.uncertain.contains_key(&(net, None)) {
            return false;
        }
        self.uncertain.insert((net, None), cause);
        true
    }

    /// Takes what `from` holds of `net`, or of its `element`.
    pub(crate) fn copy(&mut self, from: &HeldReals, net: DigitalNetId, element: Option<u64>) {
        let elements = element.map_or(0..1, |element| element..element + 1);
        let old: Vec<RealPlace> = self.moving(net, elements.clone()).map(|(place, _)| place).collect();
        for place in old {
            self.reals.remove(&place);
        }
        self.reals.extend(from.moving(net, elements));
        match from.uncertain.get(&(net, element)) {
            Some(cause) => self.uncertain.insert((net, element), *cause),
            None => self.uncertain.remove(&(net, element)),
        };
    }
}

/// The derivatives the nets hold with respect to one param.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ParamTangents {
    /// Of what each net holds.
    pub(crate) now: HeldReals,
    /// Of what it held before its last change.
    pub(crate) previous: HeldReals,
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
    const UNITS: f64 = 8.0;

    /// Whether `one` and `other` move the value to the same place, within the rounding of the value.
    pub(crate) fn same(&self, one: Tangent, other: Tangent) -> bool {
        match (one, other) {
            (Tangent::Known(one), Tangent::Known(other)) => {
                one == other || (one - other).abs() * self.change <= DifferenceRounding::UNITS * f64::EPSILON * self.magnitude.abs()
            }
            _ => one == other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A net of two reals and the cause of these tests.
    struct TwoReals;

    impl TwoReals {
        /// The net.
        const NET: DigitalNetId = DigitalNetId(3);
        /// Why something of it is missing.
        const CAUSE: TangentCause = TangentCause::Given(1);

        /// The bytes `bytes` of the net.
        fn bytes(bytes: Range<u32>) -> WrittenPlace {
            let whole = bytes == (0..16);
            WrittenPlace { net: TwoReals::NET, element: None, bytes, whole }
        }

        /// What `held` says of the two reals.
        fn of(held: &HeldReals) -> [Tangent; 2] {
            [0, 8].map(|leaf| held.real(RealPlace { net: TwoReals::NET, element: 0, leaf }))
        }
    }

    #[test]
    fn a_write_takes_the_derivatives_of_what_it_writes_over() {
        let mut held = HeldReals::default();
        let both = [(0, Tangent::Known(2.0)), (8, Tangent::Known(3.0))];
        assert!(held.write(&TwoReals::bytes(0..16), both.into_iter(), None));
        assert!(!held.write(&TwoReals::bytes(0..16), both.into_iter(), None), "the same derivatives are no move");
        assert!(held.write(&TwoReals::bytes(8..16), std::iter::empty(), None), "a constant over the second real");
        assert_eq!(TwoReals::of(&held), [Tangent::Known(2.0), Tangent::Known(0.0)]);
    }

    #[test]
    fn a_doubt_lasts_until_the_whole_value_is_written() {
        let mut held = HeldReals::default();
        assert!(held.doubt(TwoReals::NET, TwoReals::CAUSE));
        held.write(&TwoReals::bytes(0..8), [(0, Tangent::Known(2.0))].into_iter(), None);
        assert_eq!(TwoReals::of(&held), [Tangent::Missing(TwoReals::CAUSE); 2], "half of the value was written");
        held.write(&TwoReals::bytes(0..16), [(8, Tangent::Known(5.0))].into_iter(), None);
        assert_eq!(TwoReals::of(&held), [Tangent::Known(0.0), Tangent::Known(5.0)]);
    }

    #[test]
    fn a_copy_takes_the_doubt_too() {
        let (mut now, mut previous) = (HeldReals::default(), HeldReals::default());
        now.doubt(TwoReals::NET, TwoReals::CAUSE);
        previous.copy(&now, TwoReals::NET, None);
        assert_eq!(previous, now);
        now.write(&TwoReals::bytes(0..16), [(0, Tangent::Known(2.0))].into_iter(), None);
        previous.copy(&now, TwoReals::NET, None);
        assert_eq!(previous, now);
    }
}
