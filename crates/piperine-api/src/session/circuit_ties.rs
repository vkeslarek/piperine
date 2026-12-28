//! The faults of the circuit judged before the first solve of a session (`E0503`, §16), which is an equilibrium, with what
//! the host then ties to `gnd` counted as branches: the nodes it has forced (§23.1 rule 3), the impedances of the ports of
//! an `sp` run and, in a transient, the held nodes (H1). The host sources on the top's ports (§23.1 rule 1) are instances
//! of the design's `Ir` already.

use piperine_plan::{CircuitFaults, DerivativeReading, HostTie, TieKind};

use super::Session;
use crate::failure::Failure;
use crate::request::RequestAnalysis;

impl Session {
    /// `E0503` naming the parts of an island or of a loop that no value can cure, with the ties in force now. The session
    /// stays as it was, so a host that ties the circuit may run it.
    pub(super) fn require_solvable_circuit(&self) -> Result<(), Failure> {
        let ir = self.design.ir();
        let faults = CircuitFaults::of(ir).with_ties(self.ties());
        let mut found = faults.loops(DerivativeReading::Equilibrium);
        found.extend(faults.islands(&[]));
        if found.is_empty() { Ok(()) } else { Err(Failure::Circuit { faults: found }) }
    }

    /// What is tied to `gnd` in the first solve beside what the design declares.
    fn ties(&self) -> Vec<HostTie> {
        let ir = self.design.ir();
        let held = matches!(self.spec.analysis, RequestAnalysis::Transient { .. });
        let tied = ir.nodes().filter(|node| (held && node.initial_value().is_some()) || self.is_forced_at_start(node.path()));
        let mut ties: Vec<HostTie> = tied.map(|node| HostTie { node: node.id(), kind: TieKind::Source }).collect();
        if let RequestAnalysis::Sp { ports, .. } = &self.spec.analysis {
            let top = ir.top().path();
            let named = ports.iter().filter_map(|entry| ir.node_at(entry).or_else(|| ir.node_at(&format!("{top}.{entry}"))));
            ties.extend(named.map(|node| HostTie { node: node.id(), kind: TieKind::Load }));
        }
        ties
    }
}
