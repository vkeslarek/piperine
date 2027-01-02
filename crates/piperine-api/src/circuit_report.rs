//! What a person reads of the faults of a circuit (`E0503`, Part V §16): the parts and terminals first, then why. And the
//! faults a check finds in an elaborated design, where no host has tied anything yet.

use piperine_ir::{Ir, NodeId};
use piperine_plan::{CircuitFault, CircuitFaultKind, CircuitFaults, DerivativeReading};

/// How many names of one list a message gives before it says how many more.
const NAMED: usize = 8;

/// The words of one fault.
pub struct CircuitFaultText<'a>(pub &'a CircuitFault);

impl CircuitFaultText<'_> {
    /// `names` joined, cut after [`NAMED`].
    fn list(names: &[String]) -> String {
        let mut shown = names.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
        if names.len() > NAMED {
            shown.push_str(&format!(" and {} more", names.len() - NAMED));
        }
        shown
    }
}

impl std::fmt::Display for CircuitFaultText<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let fault = self.0;
        let parts = Self::list(&fault.instances);
        let nets = Self::list(&fault.nets);
        let at = if fault.terminals.is_empty() { format!("nodes {nets}") } else { format!("terminals {}; nodes {nets}", Self::list(&fault.terminals)) };
        match fault.kind {
            CircuitFaultKind::NoPathToGround => write!(
                f,
                "no path to gnd: {parts} ({at}) reach nothing but each other, so their voltages have no reference; connect one of these nodes to gnd"
            ),
            CircuitFaultKind::PotentialLoop => {
                let held = if fault.tied.is_empty() { String::new() } else { format!(", with what holds {} to gnd", Self::list(&fault.tied)) };
                let when = if fault.at_equilibrium { " in an operating point, where `ddt` is 0 and an inductor is a short" } else { "" };
                let subject = match (fault.instances.len(), fault.tied.is_empty()) {
                    (1, true) => "fixes a voltage around a loop of its own",
                    (1, false) => "closes a loop of potential sources",
                    _ => "close a loop of voltage sources or shorts",
                };
                write!(
                    f,
                    "{parts} {subject} ({at}){held}{when}, so their currents are undetermined and their voltages can contradict; remove one of them or put a resistance in series"
                )
            }
        }
    }
}

/// The faults of an elaborated design as a check finds them, with no host.
#[derive(Debug, Default)]
pub(crate) struct DesignFaults {
    /// The loops no analysis and no host can resolve: errors.
    pub(crate) certain: Vec<CircuitFault>,
    /// The islands, which a host that holds a node cures: warnings.
    pub(crate) islands: Vec<CircuitFault>,
}

impl DesignFaults {
    /// The faults of `ir`. An island that holds a node with an initial value, which a transient holds, is left out, and
    /// what the host drives a port of the top with closes no loop.
    pub(crate) fn of(ir: &Ir) -> DesignFaults {
        let faults = CircuitFaults::of(ir).without_host();
        let held: Vec<NodeId> = ir.nodes().filter(|node| node.initial_value().is_some()).map(|node| node.id()).collect();
        DesignFaults { certain: faults.loops(DerivativeReading::AnySolve), islands: faults.islands(&held) }
    }
}
