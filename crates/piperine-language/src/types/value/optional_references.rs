//! An optional parameter whose type is a reference (`H?`) takes what every optional parameter takes (§3.2.10): a reference, which
//! is lifted, `None` or `Some(n)`. Inside its function the optional of a discrete reference is read as the optional of the value.

use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::CheckedType;

use super::ExpressionTyping;

impl ExpressionTyping<'_, '_> {
    /// The argument `expr` of a parameter of type `expected`, when that is the optional of a discrete reference: `false` for any other type,
    /// which the plain argument rule judges. A reference of the payload's type is taken, lifted (§3.2.3), or written lifted, `Some(a)`:
    /// the function takes the optional of what it reads.
    pub(in crate::types) fn optional_reference_argument(&mut self, expr: BodyExpressionId, expected: &CheckedType) -> bool {
        let design = self.state.design;
        let Some(payload) = expected.optional_payload(design).cloned() else { return false };
        let CheckedType::Carrier { value, .. } = &payload else { return false };
        // `Some(a)` is the call of a constructor, which returns no reference
        let Some(given) = design.given_to_some(expr) else {
            let stands = self.reference_stands(expr, &payload);
            if stands {
                self.lift_read_reference(expr, value);
            }
            return stands;
        };
        let Some(read) = CheckedType::optional(design, (**value).clone()) else { return false };
        let stands = self.reference_stands(given, &payload);
        if stands {
            self.check(expr, &read);
        }
        stands
    }

    /// The type a parameter of type `ty` has inside its function (§3.2.8): the optional of a discrete reference is read as the
    /// optional of the value its carrier holds, since the caller passes what it reads (`lift_read_reference`); every other
    /// type is itself. A parameter read so is noted, as it stands for the reference the call names.
    pub(super) fn parameter_in_the_body(&mut self, parameter: DeclarationId, ty: CheckedType) -> CheckedType {
        let read = self.read_in_the_body(ty.clone());
        if read != ty {
            self.state.result.handles.insert_optional(parameter);
        }
        read
    }

    /// The type a parameter of type `ty` is read as, noting nothing ([`Self::parameter_in_the_body`]).
    pub(super) fn read_in_the_body(&self, ty: CheckedType) -> CheckedType {
        let design = self.state.design;
        let read = match ty.optional_payload(design) {
            Some(CheckedType::Carrier { value, .. }) => CheckedType::optional(design, (**value).clone()),
            _ => None,
        };
        read.unwrap_or(ty)
    }

    /// The type of `node`, a node operand of a branch after the nodes `natures` are typed. `None` written for the second node
    /// has no type of its own: it is the optional of the first one (§3.2.10).
    pub(in crate::types) fn node_operand(&mut self, node: BodyExpressionId, natures: &[CheckedType]) -> Option<CheckedType> {
        match natures.first() {
            Some(first) if self.state.design.names_none(node) && let Some(optional) = CheckedType::optional(self.state.design, first.clone()) => {
                self.check(node, &optional);
                Some(optional)
            }
            _ => self.infer(node),
        }
    }
}
