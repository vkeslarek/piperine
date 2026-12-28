//! The const expressions of the checked design whose value is known: one that reads nothing but literals, constants, plain functions,
//! const parameters and params has the value those give it, wherever a type that writes it is read, so it is evaluated once for each
//! set of them and not once a read.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::pom::{BodyExpressionId, DeclarationId};


/// A const expression and the number of each parameter it reads, in the order of [`FoldedLengths::reads`].
type FoldedKey = (BodyExpressionId, Vec<i128>);

/// The values folded since the check ended.
#[derive(Debug, Clone, Default)]
pub(super) struct FoldedLengths {
    /// Whether the check is done: until then the type of a literal may change, and with it a value.
    pub(in crate::types) settled: bool,
    /// The const parameters and params each expression reads; `None` for one that reads something else.
    pub(in crate::types) reads: RefCell<HashMap<BodyExpressionId, Option<Rc<[DeclarationId]>>>>,
    /// The value of each expression under what it reads.
    pub(in crate::types) values: RefCell<HashMap<FoldedKey, u128>>,
}

impl FoldedLengths {
    /// The table of a check that is done.
    pub(super) fn of_a_settled_check() -> FoldedLengths {
        FoldedLengths { settled: true, ..FoldedLengths::default() }
    }
}
