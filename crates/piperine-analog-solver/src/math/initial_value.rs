//! Initial values: the `InitialValue` seed type and its application to
//! the solution history buffer.
use crate::math::linear::AsIndex;
use crate::math::number::NumberScalar;

/// A value to overlay on a referenced unknown in the solution history.
#[derive(Clone)]
pub struct InitialValue<A: AsIndex, E: NumberScalar> {
    /// Reference to the unknown receiving the initial value.
    pub reference: A,
    /// Initial value assigned to the unknown.
    pub value: E,
}
