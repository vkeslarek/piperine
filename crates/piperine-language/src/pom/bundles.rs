//! The carriers and nodes a bundle port or signal stands for (spec part II §7 rule 14: a bundle has no
//! semantics of its own, it is its fields). The POM keeps the bundle as written; this side table, filled
//! by the stage `resolve::leaves`, names the declaration each field of it becomes, so the checker and the
//! elaborator type and place every field like a port or a signal of its own. A leaf is a `Port` or `Signal`
//! declaration of the arena that is **no child** of its module: `children` stays the authored list and
//! reflection never shows a leaf.

use serde::{Deserialize, Serialize};

use super::body::{BodyExpressionKind, BodyTypeKind, GenericArgumentNode};
use super::declaration::{DeclarationKind, Direction};
use super::Design;
use super::ids::{DeclarationId, BodyExpressionId, BodyTypeId};
use super::resolution::PomResolution;

/// The way one module sees a bundle (§7, the use table).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BundleView {
    /// `tx: Stream`: drives the `out` fields, reads the `in` fields.
    Producer,
    /// `rx: flip Stream`: every direction of a one-driver field reversed.
    Consumer,
    /// `in s: Stream`: every one-driver field an input.
    Observer,
}

impl BundleView {
    /// The view of a port written `dir name: ty` (§7 rules 3 to 5): `in` an observer, `flip` a consumer, else a producer.
    pub(crate) fn of_port(design: &Design, dir: Option<Direction>, ty: BodyTypeId) -> BundleView {
        match (dir, &design.type_node(ty).kind) {
            (Some(Direction::In), _) => BundleView::Observer,
            (_, BodyTypeKind::Flip(_)) => BundleView::Consumer,
            _ => BundleView::Producer,
        }
    }

    /// The view with the article a message needs.
    pub fn article(self) -> &'static str {
        match self {
            BundleView::Producer => "a producer",
            BundleView::Consumer => "a consumer (`flip`)",
            BundleView::Observer => "an observer (`in`)",
        }
    }

    /// The view of a field written `flip T`, or of the type of a port written `flip`: producer and consumer swap,
    /// an observer stays one (§7 rule 5).
    pub fn flipped(self) -> BundleView {
        match self {
            BundleView::Producer => BundleView::Consumer,
            BundleView::Consumer => BundleView::Producer,
            BundleView::Observer => BundleView::Observer,
        }
    }

    /// The direction a field written with `written` has under this view (§7 rules 3 to 6): a field without
    /// direction has none in any view.
    pub fn field_direction(self, written: Option<Direction>) -> Option<Direction> {
        let written = written?;
        match self {
            BundleView::Producer => Some(written),
            BundleView::Consumer => Some(if written == Direction::Out { Direction::In } else { Direction::Out }),
            BundleView::Observer => Some(Direction::In),
        }
    }
}

/// One field of a bundle port or signal, as a declaration of the arena.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct BundleLeaf {
    /// The port or signal declaration standing for the field.
    pub(crate) declaration: DeclarationId,
    /// The field of the `struct` it stands for.
    pub(crate) field: DeclarationId,
    /// The field's path under the bundle: `valid`, `inner.x`.
    pub(crate) path: String,
    /// Whether the field is a nested bundle (a group of leaves) and not a carrier or a node itself.
    pub(crate) nested: bool,
    /// What each generic parameter the initial value of the field may read is given: those of the `struct` that declares the field,
    /// after those of the ones around it, whose arguments it may be written over. Empty for a field with no initial value.
    pub(crate) arguments: Vec<(DeclarationId, GenericArgumentNode)>,
}

/// The leaves of every bundle port and signal of a design, in declaration order of the owners.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct BundleLeaves {
    /// The leaves each bundle owner has, depth first, a nested bundle before its own fields.
    pub(super) of_owner: std::collections::BTreeMap<DeclarationId, Vec<BundleLeaf>>,
    /// The bundle port or signal each leaf belongs to.
    pub(super) owner_of: std::collections::BTreeMap<DeclarationId, DeclarationId>,
    /// The number of element levels of each owner: 0 for a bundle, 1 for `[Lane; N]`, 2 for `[[Lane; 2]; 3]`. Each leaf of
    /// such an owner is the array of its field with those levels outermost (struct of arrays).
    pub(super) element_levels: std::collections::BTreeMap<DeclarationId, usize>,
}

/// What a chain of fields and indexes (`tx.valid`, `rx[k].valid`, `lanes[1]`) names of a bundle port or signal: a leaf, a
/// nested group or the bundle itself, and the indexes of the element of an array of bundles it is in, outermost first (empty
/// for a single bundle). `tx[k].a` is the leaf `tx.a` at the element `[k]`: the element `k` of that array of carriers.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BundlePlace {
    /// The leaf, the group or the bundle port or signal itself.
    pub(crate) declaration: DeclarationId,
    /// The element indexes, one per element level the chain names.
    pub(crate) elements: Vec<BodyExpressionId>,
    /// The generation `for`s around the bundle that the name is written inside: the iteration being elaborated fixes that many
    /// outer levels of the array a generated bundle is, so no index of the chain names them (§8.2.23).
    pub(crate) inside: usize,
}

/// How a person reads the name of one element of a port or signal: the subscript goes between `before` and `after`. An array
/// of carriers is `x` and the subscript (`x[2]`); a field of an array of bundles puts the element before the field
/// (`lanes[1].a`), the name the source writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ElementNaming {
    /// What comes before the subscript.
    before: String,
    /// What comes after it.
    after: String,
}

impl ElementNaming {
    /// The name of the element (or the run of elements) `subscript` names (`[1]`, `[0..2]`, `[1][0]`; empty for the whole).
    pub(crate) fn name(&self, subscript: &str) -> String {
        format!("{}{subscript}{}", self.before, self.after)
    }
}

/// One step of a chain from its root name outward.
enum ChainStep {
    /// `.name`.
    Field(String),
    /// `[index]`.
    Index(BodyExpressionId),
}

/// What a place is of the place it is a part of ([`Design::place_part`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PlacePart {
    /// The element `index` of `whole`.
    Element {
        /// The place the element is of.
        whole: BodyExpressionId,
        /// The index written.
        index: BodyExpressionId,
    },
    /// The field `name` of the value `whole` holds.
    Field {
        /// The place the field is of.
        whole: BodyExpressionId,
        /// The name of the field.
        name: String,
    },
    /// A part of no other place: the root a place starts at. Of a field of an array of bundles (`rx[k].valid`) the root is the
    /// array its leaf is, and `elements` are the indexes of that array the field names, outermost first.
    Whole {
        /// The indexes the root itself names.
        elements: Vec<BodyExpressionId>,
    },
}

impl Design {
    /// Records the leaves of the bundle port or signal `owner`, an array of bundles of `levels` element levels.
    pub(super) fn add_bundle_leaves(&mut self, owner: DeclarationId, leaves: Vec<BundleLeaf>, levels: usize) {
        for leaf in &leaves {
            self.bundle_leaves.owner_of.insert(leaf.declaration, owner);
        }
        self.bundle_leaves.of_owner.insert(owner, leaves);
        self.bundle_leaves.element_levels.insert(owner, levels);
    }

    /// The leaves of the bundle port or signal `owner`; empty for any other declaration.
    pub(crate) fn bundle_leaves(&self, owner: DeclarationId) -> &[BundleLeaf] {
        self.bundle_leaves.of_owner.get(&owner).map_or(&[], Vec::as_slice)
    }

    /// The bundle port or signal `leaf` is a field of, when it is a leaf.
    pub(crate) fn leaf_owner(&self, leaf: DeclarationId) -> Option<DeclarationId> {
        self.bundle_leaves.owner_of.get(&leaf).copied()
    }

    /// What the initial value of `leaf` reads each generic parameter of its bundle as ([`BundleLeaf::arguments`]); empty for any other
    /// declaration.
    pub(crate) fn leaf_arguments(&self, leaf: DeclarationId) -> &[(DeclarationId, GenericArgumentNode)] {
        let leaves = self.leaf_owner(leaf).map_or(&[][..], |owner| self.bundle_leaves(owner));
        leaves.iter().find(|held| held.declaration == leaf).map_or(&[], |held| held.arguments.as_slice())
    }

    /// The field of a `struct` the leaf `leaf` stands for; `None` for any other declaration.
    pub(crate) fn field_of_leaf(&self, leaf: DeclarationId) -> Option<DeclarationId> {
        let owner = self.leaf_owner(leaf)?;
        self.bundle_leaves(owner).iter().find(|held| held.declaration == leaf).map(|held| held.field)
    }

    /// The number of element levels of the bundle port or signal `decl` is, or is a leaf of: 0 for a single bundle and for any
    /// declaration that is no bundle.
    pub(crate) fn element_levels(&self, decl: DeclarationId) -> usize {
        let owner = self.leaf_owner(decl).unwrap_or(decl);
        self.bundle_leaves.element_levels.get(&owner).copied().unwrap_or(0)
    }

    /// The declaration `decl` of a bundle as the name written at `expr` stands for it: whole, in the iteration of the generation
    /// `for`s around it that `expr` is inside.
    pub(crate) fn bundle_named_at(&self, decl: DeclarationId, expr: BodyExpressionId) -> BundlePlace {
        let mut around = Vec::new();
        let mut at = Some(self.expression_node(expr).owner);
        while let Some(current) = at {
            around.push(current);
            at = self.declaration_data(current).parent;
        }
        let inside = self.generation_loops(decl).iter().take_while(|generation| around.contains(generation)).count();
        BundlePlace { declaration: decl, elements: Vec::new(), inside }
    }

    /// The number of array levels of `place` that no index names: those of the generation `for`s around the bundle that its name is
    /// outside of, then its element levels, less the indexes written.
    pub(crate) fn open_levels(&self, place: &BundlePlace) -> usize {
        let levels = self.generation_loops(place.declaration).len() - place.inside + self.element_levels(place.declaration);
        levels.saturating_sub(place.elements.len())
    }

    /// How the elements of the port or signal `decl` are named: a leaf whose levels are all element levels of its array of
    /// bundles (`lanes.a: [Bit; 3]`) puts the subscript after the owner (`lanes[1].a`); any other declaration after its name
    /// (an array field of an array of bundles keeps its flat subscript: `tx.bits[5]`).
    pub(crate) fn element_naming(&self, decl: DeclarationId) -> ElementNaming {
        let name = self.declaration_data(decl).name.as_ref().map_or("", |name| name.text.as_str()).to_string();
        let plain = ElementNaming { before: name, after: String::new() };
        let Some(owner) = self.leaf_owner(decl) else { return plain };
        let levels = self.element_levels(owner);
        if levels == 0 || self.array_levels_of(decl) != levels {
            return plain;
        }
        let owner_name = self.declaration_data(owner).name.as_ref().map_or("", |name| name.text.as_str()).to_string();
        let path = self.bundle_leaves(owner).iter().find(|leaf| leaf.declaration == decl).map_or(String::new(), |leaf| leaf.path.clone());
        ElementNaming { before: owner_name, after: format!(".{path}") }
    }

    /// The number of array levels the type of the port or signal `decl` is written with.
    fn array_levels_of(&self, decl: DeclarationId) -> usize {
        let ty = match &self.declaration_data(decl).kind {
            DeclarationKind::Port(port) => port.value_type,
            DeclarationKind::Signal(signal) => signal.value_type,
            _ => return 0,
        };
        let mut levels = 0;
        let mut at = ty;
        while let BodyTypeKind::Array { element: elem, .. } = &self.type_node(at).kind {
            levels += 1;
            at = *elem;
        }
        levels
    }

    /// The leaf of the bundle `owner` at `path` (`valid`, `inner.x`).
    pub(crate) fn leaf_at(&self, owner: DeclarationId, path: &str) -> Option<DeclarationId> {
        self.bundle_leaves(owner).iter().find(|leaf| leaf.path == path).map(|leaf| leaf.declaration)
    }

    /// The leaf at `relative` under `bundle`, a bundle port or signal or a nested group of one (`inner.x` under `tx`, `x` under
    /// the group `tx.inner`).
    pub(crate) fn leaf_under(&self, bundle: DeclarationId, relative: &str) -> Option<DeclarationId> {
        if self.is_bundle_owner(bundle) {
            return self.leaf_at(bundle, relative);
        }
        let owner = self.leaf_owner(bundle)?;
        let group = self.bundle_leaves(owner).iter().find(|leaf| leaf.declaration == bundle)?;
        self.leaf_at(owner, &format!("{}.{relative}", group.path))
    }

    /// The ports and signals of `module` the checker and the elaborator type and place: its children, each bundle
    /// port or signal followed by the carriers and nodes it stands for (the groups of nested bundles are no carrier
    /// and no node, so they are left out).
    pub(crate) fn module_items(&self, items: &[DeclarationId]) -> Vec<DeclarationId> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            out.push(*item);
            out.extend(self.bundle_leaves(*item).iter().filter(|leaf| !leaf.nested).map(|leaf| leaf.declaration));
        }
        out
    }

    /// Whether `decl` is the port or signal of a bundle owner: a bundle port or signal.
    pub(crate) fn is_bundle_owner(&self, decl: DeclarationId) -> bool {
        self.bundle_leaves.of_owner.contains_key(&decl)
    }

    /// Whether `decl` is the group a nested bundle field stands for: no carrier and no node of its own.
    pub(crate) fn is_bundle_group(&self, decl: DeclarationId) -> bool {
        self.leaf_owner(decl).is_some_and(|owner| self.bundle_leaves(owner).iter().any(|leaf| leaf.declaration == decl && leaf.nested))
    }

    /// The leaf the field access `expr` stands for (`tx.valid`, `tx.inner.x`, `rx[k].valid`): the declaration of the field of the
    /// bundle port or signal its chain starts at. The expression's own resolution stays the struct's field, as written; `None`
    /// when `expr` is no field of a bundle port or signal (a field of a handle, of a value, of an instance). The element of an
    /// array of bundles the chain names is [`Design::bundle_place`]'s.
    pub(crate) fn bundle_field(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        self.bundle_place(expr).map(|place| place.declaration).filter(|decl| self.leaf_owner(*decl).is_some())
    }

    /// What the chain `expr` names of a bundle port or signal of the module: a leaf, a group or the bundle (an element of an
    /// array of bundles, `lanes[1]`), with its element indexes.
    pub(crate) fn bundle_place(&self, expr: BodyExpressionId) -> Option<BundlePlace> {
        self.bundle_place_through(expr, self.bundle_named_at(self.bundle_chain_root(expr)?, expr))
    }

    /// What `place`, written without parentheses around it, is of the place it is a part of. A carrier is no part of another: a
    /// field of a bundle port or signal is the carrier its leaf stands for, and so is a port or a signal of an instance.
    pub(crate) fn place_part(&self, place: BodyExpressionId) -> PlacePart {
        match &self.expression_node(place).kind {
            BodyExpressionKind::Index { expression, index } => PlacePart::Element { whole: *expression, index: *index },
            BodyExpressionKind::Field { .. } if let Some(leaf) = self.bundle_place(place).filter(|leaf| self.leaf_owner(leaf.declaration).is_some()) => PlacePart::Whole { elements: leaf.elements },
            BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } if matches!(self.declaration_data(*item).kind, DeclarationKind::Port(_) | DeclarationKind::Signal(_)) => PlacePart::Whole { elements: Vec::new() },
            BodyExpressionKind::Field { expression, name, .. } => PlacePart::Field { whole: *expression, name: name.text.clone() },
            _ => PlacePart::Whole { elements: Vec::new() },
        }
    }

    /// Whether the chain of fields and indexes `expr` goes through an index that is a range (`b[1..3]`, `b[1..3][0]`): it names a
    /// value then, and no place (§1.5.9).
    pub(crate) fn goes_through_a_range(&self, expr: BodyExpressionId) -> bool {
        match &self.expression_node(expr).kind {
            BodyExpressionKind::Parenthesized(inner) => self.goes_through_a_range(*inner),
            BodyExpressionKind::Field { expression: whole, .. } => self.goes_through_a_range(*whole),
            BodyExpressionKind::Index { expression: whole, index } => matches!(self.expression_node(*index).kind, BodyExpressionKind::Range { .. }) || self.goes_through_a_range(*whole),
            _ => false,
        }
    }

    /// What the chain of fields and indexes `expr` starts at (`rx` of `rx[k].valid`, the call of `pick(a, b).valid`), through
    /// parentheses: `expr` itself when it is no chain.
    pub(crate) fn bundle_chain_start(&self, expr: BodyExpressionId) -> BodyExpressionId {
        let mut at = expr;
        loop {
            match &self.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = *inner,
                BodyExpressionKind::Field { expression: receiver, .. } => at = *receiver,
                BodyExpressionKind::Index { expression: base, .. } => at = *base,
                _ => return at,
            }
        }
    }

    /// The name a chain of fields and indexes (`rx[k].valid`) starts at, through parentheses: `None` when it starts at
    /// anything else than a name.
    pub(crate) fn bundle_chain_root(&self, expr: BodyExpressionId) -> Option<DeclarationId> {
        let BodyExpressionKind::Path(root) = &self.expression_node(self.bundle_chain_start(expr)).kind else { return None };
        match self.path_node(*root).segments.last().map(|segment| segment.resolution) {
            Some(PomResolution::Declaration(named)) => Some(named),
            _ => None,
        }
    }

    /// Whether the `struct` `declaration` is a bundle.
    pub(crate) fn is_bundle_struct(&self, declaration: DeclarationId) -> bool {
        matches!(&self.declaration_data(declaration).kind, DeclarationKind::Struct(data) if data.bundle == Some(true))
    }

    /// [`Design::bundle_place`] where what the chain starts at stands for the bundle port, signal or group `start` (a handle `self`
    /// an inlined function was given is the place the call named, a call the place it gives,
    /// `elaboration/structure/bundle_references.rs`). Each index of the chain before its first field names an element of an array
    /// of bundles, one per element level; the fields then need every level named (`tx.a` of `tx: [Lane; N]` names no field), and
    /// an index after a field is the field's own, which the caller reads (`None` here).
    pub(crate) fn bundle_place_through(&self, expr: BodyExpressionId, start: BundlePlace) -> Option<BundlePlace> {
        let mut steps = Vec::new();
        let mut at = expr;
        loop {
            match &self.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) if !steps.is_empty() => at = *inner,
                BodyExpressionKind::Field { expression: receiver, name, .. } => {
                    steps.push(ChainStep::Field(name.text.clone()));
                    at = *receiver;
                }
                BodyExpressionKind::Index { expression: base, index } => {
                    steps.push(ChainStep::Index(*index));
                    at = *base;
                }
                _ if !steps.is_empty() => {
                    steps.reverse();
                    return self.walk_chain(start, steps);
                }
                _ => return None,
            }
        }
    }

    /// What the chain `expr` names of a `pub` bundle port or signal of a placed child (`c.bus.valid`, `c.lanes[1].a`, §8.2.8), with
    /// the field access that names the bundle itself (`c.bus`): a leaf or a group, and its element indexes. `None` for any other
    /// expression.
    pub(crate) fn child_bundle_place(&self, expr: BodyExpressionId) -> Option<(BodyExpressionId, BundlePlace)> {
        let mut steps = Vec::new();
        let mut at = expr;
        loop {
            match &self.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = *inner,
                BodyExpressionKind::Field { resolution: PomResolution::Declaration(item), .. } if !steps.is_empty() && self.is_bundle_owner(*item) => {
                    steps.reverse();
                    return self.walk_chain(BundlePlace { declaration: *item, elements: Vec::new(), inside: 0 }, steps).map(|place| (at, place));
                }
                BodyExpressionKind::Field { expression: receiver, name, .. } => {
                    steps.push(ChainStep::Field(name.text.clone()));
                    at = *receiver;
                }
                BodyExpressionKind::Index { expression: base, index } => {
                    steps.push(ChainStep::Index(*index));
                    at = *base;
                }
                _ => return None,
            }
        }
    }

    /// The place the steps of a chain reach from `start`, a bundle port, signal or group (`None` for any other start).
    fn walk_chain(&self, start: BundlePlace, steps: Vec<ChainStep>) -> Option<BundlePlace> {
        if !self.is_bundle_owner(start.declaration) && !self.is_bundle_group(start.declaration) {
            return None;
        }
        let levels = start.elements.len() + self.open_levels(&start);
        let (mut elements, inside) = (start.elements, start.inside);
        let mut fields: Vec<String> = Vec::new();
        for step in steps {
            match step {
                ChainStep::Index(index) if fields.is_empty() && elements.len() < levels => elements.push(index),
                ChainStep::Index(_) => return None,
                ChainStep::Field(name) => fields.push(name),
            }
        }
        if fields.is_empty() {
            return Some(BundlePlace { declaration: start.declaration, elements, inside });
        }
        if elements.len() != levels {
            return None;
        }
        let decl = self.leaf_under(start.declaration, &fields.join("."))?;
        Some(BundlePlace { declaration: decl, elements, inside })
    }

    /// The `struct` a bundle type names, through `flip` (`Stream<u8>`, `flip Stream`): `None` for any other type.
    pub(crate) fn bundle_struct_of_type(&self, ty: BodyTypeId) -> Option<DeclarationId> {
        let mut at = ty;
        while let BodyTypeKind::Flip(inner) = &self.type_node(at).kind {
            at = *inner;
        }
        let BodyTypeKind::Path(path) = &self.type_node(at).kind else { return None };
        match self.path_node(*path).segments.last().map(|segment| segment.resolution) {
            Some(PomResolution::Declaration(decl)) if matches!(&self.declaration_data(decl).kind, DeclarationKind::Struct(s) if s.bundle == Some(true)) => Some(decl),
            _ => None,
        }
    }

    /// The direction the field at `path` (`valid`, `inner.x`) of the bundle `struct` `bundle` has under `view`, a nested bundle field
    /// written `flip` reversing the view below it (§7 rules 3 to 5); `None` for a field with no direction, or that is not there.
    pub(crate) fn direction_at(&self, bundle: DeclarationId, view: BundleView, path: &str) -> Option<Direction> {
        let (head, rest) = match path.split_once('.') {
            Some((head, rest)) => (head, Some(rest)),
            None => (path, None),
        };
        let field = self.declaration_data(bundle).children.iter().copied().find(|child| self.declaration_data(*child).name.as_ref().is_some_and(|name| name.text == head))?;
        let DeclarationKind::Field(data) = &self.declaration_data(field).kind else { return None };
        match rest {
            None => view.field_direction(data.direction),
            Some(rest) => {
                let inner = if matches!(self.type_node(data.value_type).kind, BodyTypeKind::Flip(_)) { view.flipped() } else { view };
                self.direction_at(self.bundle_struct_of_type(data.value_type)?, inner, rest)
            }
        }
    }

    /// The field the bundle leaf `leaf` stands for, as its `struct` writes it: the field's name and the direction written before it
    /// (`in` for `rx.ready` of a `flip Pipe` whose `struct` writes `in ready`, whatever the view makes it). `None` for a declaration
    /// that is no leaf.
    pub(crate) fn leaf_field(&self, leaf: DeclarationId) -> Option<(String, Option<Direction>)> {
        let owner = self.leaf_owner(leaf)?;
        let path = self.bundle_leaves(owner).iter().find(|planned| planned.declaration == leaf)?.path.clone();
        let mut ty = match &self.declaration_data(owner).kind {
            DeclarationKind::Port(port) => port.value_type,
            DeclarationKind::Signal(signal) => signal.value_type,
            _ => return None,
        };
        while let BodyTypeKind::Array { element: elem, .. } = &self.type_node(ty).kind {
            ty = *elem;
        }
        let bundle = self.bundle_struct_of_type(ty)?;
        let name = path.rsplit('.').next().unwrap_or(&path).to_string();
        Some((name, self.direction_at(bundle, BundleView::Producer, &path)))
    }

    /// Whether `expr` is the receiver of a field access (`d` of `d.p`).
    pub(crate) fn is_field_base(&self, expr: BodyExpressionId) -> bool {
        let parent = self.expression_parent.get(expr.index()).copied().flatten();
        parent.is_some_and(|parent| matches!(&self.expression_node(parent).kind, BodyExpressionKind::Field { expression: base, .. } if *base == expr))
    }

    /// Whether `expr` is the receiver of a method call (`rx` of `rx.beat(clk)`).
    pub(crate) fn is_method_receiver(&self, expr: BodyExpressionId) -> bool {
        let parent = self.expression_parent.get(expr.index()).copied().flatten();
        parent.is_some_and(|parent| matches!(&self.expression_node(parent).kind, BodyExpressionKind::MethodCall { receiver: recv, .. } if *recv == expr))
    }

    /// The bundle port, signal, nested group or element of an array of bundles `expr` names (`s`, `o.inner`, `lanes[1]`), through
    /// parentheses: what a connection passes.
    pub(crate) fn bundle_named(&self, expr: BodyExpressionId) -> Option<BundlePlace> {
        let expr = self.inside_parentheses(expr);
        match &self.expression_node(expr).kind {
            BodyExpressionKind::Path(path) => match self.path_node(*path).segments.last().map(|s| s.resolution) {
                Some(PomResolution::Declaration(decl)) if self.is_bundle_owner(decl) => Some(self.bundle_named_at(decl, expr)),
                _ => None,
            },
            BodyExpressionKind::Field { .. } | BodyExpressionKind::Index { .. } => self.bundle_place(expr).filter(|place| self.is_bundle_owner(place.declaration) || self.is_bundle_group(place.declaration)),
            _ => None,
        }
    }
}
