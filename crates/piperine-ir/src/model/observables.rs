//! The named `let`s of a body the host reads by path (§21 rule 5, SM-03): one entry per name, with
//! the expression of its last binding, read at the accepted solution.

use serde::{Deserialize, Serialize};

use crate::ids::ExpressionId;
use crate::model::IrOrigin;

/// Where a named `let` is written in its module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObservableScope {
    /// At the top level of the module body.
    Body,
    /// At the top level of an `analog` block of the module.
    Analog,
}

/// A named `let` of a body, at the top level of the body or of its `analog` block, of a type with `Repr`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Observable {
    /// The name of the `let`, the last component of the path the host names.
    pub name: String,
    /// Where the `let` is written.
    pub scope: ObservableScope,
    /// The expression whose value, at the accepted solution, is the value of the `let`: that of its last binding.
    pub expression: ExpressionId,
    /// Source location of the `let` (of the last binding).
    pub origin: IrOrigin,
}

/// What a named `let` of an `analog` block may not take the name of: the names of the other items of its module.
pub(crate) struct ObservableNames<'a> {
    /// The params, ports, signals and arrays of the body, by name.
    pub(crate) reserved: Vec<&'a str>,
    /// The entries listed so far.
    pub(crate) listed: &'a mut Vec<Observable>,
}

impl ObservableNames<'_> {
    /// Lists `observable`: a name already listed in the same scope takes the new expression (the last binding wins);
    /// an `analog` `let` that has the name of a reserved item or of a body `let` is not listed (D-14); a body `let`
    /// that an `analog` `let` of its name was listed under takes its place. Returns whether the name is listed.
    pub(crate) fn list(&mut self, observable: Observable) -> bool {
        let shadows_item = observable.scope == ObservableScope::Analog && self.reserved.contains(&observable.name.as_str());
        let shadows_body_let = observable.scope == ObservableScope::Analog && self.listed.iter().any(|entry| entry.scope == ObservableScope::Body && entry.name == observable.name);
        if shadows_item || shadows_body_let {
            return false;
        }
        if observable.scope == ObservableScope::Body {
            self.listed.retain(|entry| !(entry.scope == ObservableScope::Analog && entry.name == observable.name));
        }
        match self.listed.iter_mut().find(|entry| entry.name == observable.name) {
            Some(entry) => *entry = observable,
            None => self.listed.push(observable),
        }
        true
    }
}
