//! Discrete carriers (part II §5): each discrete port and `signal` of a module is one carrier of
//! its body, ports first and then signals, in declaration order, with its value type, its role
//! and its folded initial value.
//!
//! A body's carriers, drives, events and reactions are added by builder methods on its id
//! (contract D3), so they are gathered in a [`Structure`] while the body is lowered and added
//! once the body exists. Names are read against a [`Frame`]: the module whose declarations an
//! expression names. Frame 0 is the body's own module.

use super::DigitalLowering;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{AggregateData, BodyId, BodyNode, Carrier, CarrierRole, ChildValue, TypeConstant, Derivative, Drive, Event, Hoisted, Reach, DigitalReaction, Stream, Terminal, ValueType};

use crate::elaboration::structure::body::NodePlan;
use crate::elaboration::constants::Bindings;
use crate::elaboration::analog::core_sites::CoreSite;
use crate::refusal::forms::{DigitalForm, ValueForm};
use crate::pom::{DeclarationId, DeclarationKind, Direction, BodyExpressionId};
use crate::types::{Length, Nominal, CheckedType};

/// What a body holds besides its analog block, in the order the IR numbers it.
#[derive(Default)]
pub(in crate::elaboration) struct Structure {
    /// The nodes of the body in the order the IR numbers them: its own ports, then its own signals,
    /// then the signals of the hoisted frames (`hoist.rs`), each with the plan placement reads.
    pub(in crate::elaboration) nodes: Vec<(BodyNode, NodePlan)>,
    /// The windows of arrays of carriers each child binds: (child index, one entry per carrier port).
    pub(in crate::elaboration) child_windows: Vec<(u32, Vec<Option<piperine_ir::CarrierWindow>>)>,
    /// The arrays of nodes of the body, in declaration order (`carrier_arrays.rs`).
    pub(super) node_arrays: Vec<piperine_ir::NodeArray>,
    /// The arrays of no element the body declares (`carrier_arrays.rs`).
    pub(in crate::elaboration) empty_arrays: Vec<piperine_ir::EmptyArray>,
    /// The hoisted frames that add a node or an `analog` statement to the body (`BodyData::hoisted`).
    pub(in crate::elaboration) hoisted: Vec<Hoisted>,
    pub(in crate::elaboration) carriers: Vec<Carrier>,
    /// The carriers that start at the `Default` of their type, for no declaration writes a value: the value of whoever holds
    /// the drive comes before it (`element_coverage.rs`).
    pub(in crate::elaboration) defaulted: BTreeSet<u32>,
    /// The carriers that start at the value a bundle's field writes, whoever drives them (`kept_initial_values.rs`).
    pub(in crate::elaboration) kept_initial_values: BTreeSet<u32>,
    /// How many of the leading `carriers` are ports of the body's own module (they come first): a resolved
    /// port binds the parent's net like an `in` or `out` one, a resolved signal makes its own.
    pub(in crate::elaboration) port_carriers: usize,
    /// The resolved carriers of the body, in carrier order: the index, the declaration and the nature (`resolvers.rs`).
    pub(in crate::elaboration) resolved_carriers: Vec<(u32, DeclarationId, DeclarationId)>,
    /// The carriers some reaction of the body commits to.
    pub(in crate::elaboration) committed: BTreeSet<u32>,
    /// The carriers whose `others()` the body reads.
    pub(in crate::elaboration) others_read: BTreeSet<u32>,
    pub(in crate::elaboration) drives: Vec<Drive>,
    /// The carriers of the body (with the window of an array of them) that children hold at an `out` port: the part
    /// of each the instance drives (`element_coverage.rs`).
    pub(in crate::elaboration) handed: Vec<(u32, Option<piperine_ir::CarrierWindow>)>,
    pub(in crate::elaboration) events: Vec<Event>,
    pub(in crate::elaboration) reactions: Vec<DigitalReaction>,
    pub(super) streams: Vec<Stream>,
    /// The derivative sites of the body, in the order their `Expr::Derivative` reads number them.
    pub(in crate::elaboration) derivatives: Vec<Derivative>,
    /// The `ddx` calls of the body, in source order (`partial.rs`).
    pub(in crate::elaboration) partial_derivatives: Vec<piperine_ir::PartialDerivative>,
    /// The `ddt`s of the body that are whole addends of a contribution, in source order (`contribute.rs`).
    pub(in crate::elaboration) whole_derivatives: Vec<piperine_ir::WholeDerivative>,
    /// The delay sites of the body, in the order their `Expr::Delay` reads number them.
    pub(in crate::elaboration) delays: Vec<piperine_ir::DelaySite>,
    /// The convolution sites of the body, in the order their `Expr::Convolution` reads number them.
    pub(in crate::elaboration) convolutions: Vec<piperine_ir::ConvolutionSite>,
    /// The last-accepted sites of the body, in the order their `Expr::LastAccepted` reads number them.
    pub(in crate::elaboration) last_accepted: Vec<piperine_ir::LastAcceptedSite>,
    /// The noise sources of the body, in the order their `Expr::Noise` reads number them.
    pub(in crate::elaboration) noise_sources: Vec<piperine_ir::NoiseSource>,
    /// The session parameters the body reads, one per name, in the order they were first read.
    pub(in crate::elaboration) session_parameters: Vec<piperine_ir::SessionParameter>,
    /// The trace sites of the body (`emit` in `analog`), in the order their `Statement::Trace` numbers them.
    pub(super) traces: Vec<piperine_ir::TraceSite>,
    /// The carriers each child binds at its carrier ports: (child index, one entry per port).
    pub(in crate::elaboration) child_carriers: Vec<(u32, Vec<Option<u32>>)>,
    /// The param values of children that read the parent's params: (child, param, value).
    pub(in crate::elaboration) child_params: Vec<(u32, u32, ChildValue)>,
    /// The `pub` nodes and carriers of children the body reads (`reach/fields.rs`).
    pub(in crate::elaboration) reaches: Vec<Reach>,
    /// The `p.inflow()` ammeters of the body (`inflow.rs`).
    pub(in crate::elaboration) inflows: Vec<piperine_ir::Inflow>,
    /// Where each definition, commit and hand-over of a carrier of the body is written, for the overlaps judged per
    /// instance (`drive_overlaps.rs`); no part of the IR.
    pub(in crate::elaboration) drive_sites: Vec<super::drive_overlaps::DriveSite>,
    /// The scalar carrier mirroring each element of an array carrier the `analog` block reads, by (carrier, element)
    /// (`elements.rs`).
    pub(super) analog_mirrors: BTreeMap<(u32, u64), u32>,
}

/// The module whose names an expression of the body reads, and what those names are in the body.
/// Frame 0 is the body's own module; every other is a placement of a module with a result,
/// hoisted into the body (`hoist.rs`).
pub(in crate::elaboration) struct CarrierFrame {
    pub(in crate::elaboration) module: DeclarationId,
    /// The frame of the placement's caller; `None` for the body's own module.
    pub(in crate::elaboration) parent: Option<usize>,
    /// The placement (the call) that opened this frame; `None` for the body's own module and for
    /// a reach frame.
    pub(in crate::elaboration) call: Option<BodyExpressionId>,
    /// What the frame's carriers are named with in the body: empty for the body's own module,
    /// `gate.` for `let gate = transition(..)`.
    pub(in crate::elaboration) prefix: String,
    /// The carrier of the body each discrete port or signal declaration of `module` is.
    pub(in crate::elaboration) carriers: BTreeMap<DeclarationId, u32>,
    /// The terminal of the body each node port and node `signal` declaration of `module` is: frame
    /// 0's are the body's own nodes; a hoisted frame's node port is the caller's terminal for its
    /// argument, and its node `signal` a node the body gained (`hoist.rs`).
    pub(in crate::elaboration) nodes: BTreeMap<DeclarationId, Terminal>,
    /// The shape of each array of nodes of `nodes`: its first terminal is element 0 (`carrier_arrays.rs`).
    pub(in crate::elaboration) node_shapes: BTreeMap<DeclarationId, super::carrier_arrays::ArrayShape>,
    /// The terminal of each element of an array port of nodes that the placer connects, in flat order: the elements of a placement's
    /// array port need not be consecutive nodes (`[a, gnd]`), so its shape is in `node_shapes` and its elements are here, not in `nodes`.
    pub(in crate::elaboration) node_elements: BTreeMap<DeclarationId, Vec<Terminal>>,
    /// The arrays of carriers declared with length 0 (§1.2.3): no carrier of the body, since no element exists to hold
    /// (`carrier_arrays.rs`). Every element of one is out of range, and read whole it is the empty array.
    pub(in crate::elaboration) empty_arrays: BTreeSet<DeclarationId>,
    /// The params of a hoisted module or of a reach frame's, bound to constants by the placement or their defaults
    /// (`reach/placement_params.rs`).
    pub(in crate::elaboration) params: BTreeMap<DeclarationId, TypeConstant>,
    /// The params of a reach frame's module whose value does not fold (a value over a param of the reader that is not a key): the
    /// expression each is read as, where a `let` of the child reads it (`reach/placement_params.rs`).
    pub(in crate::elaboration) deferred_params: BTreeMap<DeclarationId, crate::elaboration::structure::reach::placement_params::DeferredParam>,
    /// A hoisted module's value inputs: the caller's expression, read in the parent frame, or
    /// `None` for a trailing `Option` input left out.
    pub(in crate::elaboration) inputs: BTreeMap<DeclarationId, Option<BodyExpressionId>>,
    /// The frames of the placements of modules with a result that `module` writes, by call and generation iteration.
    pub(in crate::elaboration) placements: BTreeMap<crate::elaboration::structure::hoist::PlacementKey, usize>,
    /// The placements whose hoisting failed, already reported.
    pub(in crate::elaboration) failed: BTreeSet<crate::elaboration::structure::hoist::PlacementKey>,
    /// The derivative site of each `ddt` call read in the frame (`derivatives.rs`): one call, one site, in each copy of an unrolled
    /// loop's body (`CarrierFrame::forget_sites_of`).
    pub(in crate::elaboration) derivatives: BTreeMap<BodyExpressionId, u32>,
    /// The delay site of each `delay` call read in the frame (`delays.rs`): one call, one site, in each copy of an unrolled loop's
    /// body.
    pub(in crate::elaboration) delays: BTreeMap<BodyExpressionId, u32>,
    /// The convolution site of each `convolve` call read in the frame (`convolutions.rs`): one call, one site, in each copy of an
    /// unrolled loop's body.
    pub(in crate::elaboration) convolutions: BTreeMap<BodyExpressionId, u32>,
    /// The last-accepted site of each `last_accepted` call read in the frame (`last_accepted.rs`): one call, one site, in each copy
    /// of an unrolled loop's body.
    pub(in crate::elaboration) last_accepted: BTreeMap<BodyExpressionId, u32>,
    /// The noise source of each `noise` call read in the frame (`noise.rs`): one call, one source, in each copy of an unrolled
    /// loop's body.
    pub(in crate::elaboration) noise_sources: BTreeMap<BodyExpressionId, u32>,
    /// For a reach frame (`reach/fields.rs`), the index of the child it stands for in the body's children.
    pub(in crate::elaboration) child: Option<u32>,
    /// For a reach frame below another (`reach/fields.rs`), the placement it stands for in the parent reach frame and the ordinals of its
    /// iteration there: a child of a child, reached through the chain of `parent`s up to the frame of a child of the body.
    pub(in crate::elaboration) placement: Option<(DeclarationId, Vec<u64>)>,
    /// The loop variables of the unrolled analog loops the placement sat in when it was hoisted,
    /// each a constant: what the caller's expressions of its inputs read (`unroll.rs`).
    pub(in crate::elaboration) unrolled: Bindings,
    /// What the generation of the frame's module unrolls into while the frame is not the one being lowered (parked by `enter_frame`;
    /// `StructureTables::generated` holds the active frame's, `hoist.rs`).
    pub(in crate::elaboration) generated: crate::elaboration::structure::generation::GeneratedItems,
    /// The iteration of the generation `for`s the placement sat in when it was hoisted: what the caller's expressions of
    /// its inputs read of the carriers and `let`s declared in those loops (§8.2.23).
    pub(in crate::elaboration) ordinals: Vec<(DeclarationId, u32)>,
    /// What the generic parameters the frame's code names are replaced by: the arguments of the instance of a generic module
    /// the frame is, else those of the body it sits in (`generic_bodies.rs`).
    pub(in crate::elaboration) substitution: crate::types::Substitution,
}

impl CarrierFrame {
    /// Whether the frame names a placed child (`reach/fields.rs`) rather than the body's own module or a hoisted placement: a child of the
    /// body, or a child of such a child.
    pub(in crate::elaboration) fn is_reached(&self) -> bool {
        self.child.is_some() || self.placement.is_some()
    }

    /// Starts a new copy of an unrolled loop's body whose expressions are `inside`: each core site a call of the body made in
    /// the copy before (every [`CoreSite`] that keeps a table here) is forgotten, so the copy makes its own, over its own input
    /// (§11 rule 12, "one copy per iteration"). A call read again in the same copy still reads its site.
    pub(in crate::elaboration) fn forget_sites_of(&mut self, inside: &[BodyExpressionId]) {
        for site in CoreSite::ALL {
            if let Some(table) = self.site_table(site) {
                table.retain(|call, _| !inside.contains(call));
            }
        }
    }

    /// The site each call of the kind `site` read in the frame made, by call; `None` for a `limit`, whose site is made
    /// afresh each time its call is lowered (`ElaboratorScope::analog`'s `limits`), so it keeps no table to forget.
    fn site_table(&mut self, site: CoreSite) -> Option<&mut BTreeMap<BodyExpressionId, u32>> {
        match site {
            CoreSite::Derivative => Some(&mut self.derivatives),
            CoreSite::Noise => Some(&mut self.noise_sources),
            CoreSite::Delay => Some(&mut self.delays),
            CoreSite::Convolution => Some(&mut self.convolutions),
            CoreSite::LastAccepted => Some(&mut self.last_accepted),
            CoreSite::Limit => None,
        }
    }

    /// The frame of the body's own module.
    pub(in crate::elaboration) fn root(module: DeclarationId) -> CarrierFrame {
        CarrierFrame { module, parent: None, call: None, prefix: String::new(), carriers: BTreeMap::new(), nodes: BTreeMap::new(), node_shapes: BTreeMap::new(), node_elements: BTreeMap::new(), empty_arrays: BTreeSet::new(), params: BTreeMap::new(), deferred_params: BTreeMap::new(), inputs: BTreeMap::new(), placements: BTreeMap::new(), failed: BTreeSet::new(), derivatives: BTreeMap::new(), delays: BTreeMap::new(), convolutions: BTreeMap::new(), last_accepted: BTreeMap::new(), noise_sources: BTreeMap::new(), child: None, placement: None, unrolled: Bindings::new(), generated: crate::elaboration::structure::generation::GeneratedItems::default(), ordinals: Vec::new(), substitution: crate::types::Substitution::new() }
    }
}

impl DigitalLowering<'_, '_, '_> {
    /// The discrete ports, then the discrete signals, of `module`, as carriers of the frame
    /// `frame`: each added to the structure and named in the frame.
    pub(in crate::elaboration) fn lower_carriers(&mut self, frame: usize, module: DeclarationId) {
        let mut children = self.state.design.declaration_data(module).children.clone();
        // the carriers of the frame's module declared in generation are arrays, one element per iteration (`generation.rs`)
        children.extend(self.state.structure.generated.elaborated().filter(|item| matches!(self.state.design.declaration_data(*item).kind, DeclarationKind::Signal(_))));
        // a bundle port or signal stands for its fields: each leaf is a carrier or a node, the bundle itself neither (`bundles.rs`)
        let children = self.state.design.module_items(&children);
        let discrete = |this: &Self, c: &DeclarationId| this.state.types.carrier(*c).is_some() && this.state.types.node_array(*c).is_none();
        let ports = children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_)) && discrete(self, c));
        let signals = children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Signal(_)) && discrete(self, c));
        for decl in ports.chain(signals).collect::<Vec<_>>() {
            // a carrier the frame already holds is the caller's own, bound at an `out` port of a hoisted module (`hoist.rs`)
            if let Some(held) = self.state.structure.frames[frame].carriers.get(&decl).copied() {
                self.give_initial_value(frame, decl, held);
                continue;
            }
            self.structure().generated_items_complete(decl);
            if self.is_empty_array(frame, decl) {
                self.state.structure.frames[frame].empty_arrays.insert(decl);
                self.record_empty_array(frame, decl);
            } else if let Some(carrier) = self.lower_carrier(frame, decl) {
                let index = self.add_carrier(carrier);
                self.note_default(decl, index);
                self.note_kept_initial_value(decl, index);
                self.state.structure.frames[frame].carriers.insert(decl, index);
                if frame == 0 && matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Port(_)) {
                    self.state.digital.structure.port_carriers += 1;
                }
                let resolved_nature = match self.state.constants.typed_carrier(decl).as_ref() {
                    Some(CheckedType::Carrier { nature, .. }) if self.state.design.is_resolved_nature(*nature) => Some(*nature),
                    _ => None,
                };
                if let Some(nature) = resolved_nature {
                    self.state.digital.structure.resolved_carriers.push((index, decl, nature));
                }
            }
        }
    }

    /// The initial value the `out` port `decl` of a hoisted frame gives the caller's carrier `held` it is bound to (§5.2.6: the
    /// `out` port, not the declaring module, gives it). A carrier that already starts at a written value keeps it, and one that
    /// starts at the `Default` of its type keeps it unless the port writes a value.
    fn give_initial_value(&mut self, frame: usize, decl: DeclarationId, held: u32) {
        let structure = &self.state.digital.structure;
        let replaced = structure.defaulted.contains(&held) && self.writes_initial_value(decl);
        if structure.carriers[held as usize].initial_value.is_some() && !replaced {
            return;
        }
        if let Some(carrier) = self.lower_carrier(frame, decl) {
            self.state.digital.structure.carriers[held as usize].initial_value = carrier.initial_value;
            self.note_default(decl, held);
            self.note_kept_initial_value(decl, held);
        }
    }

    /// Whether the port or signal `decl` writes an initial value: `= value`, or the default of the bundle field it stands for.
    pub(super) fn writes_initial_value(&self, decl: DeclarationId) -> bool {
        match &self.state.design.declaration_data(decl).kind {
            DeclarationKind::Port(port) => port.default.is_some(),
            DeclarationKind::Signal(signal) => signal.initial_value.is_some(),
            _ => false,
        }
    }

    /// Notes whether the value carrier `index` starts at, given by `decl`, is the `Default` of its type and not a written one.
    fn note_default(&mut self, decl: DeclarationId, index: u32) {
        let written = self.writes_initial_value(decl);
        let structure = &mut self.state.digital.structure;
        if structure.carriers[index as usize].initial_value.is_some() && !written {
            structure.defaulted.insert(index);
        } else {
            structure.defaulted.remove(&index);
        }
    }

    /// Append `carrier` to the body's carriers: its index.
    pub(in crate::elaboration) fn add_carrier(&mut self, carrier: Carrier) -> u32 {
        self.state.digital.structure.carriers.push(carrier);
        self.state.digital.structure.carriers.len() as u32 - 1
    }

    /// The carried value type of a carrier declaration; `None` after a diagnostic.
    pub(in crate::elaboration) fn carried_type(&mut self, decl: DeclarationId) -> Option<ValueType> {
        let data = self.state.design.declaration_data(decl);
        let (file, span) = (data.file, data.span);
        let carried = match self.state.constants.typed_carrier(decl).as_ref() {
            Some(CheckedType::Carrier { value, .. }) => self.values().stored_type(value),
            // an array of carriers holds its elements' value type (`carrier_arrays.rs`)
            Some(array @ CheckedType::Array(..)) => match array.innermost() {
                CheckedType::Carrier { value, .. } => self.values().stored_type(value),
                _ => None,
            },
            _ => None,
        };
        if carried.is_none() {
            self.refuse(file, span, DigitalForm::CarrierWhoseValueTypeHasNoValue);
        }
        carried
    }

    /// Lowers a port or signal in its frame to a carrier, including its initial value and shape.
    /// Returns `None` when the declaration cannot be lowered.
    fn lower_carrier(&mut self, frame: usize, decl: DeclarationId) -> Option<Carrier> {
        let data = self.state.design.declaration_data(decl).clone();
        let name = data.name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let (role, init) = match &data.kind {
            // A hoisted module's carriers are signals of the enclosing body: its `in` value input
            // is driven by the caller's expression (`hoist.rs`).
            DeclarationKind::Port(p) if frame != 0 => (CarrierRole::Signal, if p.direction == Some(Direction::Out) { p.default } else { None }),
            DeclarationKind::Port(p) => (if p.direction == Some(Direction::Out) { CarrierRole::Out } else { CarrierRole::In }, p.default),
            DeclarationKind::Signal(s) => (CarrierRole::Signal, s.initial_value),
            _ => return None,
        };
        let resolved = match self.state.constants.typed_carrier(decl).as_ref() {
            Some(CheckedType::Carrier { nature, .. }) if self.state.design.is_resolved_nature(*nature) => Some(*nature),
            Some(array) if array.is_carrier_element() && matches!(array.innermost(), CheckedType::Carrier { nature, .. } if self.state.design.is_resolved_nature(*nature)) => {
                self.refuse(data.file, data.span, DigitalForm::ArrayOfResolvedCarriers);
                return None;
            }
            _ => None,
        };
        if let Some(nature) = resolved {
            return self.lower_resolved_carrier(frame, decl, nature, init);
        }
        let ty = self.carried_type(decl)?;
        let array = match self.state.types.carrier_array(decl).is_some() {
            true => Some(self.carrier_array_shape(decl, frame)?.0),
            false => None,
        };
        // a generated carrier refused for its gaps keeps no initial value: the refusal is the one diagnostic
        let init = init.filter(|_| !self.state.structure.generated.refused.contains(&decl));
        // an `in` port of a hoisted module is the caller's expression, and starts at what that gives
        let holds_its_start = match &data.kind {
            DeclarationKind::Port(port) => frame == 0 || port.direction == Some(Direction::Out),
            _ => true,
        };
        let init = match init {
            // a carrier declared in generation: its initial value is one element's, folded for each iteration (§8.2.23)
            Some(expr) if self.state.structure.generated.of(decl).is_some() => {
                let shape = array.clone()?;
                Some(self.generated_array_initial_value(decl, expr, &shape, &ty)?)
            }
            Some(expr) if array.is_some() => {
                let shape = array.clone()?;
                Some(self.array_initial_value(decl, expr, &shape, &ty, frame)?)
            }
            Some(expr) => match self.values().hand_written_encode(decl) {
                Some((encode, arguments)) => Some(self.values().encoded_initial_value(expr, encode, &arguments, frame)?),
                None => {
                    let value = self.carrier_initial_value(expr, frame)?;
                    Some(self.values().ir_constant(value, &ty))
                }
            },
            None if resolved.is_some() => None,
            // a type with a hand-written `Repr` and a `Default` starts at the levels `encode` gives for its default (GN-32 AC 2); a
            // type with no `Default` has none to start at: the carrier takes its value from what drives it
            None if let Some((encode, arguments)) = self.values().hand_written_encode(decl)
                && holds_its_start =>
            {
                match self.default_initial_value(decl, &ty) {
                    Some(default) => Some(self.values().encoded_default(encode, &arguments, default)?),
                    None => None,
                }
            }
            None if holds_its_start => self.default_initial_value(decl, &ty),
            None => None,
        };
        // the connection of an `in` port gives its value and discards what the port declares: the top alone has none (§8.1.7)
        let is_top = self.state.structure.top == Some(self.state.structure.frames[0].module);
        let init = init.filter(|_| role != CarrierRole::In || is_top);
        let name = format!("{}{name}", self.state.structure.frames[frame].prefix);
        Some(Carrier { name, value_type: ty, role, initial_value: init, origin: self.state.locator.declaration(decl), count: array.map(|shape| shape.count()) })
    }

    /// The carrier of the resolved port or signal `decl` of the nature `nature`: it reads the nature's `value` and is driven
    /// with the type `X` of the `impl Resolve` its drives picked (§5.2.15), and with none when the module only reads it. An initial value `= v` is the module's first drive of
    /// it at `(0, 0)`, of type `X` (§5.2.3); a drive with none starts at the `Default` of `X` when it has one (§5.2.12).
    /// A carrier this module does not drive has no initial value. `None` after a diagnostic.
    fn lower_resolved_carrier(&mut self, frame: usize, decl: DeclarationId, nature: DeclarationId, init: Option<BodyExpressionId>) -> Option<Carrier> {
        let data = self.state.design.declaration_data(decl).clone();
        let chosen = self.chosen_resolve_implementation(decl, nature);
        let driven = match &chosen {
            Some(chosen) => match self.values().stored_type(&chosen.driven) {
                Some(driven) => Some(driven),
                None => {
                    self.refuse(data.file, data.span, ValueForm::ResolvedCarrierWhoseDriveTypeHasNo);
                    return None;
                }
            },
            None => None,
        };
        let ty = self.carried_type(decl)?;
        let init = match (init, chosen.zip(driven.clone())) {
            (Some(expr), Some((_, driven))) => {
                let value = self.carrier_initial_value(expr, frame)?;
                Some(self.values().ir_constant(value, &driven))
            }
            // the checker picks an `impl` for every initial value (§5.2.3): one with none is a broken invariant
            (Some(_), None) => {
                self.internal_error("an initial value of a resolved carrier picked no `impl Resolve`");
                return None;
            }
            (None, Some((chosen, driven))) => self.default_constant(&chosen.driven, &driven),
            (None, None) => None,
        };
        let name = format!("{}{}", self.state.structure.frames[frame].prefix, data.name.as_ref().map_or_else(String::new, |n| n.text.clone()));
        Some(Carrier { name, value_type: ty, role: CarrierRole::Resolved { driven, port: matches!(data.kind, DeclarationKind::Port(_)) }, initial_value: init, origin: self.state.locator.declaration(decl), count: None })
    }

    /// The `impl Resolve` the first drive of the resolved carrier `decl` of `nature` picked (§5.2.15): the `X` its module drives
    /// it with. `None` when no drive of it picked one: a module that only reads the carrier sees `V` and needs no `X`, and the
    /// net's `X` is its drivers' (`resolvers.rs`).
    pub(in crate::elaboration) fn chosen_resolve_implementation(&self, decl: DeclarationId, nature: DeclarationId) -> Option<crate::types::ResolveImpl> {
        let picked = self.concrete_implementation(decl, nature)?;
        self.state.types.resolve_impls(nature).iter().find(|candidate| candidate.implementation == picked).cloned()
    }

    /// The initial value of a carrier, folded: a constant expression over literals, `const`s and the
    /// params of its frame (§5.2.3, §5.1.5): a param it reads is a key param of the body, so each
    /// variant folds its own value (`structural.rs`). `None` is a diagnostic.
    pub(super) fn carrier_initial_value(&mut self, expr: BodyExpressionId, frame: usize) -> Option<TypeConstant> {
        let bindings = self.frame_bindings(frame);
        self.carrier_initial_value_over(expr, &bindings)
    }

    /// The initial value `expr` of a carrier folded over `bindings`: the params of its frame, and the loop variables of the
    /// iteration of a carrier declared in generation. `None` is a diagnostic.
    pub(super) fn carrier_initial_value_over(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<TypeConstant> {
        let bindings = bindings.clone();
        // a composite folds to a constant of the IR's arena (`consts/imported.rs`)
        let folded = if self.typed(expr).is_some_and(|ty| ty.is_composite() || ty == CheckedType::Unit) { self.values().composite_constant(expr, &bindings) } else { self.state.constants.value(expr, &bindings) };
        match folded {
            Ok(value) => Some(value),
            Err(fault) => {
                self.const_fault(&fault, "a carrier's initial value");
                None
            }
        }
    }

    /// What carrier `decl` of value type `stored` holds at `(0, 0)` when no initial value is written:
    /// the `Default::default()` of its type (§3.3.4), when it has one. A type without `Default` (a
    /// `bool`, a number, a `str`) has none here: the checker asks for the written value.
    fn default_initial_value(&mut self, decl: DeclarationId, stored: &ValueType) -> Option<TypeConstant> {
        let Some(CheckedType::Carrier { value, .. }) = self.state.constants.typed_carrier(decl).map(|ty| ty.innermost().clone()) else { return None };
        self.default_constant(&value, stored)
    }

    /// The constant `Default::default()` of the type `ty`, held as `stored`: `None` (the zero bytes)
    /// for an `Option`, the defaults of the parts of a tuple, an array or a struct that derives
    /// `Default` (H.8 rule 4). `None` for a type that has no default.
    pub(in crate::elaboration) fn default_constant(&mut self, ty: &CheckedType, stored: &ValueType) -> Option<TypeConstant> {
        let (variant, parts) = match (ty, stored) {
            (CheckedType::Enum(_), ValueType::Option(_)) if ty.is_optional(self.state.design) => (None, Vec::new()),
            (CheckedType::Unit, ValueType::Unit) => (None, Vec::new()),
            (CheckedType::Tuple(items), ValueType::Tuple(held)) => (None, items.iter().zip(held).map(|(item, held)| self.default_constant(item, held)).collect::<Option<Vec<_>>>()?),
            (CheckedType::Array(element, Length::Fixed(length)), ValueType::Array(held, _)) => {
                let one = self.default_constant(element, held)?;
                (None, vec![one; usize::try_from(*length).ok()?])
            }
            // a type with a hand-written `impl Default` starts at what its `default` returns (`Logic<N>`: every level X)
            (CheckedType::Struct(nominal) | CheckedType::Enum(nominal), _) if self.state.impls.has_written_default(ty) => return self.written_default(ty, nominal, stored),
            (CheckedType::Struct(Nominal { declaration: struct_decl, .. }), ValueType::Struct(id)) if self.state.types.derives(*struct_decl, crate::pom::LanguageItem::Default) => {
                let fields: Vec<CheckedType> = self.state.types.fields(*struct_decl)?.iter().map(|field| field.value_type.clone()).collect();
                let held = self.state.values.type_arena.field_types(*id).to_vec();
                (None, fields.iter().zip(&held).map(|(field, held)| self.default_constant(field, held)).collect::<Option<Vec<_>>>()?)
            }
            _ => return None,
        };
        Some(TypeConstant::Aggregate(self.state.builder.aggregate(AggregateData { value_type: stored.clone(), variant, parts })))
    }

    /// The constant a hand-written `impl Default` gives the struct `nominal`, held as `stored`: what its `default` returns
    /// for the arguments of the `impl` (`N` of a `Logic<N>`). `None` after a diagnostic, for a body that does not fold.
    fn written_default(&mut self, ty: &CheckedType, nominal: &Nominal, stored: &ValueType) -> Option<TypeConstant> {
        // the impl the type's own choice gives (`chosen_impl`), as the value path reads it: never the first impl of the head
        let function = self.state.constants.written_default(ty)?.item;
        let arguments: Vec<crate::elaboration::functions::instances::ConcreteValue> = nominal
            .arguments
            .iter()
            .map(|argument| match argument {
                crate::types::GenericValue::Const(crate::types::ConstTerm::Value(value)) => Some(crate::elaboration::functions::instances::ConcreteValue::Const(*value)),
                crate::types::GenericValue::Type(ty) => Some(crate::elaboration::functions::instances::ConcreteValue::Type(ty.clone())),
                _ => None,
            })
            .collect::<Option<_>>()?;
        let substitution = self.instance_substitution(function, &arguments);
        self.returned_constant(function, substitution, stored)
    }

    /// The constant the function `function` of no parameter returns under `substitution`, held as `stored`: the value of a call of
    /// it, whatever its body does before it returns. `None` after a diagnostic, for a body that does not fold.
    pub(in crate::elaboration) fn returned_constant(&mut self, function: DeclarationId, substitution: crate::types::Substitution, stored: &ValueType) -> Option<TypeConstant> {
        let DeclarationKind::Fn(written) = &self.state.design.declaration_data(function).kind else { return None };
        let last = written.body.as_ref().and_then(|body| body.statements.last()).map(|statement| self.state.design.statement_node(*statement).kind.clone());
        let Some(crate::pom::BodyStatementKind::Expression { expression: at, .. }) = last else {
            self.internal_error("a function of no parameter whose body ends in no expression gives no constant");
            return None;
        };
        let outer = self.elaboration.state.constants.set_substitution(substitution);
        let tree = self.state.constants.returned_tree(at, function);
        self.state.constants.set_substitution(outer);
        // the value is read at the type it is held as: the body of a generic `impl` (`Option<T>`'s `None`) has no type of its own
        match tree.and_then(|tree| self.values().import_tree(at, &tree, stored)) {
            Ok(value) => Some(value),
            Err(fault) => {
                self.const_fault(&fault, "the value a type gives by itself");
                None
            }
        }
    }

    /// Add the gathered structure of the body `body` to the IR, in the order it was numbered.
    pub(in crate::elaboration) fn finish_structure(&mut self, body: BodyId) {
        let mut structure = std::mem::take(&mut self.state.digital.structure);
        self.finish_items(body, &mut structure);
        self.finish_events(body, &mut structure);
        self.finish_sites(body, &mut structure);
        self.finish_child_bindings(body, &mut structure);
    }

    /// The items of the body `body` the gathering numbered first: hoisted modules, carriers, node arrays, drives.
    fn finish_items(&mut self, body: BodyId, structure: &mut Structure) {
        for hoisted in std::mem::take(&mut structure.hoisted) {
            let built = self.state.builder.hoisted(body, hoisted);
            self.built(built);
        }
        for carrier in std::mem::take(&mut structure.carriers) {
            let built = self.state.builder.carrier(body, carrier);
            self.built(built);
        }
        for carrier in std::mem::take(&mut structure.kept_initial_values) {
            let built = self.state.builder.keep_initial_value(body, carrier);
            self.built(built);
        }
        for array in std::mem::take(&mut structure.node_arrays) {
            let built = self.state.builder.node_array(body, array);
            self.built(built);
        }
        for array in std::mem::take(&mut structure.empty_arrays) {
            let built = self.state.builder.empty_array(body, array);
            self.built(built);
        }
        for drive in std::mem::take(&mut structure.drives) {
            let built = self.state.builder.drive(body, drive);
            self.built(built);
        }
    }

    /// The events, reactions and record streams of the body `body`.
    fn finish_events(&mut self, body: BodyId, structure: &mut Structure) {
        for event in std::mem::take(&mut structure.events) {
            let built = self.state.builder.event(body, event);
            self.built(built);
        }
        for reaction in std::mem::take(&mut structure.reactions) {
            let built = self.state.builder.reaction(body, reaction);
            self.built(built);
        }
        for stream in std::mem::take(&mut structure.streams) {
            let built = self.state.builder.stream(body, stream);
            self.built(built);
        }
    }

    /// The sites of the body `body`: derivatives, delays, convolutions, traces, session parameters, noise sources, partial derivatives and whole `ddt`s.
    fn finish_sites(&mut self, body: BodyId, structure: &mut Structure) {
        for derivative in std::mem::take(&mut structure.derivatives) {
            let built = self.state.builder.derivative(body, derivative);
            self.built(built);
        }
        for delay in std::mem::take(&mut structure.delays) {
            let built = self.state.builder.delay(body, delay);
            self.built(built);
        }
        for convolution in std::mem::take(&mut structure.convolutions) {
            let built = self.state.builder.convolution(body, convolution);
            self.built(built);
        }
        for site in std::mem::take(&mut structure.last_accepted) {
            let built = self.state.builder.last_accepted(body, site);
            self.built(built);
        }
        for trace in std::mem::take(&mut structure.traces) {
            let built = self.state.builder.trace(body, trace);
            self.built(built);
        }
        for parameter in std::mem::take(&mut structure.session_parameters) {
            let built = self.state.builder.session_parameter(body, parameter);
            self.built(built);
        }
        for source in std::mem::take(&mut structure.noise_sources) {
            let built = self.state.builder.noise_source(body, source);
            self.built(built);
        }
        for partial in std::mem::take(&mut structure.partial_derivatives) {
            let built = self.state.builder.partial_derivative(body, partial);
            self.built(built);
        }
        for whole in std::mem::take(&mut structure.whole_derivatives) {
            let built = self.state.builder.whole_derivative(body, whole);
            self.built(built);
        }
    }

    /// What each child of the body `body` binds: its carriers, their windows and its params.
    fn finish_child_bindings(&mut self, body: BodyId, structure: &mut Structure) {
        for (child, carriers) in std::mem::take(&mut structure.child_carriers) {
            let built = self.state.builder.bind_child_carriers(body, child, carriers);
            self.built(built);
        }
        for (child, windows) in std::mem::take(&mut structure.child_windows) {
            let built = self.state.builder.bind_child_windows(body, child, windows);
            self.built(built);
        }
        for (child, param, value) in std::mem::take(&mut structure.child_params) {
            let built = self.state.builder.child_param(body, child, param, value);
            self.built(built);
        }
        for reach in std::mem::take(&mut structure.reaches) {
            let built = self.state.builder.reach(body, reach);
            self.built(built);
        }
        for inflow in std::mem::take(&mut structure.inflows) {
            let built = self.state.builder.inflow(body, inflow);
            self.built(built);
        }
    }
}
