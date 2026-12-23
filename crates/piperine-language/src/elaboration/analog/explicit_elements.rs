//! The explicit nodes among the elements of an array of signals (Part II §6 rule 19). An element whose index folds, a loop
//! variable of an unrolled `for` included, is judged by the rule of a signal (`explicit_nodes.rs`), each element apart: one element of
//! an array may be its expression while its neighbour keeps its unknown. An array read at an index that does not fold, or given whole
//! to something that needs a node, keeps all its unknowns.
//!
//! The length of an array and the indexes fold over the params of a frame, so the search is one per frame, after that of the module's
//! signals, which it takes as they are. A place written in a loop stands for one place in each iteration ([`LoopPass`]): a contribution
//! in a loop defines one element in each, and its value there reads the loop variables of that iteration wherever the element is read.
//!
//! An element is a terminal numbered as every explicit node is, and its value has a key of its own in the tables that hold one entry
//! per `let` (`ExplicitNode::key`), so it is bound once, as a `let` is.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::rc::Rc;

use piperine_ir::{ExpressionId as LoweredExpr, IrOrigin, TypeConstant};

use super::AnalogLowering;
use super::core_sites::CoreSite;
use super::explicit_nodes::{Definition, ExplicitNode, ExplicitSearch, ExplicitSignal, Holding, NodeUse, NodeUses, ReachedItems};
use super::loop_passes::LoopPass;
use crate::elaboration::constants::Bindings;
use crate::elaboration::digital::carrier_arrays::ArrayShape;
use crate::elaboration::elaborator::{Elaboration, ElaboratorScope};
use crate::elaboration::value::bound_lets::HeldSource;
use crate::elaboration::value::environment::HeldNames;
use crate::pom::{BodyExpressionId, BodyExpressionKind, BodyStatementId, BodyStatementKind, BodyWalk, DeclarationId, DeclarationKind, LanguageItem, NatureKind, ProbeRole};
use crate::types::CheckedType;

/// What an element of an array adds to the explicit node it is.
#[derive(Debug)]
pub(in crate::elaboration) struct ExplicitElement {
    /// The index of the element, in flat order.
    pub(in crate::elaboration) index: u64,
    /// The text of the indexes: `[1][0]`.
    subscripts: String,
    /// The iteration of the loops around the contribution that defines it.
    pub(super) pass: LoopPass,
    /// How often the module reads it: a read in a loop once for each iteration, one evaluated more than once twice.
    pub(in crate::elaboration) reads: u32,
    /// Whether its value reads another element that is an explicit node.
    pub(in crate::elaboration) reads_elements: bool,
    /// The calls of its value that have a site for themselves: another element the same contribution defines has its own.
    site_calls: Vec<BodyExpressionId>,
}

/// An element of an array of signals of the module: the array and the index in flat order.
type ElementName = (DeclarationId, u64);

/// One end of a branch: a node of the module, an element of an array with its index in flat order; `None` for the reference.
type BranchEnd = Option<(DeclarationId, u64)>;

/// What the indexes written on an array name in one iteration.
enum Indexed {
    /// The elements, in flat order: one, or the run below the levels the indexes leave open.
    Elements(Range<u64>),
    /// An element the array has not: code no iteration runs, or one that is refused where it is lowered.
    Outside,
    /// An index does not fold.
    Unknown,
}

/// A read of a candidate.
struct ElementRead {
    /// The expression that names the array.
    path: BodyExpressionId,
    /// The iteration the read stands in.
    pass: LoopPass,
    /// Whether it is evaluated apart from the block it is written in: in the argument of a placement.
    apart: bool,
    /// How often it is evaluated: 2 in a loop that stays one or a closure.
    weight: u32,
}

/// A candidate left: its contribution and the iteration that makes it.
struct ElementDefinition {
    /// The contribution.
    written: Definition,
    /// The iteration.
    pass: LoopPass,
    /// The candidates its value names, those under a `last_accepted` included.
    named: BTreeSet<ElementName>,
    /// The candidates the solve reads to evaluate it.
    read: BTreeSet<ElementName>,
}

/// What the solve reads to evaluate the value of a candidate.
struct ValueReach {
    /// The candidates.
    read: BTreeSet<ElementName>,
    /// Whether every flow among it is an unknown of the solve.
    solved: bool,
}

/// An expression the walk of a value has still to visit.
struct Visit {
    /// The expression.
    expression: BodyExpressionId,
    /// The iteration it is evaluated in; a loop it leaves out is walked whole.
    pass: LoopPass,
    /// Whether it is the source of a `let` of a block, evaluated where the `let` stands: before the contribution, so it reads no value
    /// contributed after it and only its flows count.
    before: bool,
}

/// The search for the explicit nodes among the elements of the arrays of signals of one frame.
struct ElementSearch<'s, 'd, 't> {
    /// The run: what folds the indexes.
    elaboration: &'s mut Elaboration<'d, 't>,
    /// The module of the frame.
    module: DeclarationId,
    /// The frame.
    frame: usize,
    /// The params of the frame.
    params: Bindings,
    /// The shape of each array asked about; `None` for one whose length does not fold.
    shapes: BTreeMap<DeclarationId, Option<ArrayShape>>,
    /// The arrays whose elements are candidates.
    arrays: Vec<DeclarationId>,
    /// The explicit signals of the module.
    signals: Rc<Vec<ExplicitSignal>>,
    /// The reads of each element.
    reads: BTreeMap<ElementName, Vec<ElementRead>>,
    /// The candidates left.
    definitions: BTreeMap<ElementName, ElementDefinition>,
    /// The branches the module gives a potential contribution, whose flows the solve holds, each with its ends in order.
    branches: BTreeSet<[BranchEnd; 2]>,
    /// Every expression that gives a `let` of a block a value.
    writes: BTreeMap<DeclarationId, Vec<BodyExpressionId>>,
}

impl<'s, 'd, 't> ElementSearch<'s, 'd, 't> {
    /// The explicit elements of the arrays `arrays` of the frame `frame`, in the order of the arrays and of their elements.
    fn run(elaboration: &'s mut Elaboration<'d, 't>, frame: usize, arrays: Vec<DeclarationId>, signals: Rc<Vec<ExplicitSignal>>, reached: &ReachedItems) -> Vec<ExplicitSignal> {
        let module = elaboration.state.structure.frames[frame].module;
        let params = elaboration.frame_bindings(frame);
        let uses = NodeUses::of(elaboration, module);
        let read_apart = elaboration.arrays_read_by_others(module, &arrays, &uses, reached);
        let arrays = arrays.into_iter().filter(|array| !read_apart.contains(array)).collect();
        let writes = elaboration.writes_of_block_lets(module);
        let mut search = ElementSearch { elaboration, module, frame, params, shapes: BTreeMap::new(), arrays, signals, reads: BTreeMap::new(), definitions: BTreeMap::new(), branches: BTreeSet::new(), writes };
        search.find_candidates(&uses);
        if search.definitions.is_empty() {
            return Vec::new();
        }
        search.find_branches();
        search.keep_explicit();
        search.hold()
    }

    /// Gathers the reads of every element and the candidates: the elements that one potential contribution to them alone defines, at
    /// the top level of an `analog` block or in a loop there, and that no use needs as a node.
    fn find_candidates(&mut self, uses: &NodeUses) {
        let contributions = self.elaboration.contributions_of_each_iteration(self.module);
        for array in std::mem::take(&mut self.arrays) {
            let mut defined: BTreeMap<u64, Vec<(BodyExpressionId, LoopPass)>> = BTreeMap::new();
            let mut nodes: BTreeSet<u64> = BTreeSet::new();
            let mut reads: BTreeMap<u64, Vec<ElementRead>> = BTreeMap::new();
            let named = uses.uses.get(&array).map(Vec::as_slice).unwrap_or_default();
            let resolved = named.iter().all(|(path, named)| {
                let Some(places) = self.places(array, *path, &LoopPass::default()) else { return false };
                let passed = matches!(named, NodeUse::Passed { module, port } if self.elaboration.only_reads_port(*module, *port));
                for (elements, pass) in places {
                    match named {
                        NodeUse::Target(target) if elements.end - elements.start == 1 => defined.entry(elements.start).or_default().push((*target, pass)),
                        NodeUse::Read | NodeUse::Passed { .. } if passed || matches!(named, NodeUse::Read) => {
                            let weight = if self.elaboration.is_evaluated_again(*path) { 2 } else { 1 };
                            for element in elements {
                                reads.entry(element).or_default().push(ElementRead { path: *path, pass: pass.clone(), apart: passed || uses.placed.contains(path), weight });
                            }
                        }
                        _ => nodes.extend(elements),
                    }
                }
                true
            });
            if !resolved {
                continue;
            }
            self.arrays.push(array);
            for (element, made) in defined {
                let [(target, pass)] = &made[..] else { continue };
                let Some(written) = contributions.get(target).filter(|_| !nodes.contains(&element) && self.elaboration.contributes_a_potential_alone(*target)) else { continue };
                self.definitions.insert((array, element), ElementDefinition { written: *written, pass: pass.clone(), named: BTreeSet::new(), read: BTreeSet::new() });
            }
            self.reads.extend(reads.into_iter().map(|(element, reads)| ((array, element), reads)));
        }
    }

    /// The branches the module gives a potential contribution, in every iteration.
    fn find_branches(&mut self) {
        for probe in self.elaboration.potential_contributions(self.module) {
            let ends = self.ends(probe, &LoopPass::default());
            self.branches.extend(ends.into_iter().flatten().flatten());
        }
    }

    /// Leaves the candidates whose potential is their expression: it reads itself nowhere within the solve, makes nothing that has
    /// one place, and every flow it reads is an unknown of the solve. Each is judged against all of them, so those that read each other
    /// all keep their unknowns.
    fn keep_explicit(&mut self) {
        let names: Vec<ElementName> = self.definitions.keys().copied().collect();
        let mut solved = BTreeSet::new();
        for name in &names {
            let (value, pass) = (self.definitions[name].written.value, self.definitions[name].pass.clone());
            let named = self.elements_named(value, &pass);
            let reach = self.reach(value, &pass);
            if reach.solved && !self.elaboration.value_makes_a_place(value) {
                solved.insert(*name);
            }
            if let Some(definition) = self.definitions.get_mut(name) {
                (definition.named, definition.read) = (named, reach.read);
            }
        }
        let kept: BTreeSet<ElementName> = names.into_iter().filter(|name| solved.contains(name) && !self.reads_itself(*name)).collect();
        self.definitions.retain(|name, _| kept.contains(name));
    }

    /// Whether the solve reads the candidate `name` to evaluate it, through any number of others.
    fn reads_itself(&self, name: ElementName) -> bool {
        let read = |of: ElementName| self.definitions.get(&of).into_iter().flat_map(|definition| definition.read.iter().copied());
        let mut met = BTreeSet::new();
        let mut open: Vec<ElementName> = read(name).collect();
        while let Some(next) = open.pop() {
            if next == name {
                return true;
            }
            if met.insert(next) {
                open.extend(read(next));
            }
        }
        false
    }

    /// The candidates left as explicit nodes, each with how its readers get its value. One that a `let` of its block, or a node held
    /// there, gives its value is bound where it is contributed; when a read stands where that binding does not reach, it keeps its unknown.
    fn hold(mut self) -> Vec<ExplicitSignal> {
        loop {
            let in_block = self.held_in_block();
            let unreachable: Vec<ElementName> = in_block.iter().copied().filter(|name| !self.reads_follow_the_binding(*name)).collect();
            if unreachable.is_empty() {
                return self.definitions.iter().filter_map(|(name, definition)| self.explicit(*name, definition, in_block.contains(name))).collect();
            }
            self.definitions.retain(|name, _| !unreachable.contains(name));
        }
    }

    /// The candidate `name` as an explicit node, held in its block when `in_block` says so.
    fn explicit(&self, name: ElementName, definition: &ElementDefinition, in_block: bool) -> Option<ExplicitSignal> {
        let (declaration, index) = name;
        let shape = self.shapes.get(&declaration)?.as_ref()?;
        let Definition { target, value, .. } = definition.written;
        let read = self.reads.get(&name).map(Vec::as_slice).unwrap_or_default();
        let reads: u32 = read.iter().map(|read| read.weight).sum();
        let inside = self.elaboration.expressions_in(value);
        let assigned = || inside.iter().filter_map(|expression| self.elaboration.declaration_of_path(*expression)).any(|named| self.elaboration.state.types.is_assigned(named));
        let holding = if in_block { Holding::Block { local: reads >= 2 || assigned() } } else { Holding::Body };
        let site_calls = inside.iter().copied().filter(|expression| CoreSite::of(self.elaboration.state.types.core_item(*expression)).is_some_and(CoreSite::is_per_iteration)).collect();
        let reads_elements = definition.named.iter().any(|named| self.definitions.contains_key(named));
        let element = ExplicitElement { index, subscripts: shape.subscripts(index), pass: definition.pass.clone(), reads, reads_elements, site_calls };
        Some(ExplicitSignal { declaration, target, value, holding, element: Some(Rc::new(element)) })
    }

    /// The candidates whose value names a `let` of the block, or a node held in it, directly or through another such candidate.
    fn held_in_block(&self) -> BTreeSet<ElementName> {
        let search = ExplicitSearch::over(self.elaboration, self.module, NodeUses::none());
        let names_a_block_value = |definition: &ElementDefinition| {
            search.inside(definition.written.value).into_iter().filter_map(|expression| self.elaboration.declaration_of_path(expression)).any(|named| {
                let counts = definition.pass.binds(named);
                (!counts && search.is_block_let(named, &definition.written)) || self.signals.iter().any(|signal| signal.declaration == named && signal.holding != Holding::Body)
            })
        };
        let mut held: BTreeSet<ElementName> = self.definitions.iter().filter(|(_, definition)| names_a_block_value(definition)).map(|(name, _)| *name).collect();
        loop {
            let before = held.len();
            let more: Vec<ElementName> = self.definitions.iter().filter(|(_, definition)| definition.named.iter().any(|named| held.contains(named))).map(|(name, _)| *name).collect();
            held.extend(more);
            if held.len() == before {
                return held;
            }
        }
    }

    /// Whether every read of the candidate `name` stands in the block of its contribution, after it, and is evaluated there: a read in a
    /// loop around both comes after in the iteration the contribution is of, or in a later one.
    fn reads_follow_the_binding(&self, name: ElementName) -> bool {
        let design = self.elaboration.state.design;
        let ElementDefinition { written, pass, .. } = &self.definitions[&name];
        let own: BTreeSet<BodyExpressionId> = self.elaboration.expressions_in(written.value).into_iter().collect();
        // the value of a signal that reads as a module-body `let` is read anywhere
        let anywhere: BTreeSet<BodyExpressionId> = self.signals.iter().filter(|signal| signal.holding == Holding::Body).flat_map(|signal| self.elaboration.expressions_in(signal.value)).collect();
        self.reads.get(&name).into_iter().flatten().all(|read| {
            // a read of its own last accepted value, in the expression itself
            if own.contains(&read.path) && read.pass.is_within(pass) {
                return true;
            }
            let node = design.expression_node(read.path);
            let after = match pass.order(&read.pass) {
                std::cmp::Ordering::Less => true,
                std::cmp::Ordering::Equal => node.span.start >= written.span.end,
                std::cmp::Ordering::Greater => false,
            };
            node.owner == written.block && after && !read.apart && !anywhere.contains(&read.path)
        })
    }

    /// What the solve reads to evaluate `value` in the iteration `pass`: through the `let`s and the explicit signals it names.
    fn reach(&mut self, value: BodyExpressionId, pass: &LoopPass) -> ValueReach {
        let design = self.elaboration.state.design;
        let mut reach = ValueReach { read: BTreeSet::new(), solved: true };
        let mut followed: BTreeSet<(DeclarationId, bool)> = BTreeSet::new();
        let mut open = vec![Visit { expression: value, pass: pass.clone(), before: false }];
        while let Some(Visit { expression, pass, before }) = open.pop() {
            let kind = &design.expression_node(expression).kind;
            if let BodyExpressionKind::Call { callee, .. } = kind {
                // the last accepted solution is no part of this one
                if self.elaboration.state.types.core_item(expression) == Some(LanguageItem::LastAccepted) {
                    continue;
                }
                reach.solved &= self.elaboration.quantity_role(*callee) != Some(ProbeRole::Flow) || self.is_solved_flow(expression, &pass);
            }
            open.extend(BodyWalk::new(design).expression_children(kind).into_iter().map(|expression| Visit { expression, pass: pass.clone(), before }));
            let Some(named) = self.elaboration.declaration_of_path(expression) else { continue };
            if self.arrays.contains(&named) {
                if !before {
                    reach.read.extend(self.elements_at(named, expression, &pass));
                }
                continue;
            }
            if pass.binds(named) || !followed.insert((named, before)) {
                continue;
            }
            let everywhere = |expression, before| Visit { expression, pass: LoopPass::default(), before };
            let signal = self.signals.iter().find(|signal| signal.declaration == named).map(|signal| signal.value);
            match signal.or_else(|| self.elaboration.body_let_value(named)) {
                Some(value) => open.push(everywhere(value, before)),
                None => open.extend(self.writes.get(&named).into_iter().flatten().map(|written| everywhere(*written, true))),
            }
        }
        reach
    }

    /// The elements every expression of `value` names in the iteration `pass`.
    fn elements_named(&mut self, value: BodyExpressionId, pass: &LoopPass) -> BTreeSet<ElementName> {
        let mut named = BTreeSet::new();
        for expression in self.elaboration.expressions_in(value) {
            if let Some(array) = self.elaboration.declaration_of_path(expression).filter(|array| self.arrays.contains(array)) {
                named.extend(self.elements_at(array, expression, pass));
            }
        }
        named
    }

    /// The elements of the candidate array `array` that `path` names in the iteration `pass`: every one where an index does not fold.
    fn elements_at(&mut self, array: DeclarationId, path: BodyExpressionId, pass: &LoopPass) -> Vec<ElementName> {
        let places = self.places(array, path, pass);
        let all = 0..self.shape(array).map_or(0, |shape| shape.count());
        let elements = places.unwrap_or_else(|| vec![(all, LoopPass::default())]);
        elements.into_iter().flat_map(|(elements, _)| elements.map(move |element| (array, element))).collect()
    }

    /// Whether the flow the probe `probe` reads in the iteration `pass` is that of a branch the module gives a potential contribution.
    fn is_solved_flow(&mut self, probe: BodyExpressionId, pass: &LoopPass) -> bool {
        let Some(ends) = self.ends(probe, pass) else { return false };
        ends.iter().all(|ends| ends.is_some_and(|ends| self.branches.contains(&ends)))
    }

    /// The ends of the branch the probe `probe` names in each iteration of the loops around it that `pass` leaves open, in one order for
    /// both directions, `None` for one that is no name of a node. `None` when a loop does not fold.
    fn ends(&mut self, probe: BodyExpressionId, pass: &LoopPass) -> Option<Vec<Option<[BranchEnd; 2]>>> {
        let arguments = self.elaboration.call_arguments(probe);
        let passes = self.elaboration.passes_around(probe, pass, &self.params)?;
        Some(passes.iter().map(|pass| self.ends_in(&arguments, pass)).collect())
    }

    /// The ends the node arguments `arguments` of a probe name in the iteration `pass`.
    fn ends_in(&mut self, arguments: &[BodyExpressionId], pass: &LoopPass) -> Option<[BranchEnd; 2]> {
        let mut ends = match arguments {
            [plus] => [self.end(*plus, pass)?, None],
            [plus, minus] => [self.end(*plus, pass)?, self.end(*minus, pass)?],
            _ => return None,
        };
        ends.sort();
        Some(ends)
    }

    /// The end the node argument `argument` names in the iteration `pass`; `None` when it is no name of a node.
    fn end(&mut self, argument: BodyExpressionId, pass: &LoopPass) -> Option<BranchEnd> {
        if self.elaboration.is_reference(argument) {
            return Some(None);
        }
        let (path, indexes) = self.elaboration.array_path(argument);
        let node = self.elaboration.declaration_of_path(path)?;
        if self.elaboration.state.types.node_array(node).is_none() {
            return indexes.is_empty().then_some(Some((node, 0)));
        }
        match self.indexed(node, &indexes, pass) {
            Indexed::Elements(elements) if elements.end - elements.start == 1 => Some(Some((node, elements.start))),
            _ => None,
        }
    }

    /// The elements of `array` that `path` names in each iteration of the loops around it that `pass` leaves open, with the iteration.
    /// `None` when an index or the range of a loop does not fold.
    fn places(&mut self, array: DeclarationId, path: BodyExpressionId, pass: &LoopPass) -> Option<Vec<(Range<u64>, LoopPass)>> {
        let (_, indexes) = self.elaboration.element_named(path);
        let mut places = Vec::new();
        for pass in self.elaboration.passes_around(path, pass, &self.params)? {
            match self.indexed(array, &indexes, &pass) {
                Indexed::Elements(elements) => places.push((elements, pass)),
                Indexed::Outside => {}
                Indexed::Unknown => return None,
            }
        }
        Some(places)
    }

    /// What the indexes `indexes`, outermost first, name of `array` in the iteration `pass`.
    fn indexed(&mut self, array: DeclarationId, indexes: &[BodyExpressionId], pass: &LoopPass) -> Indexed {
        let Some(shape) = self.shape(array).filter(|shape| indexes.len() <= shape.dims.len()) else { return Indexed::Unknown };
        let bindings = pass.over(&self.params);
        let mut flat: u64 = 0;
        for (index, length) in indexes.iter().zip(&shape.dims) {
            let Ok(TypeConstant::Integer(at)) = self.elaboration.state.constants.value(*index, &bindings) else { return Indexed::Unknown };
            let Some(at) = u64::try_from(at).ok().filter(|at| at < length) else { return Indexed::Outside };
            flat = flat * length + at;
        }
        let below: u64 = shape.dims[indexes.len()..].iter().product();
        Indexed::Elements(flat * below..(flat + 1) * below)
    }

    /// The shape of the array of nodes `array` under the params of the frame.
    fn shape(&mut self, array: DeclarationId) -> Option<ArrayShape> {
        if let Some(known) = self.shapes.get(&array) {
            return known.clone();
        }
        let shape = self.elaboration.state.constants.typed_node_array(array).and_then(|typed| self.elaboration.digital().shape_in(&typed, self.frame, array));
        self.shapes.insert(array, shape.clone());
        shape
    }

}

impl Elaboration<'_, '_> {
    /// `expression` and every expression below it.
    pub(super) fn expressions_in(&self, expression: BodyExpressionId) -> Vec<BodyExpressionId> {
        let mut inside = Vec::new();
        BodyWalk::new(self.state.design).descendants_depth_first(expression, &mut inside);
        inside
    }

    /// The arrays among `arrays`, all of `module`, that another module reads: by name, through a `let` of `module` one reads, or as a port
    /// of an operator `uses` give one to.
    fn arrays_read_by_others(&self, module: DeclarationId, arrays: &[DeclarationId], uses: &NodeUses, reached: &ReachedItems) -> BTreeSet<DeclarationId> {
        let search = ExplicitSearch::over(self, module, NodeUses::none());
        let mut read = search.read_by_others(reached);
        let is_read = |array: &DeclarationId| reached.names_item(self.state.design, *array) || search.is_given_to_a_reached_port(uses, *array, reached, &mut BTreeSet::new());
        read.extend(arrays.iter().copied().filter(is_read));
        read
    }

    /// Whether `module` reads the potential of its node port `port` and does nothing else with it.
    fn only_reads_port(&self, module: DeclarationId, port: DeclarationId) -> bool {
        ExplicitSearch::over(self, module, NodeUses::none()).only_reads(module, port, &mut BTreeSet::new())
    }

    /// Whether `value` places a module or holds a core form that has one place in the block.
    fn value_makes_a_place(&self, value: BodyExpressionId) -> bool {
        ExplicitSearch::over(self, self.state.design.expression_node(value).owner, NodeUses::none()).makes_a_place(value)
    }

    /// Whether the node argument `argument` is the reference.
    fn is_reference(&self, argument: BodyExpressionId) -> bool {
        ExplicitSearch::over(self, self.state.design.expression_node(argument).owner, NodeUses::none()).is_ground(argument)
    }

    /// Whether `target`, the left side of a contribution, is the potential of its first node against the reference.
    fn contributes_a_potential_alone(&self, target: BodyExpressionId) -> bool {
        let BodyExpressionKind::Call { callee, .. } = &self.state.design.expression_node(target).kind else { return false };
        let nodes = self.call_arguments(target);
        let to_ground = match nodes[..] {
            [_] => true,
            [first, second] => !self.is_reference(first) && self.is_reference(second),
            _ => false,
        };
        to_ground && self.quantity_role(*callee) == Some(ProbeRole::Potential)
    }

    /// The path under the indexes written on `expression`, and the indexes, outermost first.
    fn array_path(&self, expression: BodyExpressionId) -> (BodyExpressionId, Vec<BodyExpressionId>) {
        let mut at = self.peel_parentheses(expression);
        let mut indexes = Vec::new();
        while let BodyExpressionKind::Index { expression, index } = &self.state.design.expression_node(at).kind {
            indexes.push(*index);
            at = self.peel_parentheses(*expression);
        }
        indexes.reverse();
        (at, indexes)
    }

    /// Whether one iteration of the loops over a range around `expression` evaluates it more than once: it stands in another loop or in
    /// a closure.
    fn is_evaluated_again(&self, expression: BodyExpressionId) -> bool {
        let design = self.state.design;
        let mut at = expression;
        while let Some(around) = design.parent_expression(at) {
            match &design.expression_node(around).kind {
                BodyExpressionKind::Loop { .. } | BodyExpressionKind::While { .. } | BodyExpressionKind::Closure { .. } => return true,
                BodyExpressionKind::For { iter, .. } if *iter != at && self.for_range(around).is_none() => return true,
                _ => at = around,
            }
        }
        false
    }

    /// The contributions of the `analog` blocks of `module` that every iteration of the loops around them makes, by their left side: at
    /// the top level of the block, or in a `for` over a range there that nothing leaves early.
    fn contributions_of_each_iteration(&self, module: DeclarationId) -> BTreeMap<BodyExpressionId, Definition> {
        let design = self.state.design;
        let mut found = BTreeMap::new();
        for block in ExplicitSearch::over(self, module, NodeUses::none()).blocks {
            let DeclarationKind::Behavior(behavior) = &design.declaration_data(block).kind else { continue };
            let mut open: Vec<BodyStatementId> = behavior.body.clone();
            while let Some(statement) = open.pop() {
                let node = design.statement_node(statement);
                match &node.kind {
                    BodyStatementKind::Contribution { left, right } => {
                        found.insert(*left, Definition { block, target: *left, value: *right, span: node.span });
                    }
                    BodyStatementKind::Expression { expression, .. } => open.extend(self.statements_of_each_iteration(*expression)),
                    _ => {}
                }
            }
        }
        found
    }

    /// The statements of the body of `expression` when it is a `for` over a range that nothing leaves early.
    fn statements_of_each_iteration(&self, expression: BodyExpressionId) -> Vec<BodyStatementId> {
        let expression = self.peel_parentheses(expression);
        let BodyExpressionKind::For { body, .. } = &self.state.design.expression_node(expression).kind else { return Vec::new() };
        let leaves = |expression: &BodyExpressionId| matches!(self.state.design.expression_node(*expression).kind, BodyExpressionKind::Break(_) | BodyExpressionKind::Continue | BodyExpressionKind::Return(_));
        if self.for_range(expression).is_none() || self.body_expressions(body).iter().any(leaves) {
            return Vec::new();
        }
        body.statements.clone()
    }

    /// The left sides of the potential contributions of `module`, wherever its `analog` blocks write them.
    fn potential_contributions(&self, module: DeclarationId) -> Vec<BodyExpressionId> {
        let design = self.state.design;
        let blocks = ExplicitSearch::over(self, module, NodeUses::none()).blocks;
        let statements = blocks.iter().filter_map(|block| match &design.declaration_data(*block).kind {
            DeclarationKind::Behavior(behavior) => Some(BodyWalk::new(design).nested_statements(&behavior.body)),
            _ => None,
        });
        let potential = |statement: BodyStatementId| match &design.statement_node(statement).kind {
            BodyStatementKind::Contribution { left, .. } => match &design.expression_node(*left).kind {
                BodyExpressionKind::Call { callee, .. } if self.quantity_role(*callee) == Some(ProbeRole::Potential) => Some(*left),
                _ => None,
            },
            _ => None,
        };
        statements.flatten().filter_map(potential).collect()
    }

    /// Every expression that gives a `let` of a block of `module` a value: what a pattern takes apart, and each assignment.
    fn writes_of_block_lets(&mut self, module: DeclarationId) -> BTreeMap<DeclarationId, Vec<BodyExpressionId>> {
        let design = self.state.design;
        let mut writes: BTreeMap<DeclarationId, Vec<BodyExpressionId>> = BTreeMap::new();
        for block in ExplicitSearch::over(self, module, NodeUses::none()).blocks {
            let DeclarationKind::Behavior(behavior) = &design.declaration_data(block).kind else { continue };
            for statement in BodyWalk::new(design).nested_statements(&behavior.body) {
                let BodyStatementKind::Let { pattern, initial_value: Some(value), .. } = &design.statement_node(statement).kind else { continue };
                for binding in design.pattern_bindings(*pattern) {
                    writes.entry(binding).or_default().push(*value);
                }
            }
        }
        for (binding, written) in self.analog().assignments_of_lets(module) {
            writes.entry(binding).or_default().push(written);
        }
        writes
    }

    /// The name of the value `key` names in the tables of one entry per `let`: that of the declaration, `q[1]` for an element.
    pub(in crate::elaboration) fn name_of_value(&self, key: DeclarationId) -> String {
        let node = self.state.digital.structure.explicit_nodes.keyed(key);
        let declaration = node.map_or(key, |node| node.signal.declaration);
        let declared = self.state.design.declaration_data(declaration).name.as_ref().map_or("", |name| name.text.as_str());
        let subscripts = node.and_then(|node| node.signal.element.as_ref()).map_or("", |element| element.subscripts.as_str());
        format!("{declared}{subscripts}")
    }

    /// Where the value `key` names is declared.
    pub(in crate::elaboration) fn origin_of_value(&self, key: DeclarationId) -> IrOrigin {
        let declaration = self.state.digital.structure.explicit_nodes.keyed(key).map_or(key, |node| node.signal.declaration);
        self.state.locator.declaration(declaration)
    }
}

impl AnalogLowering<'_, '_, '_> {
    /// The elements of the arrays of signals of the module of the frame `frame` that are explicit nodes under the params of the frame,
    /// searched once for the frame.
    pub(in crate::elaboration) fn explicit_elements(&mut self, frame: usize) -> Rc<Vec<ExplicitSignal>> {
        if let Some(found) = &self.state.structure.frames[frame].explicit_elements {
            return found.clone();
        }
        // the body's own frame is lowered under the arguments of its instance and its params already
        let outer = (frame != 0).then(|| {
            let (substitution, params) = (self.state.structure.frames[frame].substitution.clone(), self.frame_bindings(frame));
            (self.state.constants.set_substitution(substitution), self.state.constants.set_frame_params(params))
        });
        let module = self.state.structure.frames[frame].module;
        let arrays = self.signal_flow_arrays(module);
        let found = if arrays.is_empty() {
            Vec::new()
        } else {
            let (signals, reached) = (self.explicit_signals(module), self.reached_items());
            ElementSearch::run(self, frame, arrays, signals, &reached)
        };
        if let Some((substitution, params)) = outer {
            self.state.constants.set_substitution(substitution);
            self.state.constants.set_frame_params(params);
        }
        let found = Rc::new(found);
        self.state.structure.frames[frame].explicit_elements = Some(found.clone());
        found
    }

    /// The arrays of `signal`s of `module` of a signal-flow nature, with no initial value: a starting value is that of an unknown.
    fn signal_flow_arrays(&self, module: DeclarationId) -> Vec<DeclarationId> {
        let design = self.state.design;
        let is_candidate = |child: &DeclarationId| {
            let DeclarationKind::Signal(signal) = &design.declaration_data(*child).kind else { return false };
            let Some(array) = self.state.constants.typed_node_array(*child).filter(|_| signal.initial_value.is_none()) else { return false };
            matches!(array.innermost(), CheckedType::Node(nature) if design.nature_kind(*nature) == NatureKind::SignalFlow)
        };
        design.declaration_data(module).children.iter().copied().filter(is_candidate).collect()
    }

    /// The right side of each contribution of `module` to an element of an array of signal-flow signals, with the array: what a read of
    /// an element that is an explicit node reads.
    pub(super) fn contributed_elements(&self, module: DeclarationId) -> Vec<(DeclarationId, BodyExpressionId)> {
        let arrays = self.signal_flow_arrays(module);
        if arrays.is_empty() {
            return Vec::new();
        }
        let contributions = self.contributions_of_each_iteration(module).into_values();
        let array_of = |definition: &Definition| {
            let node = self.call_arguments(definition.target).first().copied()?;
            self.declaration_of_path(self.array_path(node).0).filter(|array| arrays.contains(array))
        };
        contributions.filter_map(|definition| Some((array_of(&definition)?, definition.value))).collect()
    }

    /// What `lower` gives where the loop variables are those of the iteration that contributes the element `node` is, and the calls of
    /// its value read the sites they made for it: an element read outside its iteration is still its own expression. `lower` as it is
    /// for a signal that is one node.
    pub(super) fn within_element<T>(&mut self, scope: &mut ElaboratorScope, node: &ExplicitNode, lower: impl FnOnce(&mut Self, &mut ElaboratorScope) -> T) -> T {
        let Some(element) = node.signal.element.clone() else { return lower(self, scope) };
        let unrolled = std::mem::replace(&mut scope.values.unrolled, element.pass.over(&Bindings::new()));
        let own = self.state.digital.structure.explicit_nodes.sites.remove(&node.key).unwrap_or_default();
        let outer = self.state.structure.frames[node.frame].exchange_sites(&element.site_calls, own);
        let lowered = lower(self, scope);
        let own = self.state.structure.frames[node.frame].exchange_sites(&element.site_calls, outer);
        self.state.digital.structure.explicit_nodes.sites.insert(node.key, own);
        scope.values.unrolled = unrolled;
        lowered
    }

    /// Keeps the sites the calls of the value of `node`, just lowered where it is contributed, made: the next iteration of the loop
    /// around the contribution makes its own.
    pub(super) fn keep_sites(&mut self, node: &ExplicitNode) {
        if let Some(element) = &node.signal.element {
            let made = self.state.structure.frames[node.frame].sites_of(&element.site_calls);
            self.state.digital.structure.explicit_nodes.sites.insert(node.key, made);
        }
    }

    /// Keeps what the names of the block stand for where the element `node` is contributed, for the code that stands alone and reads it
    /// (`read_element_source`).
    pub(super) fn hold_names(&mut self, scope: &mut ElaboratorScope, node: &ExplicitNode) {
        let names = Rc::new(HeldNames::of(scope));
        scope.values.element_names.insert(node.key, names);
    }

    /// The value of the element `node`, held in its block, in a scope that stands alone: its expression among the names of its
    /// contribution, bound once by a root that binds the `let`s it reads.
    pub(super) fn read_element_source(&mut self, scope: &mut ElaboratorScope, node: &ExplicitNode, origin: IrOrigin) -> Option<LoweredExpr> {
        let names = scope.values.element_names.get(&node.key)?.clone();
        let value = node.signal.value;
        let source = HeldSource { binding: node.key, source: value, environment: Some(names.environment.clone()) };
        let shares = scope.values.named.shares_elements();
        self.values().read_held_source(scope, source, shares, origin, |values, scope| {
            values.analog().within_element(scope, node, |analog, scope| names.during(scope, |scope| analog.values().lower_expression(scope, value)))
        })
    }
}
