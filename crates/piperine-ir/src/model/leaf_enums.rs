//! The lowered form of an elaboration value (P2.2): an ordinary enum of the type arena whose variants are its leaves, the tag
//! the selector and the fields of a variant the environment of its leaf. A use that reads or calls the value is a
//! [`Expression::Dispatch`](crate::Expression::Dispatch) on it (P2.3): the arm of the variant the value holds runs, its locals
//! bound to the variant's fields, and the arguments of a call are evaluated once, before the dispatch, into locals the arms read.
//!
//! An arm is the body of its leaf: a `return` in it leaves the arm with a value of the dispatch's type, as a `return` in a closure
//! leaves the closure (§1.5.15), and `break` and `continue` do not cross it.

use serde::{Deserialize, Serialize};

use crate::ids::ExpressionId;
use crate::model::{Derives, IrOrigin, ModelTypeKind, TypeData, TypeFieldsForm, TypeVariantData, ValueType};

/// One arm of a dispatch: the locals bound to the fields of its variant, in order, and the body of its leaf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DispatchArm {
    /// The local each field of the variant is bound to, in field order.
    pub environment: Vec<u32>,
    /// What the leaf does: its value is the dispatch's.
    pub body: ExpressionId,
}

/// The enum over the leaves of one elaboration value, as an entry of the type arena.
#[derive(Debug, Clone, PartialEq)]
pub struct LeafEnum {
    /// The name of the entry.
    pub name: String,
    /// Where the value's leaves are, as the source spells them.
    pub path: String,
    /// Where the first leaf is.
    pub origin: IrOrigin,
    /// The environment of each leaf: the types of the fields of its variant, in leaf order.
    pub environments: Vec<Vec<ValueType>>,
}

impl LeafEnum {
    /// The arena entry: one variant per leaf, `Leaf0`, `Leaf1`, .., its tag the leaf's position, its fields the leaf's environment
    /// (`0`, `1`, ..). The value is copied and cloned whole, as every value of the run is (§1.4.6).
    pub fn type_data(self) -> TypeData {
        let variants = self.environments.into_iter().enumerate().map(|(index, environment)| LeafEnum::variant(index, environment)).collect::<Vec<_>>();
        let tag_levels = LeafEnum::tag_levels(variants.len());
        let derives = Derives { clone: true, copy: true, ..Derives::default() };
        TypeData { name: self.name, path: self.path, origin: self.origin, kind: ModelTypeKind::Enum { tag_levels, variants }, derives, instance: None, repr: Default::default() }
    }

    /// The variant of the leaf at `index`, its fields `environment`.
    fn variant(index: usize, environment: Vec<ValueType>) -> TypeVariantData {
        let form = if environment.is_empty() { TypeFieldsForm::Unit } else { TypeFieldsForm::Tuple };
        let fields = environment.into_iter().enumerate().map(|(field, ty)| (field.to_string(), ty)).collect();
        TypeVariantData { name: format!("Leaf{index}"), discriminant: index as i128, form, fields }
    }

    /// The levels a tag of `count` variants takes: enough bits to number them, none for one.
    fn tag_levels(count: usize) -> u32 {
        usize::BITS - count.saturating_sub(1).leading_zeros()
    }
}
