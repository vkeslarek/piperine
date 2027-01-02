//! Aggregates in a const context (part I §1.2.4, §1.2.5, §1.3, §3.2, H.5 to H.8):
//! tuples, arrays, structs, enum variants with fields, `Option`s, ranges and iterators evaluate at
//! elaboration to the value they have at run time.
//!
//! A composite is held by the evaluator as an entry of its own arena, named inside a [`Constant`] by
//! a `Constant::Aggregate` handle that means nothing outside the evaluator: the public entry points
//! never give one out (`ConstEval::value` and its kin refuse it), and [`ConstEval::tree`] gives the
//! value as an owned [`ConstTree`] for the elaborator to turn into an IR constant. Every part is a
//! `Constant`; a value is copied where it is used (§1.4.6), so an
//! entry is never changed: an assignment builds the composite again with the one part replaced.
//!
//! An iterator holds its elements (`iter()`, the adaptors and a range used as an iterator are
//! arrays of them); an adaptor runs its closure on every element when it is called, a consumer
//! stops at the element that decides it (`any`, `all`, `contains`). An index outside an array is a
//! panic (§1 rule 11): `E0104` naming the expression. A unit variant of an enum with no field in
//! any variant stays its tag (§2 rule 5), as everywhere else in this evaluator.


pub(in crate::elaboration) mod nodes;

use piperine_ir::{AggregateId, TypeConstant};

use super::control::{ControlArgument};
use super::kept_region::KeptRegion;
use super::{Bindings, ConstEval, ConstFault};
use crate::elaboration::constants::HeldVariant;
use crate::elaboration::value::compound::EnumLayout;
use crate::pom::{BodyExpressionId, DeclarationId, Design, LanguageItem};
use crate::types::CheckedType;

/// What a composite value is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompositeKind {
    /// A tuple: one part per component.
    Tuple,
    /// An array: one part per element.
    Array,
    /// A struct: one part per field, in declaration order.
    Struct,
    /// The variant at this position of an enum with fields: one part per field of the variant.
    Variant(u32),
    /// A function value: its entry in the evaluator's arena of functions, no part. It is the evaluator's own and never a
    /// constant: [`ConstEval::tree`] refuses a value that holds one.
    Function(u32),
    /// A `str` value (§1.2.9): its entry in the evaluator's arena of texts, no part. A run reads no character: a function that
    /// reads them reads the text here (`parsed.rs`), and a value of the IR that holds a `str` holds the index of its text in the
    /// design's table (`imported.rs`).
    Text(u32),
    /// A node: the expression that names it where the evaluation began, no part. It is a value of the elaboration alone (`nodes.rs`).
    Node(BodyExpressionId),
    /// A range: the bounds it has (low, then high), whether `hi` is included.
    Range {
        /// Whether the range has a low bound.
        low: bool,
        /// Whether the range has a high bound.
        high: bool,
        /// Whether the high bound is included.
        inclusive: bool,
    },
}

impl CompositeKind {
    /// The variant of the library's enum `Option` (`std/option.msl`) a value is, `Some` when it holds a payload, at the position
    /// the declaration gives it.
    pub fn optional(design: &Design, is_present: bool) -> CompositeKind {
        let item = if is_present { LanguageItem::OptionSome } else { LanguageItem::OptionNone };
        CompositeKind::Variant(EnumLayout::item_tag(design, item).expect("every design reads `std::option`, which declares `Some` and `None`"))
    }
}

/// One composite the evaluator holds.
#[derive(Debug, Clone)]
pub(super) struct Composite {
    /// What it is made of.
    pub(super) kind: CompositeKind,
    /// Its parts.
    pub(super) parts: Vec<TypeConstant>,
}

/// A folded value with its composites taken apart, for the elaborator to turn into IR constants.
#[derive(Debug, Clone, PartialEq, Hash)]
pub enum ConstTree {
    /// A scalar.
    Scalar(TypeConstant),
    /// A composite and its parts.
    Composite {
        /// What it is made of.
        kind: CompositeKind,
        /// Its parts, each a tree.
        parts: Vec<ConstTree>,
    },
}

impl ConstTree {
    /// Whether the value names no entry of the evaluator that folded it, so any other reads the same value.
    pub(in crate::elaboration) fn is_self_contained(&self) -> bool {
        match self {
            ConstTree::Scalar(value) => matches!(value, TypeConstant::Integer(_) | TypeConstant::Real(_) | TypeConstant::Bool(_) | TypeConstant::FloatBits(_)),
            ConstTree::Composite { kind: CompositeKind::Function(_) | CompositeKind::Text(_) | CompositeKind::Node(_), .. } => false,
            ConstTree::Composite { parts, .. } => parts.iter().all(ConstTree::is_self_contained),
        }
    }

    /// The value of the library's enum `Option` that holds `payload`: `Some` of it, `None` of none.
    pub fn optional(design: &Design, payload: Option<ConstTree>) -> ConstTree {
        ConstTree::Composite { kind: CompositeKind::optional(design, payload.is_some()), parts: payload.into_iter().collect() }
    }
}

impl ConstEval<'_, '_> {
    /// Adds the composite of `kind` and `parts`; the `Constant` that names it.
    pub(super) fn make(&mut self, kind: CompositeKind, parts: Vec<TypeConstant>) -> TypeConstant {
        self.composites.push(Composite { kind, parts });
        TypeConstant::Aggregate(AggregateId((self.composites.len() - 1) as u32))
    }

    /// The composite `value` names, when it names one.
    pub(super) fn composite_of(&self, value: TypeConstant) -> Option<&Composite> {
        match value {
            TypeConstant::Aggregate(id) if KeptRegion::holds(id.0) => self.kept.composite(id.0),
            TypeConstant::Aggregate(id) => self.composites.get(id.index()),
            _ => None,
        }
    }

    /// The levels word the function `encode` of a hand-written `Repr` gives for the value `init` folds to: level `k`
    /// is bit `k`. The word is what a carrier of such a type is initialized with.
    pub(in crate::elaboration) fn encoded_word(&mut self, init: BodyExpressionId, encode: DeclarationId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let value = self.fold(init, bindings)?;
        self.levels_word(init, encode, value)
    }

    /// [`ConstEval::encoded_word`] for a value given as a `tree` (the `Default` of a type, which no expression writes);
    /// `at` is the expression a fault is reported at.
    pub(in crate::elaboration) fn encoded_tree_word(&mut self, at: BodyExpressionId, encode: DeclarationId, tree: &ConstTree) -> Result<TypeConstant, ConstFault> {
        let value = self.adopt(tree);
        self.levels_word(at, encode, value)
    }

    /// The levels word the function `encode` gives for `value`, `at` the expression a fault names.
    pub(super) fn levels_word(&mut self, init: BodyExpressionId, encode: DeclarationId, value: TypeConstant) -> Result<TypeConstant, ConstFault> {
        let levels = self.apply_function(init, encode, vec![ControlArgument { value: value }])?;
        let (_, parts) = self.parts_of(init, levels, "the levels of an `encode`")?;
        let mut word: i128 = 0;
        for (level, part) in parts.iter().enumerate() {
            let TypeConstant::Bool(high) = part else { return Err(ConstFault::mistyped(init, "an `encode` that gives a level that is not a `bool`")) };
            word |= i128::from(*high) << level;
        }
        Ok(TypeConstant::Integer(word))
    }

    /// The composite `value` names and its parts copied out, or a fault naming `expr`.
    pub(super) fn parts_of(&self, expr: BodyExpressionId, value: TypeConstant, what: &str) -> Result<(CompositeKind, Vec<TypeConstant>), ConstFault> {
        match self.composite_of(value) {
            Some(composite) => Ok((composite.kind, composite.parts.clone())),
            None => Err(ConstFault::mistyped(expr, &format!("{} that is not a composite value", what))),
        }
    }

    /// The value `tree` describes, its composites added to this evaluator's own.
    pub(super) fn adopt(&mut self, tree: &ConstTree) -> TypeConstant {
        match tree {
            ConstTree::Scalar(value) => *value,
            ConstTree::Composite { kind, parts } => {
                let parts = parts.iter().map(|part| self.adopt(part)).collect();
                self.make(*kind, parts)
            }
        }
    }

    /// `value` as a tree: its composites taken apart down to the scalars.
    pub(super) fn export(&self, value: TypeConstant) -> ConstTree {
        match self.composite_of(value) {
            Some(composite) => ConstTree::Composite { kind: composite.kind, parts: composite.parts.iter().map(|part| self.export(*part)).collect() },
            None => ConstTree::Scalar(value),
        }
    }

    /// The tree of the value of `expr` over `bindings`, a `str` in it an entry of this evaluator's texts (`held_text_at`). A value
    /// that holds a function value has none.
    pub fn tree(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Result<ConstTree, ConstFault> {
        let value = self.fold(expr, bindings)?;
        if self.holds_function(value) {
            return Err(ConstFault::without_row(expr, "this form in a const expression"));
        }
        Ok(self.export(value))
    }

    /// Which variant of an enum with fields `expr` gives over `bindings`, whatever the variant carries; `None` when the
    /// bindings do not decide it.
    pub(in crate::elaboration) fn held_variant(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<HeldVariant> {
        self.past_unbound(|constants| {
            let value = constants.fold(expr, bindings).ok()?;
            let composite = constants.composite_of(value)?;
            match composite.kind {
                CompositeKind::Variant(position) => Some(HeldVariant { position, fields: composite.parts.len() }),
                _ => None,
            }
        })
    }

    /// The tree of the value the function `function` of no parameter returns, called as at `at`, the expression a fault names.
    pub(in crate::elaboration) fn returned_tree(&mut self, at: BodyExpressionId, function: DeclarationId) -> Result<ConstTree, ConstFault> {
        let value = self.apply_function(at, function, Vec::new())?;
        if self.holds_function(value) {
            return Err(ConstFault::without_row(at, "this form in a const expression"));
        }
        Ok(self.export(value))
    }

    /// The tree of the default of `own` (`default_of_type`), which no expression of the source asks for: what a carrier with no
    /// initial value starts at. `None` for a type that has none.
    pub(in crate::elaboration) fn default_tree(&mut self, own: &CheckedType) -> Result<Option<ConstTree>, ConstFault> {
        Ok(self.default_of_type(None, own)?.map(|value| self.export(value)))
    }

    /// The tree of the value of the `const` item `decl`. A value that holds a function value has no constant form: a body
    /// reads such a `const` as its expression (`function_constants.rs`), so reaching here with one is the elaborator's bug.
    pub fn constant_tree(&mut self, decl: DeclarationId) -> Result<ConstTree, ConstFault> {
        let value = self.fold_constant(decl)?;
        if self.holds_function(value) {
            return Err(match &self.design.declaration_data(decl).kind {
                crate::pom::DeclarationKind::Const(crate::pom::ConstData { value: Some(expr), .. }) => ConstFault::internal(*expr, "a `const` that holds a function value is read as its expression"),
                _ => ConstFault::NoValue { declaration: decl },
            });
        }
        Ok(self.export(value))
    }

    /// Whether the `const` item `decl` folds to a composite value.
    pub fn is_composite_constant(&mut self, decl: DeclarationId) -> bool {
        self.fold_constant(decl).is_ok_and(|value| self.composite_of(value).is_some())
    }

    // ---- building ----------------------------------------------------------------------------

    // ---- reading -----------------------------------------------------------------------------

    // ---- comparison --------------------------------------------------------------------------

    // ---- assignment --------------------------------------------------------------------------

    // ---- patterns ----------------------------------------------------------------------------

    // ---- sequences and their rows ------------------------------------------------------------

}
