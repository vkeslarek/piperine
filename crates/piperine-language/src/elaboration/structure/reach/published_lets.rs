//! The `let`s a module gives its readers as potentials (§8.2.8): the reader of `inst.analog.name` or of `inst.name` computes the value
//! itself (`analog_reads.rs`, `fields.rs`) but where it cannot, and there the module that binds the `let` does.
//!
//! What a reader cannot compute is what the instance alone has - the flow of a branch, a module, a noise source or an `ac_stim` it
//! places - and a value that needs a local where the reading code binds none (the argument of an event, a placement).
//! The body of the module then gains a node for each `f64` part of the value, which no nature of the source is, and contributes the part to its potential at the end of the
//! block. A reader reaches the node as it reaches any other of the child (`fields.rs`, `slots.rs`) and probes it.
//!
//! A `let` of the body (`pub let z = i(p);`) is published where its value reads a flow the module contributes to, or an `inflow()`; one
//! written in generation has the nodes of each iteration, in their order. One no other module reads has no node.
//!
//! Which `let`s are published is found by running: a read that meets one asks for it (`NestedDemands::publish`) and the run is made
//! again, as for a hop the text does not name (`demands.rs`). A published `let` is read from its node by every reader.

use piperine_ir::{BodyNode, Expression, ExpressionId as LoweredExpr, IrOrigin, IrQuantity, IrReal, NatureId, NodeRole, StatementId as LoweredStmt, Terminal, ValueType};

use super::analog_reads::AnalogLetSite;
use super::demands::ReachedKind;
use super::slots::ReachedSlot;
use crate::elaboration::analog::AnalogLowering;
use crate::elaboration::elaborator::{Elaboration, ElaboratorScope};
use crate::elaboration::structure::StructureLowering;
use crate::elaboration::structure::body::NodePlan;
use crate::msl::{Diagnostic, Span};
use crate::pom::{DeclarationId, Design, FileId};

/// The nature of the nodes published `let`s have: a potential and no flow, of no declaration of the source.
struct PublishedNature;

impl PublishedNature {
    /// The name of the nature.
    const NAME: &'static str = "AnalogLet";

    /// Its potential. The value may be a current of a few picoamperes, so it is held as closely as a current is.
    fn potential() -> IrQuantity {
        IrQuantity { name: "AnalogLetValue".to_string(), access: "v".to_string(), units: String::new(), abstol: IrReal::new(1.0e-12) }
    }
}

impl StructureLowering<'_, '_, '_> {
    /// Asks for the `let` the read `site` names to be published: the run is made again. A 0 stands for an `f64` until then, nothing for any
    /// other value; `None` as well after a diagnostic: a part of the value that is no `f64` is no potential (`E0460`).
    pub(super) fn publish_analog_let(&mut self, scope: &ElaboratorScope, frame: usize, site: AnalogLetSite, origin: IrOrigin) -> Option<LoweredExpr> {
        let span = self.state.design.expression_node(site.expression).span;
        self.publish_let(frame, site.binding, (scope.values.file, span), origin)
    }

    /// [`Self::publish_analog_let`] of the `let` `binding` of the body or of an `analog` block, read at `at`.
    fn publish_let(&mut self, frame: usize, binding: DeclarationId, at: (FileId, Span), origin: IrOrigin) -> Option<LoweredExpr> {
        let Some(ty) = self.published_type(frame, binding) else {
            let name = self.state.design.declaration_data(binding).name.as_ref().map_or_else(String::new, |name| name.text.clone());
            let kind = if self.state.design.analog_let_block(binding).is_some() { "`analog` `let`" } else { "`let`" };
            let message = format!("the instance alone computes its {kind} `{name}`, which reaches this read through potentials, and a part of its value is no `f64` (§8.2.8)");
            self.report(at.0, Diagnostic::new("E0460", message, at.1, "a value with a part that is no `f64`"));
            return None;
        };
        self.state.structure.nested_demands.publish(binding);
        (ty == ValueType::F64).then(|| self.emit(Expression::Real(IrReal::new(0.0)), ValueType::F64, origin))
    }

    /// The value of type `ty` of the `let` `binding` of the body of the module `scope` stands in, at the place `iteration` among those its
    /// generation makes: as `lower` computes it, or, in a placed child whose value reads what the child alone has, from the child's nodes.
    pub(in crate::elaboration) fn read_body_let(&mut self, scope: &mut ElaboratorScope, (binding, iteration): (DeclarationId, usize), (ty, origin): (&ValueType, &IrOrigin), lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> Option<LoweredExpr>) -> Option<LoweredExpr> {
        let frame = scope.values.frame;
        if !self.state.structure.frames[frame].is_reached() {
            return lower(self, scope);
        }
        let declared = self.state.design.declaration_data(binding);
        let at = (declared.file, declared.span);
        if self.state.structure.nested_demands.publishes(binding) {
            // under these generic arguments a part may be no `f64`
            if self.published_type(frame, binding).is_none() {
                return self.publish_let(frame, binding, at, origin.clone());
            }
            return self.read_published_iteration(scope, (binding, iteration), ty, origin);
        }
        self.state.structure.nested_demands.begin_reading(binding);
        let lowered = lower(self, scope);
        if self.state.structure.nested_demands.end_reading() {
            return self.publish_let(frame, binding, at, origin.clone());
        }
        lowered
    }

    /// Whether the value being computed reads what a placed child alone has, a flow of its module or an `inflow()`, in the frame of that
    /// child: the `let` that reads it is asked to be published.
    pub(in crate::elaboration) fn child_alone_computes(&mut self, frame: usize) -> bool {
        self.state.structure.frames[frame].is_reached() && self.state.structure.nested_demands.publish_the_let_read()
    }

    /// The value of the published body `let` `binding` of the module `scope` stands in at the place `iteration`, read from its nodes.
    fn read_published_iteration(&mut self, scope: &ElaboratorScope, (binding, iteration): (DeclarationId, usize), ty: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        let nodes = self.published_nodes(scope.values.frame, binding)?;
        let parts = self.real_parts(ty)?;
        let probes: Vec<LoweredExpr> = nodes.into_iter().skip(iteration * parts).take(parts).map(|node| self.analog().probe_from(scope, node, Terminal::Ground, ValueType::F64, origin.clone())).collect();
        self.value_of_parts(ty, &mut probes.into_iter(), origin)
    }

    /// How many values the `let` `binding` of the module of the frame `frame` has: one for each iteration of the generation that declares
    /// it, else one.
    fn iterations_of_let(&mut self, frame: usize, binding: DeclarationId) -> usize {
        let written = self.state.design.declaration_data(binding).parent;
        written.and_then(|written| self.generation_of_frame(frame).of(written).map(|iterations| iterations.len())).unwrap_or(1)
    }

    /// How many nodes the published `let` `binding` of the module of the frame `frame` has. `None` when a part of it is no `f64`.
    fn published_count(&mut self, frame: usize, binding: DeclarationId) -> Option<usize> {
        let parts = self.published_type(frame, binding).and_then(|ty| self.real_parts(&ty))?;
        Some(parts * self.iterations_of_let(frame, binding))
    }

    /// The value the module `scope` stands in computes for its own body `let` `binding` at the place `iteration`. `None` after a diagnostic.
    fn own_let_value(&mut self, scope: &mut ElaboratorScope, (binding, iteration): (DeclarationId, usize), origin: &IrOrigin) -> Option<LoweredExpr> {
        let written = self.state.design.declaration_data(binding).parent?;
        let made = self.generation_of_frame(scope.values.frame).of(written).map(|iterations| iterations.get(iteration).cloned());
        self.values().lower_in_block(scope, |values, scope| match made {
            Some(made) => values.structure().generated_let_value(scope, binding, &made?),
            None => values.lower_body_binding(scope, binding, origin.clone()),
        })
    }

    /// The value of the published `let` `binding` of the module of the frame `frame`, of the type `ty`, read from its nodes.
    pub(super) fn read_published_let(&mut self, scope: &ElaboratorScope, frame: usize, binding: DeclarationId, ty: &ValueType, origin: &IrOrigin) -> Option<LoweredExpr> {
        let nodes = self.published_nodes(frame, binding)?;
        let probes: Vec<LoweredExpr> = nodes.into_iter().map(|node| self.analog().probe_from(scope, node, Terminal::Ground, ValueType::F64, origin.clone())).collect();
        self.value_of_parts(ty, &mut probes.into_iter(), origin)
    }

    /// Gives the body a node for each part of every published `let` the module of the frame `frame`, whose code is in the body, binds.
    pub(in crate::elaboration) fn open_published_lets(&mut self, frame: usize) {
        let module = self.state.structure.frames[frame].module;
        for binding in self.state.structure.nested_demands.published_of(self.state.design, module) {
            let Some(parts) = self.published_count(frame, binding) else { continue };
            let prefix = self.state.structure.frames[frame].prefix.clone();
            let nodes = (0..parts).map(|part| self.add_published_node(&prefix, binding, part, NodeRole::Signal)).collect();
            self.state.structure.frames[frame].published.insert(binding, nodes);
        }
    }

    /// The nodes of the published `let` `binding` in the frame `frame`: the body's own, or, in a reach frame, the nodes that stand for
    /// the child's, made the first time.
    pub(super) fn published_nodes(&mut self, frame: usize, binding: DeclarationId) -> Option<Vec<Terminal>> {
        if let Some(nodes) = self.state.structure.frames[frame].published.get(&binding) {
            return Some(nodes.clone());
        }
        let (child, below) = self.place_in_child(frame)?;
        let parts = self.published_count(frame, binding)?;
        self.ask_for_item(frame, binding);
        let prefix = self.state.structure.frames[frame].prefix.clone();
        let mut nodes = Vec::new();
        for part in 0..parts {
            let node = self.add_published_node(&prefix, binding, part, NodeRole::Reached);
            if let Terminal::Node(slot) = node {
                let name = format!("{below}{}", self.published_name(binding, part));
                self.state.digital.structure.reaches.push(ReachedSlot { child, kind: ReachedKind::Node, slot, name });
            }
            nodes.push(node);
        }
        self.state.structure.frames[frame].published.insert(binding, nodes.clone());
        Some(nodes)
    }

    /// The parts of the value the local `local` holds, a value of a published `let`, in the order of its nodes.
    pub(in crate::elaboration) fn parts_of_local(&mut self, local: u32, ty: &ValueType, origin: &IrOrigin) -> Vec<LoweredExpr> {
        let mut paths = Vec::new();
        self.part_paths(ty, &mut Vec::new(), &mut paths);
        paths.into_iter().map(|path| self.read_part(local, ty, &path, origin)).collect()
    }

    /// The part at `path` of the value of type `ty` the local `local` holds.
    fn read_part(&mut self, local: u32, ty: &ValueType, path: &[u32], origin: &IrOrigin) -> LoweredExpr {
        let mut ty = ty.clone();
        let mut read = self.emit(Expression::Local(local), ty.clone(), origin.clone());
        for index in path {
            if let ValueType::Array(element, _) = ty {
                let at = self.emit(Expression::Integer(i128::from(*index)), ValueType::UnsignedInteger(64), origin.clone());
                ty = *element;
                read = self.emit(Expression::Index { expression: read, index: at }, ty.clone(), origin.clone());
            } else if let Some(part) = self.values().part_types(&ty).get(*index as usize) {
                ty = part.clone();
                read = self.emit(Expression::Field { expression: read, index: *index }, ty.clone(), origin.clone());
            }
        }
        read
    }

    /// Adds to `paths` the path of every `f64` of a value of type `ty`, which stands at `at`.
    fn part_paths(&mut self, ty: &ValueType, at: &mut Vec<u32>, paths: &mut Vec<Vec<u32>>) {
        let parts = match ty {
            ValueType::F64 => return paths.push(at.clone()),
            ValueType::Array(element, count) => vec![(**element).clone(); *count as usize],
            _ => self.values().part_types(ty),
        };
        for (index, part) in parts.iter().enumerate() {
            at.push(index as u32);
            self.part_paths(part, at, paths);
            at.pop();
        }
    }

    /// The value of type `ty` whose parts are the next of `parts`. `None` when `ty` has a part that is no `f64`.
    fn value_of_parts(&mut self, ty: &ValueType, parts: &mut impl Iterator<Item = LoweredExpr>, origin: &IrOrigin) -> Option<LoweredExpr> {
        let types = match ty {
            ValueType::F64 => return parts.next(),
            ValueType::Array(element, count) => vec![(**element).clone(); *count as usize],
            _ => self.values().part_types(ty),
        };
        let mut values = Vec::new();
        for part in &types {
            values.push(self.value_of_parts(part, parts, origin)?);
        }
        let whole = match ty {
            ValueType::Array(..) => Expression::Array(values),
            ValueType::Tuple(_) => Expression::Tuple(values),
            ValueType::Struct(id) => Expression::StructOf { value_type: *id, fields: values },
            _ => return None,
        };
        Some(self.emit(whole, ty.clone(), origin.clone()))
    }

    /// How many `f64`s a value of type `ty` is made of; `None` when a part of it is anything else.
    fn real_parts(&mut self, ty: &ValueType) -> Option<usize> {
        match ty {
            ValueType::F64 => Some(1),
            ValueType::Array(element, count) => Some(self.real_parts(element)? * usize::try_from(*count).ok()?),
            ValueType::Tuple(_) | ValueType::Struct(_) => {
                let parts = self.values().part_types(ty);
                parts.iter().map(|part| self.real_parts(part)).sum()
            }
            _ => None,
        }
    }

    /// The type of the value the `let` `binding` of the module of the frame `frame` has at one iteration of the generation that declares it,
    /// under its generic arguments; `None` when a part of it is no `f64`. Outside its loops the name is the array of those values (§8.2.24).
    pub(in crate::elaboration) fn published_type(&mut self, frame: usize, binding: DeclarationId) -> Option<ValueType> {
        let outer = self.elaboration.state.constants.set_substitution(self.state.structure.frames[frame].substitution.clone());
        let ty = self.typed_local(binding).and_then(|ty| self.values().value_type(&ty));
        self.state.constants.set_substitution(outer);
        let loops = self.state.design.declaration_data(binding).parent.map_or(0, |written| self.state.design.generation_loops(written).len());
        let ty = (0..loops).try_fold(ty?, |ty, _| match ty {
            ValueType::Array(element, _) => Some(*element),
            _ => None,
        })?;
        self.real_parts(&ty)?;
        Some(ty)
    }

    /// Adds to the body the node of the part `part` of the published `let` `binding`, named after `prefix`.
    fn add_published_node(&mut self, prefix: &str, binding: DeclarationId, part: usize, role: NodeRole) -> Terminal {
        let nature = self.published_nature();
        let name = format!("{prefix}{}", self.published_name(binding, part));
        let origin = self.state.locator.declaration(binding);
        let spec = BodyNode { name: name.clone(), nature, role, initial_value: None, origin: origin.clone() };
        self.state.digital.structure.nodes.push((spec, NodePlan { name, role, nature, initial_value: None, origin }));
        Terminal::Node(self.state.digital.structure.nodes.len() as u32 - 1)
    }

    /// The name of the node of the part `part` of the `let` `binding` in the body of its module: `analog.gm.read.0`, or `z.read.0` for a
    /// `let` of the body, which no item of the source has.
    fn published_name(&self, binding: DeclarationId, part: usize) -> String {
        let name = self.state.design.declaration_data(binding).name.as_ref().map_or("", |name| name.text.as_str());
        match self.state.design.analog_let_block(binding) {
            Some(_) => format!("{}.{name}.read.{part}", Design::ANALOG_COMPONENT),
            None => format!("{name}.read.{part}"),
        }
    }

    /// The nature of the published nodes, added to the IR at the first.
    fn published_nature(&mut self) -> NatureId {
        if let Some(nature) = self.state.analog.published_nature {
            return nature;
        }
        let nature = self.state.builder.nature(PublishedNature::NAME, PublishedNature::potential(), None);
        self.state.analog.published_nature = Some(nature);
        nature
    }
}

impl Elaboration<'_, '_> {
    /// The published `let` the node `node` of the body holds a part of, and the part.
    pub(in crate::elaboration) fn published_part(&self, node: u32) -> Option<(DeclarationId, usize)> {
        let mut published = self.state.structure.frames.iter().flat_map(|frame| &frame.published);
        published.find_map(|(binding, nodes)| nodes.iter().position(|held| *held == Terminal::Node(node)).map(|part| (*binding, part)))
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// The contributions that give the published `let`s of the block `block`, just lowered in `scope`, to their nodes.
    pub(in crate::elaboration) fn contribute_published_lets(&mut self, scope: &mut ElaboratorScope, block: DeclarationId) -> Vec<LoweredStmt> {
        let frame = scope.values.frame;
        let published: Vec<(DeclarationId, Vec<Terminal>)> = self.state.structure.frames[frame].published.iter().filter(|(binding, _)| self.state.design.analog_let_block(**binding) == Some(block)).map(|(binding, nodes)| (*binding, nodes.clone())).collect();
        let mut statements = Vec::new();
        for (binding, nodes) in published {
            // one bound nowhere follows a diagnostic
            let Some(local) = scope.values.local_index.get(&binding).copied() else {
                if self.state.diagnostics.is_empty() {
                    self.internal_error("an `analog` `let` its readers read from a node is held by no local of its block");
                }
                continue;
            };
            let origin = self.state.locator.declaration(binding);
            let ty = scope.values.locals[local as usize].value_type.clone();
            let parts = self.structure().parts_of_local(local, &ty, &origin);
            for (node, value) in nodes.into_iter().zip(parts) {
                statements.push(self.contribute_potential(scope, binding, node, value));
            }
        }
        statements
    }

    /// The contributions that give the published `let`s of the body of the module `scope` stands in to their nodes, each value computed as
    /// one of its `analog` blocks reads it.
    pub(in crate::elaboration) fn contribute_published_body_lets(&mut self, scope: &mut ElaboratorScope) -> Vec<LoweredStmt> {
        let design = self.state.design;
        let published: Vec<(DeclarationId, Vec<Terminal>)> = self.state.structure.frames[scope.values.frame].published.iter().filter(|(binding, _)| design.analog_let_block(**binding).is_none()).map(|(binding, nodes)| (*binding, nodes.clone())).collect();
        let outer = (std::mem::replace(&mut scope.analog.in_analog_code, true), std::mem::replace(&mut scope.analog.in_analog_block, true));
        let position = std::mem::replace(&mut scope.values.position, crate::types::PositionRow::numbered(23));
        let mut statements = Vec::new();
        for (binding, nodes) in published {
            let parts = nodes.len() / self.structure().iterations_of_let(scope.values.frame, binding).max(1);
            for (iteration, nodes) in nodes.chunks(parts.max(1)).enumerate() {
                self.contribute_body_let(scope, &mut statements, (binding, iteration), nodes);
            }
        }
        scope.values.position = position;
        (scope.analog.in_analog_code, scope.analog.in_analog_block) = outer;
        statements
    }

    /// Appends to `out` the contributions of the value of the body `let` `binding` at the place `iteration` to `nodes`.
    fn contribute_body_let(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, (binding, iteration): (DeclarationId, usize), nodes: &[Terminal]) {
        let origin = self.state.locator.declaration(binding);
        // one with no value has said why
        let Some(value) = self.structure().own_let_value(scope, (binding, iteration), &origin) else { return };
        // the body `let`s the value reads stand ahead of it (`bound_lets.rs`)
        out.append(&mut scope.values.named.take_statements());
        let ty = self.type_of(value);
        let local = self.digital().store_local(scope, out, "published".to_string(), value);
        let parts = self.structure().parts_of_local(local, &ty, &origin);
        for (node, part) in nodes.iter().zip(parts) {
            out.push(self.contribute_potential(scope, binding, *node, part));
        }
    }
}
