//! A node a host names forceable has a row of its own, and is held at a voltage and released (feature `host-iii`).

use piperine_device_fixtures::circuits::CircuitBuilding;
use piperine_solver::prelude::{AnalogVariable, BranchIdentifier, CircuitInstance};

/// The circuits of this file and what is read of them.
struct NodeForce;

impl NodeForce {
    /// Every unknown of `circuit`, in the order of its index.
    fn unknowns(circuit: &CircuitInstance) -> Vec<AnalogVariable> {
        let mut unknowns: Vec<(usize, AnalogVariable)> =
            circuit.netlist().all_references().into_iter().filter_map(|reference| Some((reference.index()?, reference.variable().as_ref().clone()))).collect();
        unknowns.sort_by_key(|(index, _)| *index);
        unknowns.into_iter().map(|(_, variable)| variable).collect()
    }

    /// The names of the discrete nets of `circuit`, in the order of their ids.
    fn discrete_nets(circuit: &CircuitInstance) -> Vec<String> {
        circuit.bound().digital.plan().nets.iter().map(|net| net.name.clone()).collect()
    }

    /// The labels of the signals `circuit` lists, sorted.
    fn signals(circuit: &CircuitInstance) -> Vec<String> {
        let mut labels: Vec<String> = circuit.nets().iter().map(ToString::to_string).collect();
        labels.sort();
        labels
    }
}

/// The row of a forceable node is one unknown and its net is one net, each the last: none of the others moves, and the
/// list of the circuit's signals does not have it. Naming the node again adds nothing.
#[test]
fn a_forceable_node_appends_one_unknown() {
    let (mut circuit, _) = CircuitBuilding::divider_fixture("RcTop");
    let (unknowns, nets, signals) = (NodeForce::unknowns(&circuit), NodeForce::discrete_nets(&circuit), NodeForce::signals(&circuit));

    for _ in 0..2 {
        circuit.forceable("mid").expect("a node of the circuit");
        let with_row = NodeForce::unknowns(&circuit);
        assert_eq!(with_row[..unknowns.len()], unknowns[..], "no unknown moves");
        assert_eq!(with_row[unknowns.len()..], [AnalogVariable::Branch(BranchIdentifier::from("force(mid)"))]);
        let with_net = NodeForce::discrete_nets(&circuit);
        assert_eq!(with_net[..nets.len()], nets[..], "no net moves");
        assert_eq!(with_net[nets.len()..], ["$force:mid"]);
        assert_eq!(NodeForce::signals(&circuit), signals, "the row is no signal of the circuit");
    }
}

/// A circuit with no forceable node has no row and no net of one, and a refused name leaves it so: `gnd`, and a name that
/// is no node.
#[test]
fn no_forceable_node_leaves_the_netlist() {
    let (mut circuit, _) = CircuitBuilding::divider_fixture("RcTop");
    let (unknowns, nets) = (NodeForce::unknowns(&circuit), NodeForce::discrete_nets(&circuit));
    assert!(!unknowns.iter().any(|unknown| matches!(unknown, AnalogVariable::Branch(branch) if branch.component.starts_with("force("))));
    assert!(!nets.iter().any(|net| net.starts_with("$force:")));

    for (name, fragment) in [("gnd", "reference node"), ("nowhere", "no node has that name")] {
        let refusal = circuit.forceable(name).expect_err("refused").to_string();
        assert!(refusal.contains(&format!("`{name}`")) && refusal.contains(fragment), "{refusal}");
        assert_eq!(NodeForce::unknowns(&circuit), unknowns);
        assert_eq!(NodeForce::discrete_nets(&circuit), nets);
    }
}
