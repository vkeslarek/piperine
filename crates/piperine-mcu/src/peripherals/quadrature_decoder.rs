//! The quadrature decoder: a count of the edges of an encoder.

use piperine_embedded::description::TimerId;

use crate::peripheral::{Attention, PadIndex, Peripheral, PeripheralBus};
use crate::peripherals::pwm_timer::steady_pad::SteadyPad;
use crate::tick::Tick;

/// An encoder's count, four to a cycle.
pub struct QuadratureDecoder {
    /// The two inputs, each counted after the filter.
    pads: [SteadyPad; 2],
    /// The levels counted last, true for high; `None` until both are known.
    levels: Option<[bool; 2]>,
    /// The count.
    count: i32,
    /// The changes of both inputs at once.
    illegal_jumps: u32,
}

impl QuadratureDecoder {
    /// The decoder of `timer` on the pads `a` and `b`; a level counts once it held for `filter`.
    pub fn new(_timer: TimerId, a: PadIndex, b: PadIndex, filter: Tick) -> QuadratureDecoder {
        QuadratureDecoder { pads: [a, b].map(|pad| SteadyPad::new(pad, filter)), levels: None, count: 0, illegal_jumps: 0 }
    }

    /// The count.
    pub fn count(&self) -> i32 {
        self.count
    }

    /// Sets the count to 0.
    pub fn reset(&mut self) {
        self.count = 0;
    }

    /// The changes of both inputs at once, which count nothing.
    pub fn illegal_jumps(&self) -> u32 {
        self.illegal_jumps
    }

    /// Counts the change from `from` to `to`. Going up the inputs are (0, 0), (1, 0), (1, 1), (0, 1): a change of `a` leaves
    /// the two different, a change of `b` leaves them equal. Going down it is the other way round.
    fn step(&mut self, from: [bool; 2], to: [bool; 2]) {
        let up = match (from[0] != to[0], from[1] != to[1]) {
            (false, false) => return,
            (true, true) => {
                self.illegal_jumps = self.illegal_jumps.wrapping_add(1);
                return;
            }
            (true, false) => to[0] != to[1],
            (false, true) => to[0] == to[1],
        };
        self.count = self.count.wrapping_add(if up { 1 } else { -1 });
    }
}

impl Peripheral for QuadratureDecoder {
    /// Counts the crossings by the order of the edges.
    /// Latency 0: the position is read from its edge.
    fn advance(&mut self, bus: &mut PeripheralBus<'_>) -> Attention {
        let now = bus.now();
        for pad in &mut self.pads {
            pad.observe(bus);
        }
        let steady = [self.pads[0].steady(now), self.pads[1].steady(now)];
        match (self.levels, steady) {
            (Some(from), _) => {
                // A level that has not held yet is not seen: the input is still what it was.
                let to = [steady[0].unwrap_or(from[0]), steady[1].unwrap_or(from[1])];
                self.step(from, to);
                self.levels = Some(to);
            }
            (None, [Some(a), Some(b)]) => self.levels = Some([a, b]),
            (None, _) => {}
        }
        self.pads[0].attention(now).union(self.pads[1].attention(now))
    }
}
