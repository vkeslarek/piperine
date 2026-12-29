//! What a read of an item of an instance is to a fold (`g.n`, §8.2.8): the value the item has in each instance the read may name, known
//! before the body that reads it is lowered (`structure/reach/instance_items.rs`).

use std::collections::BTreeMap;

use super::{ConstFault, HeldConstant};
use crate::pom::BodyExpressionId;

/// The value of an item in one instance.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) struct InstanceValue {
    /// The iteration of each generation `for` around the placements on the way to the instance, outermost first.
    pub(in crate::elaboration) ordinals: Vec<u64>,
    /// The value.
    pub(in crate::elaboration) value: HeldConstant,
}

impl InstanceValue {
    /// Whether the instance is one `named` names: an ordinal it leaves open is any.
    pub(super) fn is_of(&self, named: &[Option<i128>]) -> bool {
        self.ordinals.len() == named.len() && self.ordinals.iter().zip(named).all(|(held, named)| named.is_none_or(|named| named == i128::from(*held)))
    }
}

/// What a read of an item of an instance is.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) enum InstanceItem {
    /// The value in each instance the read may name.
    Values(Vec<InstanceValue>),
    /// The value waits for that of another read.
    Waiting,
    /// The item has no value at elaboration.
    Refused(ConstFault),
}

/// What each read of an item of an instance is, by its expression.
pub(in crate::elaboration) type InstanceItems = BTreeMap<BodyExpressionId, InstanceItem>;
