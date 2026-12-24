//! What a value with no derivative reaches, among the equations and among the values that are no unknown: told from what a
//! function reads, and not from a number, which can be 0 where the read is not.

use std::collections::BTreeSet;

use crate::error::{AnalogError, SolverDomain};

use super::assembly::Assembly;
use super::plan::{DevicePlanSource, MarkedReads};
use super::tangent::ObservedValue;

impl Assembly {
    /// The equations of every term that reads an unknown that `unknowns` marks (one entry per unknown) or one of the discrete
    /// `slots`, and those of the forces a slot holds, by index and in order: the equations whose unknowns lose their tangent when the
    /// value there has none. A term reads in its value, its delay or its kernel, itself or through a limit; one that keeps its value
    /// for a later solve (`DELAY`, `CONVOLUTION`, `LAST_ACCEPTED`) reads it too, though the matrix may have no entry for it.
    pub fn equations_reached(&self, unknowns: &[bool], slots: &[u32]) -> Result<Vec<usize>, AnalogError> {
        self.check_slots(slots)?;
        let mut reached = BTreeSet::new();
        for (index, instance) in self.plan.instances.iter().enumerate() {
            let (marked, limits) = self.marked_reads(index, unknowns, slots)?;
            for term in instance.terms.iter().filter(|term| instance.term_reads(term, marked, &limits)) {
                reached.extend([&term.plus, &term.minus].into_iter().flatten().filter_map(|end| end.index()));
            }
        }
        let forces = self.plan.forces.iter().filter(|force| slots.contains(&(force.slot() as u32)));
        reached.extend(forces.filter_map(|force| force.row().index()));
        Ok(reached.into_iter().collect())
    }

    /// Whether the expression of crossing `watch` reads, itself or through a limit, an unknown that `unknowns` marks (one entry per
    /// unknown) or one of the discrete `slots`.
    pub fn crossing_reads(&self, watch: (usize, usize), unknowns: &[bool], slots: &[u32]) -> Result<bool, AnalogError> {
        let written = self.crossing_real(watch)?;
        let (marked, limits) = self.marked_reads(watch.0, unknowns, slots)?;
        Ok(self.plan.instances[watch.0].reads_marked(written, marked, &limits))
    }

    /// The same of `observed`. The flow of a `DDT`, `DELAY` or `CONVOLUTION` term reads what its argument does, and its delay or
    /// its kernel.
    pub fn observed_reads(&self, observed: ObservedValue<'_>, unknowns: &[bool], slots: &[u32]) -> Result<bool, AnalogError> {
        match observed {
            ObservedValue::Flow { instance, term } => {
                let (index, position) = self.term_index(instance, term)?;
                let (marked, limits) = self.marked_reads(index, unknowns, slots)?;
                let plan = &self.plan.instances[index];
                Ok(plan.term_reads(&plan.terms[position], marked, &limits))
            }
            ObservedValue::Variable { instance, name, byte } => {
                let index = self.instance_index(instance)?;
                let written = self.variable_real(index, name, byte as usize)?;
                let (marked, limits) = self.marked_reads(index, unknowns, slots)?;
                Ok(self.plan.instances[index].reads_marked(written, marked, &limits))
            }
        }
    }

    /// The marked reads of instance `index`, with whether each of its limits depends on one. A slot the assembly does not have, or
    /// an unknown the instance reads and `unknowns` has no entry for, is an error.
    fn marked_reads<'a>(&self, index: usize, unknowns: &'a [bool], slots: &'a [u32]) -> Result<(MarkedReads<'a>, Vec<bool>), AnalogError> {
        self.check_slots(slots)?;
        let instance = &self.plan.instances[index];
        let outside = instance.functions.iter().flat_map(|function| &function.reads).find_map(|(source, _)| match source {
            DevicePlanSource::Unknown(unknown) if *unknown >= unknowns.len() => Some(*unknown),
            _ => None,
        });
        if let Some(unknown) = outside {
            let detail = format!("internal error: instance `{}` reads unknown {unknown}, and {} are marked or not", instance.path, unknowns.len());
            return Err(AnalogError::simple(SolverDomain::Sensitivity, detail));
        }
        let marked = MarkedReads { unknowns, slots };
        Ok((marked, instance.limits_reading(marked)))
    }
}
