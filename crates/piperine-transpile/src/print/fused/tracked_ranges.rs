//! `TrackedRanges`: the ranges of a unit's flat state the tracked form compares, and the range a place falls in,
//! found by a binary search of the ranges sorted by first byte when no two of them overlap.

/// The tracked ranges of one unit, `(first byte, length)` in the order the unit prints them, and their sorted copy.
#[derive(Debug)]
pub struct TrackedRanges {
    /// The ranges in print order: a range's position is its index in `TRACKED_RANGES`.
    ranges: Vec<(u32, u32)>,
    /// Each range as `(first byte, length, position)`, by first byte.
    sorted: Vec<(u32, u32, u32)>,
    /// Whether no two ranges share a byte: a place is then in one range at most, the one the search finds.
    disjoint: bool,
}

impl TrackedRanges {
    /// The index of `ranges`.
    pub fn of(ranges: Vec<(u32, u32)>) -> TrackedRanges {
        let mut sorted: Vec<(u32, u32, u32)> = ranges.iter().enumerate().map(|(k, (at, length))| (*at, *length, k as u32)).collect();
        sorted.sort_unstable();
        let disjoint = sorted.windows(2).all(|pair| pair[0].0 + pair[0].1 <= pair[1].0);
        TrackedRanges { ranges, sorted, disjoint }
    }

    /// The ranges in print order.
    pub fn ranges(&self) -> &[(u32, u32)] {
        &self.ranges
    }

    /// The position of the first range, in print order, that holds `place`; `None` when none does.
    pub fn range_of(&self, place: u32) -> Option<u32> {
        if !self.disjoint {
            return self.ranges.iter().position(|(at, length)| *at <= place && place < at + length).map(|k| k as u32);
        }
        let after = self.sorted.partition_point(|(at, _, _)| *at <= place);
        let (at, length, k) = *self.sorted.get(after.checked_sub(1)?)?;
        (at <= place && place < at + length).then_some(k)
    }
}
