//! Initial values: the `InitialValue` seed type and its application to
//! the solution history buffer.
use crate::math::linear::AsIndex;
use crate::math::number::NumberScalar;

#[derive(Clone)]
pub struct InitialValue<A: AsIndex, E: NumberScalar> {
    pub reference: A,
    pub value: E,
}
