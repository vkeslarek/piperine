//! The elaborated netlist as a host lists it (§21): every instance, node, carrier, branch and definition, each by the path the
//! host probes or records it by. Reading it is the whole operation: nothing here is writable.

use piperine_ir::{Body, BranchKind, CarrierRole, InstanceHandle, Ir, IrOrigin, NatureId, Terminal};

use super::documentation::DeclaredDocs;
use super::signals::ListedSignal;

/// An instance of the design: the top, a placement, or an instance of a module with a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceInfo {
    /// Full path: `Top.adc.dac`.
    pub path: String,
    /// The module placed.
    pub module: String,
    /// The doc comments of the `let` that places it.
    pub docs: Vec<String>,
}

/// An analog node, listed by the instance that declares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeInfo {
    /// Full path.
    pub path: String,
    /// The node's nature.
    pub nature: String,
    /// The doc comments of the signal or the port.
    pub docs: Vec<String>,
}

/// A discrete carrier of an instance: a port or a signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarrierInfo {
    /// Full path.
    pub path: String,
    /// The type as the language writes it, with the length for an array of carriers.
    pub value_type: String,
    /// The doc comments of the signal or the port.
    pub docs: Vec<String>,
}

/// A branch an instance opens between two nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchInfo {
    /// The instance's full path.
    pub instance: String,
    /// The path of the positive node, or `gnd`.
    pub plus: String,
    /// The path of the negative node, or `gnd`.
    pub minus: String,
    /// `flow`, `potential` or `switch`: what is contributed to it.
    pub kind: &'static str,
}

/// A definition `c = value;`: the drive of a carrier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveInfo {
    /// The full path of the carrier driven.
    pub path: String,
    /// The doc comments of the definition.
    pub docs: Vec<String>,
}

/// The lists of an elaborated netlist.
#[derive(Debug, Default)]
pub(super) struct Netlist {
    /// Every instance.
    pub(super) instances: Vec<InstanceInfo>,
    /// Every node, ground apart.
    pub(super) nodes: Vec<NodeInfo>,
    /// Every carrier.
    pub(super) carriers: Vec<CarrierInfo>,
    /// Every branch.
    pub(super) branches: Vec<BranchInfo>,
    /// Every definition.
    pub(super) drives: Vec<DriveInfo>,
}

impl Netlist {
    /// The netlist of `ir`, documented by `docs`.
    pub(super) fn of(ir: &Ir, docs: &DeclaredDocs) -> Netlist {
        let mut netlist = Netlist { nodes: Self::nodes_of(ir, docs), ..Netlist::default() };
        for instance in ir.instances() {
            netlist.instances.push(InstanceInfo { path: instance.path().to_string(), module: instance.body().name().to_string(), docs: docs.at(instance.origin(), &["Let"]) });
            netlist.instances.extend(ir.operators_of(instance).map(|operator| InstanceInfo { path: operator.path(), module: operator.module().to_string(), docs: docs.at(operator.origin(), &["Let"]) }));
            netlist.add_body(ir, &instance, instance.body(), docs);
        }
        netlist
    }

    /// Every node of `ir`, by the instance that declares it and then in the order of the source, one whose potential is its expression
    /// included, which the solver holds no unknown for (Part II §6 rule 19).
    fn nodes_of(ir: &Ir, docs: &DeclaredDocs) -> Vec<NodeInfo> {
        let info = |path: String, nature: NatureId, origin: &IrOrigin| NodeInfo { path, nature: ir.nature(nature).name().to_string(), docs: docs.at(origin, &["Signal", "Port"]) };
        let mut nodes: Vec<_> = ir
            .nodes()
            .map(|node| {
                let owner = node.declared_by();
                let name = node.path().strip_prefix(owner.path()).unwrap_or(node.path()).trim_start_matches('.');
                ((owner.id(), ListedSignal::source_place(node.origin(), name)), info(node.path().to_string(), node.nature().id(), node.origin()))
            })
            .collect();
        for instance in ir.instances() {
            nodes.extend(ListedSignal::explicit(instance.body()).map(|signal| {
                let place = (instance.id(), ListedSignal::source_place(signal.origin, signal.name));
                (place, info(format!("{}.{}", instance.path(), signal.name), signal.nature, signal.origin))
            }));
        }
        nodes.sort_by(|(first, _), (second, _)| first.cmp(second));
        nodes.into_iter().map(|(_, node)| node).collect()
    }

    /// The carriers, branches and definitions of the instance whose body is `body`.
    fn add_body(&mut self, ir: &Ir, instance: &InstanceHandle<'_>, body: Body<'_>, docs: &DeclaredDocs) {
        let path = instance.path();
        for carrier in body.carriers().iter().filter(|carrier| carrier.role != CarrierRole::Reached) {
            let element = docs.carrier_type(&carrier.origin, &carrier.name, ir.written(&carrier.value_type));
            let value_type = carrier.count.map_or_else(|| element.clone(), |count| format!("[{element}; {count}]"));
            self.carriers.push(CarrierInfo { path: format!("{path}.{}", carrier.name), value_type, docs: docs.at(&carrier.origin, &["Signal", "Port"]) });
        }
        for branch in body.branches() {
            let (Some(plus), Some(minus)) = (Self::terminal(instance, body, branch.plus), Self::terminal(instance, body, branch.minus)) else { continue };
            let kind = match branch.kind {
                BranchKind::Flow => "flow",
                BranchKind::Potential => "potential",
                BranchKind::Switch => "switch",
            };
            self.branches.push(BranchInfo { instance: path.to_string(), plus, minus, kind });
        }
        // the potential of an explicit node is contributed against the reference (Part II §6 rule 19)
        self.branches.extend(ListedSignal::explicit(body).map(|signal| BranchInfo { instance: path.to_string(), plus: format!("{path}.{}", signal.name), minus: "gnd".to_string(), kind: "potential" }));
        for drive in body.drives() {
            let Some(carrier) = body.carriers().get(drive.carrier as usize) else { continue };
            self.drives.push(DriveInfo { path: format!("{path}.{}", carrier.name), docs: docs.at(&drive.origin, &["Definition"]) });
        }
    }

    /// The path of the node `terminal` of an instance is bound to; `None` for one that is no node of the instance.
    fn terminal(instance: &InstanceHandle<'_>, body: Body<'_>, terminal: Terminal) -> Option<String> {
        match terminal {
            Terminal::Ground => Some("gnd".to_string()),
            Terminal::Node(index) if (index as usize) < body.nodes().len() => {
                // a port is the node the placement binds it to, ground among them
                Some(instance.node(index as usize).map_or_else(|| "gnd".to_string(), |node| node.path().to_string()))
            }
            Terminal::Node(_) | Terminal::Own(_) => None,
        }
    }
}
