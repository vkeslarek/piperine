//! [`NoiseResponses`]: the unknowns of a shape whose value only an analysis that injects noise moves (ABI §7.2).

use std::collections::{BTreeMap, BTreeSet};

use piperine_abi::shape::specification::{Aspect, FunctionSpecification, Linkage, Read, SmallSignalSourceKind, TermEnd};
use piperine_abi::shape::view::ShapeView;

/// An unknown a device gives an equation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ShapeUnknown {
    /// A private continuous pin, by `ContinuousPinIndex`: its equation is what the terms that count it give. A pin that is
    /// not private has equations of others too.
    Pin(u32),
    /// The output of a term that names no pin, by `TermIndex`: its equation is the term.
    Output(u32),
}

/// The noise responses of a shape: each unknown whose equation reads only the values of small-signal sources of kind `NOISE`
/// and noise responses. A partial against one, of an equation that is not one's own, is asked only where noise is injected:
/// everywhere else the response solves to 0 by its own equation, which stays whole, and the matrix is block triangular
/// without it.
pub(crate) struct NoiseResponses {
    responses: BTreeSet<ShapeUnknown>,
    /// The equations each term adds to, by term index.
    equations: Vec<Vec<ShapeUnknown>>,
}

impl NoiseResponses {
    /// The noise responses of the shape `view` reads.
    pub(crate) fn of(view: &ShapeView<'_>) -> NoiseResponses {
        let private = |pin: u32| view.tables().continuous_pins.get(pin as usize).is_some_and(|pin| pin.linkage == Linkage::private());
        let equations: Vec<Vec<ShapeUnknown>> = view
            .terms()
            .enumerate()
            .map(|(index, (_, term))| {
                let ends = [term.positive, term.negative];
                if ends.iter().all(|end| !matches!(end, TermEnd::Pin(_))) {
                    return vec![ShapeUnknown::Output(index as u32)];
                }
                ends.into_iter()
                    .filter_map(|end| match end {
                        TermEnd::Pin(pin) => Some(ShapeUnknown::Pin(pin.position())),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        // what each equation reads
        let mut reads: BTreeMap<ShapeUnknown, Vec<Read>> = BTreeMap::new();
        for (_, function) in view.functions() {
            for (term, read) in Self::term_partials(function) {
                for unknown in equations.get(term).into_iter().flatten() {
                    reads.entry(*unknown).or_default().push(read);
                }
            }
        }
        let noise = |index: u32| view.tables().small_signal_sources.get(index as usize).is_some_and(|source| source.kind == SmallSignalSourceKind::Noise);
        // those a source of noise reaches, through the equations of unknowns reached before
        let mut reached = BTreeSet::new();
        loop {
            let before = reached.len();
            for (unknown, read) in &reads {
                let moved = read.iter().any(|read| match Self::unknown(*read) {
                    Some(other) => reached.contains(&other),
                    None => read.aspect() == Aspect::SmallSignalSourceValue && noise(read.index()),
                });
                if moved {
                    reached.insert(*unknown);
                }
            }
            if reached.len() == before {
                break;
            }
        }
        let mut responses: BTreeSet<ShapeUnknown> = reached
            .into_iter()
            .filter(|unknown| match unknown {
                ShapeUnknown::Pin(pin) => private(*pin),
                ShapeUnknown::Output(_) => true,
            })
            .collect();
        loop {
            let before = responses.len();
            for (unknown, read) in &reads {
                let closed = read.iter().all(|read| match Self::unknown(*read) {
                    Some(other) => responses.contains(&other),
                    None => read.aspect() == Aspect::SmallSignalSourceValue && noise(read.index()),
                });
                if !closed {
                    responses.remove(unknown);
                }
            }
            if responses.len() == before {
                break;
            }
        }
        NoiseResponses { responses, equations }
    }

    /// The unknown `read` reads; `None` for a read of anything else.
    fn unknown(read: Read) -> Option<ShapeUnknown> {
        match read.aspect() {
            Aspect::ContinuousPinValue => Some(ShapeUnknown::Pin(read.index())),
            Aspect::TermOutput => Some(ShapeUnknown::Output(read.index())),
            _ => None,
        }
    }

    /// Of each partial of a term's value in `function`: the term and what it is differentiated against.
    fn term_partials<'f>(function: &'f FunctionSpecification<'_>) -> impl Iterator<Item = (usize, Read)> + 'f {
        function.partials.iter().filter_map(|partial| {
            let write = function.writes.get(partial.write.position() as usize)?.write;
            let read = function.reads.get(partial.read.position() as usize)?.read;
            (write.aspect() == Aspect::TermValue).then(|| (write.index() as usize, read))
        })
    }

    /// Whether partial `position` of `function` is asked only where noise is injected: it is against a noise response and of
    /// a term that adds to an equation that is none's.
    pub(crate) fn only_injected(&self, function: &FunctionSpecification<'_>, position: usize) -> bool {
        let Some(partial) = function.partials.get(position) else { return false };
        let (Some(write), Some(read)) = (function.writes.get(partial.write.position() as usize), function.reads.get(partial.read.position() as usize)) else { return false };
        let against = Self::unknown(read.read).is_some_and(|unknown| self.responses.contains(&unknown));
        let term = write.write.aspect() == Aspect::TermValue;
        against && term && self.equations.get(write.write.index() as usize).is_some_and(|equations| equations.iter().any(|unknown| !self.responses.contains(unknown)))
    }
}
