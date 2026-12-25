//! The `Assembly` methods that find what stands on a corner or a jump along the motion of a solution (§23.3). A run with no gradient calls
//! none of them.

use piperine_abi::shape::specification::TermOperator;

use crate::device::assembly::Assembly;
use crate::device::ddt::DdtStage;
use crate::device::history_tangent::HistoryTangents;
use crate::device::plan::TermPlan;
use crate::device::read_motion::InstanceMotion;
use crate::device::tangent::{ObservedValue, PointTangent, TermCorner};
use crate::error::AnalogError;

impl Assembly {
    /// The terms that stand on a corner or a jump at the point `at`, whose unknowns move by `unknowns`: the motion of the point itself, with
    /// everything that moves, since two values that meet and move alike are on no corner. `stage` is the stage that solved it, `None` at an
    /// equilibrium, and `history` the tangents of the point.
    pub fn corners(&mut self, at: &PointTangent<'_>, unknowns: &[f64], stage: Option<DdtStage>, history: &HistoryTangents) -> Result<Vec<TermCorner>, AnalogError> {
        self.check_direction(at.solution, &at.reads, &[unknowns])?;
        if at.ambient.equilibrium {
            self.settle_outputs(at.solution, at.ambient, None)?;
        }
        self.evaluate_at_solution(at.solution, at.ambient, false)?;
        let mut corners = Vec::new();
        for (index, instance) in self.plan.instances.iter().enumerate() {
            let mut moved = self.instance_motion(index, (at.solution, at.ambient), at.reads.along(unknowns, at.time))?;
            self.note_outputs(index, &mut moved, at.kept_outputs(history))?;
            for (position, term) in instance.terms.iter().enumerate().filter(|(_, term)| !term.unlinked || term.keeps_output()) {
                corners.extend(Self::corner_of(((index, position), term), &mut moved, stage)?);
            }
        }
        Ok(corners)
    }

    /// The corner the term at `place` stands on, `moved` being the motion of its instance.
    fn corner_of((place, term): ((usize, usize), &TermPlan), moved: &mut InstanceMotion<'_>, stage: Option<DdtStage>) -> Result<Option<TermCorner>, AnalogError> {
        let keeps = term.operator != TermOperator::Direct;
        let is_read = Self::is_read(term, stage);
        let ends = Self::ends_of(term);
        if let Some(side_difference) = term.value.map(|(function, write)| moved.side_difference(function, write, 0)).transpose()?.flatten() {
            let weight = if !is_read {
                0.0
            } else if term.unlinked || term.operator == TermOperator::Convolution {
                f64::INFINITY
            } else if let (TermOperator::TimeDerivative, Some(stage)) = (term.operator, stage) {
                side_difference.apart * stage.coefficients().0
            } else {
                side_difference.apart
            };
            return Ok(Some(TermCorner { term: place, ends, apart: weight, keeps, why: side_difference.why }));
        }
        let delay = term.delay.map(|(function, write)| moved.side_difference(function, write, 0)).transpose()?.flatten();
        let apart = if stage.is_some() { f64::INFINITY } else { 0.0 };
        Ok(delay.map(|side_difference| TermCorner { term: place, ends, apart, keeps, why: side_difference.why }))
    }

    /// The equations `term` adds to and takes from.
    fn ends_of(term: &TermPlan) -> [Option<usize>; 2] {
        [&term.plus, &term.minus].map(|end| end.as_ref().and_then(|end| end.index()))
    }

    /// Whether the solve of `stage`, or of an equilibrium, reads the present value of `term`.
    fn is_read(term: &TermPlan, stage: Option<DdtStage>) -> bool {
        match term.operator {
            TermOperator::Direct | TermOperator::Delay | TermOperator::Convolution => true,
            TermOperator::TimeDerivative => stage.is_some_and(|stage| stage.time_step > 0.0),
            TermOperator::LastAccepted => false,
        }
    }

    /// How far apart the two derivatives of `observed` are at the point `at`, whose unknowns move by `unknowns`, and why; `None` where it has
    /// one. A flow is that of its term. A variable is differenced as a whole, which finds a corner itself.
    pub fn observed_corner(&mut self, observed: ObservedValue<'_>, at: &PointTangent<'_>, unknowns: &[f64], history: &HistoryTangents) -> Result<Option<(f64, String)>, AnalogError> {
        let ObservedValue::Flow { instance, term } = observed else { return Ok(None) };
        self.check_direction(at.solution, &at.reads, &[unknowns])?;
        let (index, position) = self.term_index(instance, term)?;
        let term = &self.plan.instances[index].terms[position];
        let Some((function, write)) = term.value.filter(|_| !at.ambient.equilibrium || term.operator == TermOperator::Direct) else { return Ok(None) };
        self.evaluate_at_solution(at.solution, at.ambient, true)?;
        let mut moved = self.instance_motion(index, (at.solution, at.ambient), at.reads.along(unknowns, at.time))?;
        self.note_outputs(index, &mut moved, at.kept_outputs(history))?;
        Ok(moved.side_difference(function, write, 0)?.map(|side_difference| (side_difference.apart, side_difference.why)))
    }

    /// The terms, each by its instance and its position there, that keep for a later solve a value that reads an unknown `unknowns` marks.
    pub fn terms_that_keep(&self, unknowns: &[bool]) -> Result<Vec<(usize, usize)>, AnalogError> {
        let mut keeping = Vec::new();
        for (index, instance) in self.plan.instances.iter().enumerate() {
            let (marked, limits) = self.marked_reads(index, unknowns, &[])?;
            let kept = |term: &TermPlan| term.operator != TermOperator::Direct && instance.term_reads(term, marked, &limits);
            keeping.extend(instance.terms.iter().enumerate().filter(|(_, term)| kept(term)).map(|(position, _)| (index, position)));
        }
        Ok(keeping)
    }

    /// The equations that read what the term at `place` keeps: its own, or, of one whose output the functions of its instance read, all of the
    /// instance.
    pub fn equations_of_kept(&self, place: (usize, usize)) -> Vec<usize> {
        let term = &self.plan.instances[place.0].terms[place.1];
        if term.keeps_output() { self.instance_equations(place.0) } else { Self::ends_of(term).into_iter().flatten().collect() }
    }

    /// Whether `observed` is the flow of the term at `place`, or a variable that may read its output.
    pub fn observes_kept(&self, observed: ObservedValue<'_>, place: (usize, usize)) -> Result<bool, AnalogError> {
        match observed {
            ObservedValue::Flow { instance, term } => Ok(self.term_index(instance, term)? == place),
            ObservedValue::Variable { instance, .. } => Ok(self.instance_index(instance)? == place.0 && self.plan.instances[place.0].terms[place.1].keeps_output()),
        }
    }
}
