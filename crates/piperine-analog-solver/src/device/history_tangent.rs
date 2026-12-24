//! The tangents of what the integrator remembers, for one direction: the charges and their currents, the samples of the delays
//! and of the convolutions with the times they were taken at, and the values `LAST_ACCEPTED` terms keep. They are kept by
//! instance and term, as the values are, and follow them: recorded with a stage or an acceptance, dropped with a
//! compacted sample, cloned by a mark, put back with it.

use crate::error::{AnalogError, SolverDomain};

use super::assembly::{Assembly, InstanceState};
use super::convolution::ConvolutionAdmission;
use super::ddt::{DdtStage, History};
use super::delay::DelayAdmission;
use super::plan::DeviceInstancePlan;

/// The tangent of one sample of a history: of the time it was taken at and of its value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct SampleTangent {
    /// `dt/dp` of its time.
    pub(super) time: f64,
    /// The derivative of its value along that motion.
    pub(super) value: f64,
}

/// The tangents of one `DDT` term's history: of the rows a companion reads, newest first, as `History` keeps them, and of its
/// derivative.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct ChargeTangent {
    /// Of the term's argument at the last two rows.
    charge: [f64; 2],
    /// Of the companion current of the newest row, as that stage computed it: the derivative the next trapezoidal stage subtracts.
    current: f64,
}

/// What a charge is at a stage and how it moves.
#[derive(Clone, Copy, Debug)]
pub(super) struct ChargeMotion {
    /// The stage.
    pub(super) stage: DdtStage,
    /// How the length of its step moves.
    pub(super) length: f64,
    /// The charge.
    pub(super) value: f64,
    /// How it moves.
    pub(super) moved: f64,
}

impl ChargeTangent {
    /// The derivative of the companion current `history` gives the charge `at`: of its three rows, of its coefficients, each of
    /// which is a number over the length of the step, and of the derivative it subtracts. That one is the current of the newest
    /// row whether the companion reads it stored or takes it again from the rows, which is the same sum.
    pub(super) fn companion_current(&self, history: &History, at: &ChargeMotion) -> f64 {
        let ChargeMotion { stage, length, value, moved } = *at;
        if stage.time_step <= 0.0 {
            return 0.0;
        }
        let (c0, c1, c2) = stage.coefficients();
        let rows = c0 * moved + c1 * self.charge[0] + c2 * self.charge[1];
        let sum = c0 * value + c1 * history.back(1) + c2 * history.back(2);
        let subtracted = if stage.subtracts_previous_current() { self.current } else { 0.0 };
        rows - sum * length / stage.time_step - subtracted
    }

    /// Records the row of a converged stage.
    pub(super) fn push(&mut self, charge: f64, current: f64) {
        self.charge = [charge, self.charge[0]];
        self.current = current;
    }

    /// The derivative of the companion current of the newest row.
    pub(super) fn current(&self) -> f64 {
        self.current
    }

    /// Adds `factor` times `other`.
    fn add_scaled(&mut self, other: &ChargeTangent, factor: f64) {
        for (charge, added) in self.charge.iter_mut().zip(other.charge) {
            *charge += factor * added;
        }
        self.current += factor * other.current;
    }

    /// Whether nothing of it moves.
    fn is_still(&self) -> bool {
        self.charge.iter().chain([&self.current]).all(|tangent| *tangent == 0.0)
    }
}

/// The tangents of the histories of one term: those its operator keeps, the others at rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct TermHistoryTangent {
    /// Of a `DDT` term.
    pub(super) charge: ChargeTangent,
    /// Of the samples of a `DELAY` or a `CONVOLUTION` term, oldest first.
    pub(super) samples: Vec<SampleTangent>,
    /// Of the real a `LAST_ACCEPTED` term keeps.
    pub(super) last_accepted: f64,
    /// Of the term's output, where it keeps one beside the solve (`TermPlan::keeps_output`).
    pub(super) output: f64,
}

impl TermHistoryTangent {
    /// Records the tangent of a value a `DELAY` term accepted, as the history admits the value.
    pub(super) fn admit_delayed(&mut self, admission: DelayAdmission, sample: SampleTangent) {
        if admission.replaces {
            self.samples.pop();
        }
        self.samples.push(sample);
        self.samples.drain(..admission.dropped);
    }

    /// Records the tangent of a value a `CONVOLUTION` term accepted, as the history admits the value.
    pub(super) fn admit_convolved(&mut self, admission: ConvolutionAdmission, sample: SampleTangent) {
        let joined = SampleTangent { time: self.samples.last().map_or(sample.time, |newest| newest.time), value: sample.value };
        match admission {
            ConvolutionAdmission::Restarts => self.samples = vec![sample],
            ConvolutionAdmission::ReplacesNewest => {
                self.samples.pop();
                self.samples.push(joined);
            }
            ConvolutionAdmission::JoinsNewest => self.samples.push(joined),
            ConvolutionAdmission::FollowsJump => self.samples.extend([joined, sample]),
            ConvolutionAdmission::Follows { drops_newest, .. } => {
                if drops_newest {
                    self.samples.pop();
                }
                self.samples.push(sample);
            }
        }
    }

    /// Adds `factor` times `other`, which holds as many samples.
    fn add_scaled(&mut self, other: &TermHistoryTangent, factor: f64) {
        self.charge.add_scaled(&other.charge, factor);
        for (sample, added) in self.samples.iter_mut().zip(&other.samples) {
            sample.time += factor * added.time;
            sample.value += factor * added.value;
        }
        self.last_accepted += factor * other.last_accepted;
        self.output += factor * other.output;
    }

    /// Whether nothing of it moves.
    fn is_still(&self) -> bool {
        self.charge.is_still() && self.last_accepted == 0.0 && self.output == 0.0 && self.samples.iter().all(|sample| *sample == SampleTangent::default())
    }
}

/// The tangents of every history of an assembly for one direction: a param, or the motion of a step's end alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HistoryTangents {
    /// By instance and term.
    terms: Vec<Vec<TermHistoryTangent>>,
}

impl HistoryTangents {
    /// The histories of `assembly` as they are now, none of which moves.
    pub fn still(assembly: &Assembly) -> HistoryTangents {
        let instances = assembly.plan.instances.iter().zip(&assembly.state);
        let of_instance = |(instance, state): (&DeviceInstancePlan, &InstanceState)| {
            let samples = (0..instance.terms.len()).map(|term| vec![SampleTangent::default(); Self::kept_samples(state, term)]);
            samples.map(|samples| TermHistoryTangent { samples, ..TermHistoryTangent::default() }).collect()
        };
        HistoryTangents { terms: instances.map(of_instance).collect() }
    }

    /// One entry per term of `assembly`, with nothing recorded.
    pub(super) fn unrecorded(assembly: &Assembly) -> HistoryTangents {
        HistoryTangents { terms: assembly.plan.instances.iter().map(|instance| vec![TermHistoryTangent::default(); instance.terms.len()]).collect() }
    }

    /// Whether no history moves.
    pub fn is_still(&self) -> bool {
        self.terms.iter().flatten().all(TermHistoryTangent::is_still)
    }

    /// Adds `factor` times `other`, entry by entry: the histories of a step whose end moves are those of the step moved as a whole and
    /// `factor` times those of its end alone. Both followed the same stages; histories of another shape are an error, and change
    /// nothing.
    pub fn add_scaled(&mut self, other: &HistoryTangents, factor: f64) -> Result<(), AnalogError> {
        let shape = |history: &HistoryTangents| -> Vec<Vec<usize>> { history.terms.iter().map(|terms| terms.iter().map(|term| term.samples.len()).collect()).collect() };
        if shape(self) != shape(other) {
            return Err(AnalogError::simple(SolverDomain::Sensitivity, "internal error: the tangents of the histories of two directions do not hold the same samples"));
        }
        for (term, added) in self.terms.iter_mut().flatten().zip(other.terms.iter().flatten()) {
            term.add_scaled(added, factor);
        }
        Ok(())
    }

    /// Adds `factor` times the charges of `other`, their currents and the outputs, and leaves the samples, which move with the times they were taken at.
    pub fn add_scaled_charges(&mut self, other: &HistoryTangents, factor: f64) {
        for (term, added) in self.terms.iter_mut().flatten().zip(other.terms.iter().flatten()) {
            term.charge.add_scaled(&added.charge, factor);
            term.output += factor * added.output;
        }
    }

    /// The tangent of the newest row of each charge, with the position of its instance, in one order for every direction of one circuit. A term that
    /// keeps no charge has 0.
    pub fn charges(&self) -> Vec<(usize, f64)> {
        self.terms.iter().enumerate().flat_map(|(instance, terms)| terms.iter().map(move |term| (instance, term.charge.charge[0]))).collect()
    }

    /// The tangents of the histories of term `term` of instance `instance`.
    pub(super) fn term(&self, instance: usize, term: usize) -> &TermHistoryTangent {
        &self.terms[instance][term]
    }

    /// The tangents of the histories of term `term` of instance `instance`, to record in.
    pub(super) fn term_mut(&mut self, instance: usize, term: usize) -> &mut TermHistoryTangent {
        &mut self.terms[instance][term]
    }

    /// The tangent of the charge of term `term` of instance `instance`; `None` where these are the tangents of another circuit.
    pub(super) fn charge(&self, instance: usize, term: usize) -> Option<&ChargeTangent> {
        self.terms.get(instance)?.get(term).map(|term| &term.charge)
    }

    /// Refuses tangents that are not those of the histories `assembly` holds now: of another circuit, or of another moment. A
    /// sample without its tangent would move by 0 in silence.
    pub(super) fn check_moment(&self, assembly: &Assembly) -> Result<(), AnalogError> {
        let refused = |what: String| AnalogError::simple(SolverDomain::Sensitivity, format!("internal error: the tangents of the histories {what}"));
        if self.terms.len() != assembly.plan.instances.len() {
            return Err(refused(format!("are of {} instances, and the circuit has {}", self.terms.len(), assembly.plan.instances.len())));
        }
        for ((instance, state), terms) in assembly.plan.instances.iter().zip(&assembly.state).zip(&self.terms) {
            if terms.len() != instance.terms.len() {
                return Err(refused(format!("give `{}` {} terms, and it has {}", instance.path, terms.len(), instance.terms.len())));
            }
            for (position, (plan, term)) in instance.terms.iter().zip(terms).enumerate() {
                let kept = Self::kept_samples(state, position);
                if term.samples.len() != kept {
                    let detail = format!("are of another moment: term `{}` of `{}` keeps {kept} samples, and {} have a tangent", plan.name, instance.path, term.samples.len());
                    return Err(refused(detail));
                }
            }
        }
        Ok(())
    }

    /// How many samples term `term` keeps: of a delay or of a convolution, whichever it is.
    fn kept_samples(state: &InstanceState, term: usize) -> usize {
        state.delay[term].points().len() + state.convolution[term].samples().len()
    }
}
