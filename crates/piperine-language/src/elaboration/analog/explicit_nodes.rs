//! The explicit nodes of a module (Part II §6 rule 19): a signal-flow `signal` with one potential contribution whose value does
//! not depend on the signal's own potential within the solve. Its potential is that expression, so the body gets no node and
//! no row for it: a read of the potential reads the expression, bound once as a `let` is.
//!
//! The choice is made on the POM, before any node of the body is numbered, from the module alone: it reads no param and no
//! placement, so a parent that counts the nodes of a child (`reach/fields.rs`) finds the same answer as the child's own body. A
//! signal the search does not prove explicit keeps its node and its unknown: the meaning is the same (Appendix C.1.2, note 7).
//!
//! A signal whose value a discrete carrier or the time moves alone keeps its unknown when code outside the solve reads it, or when
//! nothing does (`explicit_readers.rs`): what it holds between two solutions, and the time points it makes, are those of the unknown.
//! One whose value reads a param the host may set in a run keeps it when code outside the solve reads it. A signal the host's run prints
//! or names as a node keeps it too (`StructuralOverrides::with_read_nodes`): a small-signal analysis gives its phasor, its derivative
//! and its noise, which are those of an unknown.
//!
//! An element of an array of signals is judged by the same rule, each element apart (`explicit_elements.rs`), over the explicit
//! signals found here.
//!
//! An explicit node stands in the tables of a frame as a terminal numbered from [`ExplicitNodes::FIRST`], where no node of a
//! body reaches. Every read of a potential goes through `probe_read`, which replaces it; one that reached the IR would be
//! refused by the builder as a node the body does not have.
//!
//! The contribution of a node nothing reads is still evaluated in every solve, for the fault its value may raise
//! (`bind_unread_explicit_nodes`).

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use piperine_ir::{BinaryOp, Expression, ExpressionId as LoweredExpr, IrOrigin, Local, StatementId as LoweredStmt, Terminal, UnaryOp, ValueType};

use super::AnalogLowering;
use super::contributed_signals::ContributedSignals;
use super::explicit_elements::ExplicitElement;
use super::explicit_readers::PotentialSources;
use crate::elaboration::constants::Bindings;
use crate::elaboration::digital::carriers::CallSites;
use crate::elaboration::elaborator::{Elaboration, ElaboratorScope};
use crate::elaboration::structure::reach::analog_slice::{AnalogSlice, GrowingSlice};
use crate::elaboration::structure::reach::block_dependencies::BlockDependencies;
use crate::msl::Span;
use crate::pom::{BehaviorKind, BlockNode, BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, BodyWalk, DeclarationId, Design, DeclarationKind, LanguageItem, NatureKind, PomResolution, ProbeRole};
use crate::types::{Callee, CheckedType};

/// How the value of an explicit node reaches its readers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum Holding {
    /// The expression reads no `let` of the block: the node reads as a module-body `let` of its name does.
    Body,
    /// The expression reads a `let` of its `analog` block: the node reads as a `let` of the block, bound where it is contributed.
    Block,
}

/// A signal of a module, or an element of an array of them, that is an explicit node.
#[derive(Debug, Clone)]
pub(in crate::elaboration) struct ExplicitSignal {
    /// The `signal`.
    pub(in crate::elaboration) declaration: DeclarationId,
    /// The left side of its one contribution.
    pub(in crate::elaboration) target: BodyExpressionId,
    /// The right side: the value of its potential.
    pub(in crate::elaboration) value: BodyExpressionId,
    /// How a reader gets the value.
    pub(in crate::elaboration) holding: Holding,
    /// The element of the array `declaration` declares that the node is; `None` for a signal that is one node.
    pub(in crate::elaboration) element: Option<Rc<ExplicitElement>>,
}

/// An explicit node of the body being lowered.
#[derive(Debug, Clone)]
pub(in crate::elaboration) struct ExplicitNode {
    /// The signal.
    pub(in crate::elaboration) signal: ExplicitSignal,
    /// The frame that declares it, in which its value is lowered.
    pub(in crate::elaboration) frame: usize,
    /// The name of its value in the tables that hold one entry per `let`: the signal, or for an element of an array a number of its
    /// own, where no declaration of a design reaches.
    pub(in crate::elaboration) key: DeclarationId,
}

/// The explicit nodes of the body being lowered, in the order their frames were opened.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct ExplicitNodes {
    /// The nodes.
    nodes: Vec<ExplicitNode>,
    /// The first node of each key: two frames of one module hold the same value under it.
    keys: BTreeMap<DeclarationId, usize>,
    /// The nodes the contribution to each target defines, by frame: one, or one for each iteration of the loops around it.
    definitions: BTreeMap<(usize, BodyExpressionId), Vec<usize>>,
    /// The terminal of each element of an array of signals, by frame, array and index in flat order.
    elements: BTreeMap<(usize, DeclarationId, u64), Terminal>,
    /// The sites the calls in the value of each element made (`explicit_elements.rs`).
    pub(super) sites: BTreeMap<DeclarationId, CallSites>,
}

impl ExplicitNodes {
    /// The number of the first explicit node: above the number of any node a body has and of any declaration of a design.
    const FIRST: u32 = 1 << 31;

    /// Adds the explicit node `signal` of the frame `frame`; the terminal that stands for it.
    fn add(&mut self, frame: usize, signal: ExplicitSignal) -> Terminal {
        let index = self.nodes.len();
        let number = Self::FIRST + index as u32;
        let terminal = Terminal::Node(number);
        let key = match &signal.element {
            Some(element) => {
                self.elements.insert((frame, signal.declaration, element.index), terminal);
                DeclarationId(number)
            }
            None => signal.declaration,
        };
        self.keys.entry(key).or_insert(index);
        self.definitions.entry((frame, signal.target)).or_default().push(index);
        self.nodes.push(ExplicitNode { signal, frame, key });
        terminal
    }

    /// The explicit node `terminal` stands for; `None` for a node of the body and for ground.
    pub(in crate::elaboration) fn at(&self, terminal: Terminal) -> Option<&ExplicitNode> {
        match terminal {
            Terminal::Node(number) if number >= Self::FIRST => self.nodes.get((number - Self::FIRST) as usize),
            _ => None,
        }
    }

    /// The terminal of the element `index`, in flat order, of the array `array` of the frame `frame`; `None` for one that has a node.
    pub(in crate::elaboration) fn element(&self, frame: usize, array: DeclarationId, index: u64) -> Option<Terminal> {
        self.elements.get(&(frame, array, index)).copied()
    }

    /// Whether the array `array` of the frame `frame` has an element that is an explicit node.
    pub(in crate::elaboration) fn has_elements(&self, frame: usize, array: DeclarationId) -> bool {
        self.elements.range((frame, array, 0)..=(frame, array, u64::MAX)).next().is_some()
    }

    /// The node the contribution to `target`, written in the frame `frame`, defines where the loops around it hold `unrolled`.
    fn defined_by(&self, frame: usize, target: BodyExpressionId, unrolled: &Bindings) -> Option<&ExplicitNode> {
        let defined = self.definitions.get(&(frame, target))?;
        defined.iter().map(|index| &self.nodes[*index]).find(|node| node.signal.element.as_ref().is_none_or(|element| element.pass.holds_in(unrolled)))
    }

    /// The left sides of the contributions that define the explicit nodes of the frame `frame` held by their `analog` block, each with the
    /// signal it defines: code that reads one runs its contribution first.
    pub(in crate::elaboration) fn held_by_a_block(&self, frame: usize) -> impl Iterator<Item = (DeclarationId, BodyExpressionId)> {
        self.nodes.iter().filter(move |node| node.frame == frame && node.signal.holding == Holding::Block).map(|node| (node.signal.declaration, node.signal.target))
    }

    /// The first node of the key `key`.
    pub(in crate::elaboration) fn keyed(&self, key: DeclarationId) -> Option<&ExplicitNode> {
        self.keys.get(&key).map(|index| &self.nodes[*index])
    }

    /// The explicit nodes of the frame `frame` that read as module-body `let`s do.
    pub(in crate::elaboration) fn of_frame(&self, frame: usize) -> impl Iterator<Item = &ExplicitNode> {
        self.nodes.iter().filter(move |node| node.frame == frame && node.signal.holding == Holding::Body)
    }
}

/// What the field reads of a design name of other modules: a signal one of them reads is read by more than its own module.
#[derive(Debug, Default)]
pub(in crate::elaboration) struct ReachedItems {
    /// The items a field expression resolves to.
    items: BTreeSet<DeclarationId>,
    /// The names of the field expressions that may read an item only elaboration finds (an item of a template's module, §8.4.8).
    names: BTreeSet<String>,
}

impl ReachedItems {
    /// Whether another module may read `item` by its name.
    pub(super) fn names_item(&self, design: &Design, item: DeclarationId) -> bool {
        self.items.contains(&item) || design.declaration_data(item).name.as_ref().is_some_and(|name| self.names.contains(&name.text))
    }
}

/// One place where a module names a node.
#[derive(Debug, Clone, Copy)]
pub(super) enum NodeUse {
    /// The argument of a probe that reads the potential, or of a function that reads its past.
    Read,
    /// The argument of the left side of the contribution to the probe held.
    Target(BodyExpressionId),
    /// The argument a hoisted placement of the module binds to one of its node ports.
    Passed {
        /// The module placed.
        module: DeclarationId,
        /// The port.
        port: DeclarationId,
    },
    /// The argument a call of a function written in MSL binds to one of its parameters.
    Given {
        /// The function called.
        function: DeclarationId,
        /// The parameter.
        parameter: DeclarationId,
    },
    /// Any other place: the node is needed as a node.
    Node,
}

/// Every place where a module names each of its nodes.
pub(super) struct NodeUses {
    /// The uses of each port and signal, each with the expression that names it.
    pub(super) uses: BTreeMap<DeclarationId, Vec<(BodyExpressionId, NodeUse)>>,
    /// The expressions in the arguments of a hoisted placement, which are read where the placed module reads its input.
    pub(super) placed: BTreeSet<BodyExpressionId>,
}

/// The one contribution of a candidate.
#[derive(Clone, Copy)]
pub(super) struct NodeDefinition {
    /// The `analog` block that holds the contribution: at its top level, or for an element of an array in a loop there too.
    pub(super) block: DeclarationId,
    /// The left side.
    pub(super) target: BodyExpressionId,
    /// The right side.
    pub(super) value: BodyExpressionId,
    /// Where the statement is written.
    pub(super) span: Span,
}

/// What an expression names, followed through the `let`s it reads and the candidates whose potential it reads.
#[derive(Default)]
struct Reached {
    /// The nodes named within the solve: a read under `last_accepted` is of the last accepted solution (§14.15.3).
    nodes: BTreeSet<DeclarationId>,
    /// The nodes whose last accepted potential alone is read.
    past: BTreeSet<DeclarationId>,
    /// The params read.
    params: BTreeSet<DeclarationId>,
    /// The probes of a flow.
    flows: Vec<BodyExpressionId>,
    /// Whether an item of an instance is read.
    items: bool,
}

impl Reached {
    /// Every node named, within the solve or in the last accepted solution: one that reads the value elsewhere needs each of them.
    fn named(self) -> impl Iterator<Item = DeclarationId> {
        self.nodes.into_iter().chain(self.past)
    }
}

/// The search for the explicit nodes of one module.
pub(super) struct ExplicitSearch<'s, 'd, 't> {
    /// The run, only read.
    elaboration: &'s Elaboration<'d, 't>,
    /// The module.
    module: DeclarationId,
    /// Its `analog` blocks.
    pub(super) blocks: Vec<DeclarationId>,
    /// The def-use table of each of them, made for a search (`ExplicitSearch::run`).
    tables: BTreeMap<DeclarationId, Rc<BlockDependencies>>,
    /// Where it names each node.
    uses: NodeUses,
    /// The candidates left, each with its contribution.
    definitions: BTreeMap<DeclarationId, NodeDefinition>,
    /// How many expressions it read to find what values reach.
    steps: Cell<usize>,
}

impl<'s, 'd, 't> ExplicitSearch<'s, 'd, 't> {
    /// The search in `module`, whose nodes are named by `uses`, with no candidate.
    pub(super) fn over(elaboration: &'s Elaboration<'d, 't>, module: DeclarationId, uses: NodeUses) -> Self {
        let design = elaboration.state.design;
        let is_analog = |block: &DeclarationId| matches!(&design.declaration_data(*block).kind, DeclarationKind::Behavior(behavior) if behavior.kind == BehaviorKind::Analog);
        let blocks = match &design.declaration_data(module).kind {
            DeclarationKind::Module(data) => data.behaviors.iter().copied().filter(is_analog).collect(),
            _ => Vec::new(),
        };
        ExplicitSearch { elaboration, module, blocks, tables: BTreeMap::new(), uses, definitions: BTreeMap::new(), steps: Cell::new(0) }
    }

    /// Makes the def-use table of each `analog` block.
    pub(super) fn read_blocks(&mut self) {
        let design = self.elaboration.state.design;
        for block in &self.blocks {
            if let DeclarationKind::Behavior(behavior) = &design.declaration_data(*block).kind {
                self.tables.insert(*block, Rc::new(BlockDependencies::of(design, &behavior.body)));
            }
        }
    }

    /// The explicit nodes of `module` among its signals `candidates`, in declaration order, and how many expressions the search read.
    fn run(elaboration: &'s Elaboration<'d, 't>, module: DeclarationId, candidates: &[DeclarationId], reached: &ReachedItems) -> (Vec<ExplicitSignal>, usize) {
        let mut search = ExplicitSearch::over(elaboration, module, NodeUses::of(elaboration, module));
        search.read_blocks();
        for candidate in candidates {
            if let Some(definition) = search.definition_of(*candidate) {
                search.definitions.insert(*candidate, definition);
            }
        }
        for signal in search.read_by_others(reached) {
            search.definitions.remove(&signal);
        }
        let defined: Vec<DeclarationId> = search.definitions.keys().copied().collect();
        // every candidate is judged against all of them, so two that read each other both keep their unknown
        let kept: BTreeSet<DeclarationId> = defined.into_iter().filter(|signal| search.stands_for_its_value(*signal)).collect();
        search.definitions.retain(|signal, _| kept.contains(signal));
        let replaceable: BTreeSet<DeclarationId> = search.definitions.keys().copied().filter(|signal| search.is_hidden_by_its_expression(*signal)).collect();
        search.definitions.retain(|signal, _| replaceable.contains(signal));
        let steps = search.steps.get();
        (search.hold(candidates), steps)
    }

    /// The contribution of `signal` when it is the only one that names it, a potential contribution to it alone at the top level of
    /// an `analog` block, and every other use of the signal reads its potential.
    fn definition_of(&self, signal: DeclarationId) -> Option<NodeDefinition> {
        let mut targets = Vec::new();
        for (_, named) in self.uses.uses.get(&signal)? {
            match named {
                NodeUse::Read => {}
                NodeUse::Target(target) => targets.push(*target),
                NodeUse::Passed { module: owner, port: node } | NodeUse::Given { function: owner, parameter: node } if self.only_reads(*owner, *node, &mut BTreeSet::new()) => {}
                NodeUse::Passed { .. } | NodeUse::Given { .. } | NodeUse::Node => return None,
            }
        }
        let [target] = targets[..] else { return None };
        let design = self.elaboration.state.design;
        let BodyExpressionKind::Call { callee, .. } = &design.expression_node(target).kind else { return None };
        let nodes = self.elaboration.call_arguments(target);
        let to_ground = match nodes[..] {
            [_] => true,
            [_, second] => self.is_ground(second),
            _ => false,
        };
        if self.elaboration.quantity_role(*callee) != Some(ProbeRole::Potential) || !to_ground || self.elaboration.state.design.named_by(nodes[0]) != Some(signal) {
            return None;
        }
        self.blocks.iter().find_map(|block| {
            let DeclarationKind::Behavior(behavior) = &design.declaration_data(*block).kind else { return None };
            behavior.body.iter().find_map(|statement| match &design.statement_node(*statement).kind {
                BodyStatementKind::Contribution { left, right } if *left == target => Some(NodeDefinition { block: *block, target, value: *right, span: design.statement_node(*statement).span }),
                _ => None,
            })
        })
    }

    /// Whether the node argument `argument` is the reference, `gnd`.
    pub(super) fn is_ground(&self, argument: BodyExpressionId) -> bool {
        let design = self.elaboration.state.design;
        let argument = self.elaboration.state.design.inside_parentheses(argument);
        matches!(&design.expression_node(argument).kind, BodyExpressionKind::Path(path) if matches!(design.path_node(*path).segments.last().map(|segment| segment.resolution), Some(PomResolution::Ground)))
    }

    /// Whether `owner` reads the potential of its node `node`, the port of a module or the parameter of a function, and does nothing
    /// else with it. `visited` holds the nodes being asked about: a module that places itself is refused elsewhere (`E0341`), and a
    /// function that calls itself reads no more than its body does.
    pub(super) fn only_reads(&self, owner: DeclarationId, node: DeclarationId, visited: &mut BTreeSet<DeclarationId>) -> bool {
        if !visited.insert(node) {
            return true;
        }
        let uses = NodeUses::of(self.elaboration, owner);
        uses.uses.get(&node).is_none_or(|uses| uses.iter().all(|(_, named)| match named {
            NodeUse::Read => true,
            NodeUse::Passed { module: owner, port: node } | NodeUse::Given { function: owner, parameter: node } => self.only_reads(*owner, *node, visited),
            NodeUse::Target(_) | NodeUse::Node => false,
        }))
    }

    /// Whether `node` is given to a port of an operator that another module reads by its name (`c.op.p`), directly or through the
    /// operators that port is given to: the reader finds a node of the body there (`reach/slots.rs`). `visited` holds the ports asked about.
    pub(super) fn is_given_to_a_reached_port(&self, uses: &NodeUses, node: DeclarationId, reached: &ReachedItems, visited: &mut BTreeSet<DeclarationId>) -> bool {
        uses.uses.get(&node).into_iter().flatten().any(|(_, named)| match named {
            NodeUse::Passed { module, port } if visited.insert(*port) => reached.names_item(self.elaboration.state.design, *port) || self.is_given_to_a_reached_port(&NodeUses::of(self.elaboration, *module), *port, reached, visited),
            _ => false,
        })
    }

    /// The signals another module reads: named by a field expression, by the value of a `let` of this module that one names, or as a port of
    /// an operator they are given to. The reader of a `let` follows a derivative through the signals the `let` reads
    /// (`reach/signal_copies.rs`), so what the values contributed to those read is read too.
    pub(super) fn read_by_others(&self, reached: &ReachedItems) -> BTreeSet<DeclarationId> {
        let design = self.elaboration.state.design;
        let is_reached = |declaration: DeclarationId| reached.names_item(design, declaration);
        let is_read = |signal: &DeclarationId| is_reached(*signal) || self.is_given_to_a_reached_port(&self.uses, *signal, reached, &mut BTreeSet::new());
        let mut read = BTreeSet::new();
        for binding in self.body_lets().into_iter().filter(|binding| is_reached(*binding)) {
            if let Some(value) = self.elaboration.body_let_source(binding) {
                read.extend(self.reach(&[value]).named());
            }
        }
        for block in &self.blocks {
            let bound: BTreeSet<DeclarationId> = reached.items.iter().copied().filter(|item| design.analog_let_block(*item) == Some(*block)).collect();
            if !bound.is_empty() {
                read.extend(self.reach(&self.sliced(*block, &bound, &BTreeSet::new())).named());
            }
        }
        let contributed = if read.is_empty() { ContributedSignals::default() } else { self.elaboration.find_contributed_signals(self.module) };
        let mut open: Vec<DeclarationId> = read.iter().copied().collect();
        while let Some(signal) = open.pop() {
            for source in contributed.sources.get(&signal).into_iter().flatten() {
                let through = self.reach(&self.sliced(source.block, &BTreeSet::new(), &BTreeSet::from([source.statement])));
                open.extend(through.named().filter(|named| read.insert(*named)));
            }
        }
        read.extend(self.definitions.keys().copied().filter(is_read));
        read
    }

    /// The names the `let`s of the module body bind, those written in a generation included, whatever its depth.
    fn body_lets(&self) -> Vec<DeclarationId> {
        let design = self.elaboration.state.design;
        let (mut found, mut open) = (Vec::new(), design.declaration_data(self.module).children.clone());
        while let Some(item) = open.pop() {
            let data = design.declaration_data(item);
            match &data.kind {
                DeclarationKind::Generation(_) => open.extend(&data.children),
                DeclarationKind::Let(_) => found.extend(&data.children),
                _ => {}
            }
        }
        found
    }

    /// The expressions of the `analog` block `block` that compute its `let`s `bound` and the values of its contributions `contributions`.
    fn sliced(&self, block: DeclarationId, bound: &BTreeSet<DeclarationId>, contributions: &BTreeSet<BodyStatementId>) -> Vec<BodyExpressionId> {
        let Some(table) = self.tables.get(&block) else { return Vec::new() };
        AnalogSlice::of(Rc::clone(table), bound, contributions).kept_expressions().to_vec()
    }

    /// Everything the solve reads to evaluate `values`: through the `let`s they name, and through the value of each candidate. Each
    /// expression is read once, and one slice of each block grows by the `let`s met.
    fn reach(&self, values: &[BodyExpressionId]) -> Reached {
        let design = self.elaboration.state.design;
        let walk = BodyWalk::new(design);
        let mut reached = Reached::default();
        let (mut read, mut followed) = (BTreeSet::new(), BTreeSet::new());
        let mut slices: BTreeMap<DeclarationId, GrowingSlice> = BTreeMap::new();
        let mut open = values.to_vec();
        while let Some(expression) = open.pop() {
            if !read.insert(expression) {
                continue;
            }
            let kind = &design.expression_node(expression).kind;
            if let BodyExpressionKind::Call { callee, .. } = kind {
                // the last accepted solution is no part of this one
                if self.elaboration.state.types.core_item(expression) == Some(LanguageItem::LastAccepted) {
                    let carrier = self.inside(expression).into_iter().filter_map(|inside| self.elaboration.state.design.path_declaration(inside));
                    reached.past.extend(carrier.filter(|named| matches!(design.declaration_data(*named).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_))));
                    continue;
                }
                if self.elaboration.quantity_role(*callee) == Some(ProbeRole::Flow) {
                    reached.flows.push(expression);
                }
            }
            reached.items |= self.elaboration.reads_an_item_of_an_instance(expression);
            open.extend(walk.expression_children(kind));
            let Some(declaration) = self.elaboration.state.design.path_declaration(expression).filter(|declaration| followed.insert(*declaration)) else { continue };
            match &design.declaration_data(declaration).kind {
                DeclarationKind::Port(_) | DeclarationKind::Signal(_) => {
                    reached.nodes.insert(declaration);
                    open.extend(self.definitions.get(&declaration).map(|definition| definition.value));
                }
                DeclarationKind::Binding(_) => match (self.elaboration.body_let_value(declaration), design.analog_let_block(declaration)) {
                    (Some(value), _) => open.push(value),
                    (None, Some(block)) => open.extend(self.extended(&mut slices, block, declaration)),
                    // a `let` of a nested block: the statements of its own block, a superset of what it reads
                    (None, None) => open.extend(self.elaboration.block_declaring(declaration).into_iter().flat_map(|(statements, _)| statements).flat_map(|statement| walk.statement_children(statement))),
                },
                DeclarationKind::Param(_) => {
                    reached.params.insert(declaration);
                }
                _ => {}
            }
        }
        self.steps.set(self.steps.get() + read.len());
        reached
    }

    /// The expressions of `block` that compute its `let` `binding` and that its slice among `slices` did not hold.
    fn extended(&self, slices: &mut BTreeMap<DeclarationId, GrowingSlice>, block: DeclarationId, binding: DeclarationId) -> Vec<BodyExpressionId> {
        let Some(table) = self.tables.get(&block) else { return Vec::new() };
        slices.entry(block).or_insert_with(|| GrowingSlice::over(Rc::clone(table))).extend(binding)
    }

    /// Whether the potential of `signal` is its expression: it does not depend on itself within the solve (the test of `E0353`), its
    /// expression makes nothing that has one place (a placement, a `limit`, a source), and every flow it reads is an unknown of
    /// the solve, not the sum of the contributions met so far.
    fn stands_for_its_value(&self, signal: DeclarationId) -> bool {
        let value = self.definitions[&signal].value;
        let reached = self.reach(&[value]);
        !reached.nodes.contains(&signal) && !self.makes_a_place(value) && reached.flows.iter().all(|flow| self.is_solved_flow(*flow))
    }

    /// Whether nothing outside the solve can tell the expression of `signal` from its unknown (`explicit_readers.rs`): the value moves
    /// with unknowns alone, or only code that moves with the solve reads it.
    fn is_hidden_by_its_expression(&self, signal: DeclarationId) -> bool {
        let value = self.definitions[&signal].value;
        let reached = self.reach(&[value]);
        let own = PotentialSources { carrier: reached.items, unknown: !reached.flows.is_empty(), param: false };
        let named = reached.nodes.iter().filter(|node| !self.definitions.contains_key(node)).chain(&reached.params);
        let sources = named.map(|name| self.elaboration.sources_of_a_name(*name)).fold(own, PotentialSources::with);
        if sources.hold_the_left_value() {
            return true;
        }
        let inside: BTreeSet<BodyExpressionId> = self.inside(value).into_iter().collect();
        let reads = self.uses.uses.get(&signal).into_iter().flatten().filter(|(read, named)| !matches!(named, NodeUse::Target(_)) && !inside.contains(read)).map(|(read, _)| *read);
        self.elaboration.readers_of(self.module, reads).cannot_tell(sources)
    }

    /// Whether `value` itself holds a placement of a module, or a core form that has one place in the block.
    pub(super) fn makes_a_place(&self, value: BodyExpressionId) -> bool {
        self.inside(value).into_iter().any(|expression| match self.elaboration.state.types.callee(expression) {
            Some(Callee::Module(_)) => true,
            Some(Callee::Core(item)) => matches!(item, LanguageItem::Limit | LanguageItem::Noise | LanguageItem::AcStim | LanguageItem::BoundStep),
            // a function, or a closure a `let` names, that limits: its site is of the block that calls it
            Some(Callee::Function(function) | Callee::Method(function) | Callee::Bound { item: function }) => self.elaboration.function_reach(function).limits,
            // one the run chooses may be such a closure
            None if let BodyExpressionKind::Call { callee, .. } = self.elaboration.state.design.expression_node(expression).kind && self.elaboration.is_numbered(callee) => true,
            None => self.elaboration.state.design.path_declaration(expression).is_some_and(|name| self.is_limiting_closure(name)),
        })
    }

    /// Whether `name` is a `let` that binds a closure whose body limits.
    fn is_limiting_closure(&self, name: DeclarationId) -> bool {
        if !matches!(self.elaboration.typed_local(name), Some(CheckedType::Fn(..))) {
            return false;
        }
        let Some(value) = self.elaboration.let_initializer(name).map(|value| self.elaboration.state.design.inside_parentheses(value)) else { return false };
        matches!(self.elaboration.state.design.expression_node(value).kind, BodyExpressionKind::Closure { .. }) && self.elaboration.expression_reach(value).limits
    }

    /// `expression` and every expression below it.
    pub(super) fn inside(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        let mut inside = Vec::new();
        BodyWalk::new(self.elaboration.state.design).descendants_depth_first(expression, &mut inside);
        inside
    }

    /// Whether the flow the probe `probe` reads is that of a branch the module gives a potential contribution, which the solver
    /// holds as an unknown.
    fn is_solved_flow(&self, probe: BodyExpressionId) -> bool {
        let design = self.elaboration.state.design;
        let read = self.ends(probe);
        let walk = BodyWalk::new(design);
        self.blocks.iter().any(|block| {
            let DeclarationKind::Behavior(behavior) = &design.declaration_data(*block).kind else { return false };
            walk.nested_statements(&behavior.body).into_iter().any(|statement| {
                let BodyStatementKind::Contribution { left, .. } = &design.statement_node(statement).kind else { return false };
                let BodyExpressionKind::Call { callee, .. } = &design.expression_node(*left).kind else { return false };
                self.elaboration.quantity_role(*callee) == Some(ProbeRole::Potential) && read.is_some() && self.ends(*left) == read
            })
        })
    }

    /// The nodes the probe `probe` names, in one order for both directions; `None` when one is no name of a node.
    fn ends(&self, probe: BodyExpressionId) -> Option<[Option<DeclarationId>; 2]> {
        let end = |argument: BodyExpressionId| match self.elaboration.state.design.named_by(argument) {
            Some(node) => Some(Some(node)),
            None => self.is_ground(argument).then_some(None),
        };
        let mut ends = match self.elaboration.call_arguments(probe)[..] {
            [plus] => [end(plus)?, None],
            [plus, minus] => [end(plus)?, end(minus)?],
            _ => return None,
        };
        ends.sort();
        Some(ends)
    }

    /// The candidates left, each with how its readers get its value. One that reads a `let` of its block, or a node that does, is
    /// bound where it is contributed; when a read stands where that binding does not reach, the node keeps its unknown.
    fn hold(mut self, candidates: &[DeclarationId]) -> Vec<ExplicitSignal> {
        loop {
            let in_block = self.held_in_block();
            let Some(unreachable) = in_block.iter().copied().find(|signal| !self.reads_follow_the_binding(*signal)) else {
                return candidates.iter().filter_map(|signal| {
                    let definition = self.definitions.get(signal)?;
                    let holding = if in_block.contains(signal) { Holding::Block } else { Holding::Body };
                    Some(ExplicitSignal { declaration: *signal, target: definition.target, value: definition.value, holding, element: None })
                }).collect();
            };
            self.definitions.remove(&unreachable);
        }
    }

    /// The candidates whose expression names a `let` of the block, directly or through another such candidate.
    fn held_in_block(&self) -> BTreeSet<DeclarationId> {
        let mut held = BTreeSet::new();
        loop {
            let before = held.len();
            for (signal, definition) in &self.definitions {
                let named: Vec<DeclarationId> = self.inside(definition.value).into_iter().filter_map(|expression| self.elaboration.state.design.path_declaration(expression)).collect();
                if named.iter().any(|name| held.contains(name) || self.is_block_let(*name, definition)) {
                    held.insert(*signal);
                }
            }
            if held.len() == before {
                return held;
            }
        }
    }

    /// Whether `name` is a `let` of the block around the contribution `definition`: neither one of the module's body nor one the
    /// expression binds itself.
    pub(super) fn is_block_let(&self, name: DeclarationId, definition: &NodeDefinition) -> bool {
        let design = self.elaboration.state.design;
        let data = design.declaration_data(name);
        let expression = design.expression_node(definition.value).span;
        let own = expression.start <= data.span.start && data.span.end <= expression.end;
        matches!(data.kind, DeclarationKind::Binding(_)) && !own && self.elaboration.body_let_value(name).is_none()
    }

    /// Whether every read of `signal` stands in the block of its contribution, after it, and is evaluated there: not in the
    /// argument of a placement, which is read where the placed module reads its input.
    fn reads_follow_the_binding(&self, signal: DeclarationId) -> bool {
        let definition = &self.definitions[&signal];
        let design = self.elaboration.state.design;
        let own: BTreeSet<BodyExpressionId> = self.inside(definition.value).into_iter().collect();
        self.uses.uses.get(&signal).into_iter().flatten().all(|(expression, named)| match named {
            NodeUse::Target(_) => true,
            // a read of its own last accepted value, in the expression itself
            NodeUse::Read if own.contains(expression) => true,
            NodeUse::Read => {
                let node = design.expression_node(*expression);
                node.owner == definition.block && node.span.start >= definition.span.end && !self.uses.placed.contains(expression)
            }
            NodeUse::Passed { .. } | NodeUse::Given { .. } | NodeUse::Node => false,
        })
    }
}

impl NodeUses {
    /// No use.
    pub(super) fn none() -> NodeUses {
        NodeUses { uses: BTreeMap::new(), placed: BTreeSet::new() }
    }

    /// Every place where `owner`, a module with its behaviors or a function, names a node; an element of an array is named by the whole
    /// expression `q[j][k]`, and its use is the one of that expression.
    pub(super) fn of(elaboration: &Elaboration<'_, '_>, owner: DeclarationId) -> NodeUses {
        let design = elaboration.state.design;
        let walk = BodyWalk::new(design);
        let targets: BTreeSet<BodyExpressionId> = (0..design.statement_count() as u32).filter_map(|index| match &design.statement_node(BodyStatementId(index)).kind {
            BodyStatementKind::Contribution { left, .. } => Some(*left),
            _ => None,
        }).collect();
        let expressions = match Self::function_body(design, owner) {
            Some(body) => elaboration.body_expressions(body),
            None => elaboration.module_expressions(owner),
        };
        let mut roles: BTreeMap<BodyExpressionId, NodeUse> = BTreeMap::new();
        let mut against: Vec<BodyExpressionId> = Vec::new();
        let mut found = NodeUses::none();
        for expression in &expressions {
            let kind = &design.expression_node(*expression).kind;
            let BodyExpressionKind::Call { callee, arguments, .. } = kind else { continue };
            if let Some(role) = elaboration.quantity_role(*callee) {
                let named = match role {
                    _ if targets.contains(expression) => NodeUse::Target(*expression),
                    ProbeRole::Potential => NodeUse::Read,
                    ProbeRole::Flow => NodeUse::Node,
                };
                roles.extend(elaboration.call_arguments(*expression).into_iter().map(|argument| (elaboration.state.design.inside_parentheses(argument), named)));
            } else if elaboration.state.types.core_item(*expression).is_some_and(LanguageItem::reads_a_carrier) {
                // the past of a potential is that of its value (§6 rule 19)
                roles.extend(design.carrier_arguments(*expression).into_iter().map(|argument| (elaboration.state.design.inside_parentheses(argument), NodeUse::Read)));
            } else if elaboration.state.types.core_item(*expression) == Some(LanguageItem::Ddx) {
                // a derivative against a potential needs the potential as a quantity of its own
                against.extend(elaboration.call_arguments(*expression).get(1).copied());
            } else if let Some(Callee::Module(placed)) = elaboration.state.types.callee(*expression)
                && elaboration.hoisted_callee(*expression) == Some(placed)
            {
                roles.extend(Self::passed(elaboration, *expression, placed));
                for argument in arguments {
                    let mut inside = Vec::new();
                    walk.descendants_depth_first(argument.value, &mut inside);
                    found.placed.extend(inside);
                }
            } else if let Some(Callee::Function(function)) = elaboration.state.types.callee(*expression) {
                roles.extend(Self::given(elaboration, *expression, function));
            }
        }
        for probe in against {
            let mut inside = Vec::new();
            walk.descendants_depth_first(probe, &mut inside);
            roles.extend(inside.into_iter().map(|expression| (expression, NodeUse::Node)));
        }
        for expression in expressions {
            let Some(node) = design.path_declaration(expression) else { continue };
            if matches!(design.declaration_data(node).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_) | DeclarationKind::FnParam(_)) {
                let (named, _) = elaboration.element_named(expression);
                found.uses.entry(node).or_default().push((expression, roles.get(&named).copied().unwrap_or(NodeUse::Node)));
            }
        }
        found
    }

    /// The body of the function `function`; `None` for one that has none and for any other declaration.
    fn function_body(design: &Design, function: DeclarationId) -> Option<&BlockNode> {
        match &design.declaration_data(function).kind {
            DeclarationKind::Fn(declared) => declared.body.as_ref(),
            _ => None,
        }
    }

    /// The arguments the call `call` of `function` binds to its parameters; none for a function with no body to look into.
    fn given(elaboration: &Elaboration<'_, '_>, call: BodyExpressionId, function: DeclarationId) -> Vec<(BodyExpressionId, NodeUse)> {
        let design = elaboration.state.design;
        let (Some(_), Some(slots)) = (Self::function_body(design, function), elaboration.state.types.binding(call)) else { return Vec::new() };
        let parameters = design.declaration_data(function).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::FnParam(_)));
        parameters.zip(slots).filter_map(|(parameter, slot)| Some((elaboration.state.design.inside_parentheses((*slot)?), NodeUse::Given { function, parameter }))).collect()
    }

    /// The arguments the placement `call` of `module` binds to its node ports.
    fn passed(elaboration: &Elaboration<'_, '_>, call: BodyExpressionId, module: DeclarationId) -> Vec<(BodyExpressionId, NodeUse)> {
        let design = elaboration.state.design;
        let slots: Vec<Option<BodyExpressionId>> = match elaboration.state.types.binding(call) {
            Some(slots) => slots.to_vec(),
            None => elaboration.call_arguments(call).into_iter().map(Some).collect(),
        };
        let ports = design.declaration_data(module).children.iter().copied().filter(|child| matches!(design.declaration_data(*child).kind, DeclarationKind::Port(_)));
        let is_node = |port: &DeclarationId| (elaboration.state.types.carrier(*port).is_none() || elaboration.state.types.node_array(*port).is_some()) && !elaboration.is_operand(*port) && !design.is_bundle_owner(*port);
        ports.zip(slots).filter(|(port, _)| is_node(port)).filter_map(|(port, slot)| Some((elaboration.state.design.inside_parentheses(slot?), NodeUse::Passed { module, port }))).collect()
    }
}

impl Elaboration<'_, '_> {
    /// The arguments of the call `call` as the checker bound them, those left out omitted.
    pub(super) fn call_arguments(&self, call: BodyExpressionId) -> Vec<BodyExpressionId> {
        match (self.state.types.binding(call), &self.state.design.expression_node(call).kind) {
            (Some(slots), _) => slots.iter().flatten().copied().collect(),
            (None, BodyExpressionKind::Call { arguments, .. }) => arguments.iter().map(|argument| argument.value).collect(),
            (None, _) => Vec::new(),
        }
    }

    /// The expression that names an element, or a sub-array, of the array the path `path` names, and its indexes, outermost first: the
    /// path itself and no index where none is written.
    pub(super) fn element_named(&self, path: BodyExpressionId) -> (BodyExpressionId, Vec<BodyExpressionId>) {
        let design = self.state.design;
        let (mut named, mut indexes, mut at) = (path, Vec::new(), path);
        while let Some(around) = design.parent_expression(at) {
            match &design.expression_node(around).kind {
                BodyExpressionKind::Index { expression, index } if *expression == at => {
                    indexes.push(*index);
                    named = around;
                }
                BodyExpressionKind::Parenthesized(_) => {}
                _ => break,
            }
            at = around;
        }
        (named, indexes)
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// The explicit nodes of `module`, searched once for a run.
    pub(in crate::elaboration) fn explicit_signals(&mut self, module: DeclarationId) -> Rc<Vec<ExplicitSignal>> {
        if let Some(found) = self.state.structure.explicit_signals.get(&module) {
            return found.clone();
        }
        let candidates = self.signal_flow_signals(module);
        let found = if candidates.is_empty() {
            Vec::new()
        } else {
            let reached = self.reached_items();
            let (found, steps) = ExplicitSearch::run(self, module, &candidates, &reached);
            self.state.structure.explicit_steps += steps;
            found
        };
        let found = Rc::new(found);
        self.state.structure.explicit_signals.insert(module, found.clone());
        found
    }

    /// The `signal`s of `module` that are one node each of a signal-flow nature it names, with no initial value: a starting value
    /// is that of an unknown.
    fn signal_flow_signals(&self, module: DeclarationId) -> Vec<DeclarationId> {
        let design = self.state.design;
        let is_candidate = |child: &DeclarationId| {
            let DeclarationKind::Signal(signal) = &design.declaration_data(*child).kind else { return false };
            signal.initial_value.is_none()
                && !self.is_read_by_the_host(module, *child)
                && design.nature_of(signal.value_type).is_some_and(|nature| design.nature_kind(nature) == NatureKind::SignalFlow)
                && self.state.types.carrier(*child).is_none()
                && self.state.types.node_array(*child).is_none()
        };
        design.declaration_data(module).children.iter().copied().filter(is_candidate).collect()
    }

    /// Whether the host names the signal `signal` of `module` as a node of its run: it is a reader outside the solve, for which the
    /// signal keeps its unknown.
    pub(super) fn is_read_by_the_host(&self, module: DeclarationId, signal: DeclarationId) -> bool {
        let of_top = self.state.structure.top == Some(module);
        self.state.design.declaration_data(signal).name.as_ref().is_some_and(|name| self.state.overrides.reads_node(&name.text, of_top))
    }

    /// What the field reads of the design name, gathered once for a run.
    pub(super) fn reached_items(&mut self) -> Rc<ReachedItems> {
        if let Some(reached) = &self.state.structure.reached_items {
            return reached.clone();
        }
        let design = self.state.design;
        let mut reached = ReachedItems::default();
        // what a reader reaches through a value of a child (`reach/demands.rs`)
        reached.items.extend(self.state.structure.nested_demands.held_signals());
        let checked = self.checked_modules();
        for expression in (0..design.expression_count() as u32).map(BodyExpressionId) {
            let BodyExpressionKind::Field { expression: receiver, name, resolution } = &design.expression_node(expression).kind else { continue };
            match resolution {
                PomResolution::Declaration(item) => {
                    reached.items.insert(*item);
                }
                _ if self.may_be_an_instance(*receiver, &checked) => {
                    reached.names.insert(name.text.clone());
                }
                _ => {}
            }
        }
        let reached = Rc::new(reached);
        self.state.structure.reached_items = Some(reached.clone());
        reached
    }

    /// The modules the check reached and their behaviors: the code that may name an instance.
    fn checked_modules(&self) -> BTreeSet<DeclarationId> {
        let design = self.state.design;
        let mut checked = BTreeSet::new();
        for module in self.state.types.reached() {
            if let DeclarationKind::Module(data) = &design.declaration_data(*module).kind {
                checked.insert(*module);
                checked.extend(data.behaviors.iter().copied());
            }
        }
        checked
    }

    /// Whether `receiver`, whose field the source alone does not resolve, may be an instance of a module: its checked type is no
    /// struct and no tuple, the values that have fields (§1.3.4). The checker gives the name of an instance no type, so a receiver
    /// with none is one where the module that holds it, one of `checked` with its behaviors, was checked.
    fn may_be_an_instance(&self, receiver: BodyExpressionId, checked: &BTreeSet<DeclarationId>) -> bool {
        if let Some(value) = self.state.types.value_type(receiver) {
            return !matches!(value, CheckedType::Struct(..) | CheckedType::Tuple(_));
        }
        let mut owner = Some(self.state.design.expression_node(receiver).owner);
        while let Some(declaration) = owner {
            if checked.contains(&declaration) {
                return true;
            }
            owner = self.state.design.declaration_data(declaration).parent;
        }
        false
    }

    /// Gives the frame `frame` of `module` its explicit nodes: each named by a terminal that is no node of the body. The elements of an
    /// array take their places when its nodes are made (`open_node_array`).
    pub(in crate::elaboration) fn open_explicit_nodes(&mut self, frame: usize, module: DeclarationId) {
        for signal in self.explicit_signals(module).iter() {
            let terminal = self.state.digital.structure.explicit_nodes.add(frame, signal.clone());
            self.state.structure.frames[frame].nodes.insert(signal.declaration, terminal);
        }
        for element in self.explicit_elements(frame).iter() {
            self.state.digital.structure.explicit_nodes.add(frame, element.clone());
        }
    }

    /// The contribution to `target` when it defines an explicit node: nothing for the solver. A node held in its block is bound
    /// here, as a `let` is; any other is read where its readers stand. `None` for a contribution to a branch, `Some(false)` after
    /// a diagnostic.
    pub(super) fn lower_explicit_definition(&mut self, scope: &mut ElaboratorScope, out: &mut Vec<LoweredStmt>, target: BodyExpressionId) -> Option<bool> {
        let node = self.state.digital.structure.explicit_nodes.defined_by(scope.values.frame, target, &scope.values.unrolled)?.clone();
        if node.signal.holding == Holding::Body {
            return Some(true);
        }
        // the local is numbered, and stands for the node, before its value is lowered: a value that reads its own past reads it there
        let local = scope.values.locals.len() as u32;
        scope.values.locals.push(Local { name: self.name_of_value(node.key), value_type: ValueType::F64, mutable: false });
        scope.values.local_index.insert(node.key, local);
        let Some(lowered) = self.values().lower_expression(scope, node.signal.value) else { return Some(false) };
        self.keep_sites(&node);
        scope.values.local_initializers.insert(local, lowered);
        self.values().bind_let(out, local, lowered);
        let origin = self.state.locator.declaration(node.signal.declaration);
        let expression = self.emit(Expression::Local(local), ValueType::F64, origin);
        self.note_explicit_node(scope, &node, expression);
        Some(true)
    }

    /// Binds the value of each explicit node of the frame that no `analog` block read. Its contribution stands in a block, which is
    /// evaluated in every solve (Part IV §10 rule 10) whether or not anything reads the node, so a panic in the value fails the run
    /// as one in a `let` of the block does; a value that cannot fault costs the solve nothing.
    pub(super) fn bind_unread_explicit_nodes(&mut self, scope: &mut ElaboratorScope) {
        let nodes: Vec<ExplicitNode> = self.state.digital.structure.explicit_nodes.of_frame(scope.values.frame).cloned().collect();
        let outer = (std::mem::replace(&mut scope.analog.in_analog_code, true), std::mem::replace(&mut scope.analog.in_analog_block, true));
        let position = std::mem::replace(&mut scope.values.position, crate::types::PositionRow::numbered(23));
        for node in nodes {
            let origin = self.expression_origin(node.signal.value);
            // a value that is held already is found by its name, and one with no value has said why
            let _bound = self.lower_explicit_value(scope, node, origin);
        }
        scope.values.position = position;
        (scope.analog.in_analog_code, scope.analog.in_analog_block) = outer;
    }

    /// The potential between `plus` and `minus` when one of them is an explicit node: the difference of the two values. `None` when
    /// neither is, `Some(None)` after a diagnostic.
    pub(super) fn lower_explicit_potential(&mut self, scope: &mut ElaboratorScope, plus: Terminal, minus: Terminal, origin: &IrOrigin) -> Option<Option<LoweredExpr>> {
        let nodes = &self.state.digital.structure.explicit_nodes;
        let has_a_value = |end: Terminal| nodes.at(end).is_some();
        if !has_a_value(plus) && !has_a_value(minus) {
            return None;
        }
        let above = self.lower_side(scope, plus, origin);
        let below = self.lower_side(scope, minus, origin);
        Some(match (plus, minus) {
            (_, Terminal::Ground) => above,
            (Terminal::Ground, _) => below.map(|below| self.emit(Expression::Unary { operator: UnaryOp::Neg, expression: below }, ValueType::F64, origin.clone())),
            _ => match (above, below) {
                (Some(left), Some(right)) => Some(self.emit(Expression::Binary { operator: BinaryOp::Sub, left, right }, ValueType::F64, origin.clone())),
                _ => None,
            },
        })
    }

    /// The potential of `terminal` against the reference; `None` for the reference itself and after a diagnostic.
    fn lower_side(&mut self, scope: &mut ElaboratorScope, terminal: Terminal, origin: &IrOrigin) -> Option<LoweredExpr> {
        match self.state.digital.structure.explicit_nodes.at(terminal).cloned() {
            Some(node) => self.lower_explicit_value(scope, node, origin.clone()),
            None if terminal == Terminal::Ground => None,
            None => Some(self.probe_from(scope, terminal, Terminal::Ground, ValueType::F64, origin.clone())),
        }
    }

    /// The value of `node` where `scope` reads it, lowered in the frame that declares it.
    pub(super) fn lower_explicit_value(&mut self, scope: &mut ElaboratorScope, node: ExplicitNode, origin: IrOrigin) -> Option<LoweredExpr> {
        let entered = (scope.values.frame != node.frame).then(|| self.structure().enter_frame(scope, node.frame));
        let (key, value) = (node.key, node.signal.value);
        let lowered = match node.signal.holding {
            Holding::Body => self.within_element(scope, &node, |analog, scope| analog.values().lower_named_value(scope, key, value, origin)),
            Holding::Block => match scope.values.local_index.get(&key).copied() {
                Some(local) => Some(self.emit(Expression::Local(local), ValueType::F64, origin)),
                // the search admits a read only after the contribution, in its block
                None => {
                    self.internal_error("an explicit node held in its `analog` block is read where the block does not reach");
                    None
                }
            },
        };
        if let Some(entry) = entered {
            self.structure().leave_frame(scope, entry);
        }
        lowered
    }
}
