//! Input capture, which `embedded-hal` 1.0 leaves out: a timer latches its count at an edge of a pin.

use crate::configuration::Edge;

/// The configuration of a capture channel: rising edges, the timer's clock undivided unless told otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CaptureConfig {
    /// The edge that latches the count.
    pub edge: Edge,
    /// The divider of the timer's clock, at least 1.
    pub prescale: u16,
}

impl Default for CaptureConfig {
    fn default() -> CaptureConfig {
        CaptureConfig { edge: Edge::Rising, prescale: 1 }
    }
}

impl CaptureConfig {
    /// This configuration at `edge`.
    pub const fn with_edge(mut self, edge: Edge) -> CaptureConfig {
        self.edge = edge;
        self
    }

    /// This configuration with the clock divided by `prescale`.
    pub const fn with_prescale(mut self, prescale: u16) -> CaptureConfig {
        self.prescale = prescale;
        self
    }
}

/// A capture channel. Its counts are those of the timer's clock over the prescale.
pub trait EdgeCapture {
    /// The count latched at the last edge, given once; `None` when no edge came since.
    fn edge(&mut self) -> Option<u32>;

    /// The counts between the last two rising edges; `None` before the second.
    fn period_counts(&mut self) -> Option<u32>;

    /// The counts the pin was high in the last whole period; `None` before one.
    fn high_counts(&mut self) -> Option<u32>;
}
