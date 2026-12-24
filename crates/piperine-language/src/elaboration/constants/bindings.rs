//! The params an evaluation may read: [`Bindings`].

use std::collections::BTreeMap;

use piperine_ir::TypeConstant;

use super::ConstTree;
use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::PlacedTerm;

/// What an operand that ran before the expression that reads it is to a fold.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) enum HeldConstant {
    /// A constant.
    Known(TypeConstant),
    /// A text, or another composite value taken apart.
    Composite(ConstTree),
    /// A value the run gives.
    AtRun,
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

/// The bound value of each param declaration an evaluation may read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bindings {
    pub(super) values: BTreeMap<DeclarationId, TypeConstant>,
    /// The value of each composite param, taken apart: a `Constant::Aggregate` is an entry of the
    /// IR's arena, which this evaluator cannot read, so it reads the tree.
    pub(super) trees: BTreeMap<DeclarationId, ConstTree>,
    /// What each operand that ran already is (`value/operand_exits.rs`): it is not evaluated again.
    held: BTreeMap<BodyExpressionId, HeldConstant>,
    /// The lengths read through the instances of the body (`structure/reach/placed_lengths.rs`).
    /// Every binding of the body has them, so the copies share one table.
    placed: std::rc::Rc<PlacedLengths>,
    /// Whether a name of a node is the node it names (`evaluator/nodes.rs`), else what no fold reads.
    names_nodes: bool,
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

    /// Binds a composite param to its constant of the IR's arena and to `tree`, the same value
    /// taken apart for the evaluator.
    pub fn bind_composite(&mut self, param: DeclarationId, value: TypeConstant, tree: ConstTree) {
        self.values.insert(param, value);
        self.trees.insert(param, tree);
    }

    /// Each name bound, with its constant.
    pub(in crate::elaboration) fn constants(&self) -> impl Iterator<Item = (DeclarationId, TypeConstant)> + '_ {
        self.values.iter().map(|(name, value)| (*name, *value))
    }

    /// The integer value of each param bound to one, by param.
    pub fn integers(&self) -> Vec<(DeclarationId, i128)> {
        self.values.iter().filter_map(|(param, value)| match value {
            TypeConstant::Integer(number) => Some((*param, *number)),
            _ => None,
        }).collect()
    }

    /// The value of the composite param `param`, taken apart.
    pub fn tree(&self, param: DeclarationId) -> Option<&ConstTree> {
        self.trees.get(&param)
    }

    /// Whether no param is bound and no operand held.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.held.is_empty()
    }

    /// The constant bound to a param, or `None` when it is unbound.
    pub fn get(&self, param: DeclarationId) -> Option<TypeConstant> {
        self.values.get(&param).copied()
    }

    /// These bindings with those of `other` added: `other` wins where both bind a name.
    pub(in crate::elaboration) fn overlaid(&self, other: &Bindings) -> Bindings {
        let mut merged = self.clone();
        merged.names_nodes |= other.names_nodes;
        merged.values.extend(other.values.iter().map(|(decl, value)| (*decl, *value)));
        merged.trees.extend(other.trees.iter().map(|(decl, tree)| (*decl, tree.clone())));
        merged.held.extend(other.held.iter().map(|(operand, held)| (*operand, held.clone())));
        if merged.placed.is_empty() {
            merged.placed = std::rc::Rc::clone(&other.placed);
        } else if !other.placed.is_empty() && !std::rc::Rc::ptr_eq(&merged.placed, &other.placed) {
            std::rc::Rc::make_mut(&mut merged.placed).extend(other.placed.iter().map(|(placed, length)| (placed.clone(), *length)));
        }
        merged
    }

    /// These bindings for an evaluation that names nodes.
    pub(in crate::elaboration) fn naming_nodes(mut self) -> Bindings {
        self.names_nodes = true;
        self
    }

    /// Whether the evaluation names nodes.
    pub(in crate::elaboration) fn names_nodes(&self) -> bool {
        self.names_nodes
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
        self.held.get(&operand)
    }

    /// Forgets each operand `runs_again` says of.
    pub(in crate::elaboration) fn forget_held(&mut self, runs_again: impl Fn(BodyExpressionId) -> bool) {
        self.held.retain(|operand, _| !runs_again(*operand));
    }

    /// Forgets the value of `decl`; the value it had, if any.
    pub(crate) fn unbind(&mut self, decl: DeclarationId) -> Option<TypeConstant> {
        self.trees.remove(&decl);
        self.values.remove(&decl)
    }
}
