//! `SteadyPad`: a watched pad whose level counts once it has held for a filter's time.

use crate::peripheral::{Attention, PadIndex, PadLevel, PadMask, PeripheralBus};
use crate::tick::Tick;

/// A pad a peripheral watches. The first `observe` takes the level it finds as one that was always there; the driver has the
/// solver catch up before (`FirmwareClock::block_until` with a deadline of now), so that this level is the present one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SteadyPad {
    /// The pad.
    pad: PadIndex,
    /// How long a level must hold.
    filter: Tick,
    /// The level at the last run, true for high; `None` while the pad never crossed a threshold.
    level: Option<bool>,
    /// Since when it holds; `None` since before the watch.
    since: Option<Tick>,
    /// The crossings counted at the last run.
    edges: u32,
    /// The tick after the first run: a crossing in the instant of the first run comes before the watch, and is found there.
    settled: Option<Tick>,
}

impl SteadyPad {
    /// The watch of `pad`, whose level counts after `filter`.
    pub(crate) fn new(pad: PadIndex, filter: Tick) -> SteadyPad {
        SteadyPad { pad, filter, level: None, since: None, edges: 0, settled: None }
    }

    /// Reads the pad: gives the crossings since the last run. More than one is a pulse within one instant, and the level is
    /// that after the last.
    pub(crate) fn observe(&mut self, bus: &PeripheralBus<'_>) -> u32 {
        let level = match bus.level(self.pad) {
            PadLevel::Low => Some(false),
            PadLevel::High => Some(true),
            PadLevel::Unknown => None,
        };
        let counted = bus.edges(self.pad).wrapping_sub(self.edges);
        let (before, watched) = (self.level, self.settled.is_some());
        self.level = level;
        self.edges = bus.edges(self.pad);
        if !watched {
            self.settled = Some(bus.now().after(Tick(1)));
            return 0;
        }
        let is_changed = level != before;
        let crossings = match before {
            // The level of a pad that had none is no crossing: nothing was high or low before it.
            None => 0,
            // A crossing the count missed, in the instant of the first run, shows as a level that differs from its parity.
            Some(_) if (counted % 2 == 1) != is_changed => counted.wrapping_add(1),
            Some(_) => counted,
        };
        if crossings > 0 || is_changed {
            self.since = Some(bus.now());
        }
        crossings
    }

    /// The level at the last run, true for high.
    pub(crate) fn level(&self) -> Option<bool> {
        self.level
    }

    /// The level, once it has held for the filter's time at `now`.
    pub(crate) fn steady(&self, now: Tick) -> Option<bool> {
        self.level.filter(|_| self.held_at().is_none_or(|held| held <= now))
    }

    /// The crossings of the pad, and the instant after `now` at which its level will have held.
    pub(crate) fn attention(&self, now: Tick) -> Attention {
        let at = [self.settled, self.held_at()].into_iter().flatten().filter(|at| *at > now).min();
        Attention { at, ..Attention::pads(PadMask::of(self.pad)) }
    }

    /// The instant at which the level has held for the filter's time; `None` when it has since before the watch.
    fn held_at(&self) -> Option<Tick> {
        self.since.map(|since| since.after(self.filter))
    }
}
