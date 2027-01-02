//! The quadrature encoder, which `embedded-hal` 1.0 leaves out: a timer counts the edges of two inputs up or down.

use crate::description::PinId;

/// The two inputs of an encoder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncoderPins {
    /// The input that leads when the count goes up.
    pub a: PinId,
    /// The other.
    pub b: PinId,
}

/// The configuration of an encoder: no filter unless told otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct EncoderConfig {
    /// How long, in nanoseconds, a level must hold before it counts.
    pub filter_ns: u32,
}

impl EncoderConfig {
    /// This configuration with a filter of `nanoseconds`.
    pub const fn with_filter_ns(mut self, nanoseconds: u32) -> EncoderConfig {
        self.filter_ns = nanoseconds;
        self
    }
}

/// A quadrature encoder, four counts to a cycle.
pub trait QuadratureEncoder {
    /// The count: up when the input `a` leads, down when `b` does. It wraps.
    fn count(&self) -> i32;

    /// Sets the count to 0.
    fn reset(&mut self);

    /// The jumps seen in which both inputs changed at once: such a jump counts nothing.
    fn illegal_jumps(&self) -> u32;
}
