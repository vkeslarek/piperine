//! The params an evaluation may read: [`Bindings`].

pub(in crate::elaboration) mod nodes;

use std::hash::{Hash, Hasher};
use std::collections::BTreeMap;

use piperine_ir::TypeConstant;

use super::shared_table::SharedTable;
use super::{CompositeKind, ConstTree, InstanceItem, InstanceItems};
use crate::elaboration::structure::structural::ParamPart;
use crate::pom::{BodyExpressionId, DeclarationId, DeclarationKind, Design};
use crate::types::PlacedTerm;

/// What an operand that ran before the expression that reads it is to a fold.
#[derive(Debug, Clone, PartialEq, Hash)]
pub(in crate::elaboration) enum HeldConstant {
    /// A constant.
    Known(TypeConstant),
    /// A text, or another composite value taken apart.
    Composite(ConstTree),
    /// A value the run gives.
    AtRun,
}

/// Which variant of an enum a param holds, where what the variant carries is left to the run (§8.1.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) struct HeldVariant {
    /// The position of the variant among those of the enum.
    pub(in crate::elaboration) position: u32,
    /// How many fields the variant carries.
    pub(in crate::elaboration) fields: usize,
}

impl HeldVariant {
    /// The variant the value `tree` of an enum with fields is; `None` for any other value.
    pub(in crate::elaboration) fn of(tree: &ConstTree) -> Option<HeldVariant> {
        match tree {
            ConstTree::Composite { kind: CompositeKind::Variant(position), parts } => Some(HeldVariant { position: *position, fields: parts.len() }),
            _ => None,
        }
    }
}

/// The value of a length read through an instance of the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::elaboration) enum PlacedLength {
    /// The one value it has.
    One(i128),
    /// The instances the read names, those of a generation, have different ones.
    Several,
}

/// The value of each length a body reads through an instance it places.
pub(in crate::elaboration) type PlacedLengths = BTreeMap<PlacedTerm, PlacedLength>;

/// The bound value of each param declaration an evaluation may read. A copy shares what it holds (`shared_table.rs`), so a step that
/// adds a name to a copy costs that name, however many are bound.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bindings {
    pub(super) values: SharedTable<DeclarationId, TypeConstant>,
    /// The value of each composite param, taken apart: a `Constant::Aggregate` is an entry of the
    /// IR's arena, which this evaluator cannot read, so it reads the tree.
    pub(super) trees: SharedTable<DeclarationId, ConstTree>,
    /// The params of which the variant alone is known (`structure/initial_params.rs`): no fold reads the value of one here.
    variants: SharedTable<DeclarationId, HeldVariant>,
    /// What each operand that ran already is (`value/operand_exits.rs`): it is not evaluated again.
    held: SharedTable<BodyExpressionId, HeldConstant>,
    /// The params bound for the initial values of the body alone (`structure/initial_params.rs`), each with its constant and, for a
    /// composite, its tree: no other fold reads one, since a host writes it during a run.
    initial: SharedTable<DeclarationId, (TypeConstant, Option<ConstTree>)>,
    /// The lengths read through the instances of the body (`structure/reach/placed_lengths.rs`).
    /// Every binding of the body has them, so the copies share one table.
    placed: std::rc::Rc<PlacedLengths>,
    /// The items read of the instances of the body (`structure/reach/instance_items.rs`), shared as the lengths are.
    instance_items: std::rc::Rc<InstanceItems>,
}

impl Bindings {
    /// No param bound: the bindings of a `const` item.
    pub fn new() -> Self {
        Bindings::default()
    }

    /// Binds a param to a constant for subsequent evaluation, replacing its previous value.
    pub fn bind(&mut self, param: DeclarationId, value: TypeConstant) {
        self.values.insert(param, value);
    }

    /// Binds which variant the param `param` holds, and nothing of what the variant carries.
    pub(in crate::elaboration) fn bind_variant(&mut self, param: DeclarationId, held: HeldVariant) {
        self.variants.insert(param, held);
    }

    /// Which variant the param `param` holds, when that alone is known of it.
    pub(in crate::elaboration) fn variant(&self, param: DeclarationId) -> Option<HeldVariant> {
        self.variants.get(param).copied()
    }

    /// Whether a read of the part `part` of the param `param` is known.
    pub(in crate::elaboration) fn knows(&self, param: DeclarationId, part: ParamPart) -> bool {
        self.get(param).is_some() || (part == ParamPart::Variant && self.variants.get(param).is_some())
    }

    /// Binds a composite param to its constant of the IR's arena and to `tree`, the same value
    /// taken apart for the evaluator.
    pub fn bind_composite(&mut self, param: DeclarationId, value: TypeConstant, tree: ConstTree) {
        self.values.insert(param, value);
        self.trees.insert(param, tree);
    }

    /// Binds the param `param` to `value`, with its `tree` when it is a composite, for the folds of initial values alone.
    pub(in crate::elaboration) fn bind_initial(&mut self, param: DeclarationId, value: TypeConstant, tree: Option<ConstTree>) {
        self.initial.insert(param, (value, tree));
    }

    /// The bindings an initial value folds over: these, with the params bound for the initial values alone.
    pub(in crate::elaboration) fn for_initial_values(&self) -> Bindings {
        let mut bindings = self.clone();
        bindings.initial = SharedTable::default();
        for (param, (value, tree)) in self.initial.iter() {
            match tree {
                Some(tree) => bindings.bind_composite(param, *value, tree.clone()),
                None => bindings.bind(param, *value),
            }
        }
        bindings
    }

    /// The constant bound to the key param `param` of a body, whether every fold reads it or those of initial values alone.
    pub(in crate::elaboration) fn key_value(&self, param: DeclarationId) -> Option<TypeConstant> {
        self.get(param).or_else(|| self.initial.get(param).map(|(value, _)| *value))
    }

    /// Whether every fold reads from `self` what it reads from `other`. A composite param is read by its tree, so the two may
    /// hold it at entries of their own in the IR's arena: each instance that binds a composite value makes one.
    pub(in crate::elaboration) fn reads_as(&self, other: &Bindings) -> bool {
        self.trees == other.trees
            && self.values.iter().map(|(name, value)| (name, Self::read_of(*value, self.trees.get(name).is_some()))).eq(other.values.iter().map(|(name, value)| (name, Self::read_of(*value, other.trees.get(name).is_some()))))
            && self.initial.iter().map(|(name, (value, tree))| (name, Self::read_of(*value, tree.is_some()), tree)).eq(other.initial.iter().map(|(name, (value, tree))| (name, Self::read_of(*value, tree.is_some()), tree)))
            && self.variants == other.variants
            && self.held == other.held
            && self.placed == other.placed
            && self.instance_items == other.instance_items
    }

    /// Whether `self` and `other` are the very same tables, known without reading one.
    pub(in crate::elaboration) fn is(&self, other: &Bindings) -> bool {
        self.values.is(&other.values)
            && self.trees.is(&other.trees)
            && self.initial.is(&other.initial)
            && self.held.is(&other.held)
            && std::rc::Rc::ptr_eq(&self.placed, &other.placed)
            && std::rc::Rc::ptr_eq(&self.instance_items, &other.instance_items)
    }

    /// Hashes what [`Self::reads_as`] compares, so bindings that read the same hash the same. The tables read of instances are
    /// left to the comparison: every binding of a body has them.
    pub(in crate::elaboration) fn hash_as_read<H: Hasher>(&self, state: &mut H) {
        for (name, value) in self.values.iter() {
            (name, Self::read_of(*value, self.trees.get(name).is_some())).hash(state);
        }
        for (name, tree) in self.trees.iter() {
            (name, tree).hash(state);
        }
        for (name, (value, tree)) in self.initial.iter() {
            (name, Self::read_of(*value, tree.is_some()), tree).hash(state);
        }
        for (name, held) in self.held.iter() {
            (name, held).hash(state);
        }
    }

    /// The constant a fold reads of a param bound to `value`: none where it is an entry of the arena and the param has a tree.
    fn read_of(value: TypeConstant, has_tree: bool) -> Option<TypeConstant> {
        (!has_tree || !matches!(value, TypeConstant::Aggregate(_))).then_some(value)
    }

    /// Whether `self` and `other` bind for a module-body `let` what one instance binds: equal in everything but the names the
    /// loops and patterns of a behavior bind, which no `let` of the module reads.
    pub(in crate::elaboration) fn binds_the_instance_of(&self, other: &Bindings, design: &Design) -> bool {
        let of_instance = |name: &DeclarationId| !matches!(design.declaration_data(*name).kind, DeclarationKind::Binding(_));
        self.values.iter().filter(|(name, _)| of_instance(name)).eq(other.values.iter().filter(|(name, _)| of_instance(name)))
            && self.trees.iter().filter(|(name, _)| of_instance(name)).eq(other.trees.iter().filter(|(name, _)| of_instance(name)))
            && self.initial.iter().filter(|(name, _)| of_instance(name)).eq(other.initial.iter().filter(|(name, _)| of_instance(name)))
            && self.variants == other.variants
            && self.held == other.held
            && self.placed == other.placed
            && self.instance_items == other.instance_items
    }

    /// Each name bound, with its constant.
    pub(in crate::elaboration) fn constants(&self) -> impl Iterator<Item = (DeclarationId, TypeConstant)> + '_ {
        self.values.iter().map(|(name, value)| (name, *value))
    }

    /// The integer value of each param bound to one, by param.
    pub fn integers(&self) -> Vec<(DeclarationId, i128)> {
        self.values.iter().filter_map(|(param, value)| match value {
            TypeConstant::Integer(number) => Some((param, *number)),
            _ => None,
        }).collect()
    }

    /// The params whose value any evaluator reads: a number of up to 64 bits, a `bool`, and a composite of such values. A wider integer, a text and a
    /// function are entries of the evaluator that folded them, which another would misread.
    pub(crate) fn self_contained(&self) -> Bindings {
        let mut contained = Bindings::new();
        for (param, value) in self.values.iter() {
            match (value, self.trees.get(param)) {
                (_, Some(tree)) if tree.is_self_contained() => contained.bind_composite(param, *value, tree.clone()),
                (value, None) if ConstTree::Scalar(*value).is_self_contained() => contained.bind(param, *value),
                _ => {}
            }
        }
        contained.variants = self.variants.clone();
        contained
    }

    /// The value of the composite param `param`, taken apart.
    pub fn tree(&self, param: DeclarationId) -> Option<&ConstTree> {
        self.trees.get(param)
    }

    /// Whether some param is bound to its variant alone.
    pub(in crate::elaboration) fn holds_variants(&self) -> bool {
        !self.variants.is_empty()
    }

    /// Whether no param is bound and no operand held.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.held.is_empty() && self.variants.is_empty()
    }

    /// The constant bound to a param, or `None` when it is unbound.
    pub fn get(&self, param: DeclarationId) -> Option<TypeConstant> {
        self.values.get(param).copied()
    }

    /// These bindings with those of `other` added: `other` wins where both bind a name.
    pub(in crate::elaboration) fn overlaid(&self, other: &Bindings) -> Bindings {
        let mut merged = self.clone();
        merged.values.extend(&other.values);
        merged.trees.extend(&other.trees);
        merged.held.extend(&other.held);
        merged.initial.extend(&other.initial);
        merged.variants.extend(&other.variants);
        if merged.placed.is_empty() {
            merged.placed = std::rc::Rc::clone(&other.placed);
        } else if !other.placed.is_empty() && !std::rc::Rc::ptr_eq(&merged.placed, &other.placed) {
            std::rc::Rc::make_mut(&mut merged.placed).extend(other.placed.iter().map(|(placed, length)| (placed.clone(), *length)));
        }
        merged.share_instance_items(&other.instance_items);
        merged
    }

    /// These bindings with the items `reader` reads of the instances it places.
    pub(in crate::elaboration) fn reading_the_instances_of(mut self, reader: &Bindings) -> Bindings {
        self.share_instance_items(&reader.instance_items);
        self
    }

    /// Adds `items` to those read of instances.
    fn share_instance_items(&mut self, items: &std::rc::Rc<InstanceItems>) {
        if self.instance_items.is_empty() {
            self.instance_items = std::rc::Rc::clone(items);
        } else if !items.is_empty() && !std::rc::Rc::ptr_eq(&self.instance_items, items) {
            std::rc::Rc::make_mut(&mut self.instance_items).extend(items.iter().map(|(read, item)| (*read, item.clone())));
        }
    }

    /// The read `read` of an item of an instance is `item`.
    pub(in crate::elaboration) fn hold_instance_item(&mut self, read: BodyExpressionId, item: InstanceItem) {
        std::rc::Rc::make_mut(&mut self.instance_items).insert(read, item);
    }

    /// Nothing is known of the read `read` of an item of an instance.
    pub(in crate::elaboration) fn forget_instance_item(&mut self, read: BodyExpressionId) {
        std::rc::Rc::make_mut(&mut self.instance_items).remove(&read);
    }

    /// What the read `read` of an item of an instance is, when the body knows it.
    pub(in crate::elaboration) fn instance_item(&self, read: BodyExpressionId) -> Option<&InstanceItem> {
        self.instance_items.get(&read)
    }

    /// Each length of `lengths`, read through an instance, has the value it gives.
    pub(in crate::elaboration) fn hold_placed(&mut self, lengths: PlacedLengths) {
        std::rc::Rc::make_mut(&mut self.placed).extend(lengths);
    }

    /// The value of the length `placed`, read through an instance, when the body knows it.
    pub(in crate::elaboration) fn placed(&self, placed: &PlacedTerm) -> Option<PlacedLength> {
        self.placed.get(placed).copied()
    }

    /// The operand `operand` ran and is `constant`.
    pub(in crate::elaboration) fn hold(&mut self, operand: BodyExpressionId, constant: HeldConstant) {
        self.held.insert(operand, constant);
    }

    /// What the operand `operand` is, when it ran already.
    pub(in crate::elaboration) fn held(&self, operand: BodyExpressionId) -> Option<&HeldConstant> {
        self.held.get(operand)
    }

    /// Forgets each operand `runs_again` says of.
    pub(in crate::elaboration) fn forget_held(&mut self, runs_again: impl Fn(BodyExpressionId) -> bool) {
        let forgotten: Vec<BodyExpressionId> = self.held.iter().map(|(operand, _)| operand).filter(|operand| runs_again(*operand)).collect();
        for operand in forgotten {
            self.held.remove(operand);
        }
    }

    /// Forgets the value of `decl`; the value it had, if any.
    pub(crate) fn unbind(&mut self, decl: DeclarationId) -> Option<TypeConstant> {
        self.trees.remove(decl);
        self.variants.remove(decl);
        self.values.remove(decl)
    }
}
