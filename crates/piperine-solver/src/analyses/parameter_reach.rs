//! [`ParameterReach`]: the nets a param's value reaches through the discrete functions of a circuit, and whether every
//! function on the way declares its derivative.
//!
//! A device may declare the partials of some functions and not of others, and a generated device declares none against a
//! param. The declared partials give the whole derivative only when no function on the way from the param to a term is
//! silent about it; otherwise the derivative is a difference of two evaluations.

use std::collections::HashSet;

use piperine_abi::raw::RawShape;
use piperine_abi::shape::index::DiscretePinIndex;
use piperine_abi::shape::specification::{Aspect, FunctionSpecification, TermEnd};
use piperine_abi::shape::view::ShapeView;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::pin_tables::{PinPlace, PinTables};

use crate::circuit::bind::{BindBound, BoundNet};
use crate::circuit::result::Result;

/// A read of a function that takes the value of a net of the reach.
struct ReachedRead {
    /// The position of the read.
    position: usize,
    /// The net.
    net: ReachedNet,
}

/// A net a pin is bound to.
struct ReachedNet {
    /// The net.
    net: DigitalNetId,
    /// Whether the pin holds the whole net: the chain of the declared partials goes from net to net, and passes by a pin on
    /// elements of an array net.
    whole: bool,
}

/// The nets a param reaches, and those among them a function computes from it with no partial that says how.
#[derive(Debug)]
pub(super) struct ParameterReach {
    /// Every net whose value may move with the param, its own included.
    reached: HashSet<DigitalNetId>,
    /// The nets of `reached` that a function without a partial lies before.
    undeclared: HashSet<DigitalNetId>,
}

impl ParameterReach {
    /// What the param on `net` reaches in `bound`.
    pub(super) fn of(bound: &BindBound, net: DigitalNetId) -> Result<ParameterReach> {
        let mut reach = ParameterReach { reached: HashSet::from([net]), undeclared: HashSet::new() };
        let plan = bound.digital.plan();
        loop {
            let before = (reach.reached.len(), reach.undeclared.len());
            for node in plan.analysis().functions() {
                let instance = node.instance as usize;
                let view = Self::view(plan.instances[instance].handle.shape(), &bound.names.instances[instance])?;
                if let Some((_, function)) = view.functions().nth(node.function_index as usize) {
                    reach.pass(&bound.names.pins[instance], function);
                }
            }
            if before == (reach.reached.len(), reach.undeclared.len()) {
                return Ok(reach);
            }
        }
    }

    /// Whether the declared partials say all of the derivative of every term by the param: no function that writes a term, or
    /// the unlimited input of a limit a term reads, takes a net of the reach that a silent function computed, or takes one without
    /// a partial by it; and no steady gain of a convolution, whose function never declares one (ABI §7.3, condition 4) and is
    /// differenced along the nets whose derivative is known, takes a net that a silent function computed. A term with no end is in
    /// no equation, so a function that writes such terms alone is not asked.
    pub(super) fn is_declared(&self, bound: &BindBound) -> Result<bool> {
        for (instance, sites) in bound.names.pins.iter().enumerate() {
            let view = Self::view(bound.analog.plan().shape(instance), &bound.names.instances[instance])?;
            let silent = view
                .functions()
                .map(|(_, function)| function)
                .filter(|function| !Self::is_of_unlinked_terms(&view, function))
                .any(|function| {
                    let differentiated = Self::writes(function, &[Aspect::TermValue, Aspect::LimitProposed]);
                    let differenced = Self::writes(function, &[Aspect::TermSteadyGain]);
                    self.reached_reads(sites, function).any(|read| {
                        let unknown = self.is_unknown(&read.net);
                        (differentiated && (unknown || !Self::declares(function, read.position))) || (differenced && unknown)
                    })
                });
            if silent {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether every write of `function` is the value of a term with no end.
    fn is_of_unlinked_terms(view: &ShapeView<'_>, function: &FunctionSpecification<'_>) -> bool {
        let has_no_end = |index: u32| view.terms().nth(index as usize).is_some_and(|(_, term)| term.positive == TermEnd::Ground && term.negative == TermEnd::Ground);
        !function.writes.is_empty() && function.writes.iter().all(|typed| typed.write.aspect() == Aspect::TermValue && has_no_end(typed.write.index()))
    }

    /// The view of `shape`, the shape of the instance at `path`.
    fn view<'s>(shape: &'s RawShape<'s>, path: &str) -> Result<ShapeView<'s>> {
        ShapeView::of(shape).map_err(|error| AnalogError::simple(SolverDomain::Sensitivity, format!("`{path}`: {error}")))
    }

    /// Adds what `function`, whose pins are bound to `sites`, writes from a net of the reach.
    fn pass(&mut self, sites: &PinTables<BoundNet>, function: &FunctionSpecification<'_>) {
        let reads: Vec<ReachedRead> = self.reached_reads(sites, function).collect();
        if reads.is_empty() {
            return;
        }
        let silent = reads.iter().any(|read| self.is_unknown(&read.net) || !Self::declares(function, read.position));
        for written in function.writes.iter().filter_map(|typed| Self::net_of(sites, typed.write.aspect(), typed.write.index())) {
            self.reached.insert(written.net);
            if silent || !written.whole {
                self.undeclared.insert(written.net);
            }
        }
    }

    /// Whether the declared partials do not say how what a pin on `net` holds moves with the param.
    fn is_unknown(&self, net: &ReachedNet) -> bool {
        !net.whole || self.undeclared.contains(&net.net)
    }

    /// Whether `function` writes one of `aspects`.
    fn writes(function: &FunctionSpecification<'_>, aspects: &[Aspect]) -> bool {
        function.writes.iter().any(|typed| aspects.contains(&typed.write.aspect()))
    }

    /// The reads of `function` that take the value of a net of the reach.
    fn reached_reads<'r>(&'r self, sites: &'r PinTables<BoundNet>, function: &'r FunctionSpecification<'_>) -> impl Iterator<Item = ReachedRead> {
        function
            .reads
            .iter()
            .enumerate()
            .filter_map(move |(position, typed)| Some(ReachedRead { position, net: Self::net_of(sites, typed.read.aspect(), typed.read.index())? }))
            .filter(move |read| self.reached.contains(&read.net.net))
    }

    /// Whether `function` declares a partial by its read at `position`.
    fn declares(function: &FunctionSpecification<'_>, position: usize) -> bool {
        function.partials.iter().any(|partial| partial.read.position() as usize == position)
    }

    /// The net behind the discrete pin at table row `index`, when `aspect` is its value.
    fn net_of(sites: &PinTables<BoundNet>, aspect: Aspect, index: u32) -> Option<ReachedNet> {
        if aspect != Aspect::DiscretePinValue {
            return None;
        }
        match sites.get(PinPlace::Discrete(DiscretePinIndex::at(index)))? {
            BoundNet::Net(net) => Some(ReachedNet { net: *net, whole: true }),
            BoundNet::ArrayElement { net, .. } | BoundNet::ArrayWindow { net, .. } => Some(ReachedNet { net: *net, whole: false }),
            _ => None,
        }
    }
}
