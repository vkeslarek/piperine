//! Discrete carriers (part II §5): each discrete port and `signal` of a module is one carrier of
//! its body, ports first and then signals, in declaration order, with its value type, its role
//! and its folded initial value.
//!
//! A body's carriers, drives, events and reactions are added by builder methods on its id
//! (contract D3), so they are gathered in a [`Structure`] while the body is lowered and added
//! once the body exists. Names are read against a [`Frame`]: the module whose declarations an
//! expression names. Frame 0 is the body's own module.

use super::DigitalLowering;
use super::frame_carriers::FrameCarriers;
use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{AggregateData, BodyId, BodyNode, Carrier, CarrierRole, ChildValue, TypeConstant, Derivative, Drive, Event, EventSource, FrozenParam, Hoisted, LiveDefault, Projection, DigitalReaction, Stream, Terminal, ValueType};

use crate::elaboration::structure::body::NodePlan;
use crate::elaboration::constants::Bindings;
use crate::elaboration::analog::core_sites::CoreSite;
use crate::elaboration::analog::histories::{CarrierHistories, HistoryBranch};
use crate::pom::{DeclarationId, DeclarationKind, Direction, BodyExpressionId};
use crate::types::{Length, Nominal, CheckedType};

/// What a body holds besides its analog block, in the order the IR numbers it.
#[derive(Default)]
pub(in crate::elaboration) struct Structure {
    /// The nodes of the body in the order the IR numbers them: its own ports, then its own signals,
    /// then the signals of the hoisted frames (`hoist.rs`), each with the plan placement reads.
    pub(in crate::elaboration) nodes: Vec<(BodyNode, NodePlan)>,
    /// The explicit nodes of the body, which it has no node for (`explicit_nodes.rs`).
    pub(in crate::elaboration) explicit_nodes: crate::elaboration::analog::explicit_nodes::ExplicitNodes,
    /// The windows of arrays of carriers each child binds: (child index, one entry per carrier port).
    pub(in crate::elaboration) child_windows: Vec<(u32, Vec<Option<piperine_ir::CarrierWindow>>)>,
    /// The arrays of nodes of the body, in declaration order (`carrier_arrays.rs`).
    pub(super) node_arrays: Vec<piperine_ir::NodeArray>,
    /// The arrays of no element the body declares (`carrier_arrays.rs`).
    pub(in crate::elaboration) empty_arrays: Vec<piperine_ir::EmptyArray>,
    /// How a host names the elements of the arrays of carriers whose element `k` is not `name[k]` (`generated_arrays.rs`).
    pub(in crate::elaboration) element_names: Vec<piperine_ir::ElementNames>,
    /// The hoisted frames that add a node or an `analog` statement to the body (`BodyData::hoisted`).
    pub(in crate::elaboration) hoisted: Vec<Hoisted>,
    pub(in crate::elaboration) carriers: Vec<Carrier>,
    /// The carriers that start at the `Default` of their type, for no declaration writes a value: the value of whoever holds
    /// the drive comes before it (`element_coverage.rs`).
    pub(in crate::elaboration) defaulted: BTreeSet<u32>,
    /// The carriers that start at the value a bundle's field writes, whoever drives them (`kept_initial_values.rs`).
    pub(in crate::elaboration) kept_initial_values: BTreeSet<u32>,
    /// The `where` of each signal that starts at a value, which each instance judges (`signal_where.rs`).
    pub(in crate::elaboration) initial_conditions: Vec<super::signal_where::InitialCondition>,
    /// How many of the leading `carriers` are ports of the body's own module (they come first): a resolved
    /// port binds the parent's net like an `in` or `out` one, a resolved signal makes its own.
    pub(in crate::elaboration) port_carriers: usize,
    /// The resolved carriers of the body, in carrier order (`resolved_drives.rs`).
    pub(in crate::elaboration) resolved_carriers: Vec<super::resolved_drives::ResolvedCarrier>,
    /// The carriers some reaction of the body commits to.
    pub(in crate::elaboration) committed: BTreeSet<u32>,
    /// The carriers whose `others()` the body reads.
    pub(in crate::elaboration) others_read: BTreeSet<u32>,
    pub(in crate::elaboration) drives: Vec<Drive>,
    /// The table of locals the drives of the body share (`piperine_ir::Body::drive_locals`): it is a table apart because a placement
    /// hoisted while the `analog` block is lowered makes drives, when the body's own table is still growing.
    pub(in crate::elaboration) drive_locals: Vec<piperine_ir::Local>,
    /// The locals of the body while code with a table of its own (a reaction, a drive, what a hoisted placement holds) is lowered
    /// (`site_inputs.rs`).
    pub(in crate::elaboration) parked_locals: Option<Vec<piperine_ir::Local>>,
    /// The carriers of the body (with the window of an array of them) that children hold at an `out` port: the part
    /// of each the instance drives (`element_coverage.rs`).
    pub(in crate::elaboration) handed: Vec<(u32, Option<piperine_ir::CarrierWindow>)>,
    pub(in crate::elaboration) events: Vec<Event>,
    pub(in crate::elaboration) reactions: Vec<DigitalReaction>,
    pub(super) streams: Vec<Stream>,
    /// The derivative sites of the body, in the order their `Expr::Derivative` reads number them.
    pub(in crate::elaboration) derivatives: Vec<Derivative>,
    /// The derivative and last-accepted site of each branch, which every read of the branch's past in the body shares (`histories.rs`).
    pub(in crate::elaboration) histories: CarrierHistories,
    /// The `ddx` calls of the body, in source order (`partial.rs`).
    pub(in crate::elaboration) partial_derivatives: Vec<piperine_ir::PartialDerivative>,
    /// The `ddt`s of the body that are whole addends of a contribution, in source order (`contribute.rs`).
    pub(in crate::elaboration) whole_derivatives: Vec<piperine_ir::WholeDerivative>,
    /// The delay sites of the body, in the order their `Expr::Delay` reads number them.
    pub(in crate::elaboration) delays: Vec<piperine_ir::DelaySite>,
    /// The convolution sites of the body, in the order their `Expr::Convolution` reads number them.
    pub(in crate::elaboration) convolutions: Vec<piperine_ir::ConvolutionSite>,
    /// The branches of the body, while its reactions and guards are lowered: one that reads a flow reads the unknown of its branch.
    pub(in crate::elaboration) solved_branches: Option<crate::elaboration::analog::branches::BranchTable>,
    /// The last-accepted sites of the body, in the order their `Expr::LastAccepted` reads number them.
    pub(in crate::elaboration) last_accepted: Vec<piperine_ir::LastAcceptedSite>,
    /// The noise sources of the body, in the order their `Expr::Noise` reads number them.
    pub(in crate::elaboration) noise_sources: Vec<piperine_ir::NoiseSource>,
    /// The session parameters the body reads, one per name, in the order they were first read.
    pub(in crate::elaboration) session_parameters: Vec<piperine_ir::SessionParameter>,
    /// The trace sites of the body (`emit` in `analog`), in the order their `Statement::Trace` numbers them.
    pub(super) traces: Vec<piperine_ir::TraceSite>,
    /// The recursions that emit the body calls, each as its functions (`recorded_calls.rs`).
    pub(super) recorded: Vec<std::rc::Rc<super::recorded_calls::RecordedFunctions>>,
    /// The carriers each child binds at its carrier ports: (child index, one entry per port).
    pub(in crate::elaboration) child_carriers: Vec<(u32, Vec<Option<u32>>)>,
    /// The param values of children that read the parent's params: (child, param, value).
    pub(in crate::elaboration) child_params: Vec<(u32, u32, ChildValue)>,
    /// The `pub` nodes and carriers of children the body reads (`reach/fields.rs`), each by its name in the child's body
    /// (`reach/slots.rs`).
    pub(in crate::elaboration) reaches: Vec<crate::elaboration::structure::reach::slots::ReachedSlot>,
    /// The defaults of the body's params that read a param the host may set, in the order of the params (`structure/body.rs`).
    pub(in crate::elaboration) live_defaults: Vec<LiveDefault>,
    /// The initial values over params the body does not fix, until the body has a param for each (`structure/live_starts.rs`).
    pub(in crate::elaboration) written_starts: Vec<crate::elaboration::structure::live_starts::WrittenStart>,
    /// The same, each with the param its item starts at.
    pub(in crate::elaboration) planned_starts: Vec<crate::elaboration::structure::live_starts::PlannedStart>,
    /// The params of children whose value a read of the body took while it was elaborated (`reach/frozen_params.rs`).
    pub(in crate::elaboration) frozen_params: Vec<FrozenParam>,
    /// The params of the body that its initial values alone read as constants (`structure/initial_params.rs`).
    pub(in crate::elaboration) initial_params: Vec<String>,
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
    pub(in crate::elaboration) carriers: FrameCarriers,
    /// The array of carriers of its own each array of resolved carriers of `module` is: its first carrier, and the shape its
    /// consecutive carriers have (`separate_elements.rs`).
    pub(in crate::elaboration) resolved_arrays: BTreeMap<DeclarationId, (u32, super::carrier_arrays::ArrayShape)>,
    /// The terminal of the body each node port and node `signal` declaration of `module` is: frame
    /// 0's are the body's own nodes; a hoisted frame's node port is the caller's terminal for its
    /// argument, and its node `signal` a node the body gained (`hoist.rs`); a reach frame's node port is the terminal its
    /// placement connects too (`reach/port_nodes.rs`).
    pub(in crate::elaboration) nodes: BTreeMap<DeclarationId, Terminal>,
    /// The nodes of each published `analog` `let` of `module`, one for each `f64` of its value (`reach/published_lets.rs`).
    pub(in crate::elaboration) published: BTreeMap<DeclarationId, Vec<Terminal>>,
    /// The shape of each array of nodes of `nodes`: its first terminal is element 0 (`carrier_arrays.rs`).
    pub(in crate::elaboration) node_shapes: BTreeMap<DeclarationId, super::carrier_arrays::ArrayShape>,
    /// The terminal of each element of an array whose elements need not be consecutive nodes, in flat order: an array port of nodes that
    /// the placer connects (`[a, gnd]`), an array of signals with an element that is an explicit node (`explicit_elements.rs`). Its shape
    /// is in `node_shapes` and its elements are here, not in `nodes`.
    pub(in crate::elaboration) node_elements: BTreeMap<DeclarationId, Vec<Terminal>>,
    /// The arrays of carriers declared with length 0 (§1.2.3): no carrier of the body, since no element exists to hold
    /// (`carrier_arrays.rs`). Every element of one is out of range, and read whole it is the empty array.
    pub(in crate::elaboration) empty_arrays: BTreeSet<DeclarationId>,
    /// The params of a hoisted module or of a reach frame's, bound to constants by the placement or their defaults
    /// (`reach/placement_params.rs`).
    pub(in crate::elaboration) params: BTreeMap<DeclarationId, TypeConstant>,
    /// The params and the inputs of the frame that the initial values of its nodes and carriers alone read as constants, since a host
    /// writes what they are made from during a run (`structure/initial_params.rs`).
    pub(in crate::elaboration) initial_params: BTreeMap<DeclarationId, TypeConstant>,
    /// Those of `params` of a reach frame that nothing binds, each at its default (`reach/frozen_params.rs`).
    pub(in crate::elaboration) defaulted_params: BTreeSet<DeclarationId>,
    /// The elements of the arrays of signals of `module` that are explicit nodes under the params of the frame, found once
    /// (`explicit_elements.rs`).
    pub(in crate::elaboration) explicit_elements: Option<std::rc::Rc<Vec<crate::elaboration::analog::explicit_nodes::ExplicitSignal>>>,
    /// The params of a reach frame's module whose value does not fold (a value over a param of the reader that is not a key): the
    /// expression each is read as, where a `let` of the child reads it (`reach/placement_params.rs`).
    pub(in crate::elaboration) deferred_params: BTreeMap<DeclarationId, crate::elaboration::structure::reach::placement_params::DeferredParam>,
    /// A hoisted module's value inputs: the caller's expression, read in the parent frame, or
    /// `None` for a trailing `Option` input left out.
    pub(in crate::elaboration) inputs: BTreeMap<DeclarationId, Option<BodyExpressionId>>,
    /// The local of the placer's `analog` block that holds each input that reads a local of it (`analog/placement_inputs.rs`).
    pub(in crate::elaboration) placed_inputs: BTreeMap<DeclarationId, u32>,
    /// The frames of the placements of modules with a result that `module` writes, by call and generation iteration.
    pub(in crate::elaboration) placements: BTreeMap<crate::elaboration::structure::hoist::PlacementKey, usize>,
    /// The placements whose hoisting failed, already reported.
    pub(in crate::elaboration) failed: BTreeSet<crate::elaboration::structure::hoist::PlacementKey>,
    /// The modules with no result an `analog` block of the frame has placed (`children.rs`): one placement, one instance, in each copy
    /// of an unrolled loop's body.
    pub(in crate::elaboration) block_placements: BTreeSet<BodyExpressionId>,
    /// The delay site of each `delay` call and branch read in the frame (`delays.rs`): one call, one site, in each copy of an
    /// unrolled loop's body (`CarrierFrame::forget_sites_of`).
    pub(in crate::elaboration) delays: BTreeMap<(BodyExpressionId, HistoryBranch), u32>,
    /// The convolution site of each `convolve` call and branch read in the frame (`convolutions.rs`): one call, one site, in each
    /// copy of an unrolled loop's body.
    pub(in crate::elaboration) convolutions: BTreeMap<(BodyExpressionId, HistoryBranch), u32>,
    /// The noise source of each `noise` call read in the frame (`noise.rs`): one call, one source, in each copy of an unrolled
    /// loop's body.
    pub(in crate::elaboration) noise_sources: BTreeMap<BodyExpressionId, u32>,
    /// Whether the lowering of the `analog` blocks of `module` in the frame has begun: a flow sum opened from then on misses the
    /// contributions lowered before it (`analog/branch_flows.rs`).
    pub(in crate::elaboration) analog_begun: bool,
    /// For a reach frame (`reach/fields.rs`), the index of the child it stands for in the body's children.
    pub(in crate::elaboration) child: Option<u32>,
    /// For a reach frame below another (`reach/fields.rs`), the call that places it in the module of the parent reach frame and the ordinals of its
    /// iteration there: a child of a child, reached through the chain of `parent`s up to the frame of a child of the body.
    pub(in crate::elaboration) placement: Option<(BodyExpressionId, Vec<u64>)>,
    /// For a reach frame, the call that places its module: what its node ports are connected to (`reach/port_nodes.rs`).
    pub(in crate::elaboration) connection: Option<BodyExpressionId>,
    /// The node ports of a reach frame whose connection is being read, which no other read of it goes through.
    pub(in crate::elaboration) connecting: BTreeSet<DeclarationId>,
    /// The loop variables of the unrolled analog loops the placement sat in when it was hoisted,
    /// each a constant: what the caller's expressions of its inputs read (`unroll.rs`).
    pub(in crate::elaboration) unrolled: Bindings,
    /// The ordinal of the iteration of each unrolled loop around the placement when it was hoisted, outermost first: what a placement
    /// in the caller's expressions is named by (`unroll.rs`).
    pub(in crate::elaboration) loop_ordinals: Vec<u64>,
    /// The lengths its module reads through the instances it places (`structure/reach/placed_lengths.rs`).
    pub(in crate::elaboration) placed: crate::elaboration::constants::PlacedLengths,
    /// The items its module reads of the instances it places (`structure/reach/instance_items.rs`), and no other binding.
    pub(in crate::elaboration) instance_items: Bindings,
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

/// The sites some calls of a frame made, taken out of its tables.
#[derive(Debug, Clone, Default)]
pub(in crate::elaboration) struct CallSites {
    /// The delay sites (`CarrierFrame::delays`).
    delays: BTreeMap<(BodyExpressionId, HistoryBranch), u32>,
    /// The convolution sites (`CarrierFrame::convolutions`).
    convolutions: BTreeMap<(BodyExpressionId, HistoryBranch), u32>,
    /// The noise sources (`CarrierFrame::noise_sources`).
    noise_sources: BTreeMap<BodyExpressionId, u32>,
}

impl CarrierFrame {
    /// The sites the calls `calls` made and still read.
    pub(in crate::elaboration) fn sites_of(&self, calls: &[BodyExpressionId]) -> CallSites {
        CallSites {
            delays: self.delays.iter().filter(|((call, _), _)| calls.contains(call)).map(|(read, site)| (*read, *site)).collect(),
            convolutions: self.convolutions.iter().filter(|((call, _), _)| calls.contains(call)).map(|(read, site)| (*read, *site)).collect(),
            noise_sources: self.noise_sources.iter().filter(|(call, _)| calls.contains(call)).map(|(call, site)| (*call, *site)).collect(),
        }
    }

    /// Makes `sites` the ones the calls `calls` read, and gives the ones it replaces.
    pub(in crate::elaboration) fn exchange_sites(&mut self, calls: &[BodyExpressionId], sites: CallSites) -> CallSites {
        let replaced = self.sites_of(calls);
        self.forget_sites_of(calls);
        self.delays.extend(sites.delays);
        self.convolutions.extend(sites.convolutions);
        self.noise_sources.extend(sites.noise_sources);
        replaced
    }

    /// Whether the frame names a placed child (`reach/fields.rs`) rather than the body's own module or a hoisted placement: a child of the
    /// body, or a child of such a child.
    pub(in crate::elaboration) fn is_reached(&self) -> bool {
        self.child.is_some() || self.placement.is_some()
    }

    /// Starts a new copy of an unrolled loop's body whose expressions are `inside`: each core site a call of the body made in
    /// the copy before (every [`CoreSite`] a call has for itself) is forgotten, so the copy makes its own, over its own input
    /// (§11 rule 12, "one copy per iteration"). A call read again in the same copy still reads its site. The sites of a `ddt` and a
    /// `last_accepted` are their branch's (`CarrierHistories`), and a `limit` keeps no table: its site is made afresh each time its
    /// call is lowered (`ElaboratorScope::analog`'s `limits`).
    pub(in crate::elaboration) fn forget_sites_of(&mut self, inside: &[BodyExpressionId]) {
        for site in CoreSite::ALL {
            match site {
                CoreSite::Noise => self.noise_sources.retain(|call, _| !inside.contains(call)),
                CoreSite::Delay => self.delays.retain(|(call, _), _| !inside.contains(call)),
                CoreSite::Convolution => self.convolutions.retain(|(call, _), _| !inside.contains(call)),
                CoreSite::Derivative | CoreSite::LastAccepted | CoreSite::Limit => {}
            }
        }
    }

    /// The frame of the body's own module.
    pub(in crate::elaboration) fn root(module: DeclarationId) -> CarrierFrame {
        CarrierFrame { module, parent: None, call: None, prefix: String::new(), carriers: FrameCarriers::default(), resolved_arrays: BTreeMap::new(), nodes: BTreeMap::new(), published: BTreeMap::new(), node_shapes: BTreeMap::new(), node_elements: BTreeMap::new(), empty_arrays: BTreeSet::new(), params: BTreeMap::new(), initial_params: BTreeMap::new(), defaulted_params: BTreeSet::new(), explicit_elements: None, deferred_params: BTreeMap::new(), inputs: BTreeMap::new(), placed_inputs: BTreeMap::new(), placements: BTreeMap::new(), failed: BTreeSet::new(), block_placements: BTreeSet::new(), delays: BTreeMap::new(), convolutions: BTreeMap::new(), noise_sources: BTreeMap::new(), analog_begun: false, child: None, placement: None, connection: None, connecting: BTreeSet::new(), unrolled: Bindings::new(), loop_ordinals: Vec::new(), placed: BTreeMap::new(), instance_items: Bindings::new(), generated: crate::elaboration::structure::generation::GeneratedItems::default(), ordinals: Vec::new(), substitution: crate::types::Substitution::new() }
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
        let never: Vec<DeclarationId> = self.structure().unelaborated_signals().into_iter().filter(|c| discrete(self, c)).collect();
        let ports = children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Port(_)) && discrete(self, c));
        let signals = children.iter().copied().filter(|c| matches!(self.state.design.declaration_data(*c).kind, DeclarationKind::Signal(_)) && discrete(self, c));
        for decl in ports.chain(signals).collect::<Vec<_>>() {
            // a carrier the frame already holds is the caller's own, bound at an `out` port of a hoisted module (`hoist.rs`)
            if let Some(held) = self.state.structure.frames[frame].carriers.get(&decl).copied() {
                self.give_initial_value(frame, decl, held);
                continue;
            }
            if self.is_empty_array(frame, decl) {
                self.state.structure.frames[frame].empty_arrays.insert(decl);
                self.record_empty_array(frame, decl);
            } else if self.is_resolved_array(decl) {
                self.lower_resolved_array(frame, decl);
            } else if let Some(carrier) = self.lower_carrier(frame, decl) {
                let initial = carrier.initial_value;
                let index = self.add_carrier(carrier);
                let is_live = self.keep_written_start(frame, decl, index);
                if is_live || initial.is_some() {
                    self.keep_initial_condition(frame, decl, index, initial);
                }
                self.note_default(decl, index);
                self.note_kept_initial_value(decl, index);
                self.state.structure.frames[frame].carriers.insert(decl, index);
                self.record_element_names(frame, decl, index);
                if frame == 0 && matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Port(_)) {
                    self.state.digital.structure.port_carriers += 1;
                }
                if let Ok(Some(nature)) = self.resolved_nature(decl) {
                    self.record_resolved_carrier(index, decl, nature);
                }
            }
        }
        // a generated array no iteration made an element of holds none: an empty one when its range has no iteration
        for decl in never {
            self.state.structure.frames[frame].empty_arrays.insert(decl);
            if self.structure().generated_places(decl, frame).is_some_and(|places| places.held().is_none()) {
                self.record_empty_array(frame, decl);
            }
        }
    }

    /// Keeps the initial value of the carrier `index` of the body, the port or signal `decl` of the frame `frame`, when it reads a
    /// param the body does not fix: whether it does. The connection of an `in` port gives its value in every module but the top.
    fn keep_written_start(&mut self, frame: usize, decl: DeclarationId, index: u32) -> bool {
        let Some(expression) = self.declared_start(decl) else { return false };
        if !self.structure().starts_at_a_param(frame, decl, expression) {
            return false;
        }
        let is_top = self.state.structure.top == Some(self.state.structure.frames[0].module);
        let carrier = &self.state.digital.structure.carriers[index as usize];
        if carrier.role == CarrierRole::In && !is_top {
            return false;
        }
        let start = crate::elaboration::structure::live_starts::WrittenStart {
            item: piperine_ir::StartItem::Carrier(index),
            name: carrier.name.clone(),
            value_type: carrier.value_type.clone(),
            expression,
            origin: carrier.origin.clone(),
        };
        self.state.digital.structure.written_starts.push(start);
        true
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
            Some(CheckedType::Carrier { value, .. }) => self.values().held_value_type(value),
            // an array of carriers holds its elements' value type (`carrier_arrays.rs`)
            Some(array @ CheckedType::Array(..)) => match array.innermost() {
                CheckedType::Carrier { value, .. } => self.values().held_value_type(value),
                _ => None,
            },
            _ => None,
        };
        if carried.is_none() {
            self.carrier_holds_no_value(file, span);
        }
        carried
    }

    /// `E0112` for the carrier declared at `span` whose value type has no value in the IR.
    pub(super) fn carrier_holds_no_value(&mut self, file: crate::pom::FileId, span: crate::msl::Span) {
        let message = "the type of a carrier has no value to carry: a carrier holds only a type that implements `Repr` (part I §2)";
        self.report(file, crate::msl::Diagnostic::new("E0112", message, span, "a type with no value"));
    }

    /// Lowers a port or signal in its frame to a carrier, including its initial value and shape.
    /// The initial value of a field of a bundle reads the parameters of its `struct` as the type of the bundle gives them (§7 rule 10).
    /// Returns `None` when the declaration cannot be lowered.
    fn lower_carrier(&mut self, frame: usize, decl: DeclarationId) -> Option<Carrier> {
        let arguments = self.state.design.leaf_arguments(decl).to_vec();
        if arguments.is_empty() {
            return self.lower_declared_carrier(frame, decl);
        }
        let params = self.frame_bindings(frame);
        let outer = self.state.constants.read_arguments(&arguments, &params);
        let lowered = self.lower_declared_carrier(frame, decl);
        self.state.constants.set_substitution(outer);
        lowered
    }

    /// [`Self::lower_carrier`] under the generic arguments in force.
    fn lower_declared_carrier(&mut self, frame: usize, decl: DeclarationId) -> Option<Carrier> {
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
        if let Some(nature) = self.resolved_nature(decl).ok()? {
            return self.lower_resolved_carrier(frame, decl, nature, init);
        }
        let ty = self.carried_type(decl)?;
        let array = match self.state.types.carrier_array(decl).is_some() {
            true => Some(self.carrier_array_shape(decl, frame)?.0),
            false => None,
        };
        // an `in` port of a hoisted module is the caller's expression, and starts at what that gives
        let holds_its_start = match &data.kind {
            DeclarationKind::Port(port) => frame == 0 || port.direction == Some(Direction::Out),
            _ => true,
        };
        let init = match init {
            // no constant of the body: `keep_written_start` keeps it
            Some(expr) if self.structure().starts_at_a_param(frame, decl, expr) => None,
            // an array made by a generation `for`: the initial value is one element's, folded for each iteration (§8.2.23)
            Some(expr) if array.is_some() && self.state.structure.generated.of(decl).is_some() => {
                let shape = array.clone()?;
                Some(self.generated_array_initial_value(decl, expr, &shape, &ty)?)
            }
            Some(expr) if array.is_some() => {
                let shape = array.clone()?;
                Some(self.array_initial_value(expr, &shape, &ty, frame)?)
            }
            Some(expr) => match self.values().hand_written_encode(decl) {
                Some((encode, arguments)) => Some(self.values().encoded_initial_value(expr, encode, &arguments, frame)?),
                None => {
                    let value = self.carrier_initial_value(expr, frame)?;
                    Some(self.values().ir_constant(value, &ty))
                }
            },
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

    /// The initial value of a carrier, folded: a constant expression over literals, `const`s and the
    /// params of its frame (§5.2.3, §5.1.5) the body fixes; one over any other param is no constant of the
    /// body (`structure/live_starts.rs`). `None` is a diagnostic.
    pub(super) fn carrier_initial_value(&mut self, expr: BodyExpressionId, frame: usize) -> Option<TypeConstant> {
        let bindings = self.frame_bindings(frame).for_initial_values();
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

    /// The constant `Default::default()` of the type `ty`, held as `stored`: the defaults of the parts of a tuple, an array or a struct that derives
    /// `Default` (H.8 rule 4). `None` for a type that has no default.
    pub(in crate::elaboration) fn default_constant(&mut self, ty: &CheckedType, stored: &ValueType) -> Option<TypeConstant> {
        let (variant, parts) = match (ty, stored) {
            (CheckedType::Unit, ValueType::Unit) => (None, Vec::new()),
            (CheckedType::Tuple(items), ValueType::Tuple(held)) => (None, items.iter().zip(held).map(|(item, held)| self.default_constant(item, held)).collect::<Option<Vec<_>>>()?),
            (CheckedType::Array(element, Length::Fixed(length)), ValueType::Array(held, _)) => {
                let one = self.default_constant(element, held)?;
                (None, vec![one; usize::try_from(*length).ok()?])
            }
            // a type with a hand-written `impl Default` starts at what its `default` returns (`Logic<N>`: every level X)
            (CheckedType::Struct(nominal) | CheckedType::Enum(nominal), _) if self.state.impls.has_written_default(ty) => return self.written_default(ty, nominal, stored),
            (CheckedType::Struct(nominal), ValueType::Struct(id)) if self.state.types.derives(nominal.declaration, crate::pom::LanguageItem::Default) => {
                let fields: Vec<CheckedType> = self.values().fields_of_instance(nominal.declaration, nominal).into_iter().map(|field| field.value_type).collect();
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
        let arguments = nominal.arguments.iter().map(crate::elaboration::functions::instances::ConcreteValue::of).collect::<Option<Vec<_>>>()?;
        let substitution = self.instance_substitution(function, &arguments);
        self.returned_constant(function, substitution, stored)
    }

    /// The constant the function `function` of no parameter returns under `substitution`, held as `stored`: the value of a call of
    /// it, whatever its body does before it returns. `None` after a diagnostic, for a body that does not fold.
    pub(in crate::elaboration) fn returned_constant(&mut self, function: DeclarationId, substitution: crate::types::Substitution, stored: &ValueType) -> Option<TypeConstant> {
        let data = self.state.design.declaration_data(function);
        let (file, span) = (data.file, data.span);
        let DeclarationKind::Fn(written) = &data.kind else { return None };
        let last = written.body.as_ref().and_then(|body| body.statements.last()).map(|statement| self.state.design.statement_node(*statement).kind.clone());
        let Some(crate::pom::BodyStatementKind::Expression { expression: at, .. }) = last else {
            self.broken_invariant(file, span, "a function of no parameter whose body ends in no expression gives no constant");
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
        self.finish_live_defaults(body, &mut structure);
        for start in std::mem::take(&mut structure.planned_starts) {
            let built = self.state.builder.live_start(body, start.live_start());
            self.built(built);
        }
        self.finish_items(body, &mut structure);
        self.finish_events(body, &mut structure);
        self.finish_sites(body, &mut structure);
        self.finish_child_bindings(body, &mut structure);
    }

    /// The defaults of the params of the body `body` the host recomputes, each an expression of its own.
    fn finish_live_defaults(&mut self, body: BodyId, structure: &mut Structure) {
        for mut default in std::mem::take(&mut structure.live_defaults) {
            self.own_each([&mut default.expression]);
            let built = self.state.builder.live_default(body, default);
            self.built(built);
        }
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
        for names in std::mem::take(&mut structure.element_names) {
            let built = self.state.builder.element_names(body, names);
            self.built(built);
        }
        for mut drive in std::mem::take(&mut structure.drives) {
            self.own_each([&mut drive.value].into_iter().chain(&mut drive.after).chain(Projection::indexes_mut(&mut drive.path)));
            let built = self.state.builder.drive(body, drive);
            self.built(built);
        }
        if !structure.drive_locals.is_empty() {
            let built = self.state.builder.drive_locals(body, std::mem::take(&mut structure.drive_locals));
            self.built(built);
        }
    }

    /// The events, reactions and record streams of the body `body`.
    fn finish_events(&mut self, body: BodyId, structure: &mut Structure) {
        for mut event in std::mem::take(&mut structure.events) {
            let source = match &mut event.source {
                EventSource::Cross { expression, ttol, etol } => [Some(expression), ttol.as_mut(), etol.as_mut()],
                EventSource::At(instant) => [Some(instant), None, None],
                EventSource::Changed(_) | EventSource::ParamChanged(_) | EventSource::Settle | EventSource::ElementChanged { .. } => [None, None, None],
            };
            self.own_each(source.into_iter().flatten().chain(&mut event.guard));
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
        for mut derivative in std::mem::take(&mut structure.derivatives) {
            self.own_each([&mut derivative.state].into_iter().chain(&mut derivative.abstol));
            let built = self.state.builder.derivative(body, derivative);
            self.built(built);
        }
        for mut delay in std::mem::take(&mut structure.delays) {
            self.own_each([&mut delay.input, &mut delay.time].into_iter().chain(&mut delay.maximum));
            let built = self.state.builder.delay(body, delay);
            self.built(built);
        }
        for mut convolution in std::mem::take(&mut structure.convolutions) {
            let inputs = [&mut convolution.input, &mut convolution.second_integral, &mut convolution.steady, &mut convolution.response];
            self.own_each(inputs.into_iter().chain(&mut convolution.relative_tolerance).chain(&mut convolution.absolute_tolerance));
            let built = self.state.builder.convolution(body, convolution);
            self.built(built);
        }
        for mut site in std::mem::take(&mut structure.last_accepted) {
            self.own_each([&mut site.input]);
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
        for mut source in std::mem::take(&mut structure.noise_sources) {
            self.own_each([&mut source.density]);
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
        for (child, param, mut value) in std::mem::take(&mut structure.child_params) {
            if let ChildValue::Expression(expression) = &mut value {
                self.own_each([expression]);
            }
            let built = self.state.builder.child_param(body, child, param, value);
            self.built(built);
        }
        for frozen in std::mem::take(&mut structure.frozen_params) {
            let built = self.state.builder.frozen_param(body, frozen);
            self.built(built);
        }
        for param in std::mem::take(&mut structure.initial_params) {
            let built = self.state.builder.initial_param(body, param);
            self.built(built);
        }
        for inflow in std::mem::take(&mut structure.inflows) {
            let built = self.state.builder.inflow(body, inflow);
            self.built(built);
        }
    }
}
