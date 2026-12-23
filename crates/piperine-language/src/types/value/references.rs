//! References (part I §3.1.5, §3.1.6, P2.8): the one path of every name that stands for a carrier or a node, or for a bundle.
//!
//! A reference reads its value where the expected type is not its reference type, and stays a reference where the position names
//! one: a `let`, a parameter or a result written with a nature or bundle type, a parameter bounded by a trait implemented for a
//! nature and not for its value, a connection, the receiver of a carrier method or of a `self` of the nature, and the target of a
//! commit.
//!
//! A bundle (part II §7 rule 13): in `impl Diff { fn vd(self) -> f64 }` `self` is a read-only reference to the bundle the caller
//! names. Its type is the bundle's `struct` ([`CheckedType::Struct`], the one place a bundle is named as a type: it is no value),
//! and a field of it (`self.p`) is the carrier or node the field declares, read through the reference: read, probed and passed on,
//! never written (`E0133`, §3.1.5).

use crate::pom::{BodyExpressionId, BodyExpressionKind};

use super::ExpressionTyping;
use crate::types::CheckedType;

/// The deepest chain of references followed to the carriers it names (`let s = r;`, a function returning its argument).
const DEEPEST_REFERENCE: usize = 32;

impl ExpressionTyping<'_, '_> {
    /// Types `expr` as a reference of the carrier type `expected` when it names one: a port, a signal, a handle, an element of
    /// an array of carriers, a bound reference or a call that returns one. The expression then has the type a read of it gives,
    /// and whoever asked keeps the reference. `false` when `expr` names no reference, which the plain check then judges.
    pub(in crate::types) fn reference_stands(&mut self, expr: BodyExpressionId, expected: &CheckedType) -> bool {
        let CheckedType::Carrier { value, .. } = expected else { return false };
        let node = self.state.design.expression_node(expr).clone();
        let found = match &node.kind {
            BodyExpressionKind::Parenthesized(inner) => {
                if !self.reference_stands(*inner, expected) {
                    return false;
                }
                Some(expected.clone())
            }
            BodyExpressionKind::Path(_) | BodyExpressionKind::Field { .. } => self.modules().carrier_named(expr).filter(|found| found == expected),
            BodyExpressionKind::Index { .. } => {
                let found = self.modules().carrier_named(expr).filter(|found| found == expected);
                if found.is_some() {
                    self.infer(expr);
                }
                found
            }
            BodyExpressionKind::Call { .. } => {
                let read = self.infer(expr);
                match self.state.values.reference_calls.get(&expr) {
                    Some(found) if found == expected => Some(expected.clone()),
                    // the call is typed: a mismatch is reported here, as the plain check would
                    _ => {
                        let file = self.file_of_expression(expr);
                        self.report_found_mismatch(expr, file, node.span, read, expected, "E0180");
                        return true;
                    }
                }
            }
            _ => return false,
        };
        if found.is_none() {
            return false;
        }
        self.state.result.expressions[expr.index()] = Some((**value).clone());
        true
    }

    /// The type a call of a function that returns a reference has where it stands: the value a read of it gives. The reference
    /// type is kept for the positions that name one ([`ExpressionTyping::reference_stands`], [`ModuleTyping::carrier_named`]).
    pub(super) fn read_of_returned_reference(&mut self, expr: BodyExpressionId, returned: CheckedType) -> CheckedType {
        match &returned {
            CheckedType::Carrier { value, .. } => {
                let read = (**value).clone();
                self.state.values.reference_calls.insert(expr, returned);
                read
            }
            _ => returned,
        }
    }
}
