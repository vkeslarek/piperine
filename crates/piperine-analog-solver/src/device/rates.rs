//! Rate unknowns (§14.5.2, §17.2 Resolution): an unknown whose row is a pure differentiator,
//! `g·r + d/dt q = 0` and nothing else, is the rate of the state `q`. A `ddt` whose result is read
//! anywhere but as a whole addend writes one (its private pin `d<k>.rate`, ABI §6.1), and so does a
//! model that writes the row itself. A state that reads such an unknown — a `ddt` of a `ddt` — has
//! the tolerance the rate is known to: the inner state's tolerance over the step (Appendix C.2).
//! `Differentiators` finds the rate unknowns from the declared terms alone and gives every
//! `TIME_DERIVATIVE` term the rates its value reads.

use std::collections::HashMap;

use piperine_abi::shape::specification::TermOperator;

use super::plan::{DeviceInstancePlan, TermPlan};

/// A `TIME_DERIVATIVE` term's read of a rate unknown: where its partial against the rate is, and the
/// two terms that make the rate's row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RateRead {
    /// The position, in the reading term's writer, of its partial against the rate.
    pub partial: usize,
    /// The position, among the circuit's `TIME_DERIVATIVE` terms in instance and term order, of the state the rate
    /// differentiates.
    pub state: usize,
    /// The instance and term of the row's `DIRECT` term, `g·r`, and the position of `g` in its writer.
    pub direct: (usize, usize, usize),
}

/// A `TIME_DERIVATIVE` term that reads rate unknowns: its instance, its term and its position among the circuit's
/// `TIME_DERIVATIVE` terms, in instance and term order (the order of `Assembly::ddt_states`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RateReader {
    /// The instance of the term.
    pub instance: usize,
    /// The term.
    pub term: usize,
    /// Its position among the circuit's states.
    pub state: usize,
}

/// The rate unknowns of a bound circuit, found from the terms that name each row.
#[derive(Debug, Default)]
pub(crate) struct Differentiators {
    /// Per row index, the `(instance, term)` of every term that names it as an end.
    rows: HashMap<usize, Vec<(usize, usize)>>,
    /// Per `(instance, term)` of a `TIME_DERIVATIVE` term, its position among the circuit's states.
    states: HashMap<(usize, usize), usize>,
}

impl Differentiators {
    /// The rows of `instances`, each with the terms that name it.
    pub fn of(instances: &[DeviceInstancePlan]) -> Differentiators {
        let mut rows: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
        let mut states = HashMap::new();
        for (i, inst) in instances.iter().enumerate() {
            for (t, term) in inst.terms.iter().enumerate() {
                for end in [&term.plus, &term.minus].into_iter().flatten() {
                    if let Some(row) = end.index() {
                        rows.entry(row).or_default().push((i, t));
                    }
                }
                if term.operator == TermOperator::TimeDerivative {
                    let position = states.len();
                    states.insert((i, t), position);
                }
            }
        }
        Differentiators { rows, states }
    }

    /// Gives every `TIME_DERIVATIVE` term of `instances` the rate unknowns its value reads, and returns those terms.
    pub fn link(&self, instances: &mut [DeviceInstancePlan]) -> Vec<RateReader> {
        let mut found = Vec::new();
        for (i, inst) in instances.iter().enumerate() {
            for (t, term) in inst.terms.iter().enumerate().filter(|(_, term)| term.operator == TermOperator::TimeDerivative) {
                let reads: Vec<RateRead> = term
                    .direct
                    .iter()
                    .filter_map(|(partial, column)| {
                        let (state, direct) = self.rate(instances, column.index()?)?;
                        Some(RateRead { partial: *partial, state, direct })
                    })
                    .collect();
                if let (false, Some(state)) = (reads.is_empty(), self.states.get(&(i, t))) {
                    found.push((RateReader { instance: i, term: t, state: *state }, reads));
                }
            }
        }
        let mut readers = Vec::with_capacity(found.len());
        for (reader, reads) in found {
            instances[reader.instance].terms[reader.term].rates = reads;
            readers.push(reader);
        }
        readers
    }

    /// The state and the direct term of row `row` when it is a pure differentiator: two terms name it,
    /// one `TIME_DERIVATIVE` and one `DIRECT` whose value reads the row's own unknown and nothing else.
    fn rate(&self, instances: &[DeviceInstancePlan], row: usize) -> Option<(usize, (usize, usize, usize))> {
        let named = self.rows.get(&row)?;
        let [first, second] = named.as_slice() else { return None };
        let term = |(i, t): (usize, usize)| &instances[i].terms[t];
        let (state, direct) = match (term(*first).operator, term(*second).operator) {
            (TermOperator::TimeDerivative, TermOperator::Direct) => (*first, *second),
            (TermOperator::Direct, TermOperator::TimeDerivative) => (*second, *first),
            _ => return None,
        };
        let partial = Self::own_partial(term(direct), row)?;
        Some((*self.states.get(&state)?, (direct.0, direct.1, partial)))
    }

    /// The position of the partial of `term` against unknown `row`, when that is its only partial.
    fn own_partial(term: &TermPlan, row: usize) -> Option<usize> {
        let [(partial, column)] = term.direct.as_slice() else { return None };
        (term.via.is_empty() && column.index() == Some(row)).then_some(*partial)
    }
}
