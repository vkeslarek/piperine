//! [`NoiseResponses`]: the private pins of a shape whose value only an analysis that injects noise moves (ABI §7.2).

use std::collections::{BTreeMap, BTreeSet};

use piperine_abi::shape::specification::{Aspect, FunctionSpecification, Linkage, SmallSignalSourceKind, TermEnd};
use piperine_abi::shape::view::ShapeView;

/// The noise responses of a shape, by `ContinuousPinIndex`: each private pin whose equation reads only the values of
/// small-signal sources of kind `NOISE` and noise responses. A partial against one, of an equation that is not one's own,
/// is asked only where noise is injected: everywhere else the response solves to 0 by its own equation, which stays whole,
/// and the matrix is block triangular without it.
pub(crate) struct NoiseResponses {
    /// The pins, by index.
    pins: BTreeSet<u32>,
    /// The pins each term counts, by term index.
    ends: Vec<Vec<u32>>,
}

impl NoiseResponses {
    /// The noise responses of the shape `view` reads.
    pub(crate) fn of(view: &ShapeView<'_>) -> NoiseResponses {
        let ends: Vec<Vec<u32>> = view
            .terms()
            .map(|(_, term)| {
                [term.positive, term.negative]
                    .into_iter()
                    .filter_map(|end| match end {
                        TermEnd::Pin(pin) => Some(pin.position()),
                        _ => None,
                    })
                    .collect()
            })
            .collect();
        // what the equation of each pin reads
        let mut equations: BTreeMap<u32, Vec<(Aspect, u32)>> = BTreeMap::new();
        for (_, function) in view.functions() {
            for (pins, read) in Self::term_partials(function, &ends) {
                for pin in pins {
                    equations.entry(*pin).or_default().push(read);
                }
            }
        }
        let noise = |index: u32| view.tables().small_signal_sources.get(index as usize).is_some_and(|source| source.kind == SmallSignalSourceKind::Noise);
        // those a source of noise reaches, through the equations of pins reached before
        let mut reached = BTreeSet::new();
        loop {
            let before = reached.len();
            for (pin, reads) in &equations {
                let moved = reads.iter().any(|(aspect, index)| match aspect {
                    Aspect::SmallSignalSourceValue => noise(*index),
                    Aspect::ContinuousPinValue => reached.contains(index),
                    _ => false,
                });
                if moved {
                    reached.insert(*pin);
                }
            }
            if reached.len() == before {
                break;
            }
        }
        let private = |pin: u32| view.tables().continuous_pins.get(pin as usize).is_some_and(|pin| pin.linkage == Linkage::private());
        let mut pins: BTreeSet<u32> = reached.into_iter().filter(|pin| private(*pin)).collect();
        loop {
            let before = pins.len();
            for (pin, reads) in &equations {
                let closed = reads.iter().all(|(aspect, index)| match aspect {
                    Aspect::SmallSignalSourceValue => noise(*index),
                    Aspect::ContinuousPinValue => pins.contains(index),
                    _ => false,
                });
                if !closed {
                    pins.remove(pin);
                }
            }
            if pins.len() == before {
                break;
            }
        }
        NoiseResponses { pins, ends }
    }

    /// Of each partial of a term's value in `function`: the pins the term counts and what it is differentiated against.
    fn term_partials<'e>(function: &'e FunctionSpecification<'_>, ends: &'e [Vec<u32>]) -> impl Iterator<Item = (&'e [u32], (Aspect, u32))> + 'e {
        function.partials.iter().filter_map(move |partial| {
            let write = function.writes.get(partial.write.position() as usize)?.write;
            let read = function.reads.get(partial.read.position() as usize)?.read;
            if write.aspect() != Aspect::TermValue {
                return None;
            }
            Some((ends.get(write.index() as usize)?.as_slice(), (read.aspect(), read.index())))
        })
    }

    /// Whether partial `position` of `function` is asked only where noise is injected: it is against a noise response and of
    /// a term that counts a pin that is none.
    pub(crate) fn only_injected(&self, function: &FunctionSpecification<'_>, position: usize) -> bool {
        let Some(partial) = function.partials.get(position) else { return false };
        let (Some(write), Some(read)) = (function.writes.get(partial.write.position() as usize), function.reads.get(partial.read.position() as usize)) else { return false };
        let against = read.read.aspect() == Aspect::ContinuousPinValue && self.pins.contains(&read.read.index());
        let term = write.write.aspect() == Aspect::TermValue;
        against && term && self.ends.get(write.write.index() as usize).is_some_and(|ends| ends.iter().any(|pin| !self.pins.contains(pin)))
    }
}
