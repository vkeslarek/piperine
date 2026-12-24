//! `inst.name` through children of children, at any depth (§8.2.8, §8.4.8): `bank.c0.sn`, `p.mid.c0.sn`, `a.b.c.d.x`, each child
//! placed by name, through a template or in generation. A body reads the items of its own children, never of a grandchild's, so
//! the child's body carries a reached node (or carrier) for the item (`NodeRole::Reached`, bound to the grandchild's own when it
//! is placed) and the body that reads it reaches that one: a read of `a.b.c.x` is a reach of `a`'s body into `b.c.x`, which is a
//! reach of `b`'s body into `c.x`, one hop for each name, every hop the same.
//!
//! * A **demand** is one such hop: the body of `module` reaches `child.path` (the names after the child, the item last). A body
//!   lowers a reached slot for every demand it meets, once for each iteration of the placement it names (`lower_nested_demands`).
//!   The body that reads the slot finds it by the name it has there, `path` (`reach/slots.rs`), so where a body lists it is its own
//!   business.
//! * A hop into an operator (`h.n`, `h` an instance of a module with a result) is no hop of its own: the operator's code is in the body
//!   that places it, and so are its nodes, its carriers and the children it places (`h.w`). Its body lowers a slot only for what lies
//!   below such a child (`h.w.sn`). An operator no `let` names is a hop too, under the name of its instance (`f#[0]`).
//! * A signal of an operator that would be its expression alone (Part II §6 rule 19) keeps its node when a reader reaches it through
//!   a value of the child (`NestedDemands::hold`): no field expression names it, so it is found by running, as such a hop is.
//! * The demands are what the design reads. The names it writes are found before the first run (`reach/seed.rs`: each hop the checker
//!   resolved to a placement, and the reads the `let` a path ends on makes through its own children); a hop the text does not name a
//!   module for (a read through a type-parameter template) is found by running: a hop whose demand the run's tables lack records it
//!   (`NestedDemands::require`) and the run is made again with it (`Elaborator::run_with`). A read of `a.b.c.x` asks `a`'s module
//!   for `b.c.x`; that demand, met, asks `b`'s module for `c.x`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::elaboration::Bindings;
use crate::elaboration::structure::StructureLowering;

use crate::elaboration::structure::generation::Iteration;
use crate::elaboration::elaborator::ElaboratorScope;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, Design};

/// One hop of a read through children of children: the body of `module` reaches the item at the end of `path` below its child
/// `child`, a placement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::elaboration) struct NestedDemand {
    /// The module whose body holds the child.
    pub(in crate::elaboration) module: DeclarationId,
    /// The call that places the child.
    pub(in crate::elaboration) child: BodyExpressionId,
    /// The names below the child: the components of the children of the child it passes through, then the item.
    pub(in crate::elaboration) path: Vec<String>,
}

/// The demands a run knows and the ones it found missing.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct NestedDemands {
    /// The demands the run lowers slots for, in the order they were found.
    known: Vec<NestedDemand>,
    /// The demands a read met that `known` lacks.
    wanted: Vec<NestedDemand>,
    /// The `let`s their modules give the readers as potentials (`published_lets.rs`).
    published: BTreeSet<DeclarationId>,
    /// Those a read met that `published` lacks.
    unpublished: BTreeSet<DeclarationId>,
    /// The signals of operators of a child that its readers reach through a value of the child, which no field expression names: each
    /// keeps its node (`analog/explicit_nodes.rs`).
    held: BTreeSet<DeclarationId>,
    /// Those a read met that `held` lacks.
    unheld: BTreeSet<DeclarationId>,
    /// The body `let`s of placed children being computed by their readers, the innermost last.
    reading: Vec<DeclarationId>,
}

impl NestedDemands {
    /// The tables of a run that knows `demands`.
    pub(in crate::elaboration) fn known(demands: Vec<NestedDemand>) -> NestedDemands {
        NestedDemands { known: demands, ..NestedDemands::default() }
    }

    /// The tables of the next run: what this one knew and what it found missing.
    pub(in crate::elaboration) fn learned(mut self) -> NestedDemands {
        self.known.append(&mut self.wanted);
        self.published.append(&mut self.unpublished);
        self.held.append(&mut self.unheld);
        self
    }

    /// Records the `let` `binding` as one to publish: the run is made again with it.
    pub(in crate::elaboration) fn publish(&mut self, binding: DeclarationId) {
        if !self.published.contains(&binding) {
            self.unpublished.insert(binding);
        }
    }

    /// Records the signal `signal` as one that keeps its node: the run is made again with it.
    fn hold(&mut self, signal: DeclarationId) {
        if !self.held.contains(&signal) {
            self.unheld.insert(signal);
        }
    }

    /// The signals that keep their nodes for a reader no field expression names.
    pub(in crate::elaboration) fn held_signals(&self) -> &BTreeSet<DeclarationId> {
        &self.held
    }

    /// Notes that a reader computes the body `let` `binding` of a placed child, until [`Self::end_reading`].
    pub(super) fn begin_reading(&mut self, binding: DeclarationId) {
        self.reading.push(binding);
    }

    /// The reader is done with the `let` begun last: gives whether its value met what the child alone computes.
    pub(super) fn end_reading(&mut self) -> bool {
        self.reading.pop().is_some_and(|binding| self.unpublished.contains(&binding))
    }

    /// Asks for the body `let` a reader computes to be published: its value reads what the child alone has. False when none is being
    /// computed.
    pub(super) fn publish_the_let_read(&mut self) -> bool {
        let Some(binding) = self.reading.last().copied() else { return false };
        self.publish(binding);
        true
    }

    /// Whether the `let` `binding` is read from nodes.
    pub(in crate::elaboration) fn publishes(&self, binding: DeclarationId) -> bool {
        self.published.contains(&binding)
    }

    /// The published `let`s of `module`, of its body and of its `analog` blocks.
    pub(in crate::elaboration) fn published_of(&self, design: &Design, module: DeclarationId) -> Vec<DeclarationId> {
        let DeclarationKind::Module(data) = &design.declaration_data(module).kind else { return Vec::new() };
        let is_held = |binding: &DeclarationId| match design.analog_let_block(*binding) {
            Some(block) => data.behaviors.contains(&block),
            None => std::iter::successors(design.declaration_data(*binding).parent, |around| design.declaration_data(*around).parent).any(|around| around == module),
        };
        self.published.iter().copied().filter(is_held).collect()
    }

    /// The demands of `module`, in the order they were found.
    fn of(&self, module: DeclarationId) -> Vec<NestedDemand> {
        self.known.iter().filter(|demand| demand.module == module).cloned().collect()
    }

    /// Records `demand` as wanted unless the run knows it: the run is made again with it.
    pub(in crate::elaboration) fn require(&mut self, demand: NestedDemand) {
        if !self.known.contains(&demand) && !self.wanted.contains(&demand) {
            self.wanted.push(demand);
        }
    }

    /// Whether a read met a demand `known` lacks: the run is made again.
    pub(in crate::elaboration) fn has_wanted(&self) -> bool {
        !self.wanted.is_empty() || !self.unpublished.is_empty() || !self.unheld.is_empty()
    }
}

/// The items of each module by name, each module indexed at the first name asked of it: the design does not change during a run.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct ItemNames {
    modules: RefCell<BTreeMap<DeclarationId, BTreeMap<String, DeclarationId>>>,
}

impl ItemNames {
    /// The item named `name` of `module` in `design`.
    fn of(&self, design: &Design, module: DeclarationId, name: &str) -> Option<DeclarationId> {
        self.modules.borrow_mut().entry(module).or_insert_with(|| design.items_by_name(module)).get(name).copied()
    }
}

/// What a reached slot stands for in the body that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum ReachedKind {
    /// A node of the grandchild.
    Node,
    /// A carrier of the grandchild.
    Carrier,
}

impl ReachedKind {
    /// Every kind.
    pub(in crate::elaboration) const ALL: [ReachedKind; 2] = [ReachedKind::Node, ReachedKind::Carrier];
}

impl StructureLowering<'_, '_, '_> {
    /// Whether the `let` binding `binding` of a module's body is a placement.
    pub(in crate::elaboration) fn is_placement_binding(&self, binding: DeclarationId) -> bool {
        self.placement_bound_by(binding).is_some()
    }

    /// The placement that is the whole value of the `let` binding `binding` of a module's body.
    pub(super) fn placement_bound_by(&self, binding: DeclarationId) -> Option<BodyExpressionId> {
        let call = self.state.design.inside_parentheses(self.body_let_value(binding)?);
        matches!(&self.state.design.expression_node(call).kind, BodyExpressionKind::Call { class: crate::pom::CallClass::Instance { .. }, .. }).then_some(call)
    }

    /// The item named `name` of `module` (a port, a signal, a param or a `let` name, entering generation).
    pub(in crate::elaboration) fn item_named(&self, module: DeclarationId, name: &str) -> Option<DeclarationId> {
        self.state.structure.item_names.of(self.state.design, module, name)
    }

    /// Whether the code of a parent may name `item` of a child: a port always, any other item when it is `pub` (§8.2.8).
    fn is_visible_item(&self, item: DeclarationId) -> bool {
        let data = self.state.design.declaration_data(item);
        match &data.kind {
            DeclarationKind::Port(_) => true,
            DeclarationKind::Binding(_) => data.parent.is_some_and(|p| self.state.design.declaration_data(p).public),
            _ => data.public,
        }
    }

    /// The item named `name` of `module`, when a parent may read it.
    pub(super) fn visible_item(&self, module: DeclarationId, name: &str) -> Option<DeclarationId> {
        self.item_named(module, name).filter(|item| self.is_visible_item(*item))
    }

    /// The item `item` of `concrete` as a parent may read it. `None` after a diagnostic: `E0161` for one the module lacks, `E0343` for one that is not `pub`.
    pub(in crate::elaboration) fn visible_item_of(&mut self, scope: &ElaboratorScope, concrete: DeclarationId, item: &str, span: crate::msl::Span) -> Option<DeclarationId> {
        let module_name = self.state.design.declaration_data(concrete).name.as_ref().map_or_else(String::new, |n| n.text.clone());
        let Some(decl) = self.item_named(concrete, item) else {
            self.report(scope.values.file, crate::msl::Diagnostic::new("E0161", format!("no item `{item}` in module `{module_name}`"), span, "no such item"));
            return None;
        };
        if !self.is_visible_item(decl) {
            self.report(scope.values.file, crate::msl::Diagnostic::new("E0343", format!("`{item}` is not `pub` in module `{module_name}`"), span, "not `pub`"));
            return None;
        }
        Some(decl)
    }

    /// The top-level `let` `name` of the `analog` blocks of `concrete`, the module a template folded to. `None` after `E0161`.
    pub(in crate::elaboration) fn analog_let_of(&mut self, scope: &ElaboratorScope, concrete: DeclarationId, name: &str, span: crate::msl::Span) -> Option<DeclarationId> {
        let found = self.state.design.analog_let_named(concrete, name);
        if found.is_none() {
            let module = self.state.design.declaration_data(concrete).name.as_ref().map_or_else(String::new, |n| n.text.clone());
            self.report(scope.values.file, crate::msl::Diagnostic::new("E0161", format!("no `analog` `let` `{name}` in module `{module}`"), span, "no such item"));
        }
        found
    }

    /// What the item `item` of a module is when a parent reaches it: a node or a carrier, one or an array of them, or neither (a
    /// param, a `let`, an operand).
    pub(in crate::elaboration) fn reached_kind(&self, item: DeclarationId) -> Option<ReachedKind> {
        if !matches!(self.state.design.declaration_data(item).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) || self.state.design.is_bundle_owner(item) || self.is_operand(item) {
            return None;
        }
        let node = self.state.types.carrier(item).is_none() || self.state.types.node_array(item).is_some();
        Some(if node { ReachedKind::Node } else { ReachedKind::Carrier })
    }

    /// Gives the body of `module`, being lowered, the reached slots of the kinds `kinds` for every demand its variant meets below a
    /// child of the body (`operators` false) or below an operator (`operators` true, once the operators are lowered).
    pub(in crate::elaboration) fn lower_nested_demands(&mut self, module: DeclarationId, kinds: &[ReachedKind], operators: bool) {
        for demand in self.state.structure.nested_demands.of(module) {
            let placed = self.placed_module(demand.child, &self.frame_bindings(0));
            if placed.is_some_and(|placed| self.state.design.declares_result(placed) == operators) {
                self.reach_along(0, demand.child, &demand.path, kinds);
            }
        }
    }

    /// Lowers the slots of `path`, the names below the placement `call` of the module of the frame `frame`, for every iteration of
    /// the placement.
    fn reach_along(&mut self, frame: usize, call: BodyExpressionId, path: &[String], kinds: &[ReachedKind]) {
        if self.placed_module(call, &self.frame_bindings(frame)).is_none() {
            return;
        }
        let owner = self.state.design.expression_node(call).owner;
        let written = self.generation_of_frame(frame).of(owner).cloned();
        let iterations: Vec<Option<Iteration>> = written.map_or_else(|| vec![None], |iterations| iterations.into_iter().map(Some).collect());
        for iteration in iterations {
            if let Some(child) = self.frame_of_iteration(frame, call, iteration.as_ref()) {
                self.reach_item(child, path, kinds);
            }
        }
    }

    /// Lowers the slots `path` names from the frame `frame` of a placed module: the item itself when the path ends (a field of a
    /// bundle takes the names after it), else what lies below the placement it names first.
    fn reach_item(&mut self, frame: usize, path: &[String], kinds: &[ReachedKind]) {
        if let [component, name] = path
            && component == Design::ANALOG_COMPONENT
            && self.item_named(self.state.structure.frames[frame].module, component).is_none()
            && let Some(binding) = self.state.design.analog_let_named(self.state.structure.frames[frame].module, name)
        {
            // a `let` the reader computes is no slot of this body
            if kinds.contains(&ReachedKind::Node) && self.state.structure.nested_demands.publishes(binding) {
                self.published_nodes(frame, binding);
            }
            return;
        }
        let Some((first, rest)) = path.split_first() else { return };
        let module = self.state.structure.frames[frame].module;
        let Some(next) = self.item_named(module, first) else {
            // an operator no `let` of the body names (`init#[0]`)
            if let Some(call) = self.placement_named(module, first).filter(|_| !rest.is_empty()) {
                self.reach_along(frame, call, rest, kinds);
            }
            return;
        };
        let item = match rest {
            // a `let` of the body the grandchild computes; any other is computed by its reader and is no slot of this body
            [] if self.state.structure.nested_demands.publishes(next) => {
                if kinds.contains(&ReachedKind::Node) {
                    self.published_nodes(frame, next);
                }
                return;
            }
            [] => next,
            _ if self.state.design.is_bundle_owner(next) => match self.state.design.leaf_at(next, &rest.join(".")) {
                Some(leaf) => leaf,
                None => return,
            },
            _ => {
                if let Some(call) = self.placement_bound_by(next) {
                    self.reach_along(frame, call, rest, kinds);
                }
                return;
            }
        };
        match self.reached_kind(item).filter(|kind| kinds.contains(kind)) {
            Some(ReachedKind::Node) if self.state.types.node_array(item).is_some() => {
                self.reach_node_array(frame, item);
            }
            Some(ReachedKind::Node) => {
                self.frame_node(frame, item);
            }
            Some(ReachedKind::Carrier) => {
                if self.digital().separate_array(frame, item).is_none() {
                    self.frame_carrier(frame, item);
                }
            }
            None => {}
        }
    }

    /// The reach frame of the placement `call` of the module of `parent`, for the iteration `iteration` of its generation
    /// (`None` outside generation).
    pub(in crate::elaboration) fn frame_of_iteration(&mut self, parent: usize, call: BodyExpressionId, iteration: Option<&Iteration>) -> Option<usize> {
        let file = self.state.design.declaration_data(self.state.design.expression_node(call).owner).file;
        let mut within = ElaboratorScope::new(file);
        within.values.frame = parent;
        within.values.keys = self.frame_bindings(parent);
        if let Some(iteration) = iteration {
            self.enter_iteration(&mut within, iteration);
        }
        let key = self.placement_key(&within, call);
        self.placement_frame(&within, key)
    }

    /// The reach frame at the root of the chain `frame` hangs from (the frame of a child of the body, which has a body of its own), and
    /// the frames of the chain below it, outermost first, `frame` the last. `None` for a frame that is no reach frame.
    fn reach_chain(&self, frame: usize) -> Option<(usize, Vec<usize>)> {
        let mut below = Vec::new();
        let mut at = frame;
        while self.state.structure.frames[at].child.is_none() {
            self.state.structure.frames[at].placement.as_ref()?;
            below.push(at);
            at = self.state.structure.frames[at].parent?;
        }
        below.reverse();
        Some((at, below))
    }

    /// The child of the body the reach frame `frame` hangs from, and what the names of `frame` begin with in that child's body:
    /// nothing for the child itself, `c0.` for its child, `h.` for an operator it places. `None` for a frame that is no reach frame.
    pub(in crate::elaboration) fn place_in_child(&self, frame: usize) -> Option<(u32, String)> {
        let (root, _) = self.reach_chain(frame)?;
        let frames = &self.state.structure.frames;
        let below = frames[frame].prefix.strip_prefix(frames[root].prefix.as_str())?;
        Some((frames[root].child?, below.to_string()))
    }

    /// Asks the body of the child the reach frame `frame` hangs from for a slot of the item `item` of `frame`. Nothing is asked for
    /// what that body holds of its own: the items of the child, and those of the operators it places.
    pub(in crate::elaboration) fn ask_for_item(&mut self, frame: usize, item: DeclarationId) {
        let Some((_, below)) = self.reach_chain(frame) else { return };
        self.hold_the_node_of(frame, item);
        let frames = &self.state.structure.frames;
        if below.iter().all(|step| self.state.design.declares_result(frames[*step].module)) {
            return;
        }
        let hops: Vec<(DeclarationId, BodyExpressionId)> = below.iter().filter_map(|step| Some((frames[frames[*step].parent?].module, frames[*step].placement.as_ref()?.0))).collect();
        let Some(((module, child), rest)) = hops.split_first() else { return };
        let mut path: Vec<String> = rest.iter().map(|(placer, call)| self.instance_name(*placer, *call, Vec::new())).collect();
        // an `analog` `let` is named under its component
        path.extend(self.state.design.analog_let_block(item).map(|_| Design::ANALOG_COMPONENT.to_string()));
        // the leaf of a bundle is named by its path (`bus.valid`)
        let named = self.state.design.declaration_data(item).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        path.extend(named.split('.').map(str::to_string));
        self.state.structure.nested_demands.require(NestedDemand { module: *module, child: *child, path });
    }

    /// Asks for the node of the item `item` of the reach frame `frame` when it is a signal of an operator that would be its expression
    /// alone: the reader reaches it through the operator's result, and no field expression says so.
    fn hold_the_node_of(&mut self, frame: usize, item: DeclarationId) {
        let module = self.state.structure.frames[frame].module;
        if !self.state.design.declares_result(module) || self.reached_kind(item) != Some(ReachedKind::Node) || !matches!(self.state.design.declaration_data(item).kind, DeclarationKind::Signal(_)) {
            return;
        }
        // an array is judged element by element in each frame (`analog/explicit_elements.rs`): it is held whole
        let is_explicit = self.state.types.node_array(item).is_some() || self.analog().explicit_signals(module).iter().any(|signal| signal.declaration == item);
        if is_explicit {
            self.state.structure.nested_demands.hold(item);
        }
    }

    /// The ordinals of `iteration` in the generation `for`s around the placement owned by `owner`, outermost first.
    pub(in crate::elaboration) fn iteration_ordinals(&self, owner: DeclarationId, iteration: &Iteration) -> Vec<u64> {
        self.state.design.generation_loops(owner).iter().filter_map(|generation| iteration.ordinals.iter().find(|(held, _)| held == generation).map(|(_, ordinal)| u64::from(*ordinal))).collect()
    }

    /// The ordinals the index expressions `indexes` fold to in the scope: `None` after a diagnostic.
    pub(in crate::elaboration) fn fold_ordinals(&mut self, scope: &ElaboratorScope, indexes: &[BodyExpressionId]) -> Option<Vec<u64>> {
        let bindings = self.frame_bindings(scope.values.frame).overlaid(&scope.values.unrolled);
        let mut ordinals = Vec::new();
        for index in indexes {
            match self.folded_index(*index, &bindings).and_then(|ordinal| u64::try_from(ordinal).ok()) {
                Some(ordinal) => ordinals.push(ordinal),
                None => {
                    let span = self.state.design.expression_node(*index).span;
                    self.digital().not_folded(scope, span, "the index of a generated instance");
                    return None;
                }
            }
        }
        Some(ordinals)
    }

    /// The outermost level of `ordinals` that no row of `held` (the ordinals the iterations of a generation make) reaches under the
    /// levels outside it, as its ordinal and the number of ordinals that level does have there.
    pub(in crate::elaboration) fn outermost_missing_ordinal(held: &[Vec<u64>], ordinals: &[u64]) -> (u64, u64) {
        for level in 0..ordinals.len() {
            let mut reached: Vec<u64> = held.iter().filter(|each| each[..level] == ordinals[..level]).map(|each| each[level]).collect();
            reached.sort_unstable();
            reached.dedup();
            if !reached.contains(&ordinals[level]) {
                return (ordinals[level], reached.len() as u64);
            }
        }
        (ordinals.last().copied().unwrap_or(0), held.len() as u64)
    }

    /// `read` of the generation of `module` expanded under the params and generic arguments of `frame`, the state of the body being
    /// lowered put back after.
    pub(super) fn with_generation_of<T>(&mut self, frame: usize, module: DeclarationId, read: impl FnOnce(&mut Self) -> T) -> T {
        let (keys, substitution) = (self.frame_bindings(frame), self.state.structure.frames[frame].substitution.clone());
        self.with_generation_under(&keys, &substitution, module, read)
    }

    /// `read` of the generation of `module` expanded under the params `keys` and the generic arguments `substitution`, the state of the
    /// body being lowered put back after.
    pub(super) fn with_generation_under<T>(&mut self, keys: &Bindings, substitution: &crate::types::Substitution, module: DeclarationId, read: impl FnOnce(&mut Self) -> T) -> T {
        let outer_generated = std::mem::take(&mut self.state.structure.generated);
        let outer_keys = std::mem::replace(&mut self.state.structure.body_keys, keys.clone());
        let outer_params = self.state.constants.set_frame_params(keys.clone());
        let outer_substitution = self.elaboration.state.constants.set_substitution(substitution.clone());
        self.expand_generation(module);
        let found = read(self);
        self.state.constants.set_substitution(outer_substitution);
        self.state.constants.set_frame_params(outer_params);
        self.state.structure.body_keys = outer_keys;
        self.state.structure.generated = outer_generated;
        found
    }
}
