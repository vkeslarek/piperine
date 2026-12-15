//! The receivers a reference or an `Event` is looked up as (part I §3.7.8): a reference that reads a value
//! of type `V` has the two ranks of its nature first and the two ranks of `V` after; an `Event`, which reads as a `bool` in
//! a guard and in a reaction body (part IV §13 rule 9), has the two ranks of `Event` first and those of `bool` after. This
//! is the lookup of [`super::lookup::MethodLookup`] run once per receiver, in this order, and no rule of its own.

use crate::types::CheckedType;

/// The receivers one expression is looked up as, in the order their ranks are tried.
#[derive(Debug, Clone, Copy)]
pub struct ReferenceRanks;

impl ReferenceRanks {
    /// The receivers of an expression of type `declared`: the type itself, then what a read of it gives when that is
    /// another type (a carrier reads its value, an `Event` a `bool`); any other type is its own only receiver.
    pub fn of(declared: &CheckedType) -> Vec<CheckedType> {
        match declared {
            CheckedType::Carrier { value, .. } => vec![declared.clone(), (**value).clone()],
            CheckedType::Event => vec![CheckedType::Event, CheckedType::Bool],
            other => vec![other.clone()],
        }
    }
}
