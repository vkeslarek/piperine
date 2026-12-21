//! A foreign descriptor against the interface of its external module (Part III §8.5.11): the first difference, as the
//! text of `E0373`. It is not `ShapeCheck`, which holds a generated shape to its plan entry by entry: a foreign device
//! has private pins, events and code of its own, and only what the module declares is compared, in this order:
//!
//! 1. the ports, by position over the three pin tables: their count; the table (a continuous or an event port is a
//!    difference); the layout (size, alignment, and each field's leaf, offset and count: field names are each
//!    language's own); the element count; the initial value where both give one, a value of one element standing for
//!    every element of an array;
//! 2. the directions, which the ABI does not record: an `out` port is the target of a commit site of some reaction,
//!    an `in` port of none;
//! 3. each listed param: a parameter of the same name, layout and element count;
//! 4. every reaction is `IRREVERSIBLE`: a foreign device's call is never rolled back.

use piperine_abi::raw::{RawDeviceType, RawShape, ShapeLayout, discrete_pin_flag};
use piperine_abi::shape::index::DiscretePinIndex;
use piperine_abi::shape::specification::{DiscretePinSpecification, LinkageKind, ShapeTables, Write};
use piperine_abi::shape::view::ShapeView;
use piperine_ir::{Body, BodyId};
use piperine_plan::{BodyPlan, InterfaceDirection};

use crate::error::TranspileError;

/// A port of a foreign descriptor: its position and the pin that carries it.
enum DescriptorPort<'a> {
    /// A discrete pin, with its index in the discrete pin table.
    Discrete(DiscretePinIndex, &'a DiscretePinSpecification<'a>),
    /// A continuous pin, by name.
    Continuous(&'a str),
    /// An event pin, by name.
    Event(&'a str),
}

impl DescriptorPort<'_> {
    /// The name of the pin.
    fn name(&self) -> &str {
        match self {
            DescriptorPort::Discrete(_, pin) => pin.name,
            DescriptorPort::Continuous(name) | DescriptorPort::Event(name) => name,
        }
    }
}

/// Holds a foreign descriptor to the interface of its module.
#[derive(Debug)]
pub struct DescriptorCheck;

impl DescriptorCheck {
    /// The code of a descriptor that differs from its module's interface.
    pub const CODE: &'static str = "E0373";

    /// `Ok` when `device`'s default shape matches the interface `interface` of the external body `body`; otherwise
    /// `E0373` naming the module, its link and the first difference.
    pub fn check(body: Body<'_>, interface: &BodyPlan, device: &RawDeviceType) -> Result<(), TranspileError> {
        let Some(difference) = Self::first_difference(interface, device.default_shape()) else { return Ok(()) };
        let (origin, path) = body.external().map_or_else(|| (body.origin().clone(), Default::default()), |external| (external.origin.clone(), external.library.clone()));
        Err(TranspileError::External { code: Self::CODE, module: body.name().to_string(), origin, path, cause: format!("the device type `{}` {difference}", device.name().as_str()) })
    }

    /// The first way `descriptor` differs from the interface `interface`, in the order of this module; `None` when it
    /// matches.
    pub fn first_difference(interface: &BodyPlan, descriptor: &RawShape<'_>) -> Option<String> {
        let wanted = match ShapeView::of(interface.shape()) {
            Ok(view) => view,
            Err(unreadable) => return Some(format!("cannot be compared: the interface's shape is unreadable ({unreadable})")),
        };
        let found = match ShapeView::of(descriptor) {
            Ok(view) => view,
            Err(unreadable) => return Some(format!("has a shape this host cannot read ({unreadable})")),
        };
        let (wanted, found) = (wanted.tables(), found.tables());
        let interface_ports = Self::interface_ports(wanted);
        let ports = Self::descriptor_ports(found);
        Self::port_difference(&interface_ports, &ports)
            .or_else(|| Self::direction_difference(interface, &interface_ports, &ports, found))
            .or_else(|| Self::parameter_difference(wanted, found))
            .or_else(|| Self::reaction_difference(found))
    }

    /// The `PORT` pins of the interface, in position order.
    fn interface_ports<'a>(tables: &'a ShapeTables<'a>) -> Vec<&'a DiscretePinSpecification<'a>> {
        let mut ports: Vec<&DiscretePinSpecification> = tables.discrete_pins.iter().filter(|pin| pin.linkage.kind() == LinkageKind::Port).collect();
        ports.sort_by_key(|pin| pin.linkage.port_position());
        ports
    }

    /// The `PORT` pins of the descriptor over its three pin tables, each with its position, in position order.
    fn descriptor_ports<'a>(tables: &'a ShapeTables<'a>) -> Vec<(u32, DescriptorPort<'a>)> {
        let continuous = tables.continuous_pins.iter().filter(|pin| pin.linkage.kind() == LinkageKind::Port).map(|pin| (pin.linkage.port_position(), DescriptorPort::Continuous(pin.name)));
        let discrete = tables
            .discrete_pins
            .iter()
            .enumerate()
            .filter(|(_, pin)| pin.linkage.kind() == LinkageKind::Port)
            .map(|(index, pin)| (pin.linkage.port_position(), DescriptorPort::Discrete(DiscretePinIndex::at(index as u32), pin)));
        let event = tables.event_pins.iter().filter(|pin| pin.linkage.kind() == LinkageKind::Port).map(|pin| (pin.linkage.port_position(), DescriptorPort::Event(pin.name)));
        let mut ports: Vec<(u32, DescriptorPort)> = continuous.chain(discrete).chain(event).collect();
        ports.sort_by_key(|(position, _)| *position);
        ports
    }

    /// The first port that differs: the count, then each port by position.
    fn port_difference(interface: &[&DiscretePinSpecification<'_>], ports: &[(u32, DescriptorPort<'_>)]) -> Option<String> {
        if interface.len() != ports.len() {
            let counts = format!("the library has {} ports, the interface {}", ports.len(), interface.len());
            return Some(match interface.get(ports.len()) {
                Some(missing) => format!("lacks port {} `{}` ({counts})", ports.len(), missing.name),
                None => format!("has port {} `{}` that the interface lacks ({counts})", interface.len(), ports[interface.len()].1.name()),
            });
        }
        interface.iter().zip(ports).enumerate().find_map(|(k, (wanted, (position, port)))| Self::one_port_difference(k as u32, wanted, *position, port))
    }

    /// How port `k` of the descriptor, `port` at `position`, differs from the interface's `wanted`.
    fn one_port_difference(k: u32, wanted: &DiscretePinSpecification<'_>, position: u32, port: &DescriptorPort<'_>) -> Option<String> {
        let named = format!("port {k} `{}`", wanted.name);
        if position != k {
            return Some(format!("has no port at position {k} (`{}` of the interface): its next port is at {position}", wanted.name));
        }
        let pin = match port {
            DescriptorPort::Discrete(_, pin) => pin,
            DescriptorPort::Continuous(name) => return Some(format!("makes {named} the continuous pin `{name}`, not a discrete pin")),
            DescriptorPort::Event(name) => return Some(format!("makes {named} the event pin `{name}`, not a discrete pin")),
        };
        let (found_layout, wanted_layout) = (Self::layout(pin.layout), Self::layout(wanted.layout));
        if found_layout != wanted_layout {
            return Some(format!("lays out {named} as {found_layout}, the interface as {wanted_layout}"));
        }
        let (found_count, wanted_count) = (pin.element_count.unwrap_or(0), wanted.element_count.unwrap_or(0));
        if found_count != wanted_count {
            return Some(format!("gives {named} {found_count} elements, the interface {wanted_count}"));
        }
        let (Some(found_initial), Some(wanted_initial)) = (pin.initial_value, wanted.initial_value) else { return None };
        let size = wanted.layout.size as usize;
        let (found_initial, wanted_initial) = (Self::every_element(found_initial, size, wanted_count), Self::every_element(wanted_initial, size, wanted_count));
        (found_initial != wanted_initial).then(|| format!("starts {named} at {found_initial:?}, the interface at {wanted_initial:?}"))
    }

    /// The bytes of `initial` for every element: a value of one element of `size` bytes stands for each of `count`.
    fn every_element(initial: &[u8], size: usize, count: u64) -> Vec<u8> {
        if count > 1 && initial.len() == size { initial.repeat(count as usize) } else { initial.to_vec() }
    }

    /// The first port whose direction the descriptor's commit sites contradict.
    fn direction_difference(interface: &BodyPlan, wanted: &[&DiscretePinSpecification<'_>], ports: &[(u32, DescriptorPort<'_>)], found: &ShapeTables<'_>) -> Option<String> {
        interface.interface_ports().iter().find_map(|port| {
            let (_, DescriptorPort::Discrete(index, _)) = ports.get(port.position as usize)? else { return None };
            let name = wanted.get(port.position as usize).map_or("", |pin| pin.name);
            let target = Write::discrete_pin_value(*index);
            let committing = found.reactions.iter().find(|reaction| reaction.commit_sites.iter().any(|site| site.target == target));
            match (port.direction, committing) {
                (InterfaceDirection::Out, None) => Some(format!("never commits port {} `{name}`, an `out` port", port.position)),
                (InterfaceDirection::In, Some(reaction)) => Some(format!("commits port {} `{name}`, an `in` port, in its reaction `{}`", port.position, reaction.name)),
                _ => None,
            }
        })
    }

    /// The first param the interface lists that the descriptor lacks, or holds with another layout or element count.
    fn parameter_difference(wanted: &ShapeTables<'_>, found: &ShapeTables<'_>) -> Option<String> {
        let parameters = |tables: &ShapeTables<'_>| -> Vec<String> { tables.discrete_pins.iter().filter(|pin| pin.linkage.kind() == LinkageKind::Parameter).map(|pin| pin.name.to_string()).collect() };
        wanted.discrete_pins.iter().filter(|pin| pin.linkage.kind() == LinkageKind::Parameter).find_map(|param| {
            let Some(pin) = found.discrete_pins.iter().find(|pin| pin.linkage.kind() == LinkageKind::Parameter && pin.name == param.name) else {
                return Some(format!("has no parameter `{}` (it has {:?})", param.name, parameters(found)));
            };
            let (found_layout, wanted_layout) = (Self::layout(pin.layout), Self::layout(param.layout));
            if found_layout != wanted_layout {
                return Some(format!("lays out the parameter `{}` as {found_layout}, the module as {wanted_layout}", param.name));
            }
            let (found_count, wanted_count) = (pin.element_count.unwrap_or(0), param.element_count.unwrap_or(0));
            (found_count != wanted_count).then(|| format!("gives the parameter `{}` {found_count} elements, the module {wanted_count}", param.name))
        })
    }

    /// The params `interface` lists that `descriptor` marks `STRUCTURAL` (read when the instance is created), by name in
    /// the interface's order; empty for a descriptor this host cannot read, which [`DescriptorCheck::check`] refuses.
    pub fn structural_params(interface: &BodyPlan, descriptor: &RawShape<'_>) -> Vec<String> {
        let (Ok(wanted), Ok(found)) = (ShapeView::of(interface.shape()), ShapeView::of(descriptor)) else { return Vec::new() };
        let marked = |name: &str| found.tables().discrete_pins.iter().any(|pin| pin.linkage.kind() == LinkageKind::Parameter && pin.name == name && pin.flags & discrete_pin_flag::STRUCTURAL != 0);
        wanted.tables().discrete_pins.iter().filter(|pin| pin.linkage.kind() == LinkageKind::Parameter && marked(pin.name)).map(|pin| pin.name.to_string()).collect()
    }

    /// The first reaction of the descriptor that is not `IRREVERSIBLE`.
    fn reaction_difference(found: &ShapeTables<'_>) -> Option<String> {
        found.reactions.iter().find(|reaction| !reaction.irreversible).map(|reaction| format!("has the reaction `{}`, which is not IRREVERSIBLE", reaction.name))
    }

    /// A layout as text, field names left out: its size, alignment and each field's leaf, offset and count.
    fn layout(layout: &ShapeLayout<'_>) -> String {
        let fields: Vec<String> = layout.fields.iter().map(|field| format!("leaf {} at {} x{}", field.leaf, field.offset, field.count)).collect();
        format!("{} bytes aligned to {} [{}]", layout.size, layout.align, fields.join(", "))
    }
}

/// The params of a design's extern bodies that their descriptors mark `STRUCTURAL`, recorded when each descriptor is held to
/// its module (Part III §8.5.10): the side table beside the `Ir`, which is built before any library is opened and so
/// cannot carry the mark. A host reads a param as structural when the IR marks it or this table holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExternalStructure {
    /// Each marked param, by its body and name.
    params: Vec<(BodyId, String)>,
}

impl ExternalStructure {
    /// The table of a design with no extern body, or of one not compiled yet: it marks nothing.
    pub const NONE: ExternalStructure = ExternalStructure { params: Vec::new() };

    /// Records `names`, the params of the extern body `body` its descriptor marks `STRUCTURAL`.
    pub fn record(&mut self, body: BodyId, names: Vec<String>) {
        self.params.extend(names.into_iter().map(|name| (body, name)));
    }

    /// Whether the descriptor of the extern body `body` marks its param `param` `STRUCTURAL`.
    pub fn marks(&self, body: BodyId, param: &str) -> bool {
        self.params.iter().any(|(marked, name)| *marked == body && name == param)
    }
}
