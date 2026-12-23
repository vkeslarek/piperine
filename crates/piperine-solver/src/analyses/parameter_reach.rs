//! [`ParameterReach`]: the nets a param's value reaches through the discrete functions of a circuit, and whether every
//! function on the way declares its derivative.
//!
//! A device may declare the partials of some functions and not of others, and a generated device declares none against a
//! param. The declared partials give the whole derivative only when no function on the way from the param to a term is
//! silent about it; otherwise the derivative is a difference of two evaluations.

use std::collections::HashSet;

use piperine_abi::raw::RawShape;
use piperine_abi::shape::index::DiscretePinIndex;
use piperine_abi::shape::specification::{Aspect, FunctionSpecification};
use piperine_abi::shape::view::ShapeView;
use piperine_analog_solver::error::{AnalogError, SolverDomain};
use piperine_digital_solver::net::DigitalNetId;
use piperine_digital_solver::pin_tables::{PinPlace, PinTables};

use crate::circuit::bind::{BindBound, BoundNet};
use crate::circuit::result::Result;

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

    /// Whether the declared partials say all of the derivative of every term by the param: no function that writes a term
    /// reads a net of the reach that a silent function computed, or reads one without a partial by it.
    pub(super) fn is_declared(&self, bound: &BindBound) -> Result<bool> {
        for (instance, sites) in bound.names.pins.iter().enumerate() {
            let view = Self::view(bound.analog.plan().shape(instance), &bound.names.instances[instance])?;
            let silent = view
                .functions()
                .map(|(_, function)| function)
                .filter(|function| function.writes.iter().any(|typed| typed.write.aspect() == Aspect::TermValue))
                .any(|function| self.reached_reads(sites, function).any(|(read, net)| self.undeclared.contains(&net) || !Self::declares(function, read)));
            if silent {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The view of `shape`, the shape of the instance at `path`.
    fn view<'s>(shape: &'s RawShape<'s>, path: &str) -> Result<ShapeView<'s>> {
        ShapeView::of(shape).map_err(|error| AnalogError::simple(SolverDomain::Sensitivity, format!("`{path}`: {error}")))
    }

    /// Adds what `function`, whose pins are bound to `sites`, writes from a net of the reach.
    fn pass(&mut self, sites: &PinTables<BoundNet>, function: &FunctionSpecification<'_>) {
        let reads: Vec<(usize, DigitalNetId)> = self.reached_reads(sites, function).collect();
        if reads.is_empty() {
            return;
        }
        let silent = reads.iter().any(|(read, net)| self.undeclared.contains(net) || !Self::declares(function, *read));
        for net in function.writes.iter().filter_map(|typed| Self::net_of(sites, typed.write.aspect(), typed.write.index())) {
            self.reached.insert(net);
            if silent {
                self.undeclared.insert(net);
            }
        }
    }

    /// The reads of `function` that take the value of a net of the reach, each with its position and the net.
    fn reached_reads<'r>(&'r self, sites: &'r PinTables<BoundNet>, function: &'r FunctionSpecification<'_>) -> impl Iterator<Item = (usize, DigitalNetId)> {
        function
            .reads
            .iter()
            .enumerate()
            .filter_map(move |(position, typed)| Some((position, Self::net_of(sites, typed.read.aspect(), typed.read.index())?)))
            .filter(move |(_, net)| self.reached.contains(net))
    }

    /// Whether `function` declares a partial by its read at `position`.
    fn declares(function: &FunctionSpecification<'_>, position: usize) -> bool {
        function.partials.iter().any(|partial| partial.read.position() as usize == position)
    }

    /// The net behind the discrete pin at table row `index`, when `aspect` is its value.
    fn net_of(sites: &PinTables<BoundNet>, aspect: Aspect, index: u32) -> Option<DigitalNetId> {
        if aspect != Aspect::DiscretePinValue {
            return None;
        }
        match sites.get(PinPlace::Discrete(DiscretePinIndex::at(index)))? {
            BoundNet::Net(net) | BoundNet::ArrayElement { net, .. } | BoundNet::ArrayWindow { net, .. } => Some(*net),
            _ => None,
        }
    }
}
