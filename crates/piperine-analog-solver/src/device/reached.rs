//! What a value with no derivative reaches among the values that are no unknown: told from what a function reads, as
//! [`Assembly::equations_reading`] tells it of the terms, and not from a number, which can be 0 where the read is not.

use crate::error::{AnalogError, SolverDomain};

use super::assembly::Assembly;
use super::history_tangent::HistoryTangents;
use super::tangent::ObservedValue;

impl Assembly {
    /// Whether the expression of crossing `watch` reads, itself or through a limit, an unknown that `unknowns` marks (one entry per
    /// unknown) or one of the discrete `slots`.
    pub fn crossing_reads(&self, _watch: (usize, usize), _unknowns: &[bool], _slots: &[u32]) -> Result<bool, AnalogError> {
        Err(AnalogError::simple(SolverDomain::Sensitivity, "what a crossing reads is not told yet (gradients T15)"))
    }

    /// The same of `observed`. The flow of a `DDT`, `DELAY` or `CONVOLUTION` term reads what its argument does.
    pub fn observed_reads(&self, _observed: ObservedValue<'_>, _unknowns: &[bool], _slots: &[u32]) -> Result<bool, AnalogError> {
        Err(AnalogError::simple(SolverDomain::Sensitivity, "what an observed value reads is not told yet (gradients T15)"))
    }
}

impl HistoryTangents {
    /// Adds `factor` times `other`, entry by entry: the histories of a step whose end moves are those of the step moved as a whole and
    /// `factor` times those of its end alone. Both followed the same stages; histories of another shape are an error.
    pub fn add_scaled(&mut self, _other: &HistoryTangents, _factor: f64) -> Result<(), AnalogError> {
        Err(AnalogError::simple(SolverDomain::Sensitivity, "the histories of two directions are not added yet (gradients T14)"))
    }
}
