//! The validator of ABI §10: the rules a shape must keep that need one shape and no net, V1 to V9 in order. Lists are
//! read only through `List::get`, every index is checked before it is followed, and no constant is interpreted before
//! it is known. The rules that need nets (one writer, layout equality across a net, cycles, the parameter cone)
//! belong to the sub-solvers' bind.

mod access;
mod aspect_facts;
mod entries;
mod refusal;
mod specification;

pub use access::{AccessCell, AccessMode, AccessRow, AccessTable, AccessUser};
pub use refusal::{ValidationRefusal, Rule};
pub use specification::Validator;
