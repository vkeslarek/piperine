//! The demands of a design that its text names (`reach/demands.rs`), found before the first run so that a read through
//! children of children costs one pass, not one for each name of the path.
//!
//! A read `p.h1.h2.x` names a placement `p` of the reader, then one name for each hop and the item `x`. Each hop whose name the
//! checker resolved to a placement `let` (`Resolution::Declaration`) is a demand of the module that holds that `let`: the names after it.
//! When `x` is a `let` of the module the last hop places, what that `let` reads is read through the same hops (§8.2.25: it is
//! evaluated in the reader's context), so the chain goes on with each of its reads: a field chain through its own children
//! (`c1.sn`), and a plain name of an item of its own module (`v(sn)` reads the node `sn`, `twice + 1.0` the `let` `twice`, whose
//! reads go on in turn). Every read of a module item in an expression, whatever the form around it (a call, an operator, a method,
//! an index, a block), is a path expression of the arena, so these two kinds are every read a `let` makes. A hop the text does not
//! name a module for (a read through a type-parameter template) is left to the run, which asks for what it meets
//! (`NestedDemands::require`).

use crate::elaboration::structure::StructureLowering;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::elaboration::constants::Bindings;
use super::demands::NestedDemand;
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, BodyWalk, PomResolution};

/// How many `let`s a chain is followed through: a chain longer than any design writes stops there.
const CLOSURE_DEPTH: usize = 16;

/// One name of a read below a placement: the `let` of a placement the checker resolved it to (none for the item itself, or a name it
/// did not resolve) and the name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ReadName {
    /// The placement `let` the name is, when the checker resolved it to one.
    placement: Option<DeclarationId>,
    /// The name as written.
    text: String,
}

/// What the expressions of the design read, by the declaration that owns them (the `let` whose value holds them).
#[derive(Debug, Default)]
struct DesignReads<'c> {
    /// The field chains rooted at a placement.
    chains: BTreeMap<DeclarationId, Vec<&'c ReadChain>>,
    /// The declarations a plain name resolves to.
    names: BTreeMap<DeclarationId, BTreeSet<DeclarationId>>,
}

/// A `let` a chain of names ends on.
struct ReadLet {
    /// The module that holds it.
    holder: DeclarationId,
    /// The declaration whose expressions compute it: a body `let`, or the `analog` block that binds it.
    computed_by: DeclarationId,
    /// The binding, for a `let` of an `analog` block: the statements it depends on are the ones that compute it.
    in_block: Option<DeclarationId>,
    /// How many names lead to the module.
    hops: usize,
}

/// What the search has found so far.
#[derive(Debug, Default)]
struct SeedItems {
    /// The demands, in the order of the reads that make them.
    demands: Vec<NestedDemand>,
    /// The chains followed.
    seen: BTreeSet<Vec<ReadName>>,
    /// The items each `let` reads of the module that holds it, by module and by what computes the `let` (`items_read`).
    items: BTreeMap<(DeclarationId, DeclarationId), Rc<Vec<String>>>,
}

/// A read of the design: a field chain rooted at a name bound to a placement.
#[derive(Debug, Clone)]
struct ReadChain {
    /// The declaration that owns the expression (the `let` whose value holds it).
    owner: DeclarationId,
    /// The `let` of the placement the chain starts at.
    root: DeclarationId,
    /// The names below the root, the item last.
    names: Vec<ReadName>,
}

impl StructureLowering<'_, '_, '_> {
    /// The demands the text of the design names, in the order of its reads, without duplicates.
    pub(in crate::elaboration) fn static_demands(&mut self) -> Vec<NestedDemand> {
        let chains = self.outermost_chains();
        let mut reads = DesignReads { names: self.plain_reads(), ..DesignReads::default() };
        for chain in &chains {
            reads.chains.entry(chain.owner).or_default().push(chain);
        }
        let mut items_so_far = SeedItems::default();
        for chain in &chains {
            // a read of the reader's own child (`c0.sn`, one name) is no demand; it is the chain of a `let` below a hop that is
            let Some(base) = self.placed_by_root(chain.root) else { continue };
            self.add_chain(base, chain.names.clone(), &reads, &mut items_so_far, 0);
        }
        items_so_far.demands
    }

    /// Every typed read of the design that is not the receiver of another.
    fn outermost_chains(&self) -> Vec<ReadChain> {
        let count = self.state.design.expression_count();
        let mut receivers = BTreeSet::new();
        for index in 0..count {
            if let BodyExpressionKind::Field { expression: expr, .. } = &self.state.design.expression_node(BodyExpressionId(index as u32)).kind {
                receivers.insert(self.peel_receiver(*expr));
            }
        }
        (0..count).map(|index| BodyExpressionId(index as u32)).filter(|expr| !receivers.contains(expr) && self.typed(*expr).is_some()).filter_map(|expr| self.chain_of(expr)).collect()
    }

    /// The declaration each plain name of the design resolves to, by the declaration that owns the name's expression.
    fn plain_reads(&self) -> BTreeMap<DeclarationId, BTreeSet<DeclarationId>> {
        let mut reads: BTreeMap<DeclarationId, BTreeSet<DeclarationId>> = BTreeMap::new();
        for index in 0..self.state.design.expression_count() {
            let node = self.state.design.expression_node(BodyExpressionId(index as u32));
            let BodyExpressionKind::Path(path) = &node.kind else { continue };
            if let Some(PomResolution::Declaration(decl)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                reads.entry(node.owner).or_default().insert(decl);
            }
        }
        reads
    }

    /// `expr` through parentheses and indexes.
    fn peel_receiver(&self, mut expr: BodyExpressionId) -> BodyExpressionId {
        loop {
            match &self.state.design.expression_node(expr).kind {
                BodyExpressionKind::Parenthesized(inner) | BodyExpressionKind::Index { expression: inner, .. } => expr = *inner,
                _ => return expr,
            }
        }
    }

    /// The read `expr` is, when it is a field chain rooted at a name bound to a placement.
    fn chain_of(&self, expr: BodyExpressionId) -> Option<ReadChain> {
        let mut names = Vec::new();
        let mut at = expr;
        while let BodyExpressionKind::Field { expression: receiver, name, resolution: res } = &self.state.design.expression_node(at).kind {
            let placement = match res {
                PomResolution::Declaration(binding) if self.is_placement_binding(*binding) => Some(*binding),
                _ => None,
            };
            names.push(ReadName { placement, text: name.text.clone() });
            at = self.peel_receiver(*receiver);
        }
        names.reverse();
        let BodyExpressionKind::Path(path) = &self.state.design.expression_node(at).kind else { return None };
        let Some(PomResolution::Declaration(root)) = self.state.design.path_node(*path).segments.last().map(|segment| segment.resolution) else { return None };
        if names.is_empty() || !self.is_placement_binding(root) {
            return None;
        }
        Some(ReadChain { owner: self.state.design.expression_node(expr).owner, root, names })
    }

    /// The module the placement `binding` places, when the text names it.
    fn placed_by_root(&self, binding: DeclarationId) -> Option<DeclarationId> {
        let call = self.state.design.inside_parentheses(self.body_let_value(binding)?);
        self.placed_module(call, &Bindings::new())
    }

    /// The demands of the read of `names` below a placement of `base`, and of the reads the `let` it ends on makes, below the same
    /// hops: through its own children, and of the items of its own module it names.
    fn add_chain(&mut self, base: DeclarationId, names: Vec<ReadName>, reads: &DesignReads, items_so_far: &mut SeedItems, depth: usize) {
        if depth > CLOSURE_DEPTH || !items_so_far.seen.insert(names.clone()) {
            return;
        }
        for (at, name) in names.iter().enumerate().take(names.len() - 1) {
            let Some(binding) = name.placement else { continue };
            let (Some(module), Some(child)) = (self.module_holding(binding), self.placement_bound_by(binding)) else { continue };
            let demand = NestedDemand { module, child, path: names[at + 1..].iter().map(|name| name.text.clone()).collect() };
            if !items_so_far.demands.contains(&demand) {
                items_so_far.demands.push(demand);
            }
        }
        let Some(read) = self.read_let(base, &names) else { return };
        let hops = &names[..read.hops];
        for inner in reads.chains.get(&read.computed_by).into_iter().flatten() {
            let mut below: Vec<ReadName> = hops.to_vec();
            below.push(ReadName { placement: Some(inner.root), text: self.declaration_name(inner.root) });
            below.extend(inner.names.iter().cloned());
            self.add_chain(base, below, reads, items_so_far, depth + 1);
        }
        // a name of the holder's own node, carrier or `let` (`v(sn)`): read through the same hops; a placement is read only through a
        // field chain, met above, and a param is folded with the frame, no demand
        for text in self.items_read(&read, reads, items_so_far).iter() {
            let mut below: Vec<ReadName> = hops.to_vec();
            below.push(ReadName { placement: None, text: text.clone() });
            self.add_chain(base, below, reads, items_so_far, depth + 1);
        }
    }

    /// The names of the nodes, carriers and body `let`s of its module that the expressions that compute the `let` `read` name, in the
    /// order of their declarations: found once, however many chains end on it. Of an `analog` block they are those of the statements the
    /// `let` depends on: a signal the rest of the block alone reads may have no node in its module (Part II §6 rule 19).
    fn items_read(&mut self, read: &ReadLet, reads: &DesignReads, items_so_far: &mut SeedItems) -> Rc<Vec<String>> {
        let key = (read.holder, read.in_block.unwrap_or(read.computed_by));
        if let Some(found) = items_so_far.items.get(&key) {
            return Rc::clone(found);
        }
        let named = match read.in_block {
            Some(binding) => self.names_a_block_let_reads(read.computed_by, binding),
            None => reads.names.get(&read.computed_by).cloned().unwrap_or_default(),
        };
        let items = named.into_iter().filter_map(|name| {
            let text = self.declaration_name(name);
            let own = self.item_named(read.holder, &text) == Some(name);
            let item = matches!(self.state.design.declaration_data(name).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) || (self.body_let_source(name).is_some() && !self.is_placement_binding(name));
            (own && item).then_some(text)
        });
        let found = Rc::new(items.collect::<Vec<String>>());
        items_so_far.items.insert(key, Rc::clone(&found));
        found
    }

    /// The declarations the statements of the `analog` block `block` that compute its `let` `binding` name.
    fn names_a_block_let_reads(&mut self, block: DeclarationId, binding: DeclarationId) -> BTreeSet<DeclarationId> {
        let design = self.state.design;
        let slice = self.state.structure.blocks.slice_of_let(design, block, binding);
        let mut inside = Vec::new();
        for expression in slice.kept_expressions() {
            BodyWalk::new(design).descendants_depth_first(*expression, &mut inside);
        }
        inside.into_iter().filter_map(|expression| self.state.design.path_declaration(expression)).collect()
    }

    /// The `let` the chain `names` ends on. `None` when it ends on no `let`.
    fn read_let(&self, base: DeclarationId, names: &[ReadName]) -> Option<ReadLet> {
        if let [hops @ .., component, last] = names
            && component.placement.is_none()
            && component.text == crate::pom::Design::ANALOG_COMPONENT
        {
            let holder = self.holder_of_last(base, &names[..names.len() - 1])?;
            if self.item_named(holder, &component.text).is_none() {
                let binding = self.state.design.analog_let_named(holder, &last.text)?;
                return Some(ReadLet { holder, computed_by: self.state.design.analog_let_block(binding)?, in_block: Some(binding), hops: hops.len() });
            }
        }
        let holder = self.holder_of_last(base, names)?;
        let item = self.item_named(holder, &names.last()?.text)?;
        if self.is_placement_binding(item) || self.body_let_source(item).is_none() {
            return None;
        }
        Some(ReadLet { holder, computed_by: self.state.design.declaration_data(item).parent?, in_block: None, hops: names.len() - 1 })
    }

    /// The name `decl` is declared with.
    fn declaration_name(&self, decl: DeclarationId) -> String {
        self.state.design.declaration_data(decl).name.as_ref().map_or_else(String::new, |n| n.text.clone())
    }

    /// The module that holds the item `names` ends on: the one the last hop places, or `base` when the chain has one name.
    fn holder_of_last(&self, base: DeclarationId, names: &[ReadName]) -> Option<DeclarationId> {
        let mut holder = base;
        for name in &names[..names.len() - 1] {
            holder = self.placed_by_root(name.placement?)?;
        }
        Some(holder)
    }

    /// The module whose body holds the `let` binding `binding`.
    fn module_holding(&self, binding: DeclarationId) -> Option<DeclarationId> {
        let mut parent = self.state.design.declaration_data(binding).parent;
        while let Some(decl) = parent {
            if matches!(self.state.design.declaration_data(decl).kind, DeclarationKind::Module(_)) {
                return Some(decl);
            }
            parent = self.state.design.declaration_data(decl).parent;
        }
        None
    }
}
