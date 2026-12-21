//! The PWM generator: the edges of one pad's wave, which the device commits in windows up to its next wake.
//!
//! A wave written at `start` with a period of `period` ticks (not rounded) and a duty `duty` goes high at
//! `start + round(k·period)` and low at `start + round((k + duty)·period)`, `k = 0, 1, …`, each instant rounded on
//! its own to the nearest tick. Its first edge, at `start`, is the wave's first level. Two edges that round to one
//! tick leave the later one (a pulse shorter than half a tick is no pulse), and an edge that does not change the
//! level is not given. A duty of 0 or 1 is a level at `start` and no edges. A later write to the pad ends the wave
//! from its instant: no edge at or after it is given.

use crate::tick::Tick;

/// One level change of a PWM pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PwmEdge {
    /// The instant of the change.
    pub at: Tick,
    /// The level from that instant: high or low.
    pub high: bool,
}

/// The wave of one PWM pad, given edge by edge.
#[derive(Clone, Debug, PartialEq)]
pub struct PwmGenerator {
    /// The instant of the write that started the wave.
    start: Tick,
    /// The period in ticks, not rounded.
    period: f64,
    /// The fraction of the period the pad is high, from 0 to 1.
    duty: f64,
    /// The next transition: an even index `2k` is the rise of period `k`, an odd one `2k + 1` its fall.
    next: u64,
    /// The level last given.
    level: Option<bool>,
    /// The instant of a later write to the pad: no edge at or after it.
    end: Option<Tick>,
}

impl PwmGenerator {
    /// 2^64, the first offset past the tick range (`u64::MAX as f64` rounds up to it).
    const TICK_RANGE: f64 = 18_446_744_073_709_551_616.0;

    /// The wave written at `start` with `period` ticks and `duty`.
    pub fn new(start: Tick, period: f64, duty: f64) -> PwmGenerator {
        PwmGenerator { start, period, duty, next: 0, level: None, end: None }
    }

    /// The edges after the last window, up to `until` inclusive, in increasing order (the first window starts at
    /// the wave's start, inclusive).
    pub fn edges_until(&mut self, until: Tick) -> Vec<PwmEdge> {
        let mut edges = Vec::new();
        while let Some(edge) = self.transition(self.next).filter(|edge| edge.at <= until && self.end.is_none_or(|end| edge.at < end)) {
            self.next += 1;
            // Two transitions at one tick: the later one is the level from that tick on.
            if self.transition(self.next).is_some_and(|following| following.at == edge.at) {
                continue;
            }
            if self.level != Some(edge.high) {
                self.level = Some(edge.high);
                edges.push(edge);
            }
        }
        edges
    }

    /// Ends the wave at `at`, the instant of a later write to the pad: no edge at or after it is given.
    pub fn end_at(&mut self, at: Tick) {
        self.end = Some(self.end.map_or(at, |end| end.min(at)));
    }

    /// Whether the wave gives no edge any more: past the one level of a duty of 0 or 1, past the tick range, or
    /// at the end a later write set.
    pub fn is_over(&self) -> bool {
        self.transition(self.next).is_none_or(|edge| self.end.is_some_and(|end| edge.at >= end))
    }

    /// Transition `index` of the wave, or `None` past the one level of a wave of duty 0 or 1, or past the tick
    /// range.
    fn transition(&self, index: u64) -> Option<PwmEdge> {
        if self.duty <= 0.0 || self.duty >= 1.0 {
            return (index == 0).then_some(PwmEdge { at: self.start, high: self.duty >= 1.0 });
        }
        let period_index = (index / 2) as f64;
        let rise = index.is_multiple_of(2);
        let offset = if rise { period_index * self.period } else { (period_index + self.duty) * self.period };
        // An offset past the tick range is no edge: the wave ends there. It is compared before the cast, since `as`
        // would saturate it to `u64::MAX`, an edge that a wave from 0 reaches and never passes.
        let offset = offset.round();
        if offset >= PwmGenerator::TICK_RANGE {
            return None;
        }
        let at = self.start.0.checked_add(offset as u64)?;
        Some(PwmEdge { at: Tick(at), high: rise })
    }
}

#[cfg(test)]
mod tests {
    use super::{PwmEdge, PwmGenerator};
    use crate::tick::Tick;

    /// The edges the tests expect.
    struct Edges;

    impl Edges {
        /// The pad high from `at`.
        fn high(at: u64) -> PwmEdge {
            PwmEdge { at: Tick(at), high: true }
        }

        /// The pad low from `at`.
        fn low(at: u64) -> PwmEdge {
            PwmEdge { at: Tick(at), high: false }
        }
    }

    #[test]
    fn edges_at_k_over_f_and_duty_until_next_write() {
        // A period of 100/3 ticks and a quarter duty from 1000: highs at 1000 + round(k·33.33…) = 1000, 1033,
        // 1067, 1100; lows at 1000 + round((k + 0.25)·33.33…) = 1008, 1042, 1075, 1108.
        let mut wave = PwmGenerator::new(Tick(1_000), 100.0 / 3.0, 0.25);
        assert_eq!(wave.edges_until(Tick(1_050)), vec![Edges::high(1_000), Edges::low(1_008), Edges::high(1_033), Edges::low(1_042)]);
        assert_eq!(wave.edges_until(Tick(1_050)), Vec::new(), "a window gives each edge once");
        // A write to the pad at 1100 ends the wave there: the high at 1100 is the write's, not the wave's.
        wave.end_at(Tick(1_100));
        assert_eq!(wave.edges_until(Tick(2_000)), vec![Edges::high(1_067), Edges::low(1_075)]);
        assert_eq!(wave.edges_until(Tick(9_000)), Vec::new());
        // A whole period: windows of any size give the same edges.
        let mut whole = PwmGenerator::new(Tick(0), 10.0, 0.5);
        let mut windowed = Vec::new();
        for until in [0, 3, 5, 12, 12, 40] {
            windowed.extend(whole.edges_until(Tick(until)));
        }
        let expected: Vec<PwmEdge> = (0..=4).flat_map(|k| [Edges::high(10 * k), Edges::low(10 * k + 5)]).filter(|edge| edge.at.0 <= 40).collect();
        assert_eq!(windowed, expected);
    }

    #[test]
    fn duty_zero_or_full_holds_a_level() {
        let mut off = PwmGenerator::new(Tick(10), 50.0, 0.0);
        assert!(!off.is_over(), "its one level is still to give");
        assert_eq!(off.edges_until(Tick(1_000_000)), vec![Edges::low(10)]);
        assert!(off.is_over(), "a level and no edge after it");
        assert_eq!(off.edges_until(Tick(2_000_000)), Vec::new());
        let mut on = PwmGenerator::new(Tick(10), 50.0, 1.0);
        assert_eq!(on.edges_until(Tick(5)), Vec::new(), "nothing before the write");
        assert_eq!(on.edges_until(Tick(1_000_000)), vec![Edges::high(10)]);
        assert_eq!(on.edges_until(Tick(2_000_000)), Vec::new());
    }

    #[test]
    fn a_wave_ends_at_the_end_of_the_tick_range() {
        // A period of 1e19 ticks from 1000: the third rise, at 2e19, is past u64::MAX and ends the wave.
        let mut wave = PwmGenerator::new(Tick(1_000), 1e19, 0.5);
        let edges = wave.edges_until(Tick(u64::MAX));
        assert_eq!(
            edges,
            vec![Edges::high(1_000), Edges::low(5_000_000_000_000_001_000), Edges::high(10_000_000_000_000_001_000), Edges::low(15_000_000_000_000_001_000)]
        );
        assert!(wave.is_over(), "no edge past the tick range");
    }

    #[test]
    fn a_wave_from_zero_ends_where_its_offset_leaves_the_tick_range() {
        // From 0 the third rise, at 2e19, would saturate to the edge u64::MAX that `edges_until(u64::MAX)` reaches
        // again and again; the offset is compared with 2^64 first, so the wave ends.
        let mut wave = PwmGenerator::new(Tick(0), 1e19, 0.5);
        let edges = wave.edges_until(Tick(u64::MAX));
        assert_eq!(edges, vec![Edges::high(0), Edges::low(5_000_000_000_000_000_000), Edges::high(10_000_000_000_000_000_000), Edges::low(15_000_000_000_000_000_000)]);
        assert!(wave.is_over(), "no edge past the tick range");
    }

    #[test]
    fn later_plain_write_wins_from_its_instant() {
        let mut wave = PwmGenerator::new(Tick(0), 10.0, 0.5);
        assert_eq!(wave.edges_until(Tick(20)), vec![Edges::high(0), Edges::low(5), Edges::high(10), Edges::low(15), Edges::high(20)]);
        // A write at 25, the instant of the next fall: the write wins there and from then on.
        assert!(!wave.is_over(), "a running wave");
        wave.end_at(Tick(25));
        assert!(wave.is_over(), "its next edge, at 25, is at the end");
        assert_eq!(wave.edges_until(Tick(1_000)), Vec::new());
        // A write between edges: the edges before it stay.
        let mut wave = PwmGenerator::new(Tick(0), 10.0, 0.5);
        wave.end_at(Tick(17));
        assert!(!wave.is_over(), "the edges before the end are still to give");
        assert_eq!(wave.edges_until(Tick(1_000)), vec![Edges::high(0), Edges::low(5), Edges::high(10), Edges::low(15)]);
        // A later end never moves an earlier one.
        wave.end_at(Tick(500));
        assert_eq!(wave.edges_until(Tick(1_000)), Vec::new());
    }

    #[test]
    fn a_pulse_shorter_than_half_a_tick_is_no_pulse() {
        // A duty of 1 % of 10 ticks: each fall rounds onto its rise; the pad stays low.
        let mut narrow = PwmGenerator::new(Tick(0), 10.0, 0.01);
        assert_eq!(narrow.edges_until(Tick(100)), vec![Edges::low(0)]);
        // A duty of 99 %: each fall rounds onto the next rise; the pad stays high.
        let mut wide = PwmGenerator::new(Tick(0), 10.0, 0.99);
        assert_eq!(wide.edges_until(Tick(100)), vec![Edges::high(0)]);
    }
}
