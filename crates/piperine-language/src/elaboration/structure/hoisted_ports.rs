//! What a hoisted placement gives the ports of its module (`hoist.rs`): a node port is the caller's terminals, an `out` and a resolved
//! port the caller's own carriers, an `in` port a carrier of the frame the caller's value defines. A bundle port is given field by
//! field (§7 rule 8), as at a placement that keeps its body (`bundles.rs`): each field is a port of its own direction, given the
//! field of the same name of the bundle the argument names, or what a literal writes at it.

use super::StructureLowering;
use super::bundles::{LeafSource, PlacedModule};
use piperine_ir::{CarrierWindow, ExpressionId as LoweredExpr, Terminal};

use crate::elaboration::digital::array_places::ElementRun;
use crate::elaboration::digital::carrier_arrays::ArrayShape;
use crate::elaboration::digital::carriers::CarrierFrame;
use crate::elaboration::digital::elements::ArrayBase;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{BodyExpressionId, BundlePlace, DeclarationId};

/// A port of a hoisted module, or a field of a bundle port of it, with what the placement gives it.
pub(super) struct GivenPort {
    /// The port or the field.
    pub(super) port: DeclarationId,
    /// What it is given.
    source: LeafSource,
    /// The argument that gives it, as written: the value a literal writes at the field, else the argument of the port.
    argument: BodyExpressionId,
    /// How the frame holds it.
    role: PortRole,
}

/// How the frame of a hoisted placement holds a port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PortRole {
    /// The caller's terminals.
    Node,
    /// The caller's carriers, driven by the frame.
    Out,
    /// The caller's carriers, which both drive.
    Resolved,
    /// A carrier of the frame, defined by the caller's value.
    In,
}

/// An `out` port of a hoisted placement given an element or a sub-array of an array of carriers of the caller.
pub(super) struct HandedWindow {
    /// The port.
    pub(super) port: DeclarationId,
    /// The argument as written.
    pub(super) argument: BodyExpressionId,
    /// The caller's array, a carrier of the body.
    pub(super) carrier: u32,
    /// The elements the port is given.
    pub(super) window: CarrierWindow,
}

/// What the ports of a hoisted placement are connected to, beside what its frame holds of them.
#[derive(Default)]
pub(super) struct PortConnections {
    /// The `out` ports given part of an array of carriers of the caller.
    pub(super) windows: Vec<HandedWindow>,
    /// Each resolved port with the carriers of the caller's that stand for it.
    pub(super) resolved: Vec<(DeclarationId, std::ops::Range<u32>)>,
    /// Each array port of nodes with the caller's terminal for each element.
    pub(super) node_arrays: Vec<(DeclarationId, Vec<Terminal>)>,
}

impl StructureLowering<'_, '_, '_> {
    /// The ports of `ports` that are no operand, each with what its argument in `bound` gives it; a bundle port as its fields.
    /// `None` after a diagnostic.
    pub(super) fn given_ports(&mut self, scope: &ElaboratorScope, ports: &[DeclarationId], bound: &[Option<BodyExpressionId>]) -> Option<Vec<GivenPort>> {
        let mut given = Vec::with_capacity(ports.len());
        for (slot, port) in ports.iter().enumerate() {
            if self.is_operand(*port) {
                continue;
            }
            let Some(argument) = bound.get(slot).copied().flatten() else {
                self.unexplained("a carrier port of a module with a result is given nothing");
                return None;
            };
            if !self.state.design.is_bundle_owner(*port) {
                given.push(GivenPort { port: *port, source: LeafSource::Expression(argument), argument, role: self.port_role(*port) });
                continue;
            }
            let fields = self.bundle_sources(scope, *port, argument)?;
            if fields.len() != self.state.design.bundle_leaves(*port).iter().filter(|leaf| !leaf.nested).count() {
                self.unexplained("a field of a bundle port of a module with a result is given nothing");
                return None;
            }
            for (field, source) in fields {
                let argument = source.written().unwrap_or(argument);
                given.push(GivenPort { port: field, source, argument, role: self.port_role(field) });
            }
        }
        Some(given)
    }

    /// How the frame of a hoisted placement holds the port `port`.
    fn port_role(&self, port: DeclarationId) -> PortRole {
        match self.state.types.carrier(port) {
            _ if self.state.types.node_array(port).is_some() => PortRole::Node,
            None => PortRole::Node,
            Some(_) if self.is_out_port(port) => PortRole::Out,
            Some(carrier) if self.state.types.resolved_nature(carrier).is_some() => PortRole::Resolved,
            Some(_) => PortRole::In,
        }
    }

    /// Connects the ports `given` of the module `placed`, whose frame `frame` is not open yet: the `out` ports first, then the resolved
    /// ones, then the nodes. `through_a_template` tells a placement whose module only this elaboration knows. `None` after a
    /// diagnostic.
    pub(super) fn connect_given_ports(&mut self, scope: &mut ElaboratorScope, (placed, through_a_template): (PlacedModule<'_>, bool), frame: &mut CarrierFrame, given: &[GivenPort]) -> Option<PortConnections> {
        let mut connections = PortConnections::default();
        for port in given.iter().filter(|given| given.role == PortRole::Out) {
            // an array of no element has no carrier on either side, so it binds nothing (§1.2.3)
            if self.gives_no_element(scope, &port.source) {
                continue;
            }
            let (carrier, window) = self.given_carrier(scope, placed, port)?;
            if through_a_template && !self.may_hand_over(scope, carrier, port.argument) {
                return None;
            }
            match window {
                None => {
                    frame.carriers.insert(port.port, carrier);
                }
                Some(window) => connections.windows.push(HandedWindow { port: port.port, argument: port.argument, carrier, window }),
            }
        }
        for port in given.iter().filter(|given| given.role == PortRole::Resolved) {
            if self.gives_no_element(scope, &port.source) {
                continue;
            }
            let carriers = self.connect_resolved_port(scope, placed, frame, port)?;
            connections.resolved.push((port.port, carriers));
        }
        for port in given.iter().filter(|given| given.role == PortRole::Node) {
            let span = self.state.design.expression_node(port.argument).span;
            let terminals = self.leaf_terminals(scope, port.port, &port.source, span)?;
            if self.state.types.node_array(port.port).is_some() {
                connections.node_arrays.push((port.port, terminals));
            } else if let [terminal] = terminals.as_slice() {
                frame.nodes.insert(port.port, *terminal);
            } else {
                self.unexplained("a node port of a module with a result is given no one node");
                return None;
            }
        }
        Some(connections)
    }

    /// The carriers of the caller's the resolved port `given` of `frame` stands for: the drive the callee writes is the body's drive of
    /// the net. `None` after a diagnostic.
    fn connect_resolved_port(&mut self, scope: &mut ElaboratorScope, placed: PlacedModule<'_>, frame: &mut CarrierFrame, given: &GivenPort) -> Option<std::ops::Range<u32>> {
        let span = self.state.design.expression_node(given.argument).span;
        let Some(run) = self.leaf_run(scope, &given.source, span) else {
            let (carrier, _) = self.given_carrier(scope, placed, given)?;
            frame.carriers.insert(given.port, carrier);
            return Some(carrier..carrier + 1);
        };
        let run = run?;
        if run.shape.dims.is_empty() {
            frame.carriers.insert(given.port, run.first);
        } else {
            frame.resolved_arrays.insert(given.port, (run.first, run.shape.clone()));
        }
        Some(run.carriers())
    }

    /// The carrier of the caller, and the window of it, that `given` is. `None` after a diagnostic.
    fn given_carrier(&mut self, scope: &mut ElaboratorScope, placed: PlacedModule<'_>, given: &GivenPort) -> Option<(u32, Option<CarrierWindow>)> {
        let span = self.state.design.expression_node(given.argument).span;
        self.leaf_carrier(scope, placed, given.port, &given.source, span)
    }

    /// Defines the carrier of the frame `frame` that each `in` port of `given` is by the caller's value, read in `scope` under the
    /// caller's generic arguments, `caller`.
    pub(super) fn define_in_ports(&mut self, scope: &ElaboratorScope, frame: usize, given: &[GivenPort], caller: &crate::types::Substitution) {
        for port in given.iter().filter(|given| given.role == PortRole::In) {
            // an array of no element has no carrier
            let Some(carrier) = self.state.structure.frames[frame].carriers.get(&port.port).copied() else { continue };
            let origin = self.expression_origin(port.argument);
            // the caller's expression reads the caller's generic names, not the callee's
            let callee = self.state.constants.set_substitution(caller.clone());
            let value = match &port.source {
                LeafSource::Expression(expression) => self.digital().lower_drive_value(scope, *expression, None).map(|(value, _)| value),
                LeafSource::Leaf(from) => self.leaf_value(scope, from, port.argument),
            };
            self.state.constants.set_substitution(callee);
            if let Some(value) = value {
                self.digital().define_whole(carrier, value, origin);
            }
        }
    }

    /// The value of the carrier field `from` of a bundle of the caller, at the element of an array of bundles its place names, given by
    /// `argument`: that of its carrier, or of the elements of it. `None` after a diagnostic.
    fn leaf_value(&mut self, scope: &ElaboratorScope, from: &BundlePlace, argument: BodyExpressionId) -> Option<LoweredExpr> {
        let origin = self.expression_origin(argument);
        let span = self.state.design.expression_node(argument).span;
        let Some((carrier, window)) = self.named_leaf_carrier(scope, from, span) else {
            self.unexplained("a carrier port or field was given no carrier");
            return None;
        };
        let Some(window) = window else { return Some(self.digital().carrier_read(carrier, origin)) };
        // a definition reads the carriers as digital code does, wherever the placement stands
        let reading = ElaboratorScope::sub_scope(scope);
        let first = self.digital().wide_integer(window.first, &origin);
        let run = ElementRun { first: ArrayBase::of_carrier(carrier).element(first, Some(window.first)), shape: ArrayShape::dense(window.length.into_iter().collect()) };
        Some(self.digital().run_read(&reading, &run, &origin))
    }

    /// Whether every array `argument` gives the port `port` agrees in shape with it, field by field for a bundle port: the port's
    /// lengths are read under the generic arguments of the instance, `substitution`, and the params `keys` (§8.1.10). `false` after
    /// `E0313`.
    pub(super) fn argument_shape_agrees(&mut self, scope: &ElaboratorScope, (port, substitution): (DeclarationId, &crate::types::Substitution), argument: BodyExpressionId, keys: &crate::elaboration::constants::Bindings) -> bool {
        if !self.state.design.is_bundle_owner(port) {
            return self.digital().check_array_argument(scope, (port, substitution), argument, keys);
        }
        let Some(fields) = self.bundle_sources(scope, port, argument) else { return false };
        // one diagnostic for the bundle: an array of bundles of another length is that at each field
        fields.into_iter().all(|(field, source)| match source {
            LeafSource::Expression(written) => self.digital().check_array_argument(scope, (field, substitution), written, keys),
            LeafSource::Leaf(from) => self.digital().check_leaf_shape(scope, (field, substitution), (&from, argument), keys),
        })
    }
}
