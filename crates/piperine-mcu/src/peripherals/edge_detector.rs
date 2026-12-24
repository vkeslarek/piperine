//! The edge detector of a pin: it watches the pad and sees each crossing at its instant.
//!
//! The core counts the crossings of a watched pad (`PeripheralBus::edges`), one for each change between low and high, so
//! the count since the last run says how many edges came, and the level says which way the last one went: the ones before
//! it alternate.

use std::collections::VecDeque;

use piperine_embedded::configuration::Edge;
use piperine_embedded::description::PinId;
use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::{Attention, PadIndex, PadLevel, PadMask, Peripheral, PeripheralBus};

/// The edges of one pin. It watches its pad only between `start` and `stop`.
pub struct EdgeDetector {
    /// The pin.
    pin: PinId,
    /// Its pad.
    pad: PadIndex,
    /// The edges watched for, or those watched for last.
    filter: Edge,
    /// Whether it watches.
    armed: bool,
    /// The crossings counted and the level at the last run; `None` before the first run since `start`.
    seen: Option<(u32, PadLevel)>,
    /// The edges watched for that nobody took.
    pending: VecDeque<Edge>,
}

impl EdgeDetector {
    /// The detector of `pin`, stopped.
    pub fn new(pin: PinId) -> EdgeDetector {
        EdgeDetector { pin, pad: PadIndex::of(pin), filter: Edge::Rising, armed: false, seen: None, pending: VecDeque::new() }
    }

    /// Watches for `edge` from now on; an edge seen before is forgotten.
    pub fn start(&mut self, edge: Edge) {
        self.filter = edge;
        self.armed = true;
        self.seen = None;
        self.pending.clear();
    }

    /// Watches no more.
    pub fn stop(&mut self) {
        self.armed = false;
        self.seen = None;
    }

    /// Whether an edge came since the last `take`.
    pub fn is_done(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Takes the first edge not taken yet: a rising or a falling one.
    pub fn take(&mut self) -> Option<Edge> {
        self.pending.pop_front()
    }

    /// The interrupt raised at each edge watched for.
    pub fn source(&self) -> InterruptSource {
        InterruptSource::Pin(self.pin, self.filter)
    }

    /// The other level of a pad that was low or high.
    fn opposite(level: PadLevel) -> PadLevel {
        match level {
            PadLevel::Low => PadLevel::High,
            PadLevel::High => PadLevel::Low,
            PadLevel::Unknown => PadLevel::Unknown,
        }
    }

    /// The level after the last of `crossed` crossings from `known`, when the pad now reads `level`. A net that is at
    /// neither level now (a digital net nobody drives) still says it by the parity of the count; with neither, the
    /// direction of an edge cannot be told, and the firmware panics naming the pin.
    fn level_after(&self, known: PadLevel, level: PadLevel, crossed: u32) -> PadLevel {
        match (level, known) {
            (PadLevel::Unknown, PadLevel::Unknown) if crossed > 0 => panic!("the direction of an edge of pin {} is unknown", self.pin.0),
            (PadLevel::Unknown, _) if crossed % 2 == 0 => known,
            (PadLevel::Unknown, _) => EdgeDetector::opposite(known),
            _ => level,
        }
    }

    /// Whether an edge that ends at `level` is one watched for.
    fn matches(&self, edge: Edge) -> bool {
        self.filter == Edge::Any || self.filter == edge
    }
}

impl Peripheral for EdgeDetector {
    /// Counts the crossings since the last run by the pad's `edge` count, so one that came and went is seen.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        if !self.armed {
            return Attention::IDLE;
        }
        let count = bus.edges(self.pad);
        let level = bus.level(self.pad);
        let now_known = match self.seen {
            None => level,
            Some((before, known)) => {
                let crossed = count.wrapping_sub(before);
                let end = self.level_after(known, level, crossed);
                for index in 0..crossed {
                    let target = if (crossed - 1 - index) % 2 == 0 { end } else { EdgeDetector::opposite(end) };
                    let edge = if target == PadLevel::High { Edge::Rising } else { Edge::Falling };
                    if self.matches(edge) {
                        self.pending.push_back(edge);
                        bus.raise(self.source());
                    }
                }
                end
            }
        };
        self.seen = Some((count, now_known));
        Attention::pads(PadMask::of(self.pad))
    }
}
