//! `Option`s in a const expression (part I §3.2.10): `Some` and `None` as constants, and the rows of Appendix H that read them.

use piperine_ir::{TypeConstant};
use super::{CompositeKind, Bindings, ConstEval, ConstFault, FaultExit};
use crate::pom::{BodyExpressionId, BodyExpressionKind, LanguageItem};
use crate::types::CalleeMethod;

impl ConstEval<'_, '_> {
    /// `Some(x)` or `None` named as a value; `None` for any other call or name.
    pub(super) fn option_value(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        match &self.design.expression_node(expr).kind.clone() {
            BodyExpressionKind::Path(path) if self.names_item(*path, LanguageItem::OptionNone) => Some(Ok(self.make(CompositeKind::Option, Vec::new()))),
            BodyExpressionKind::Call { callee, arguments: args, .. } if self.callee_names_item(*callee, LanguageItem::OptionSome) && args.len() == 1 => {
                // the payload: a probe does not need it (`presence.rs`)
                let inner = self.payload_of(|this| this.carried(args[0].value, bindings));
                Some(inner.map(|inner| self.make(CompositeKind::Option, vec![inner])))
            }
            _ => None,
        }
    }

    /// `operand?` of an `Option` (§1.5.15): the payload of `Some`, or the innermost function or closure returns `None`.
    pub(super) fn exec_option_try(&mut self, expr: BodyExpressionId, operand: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let option = self.fold(operand, bindings)?;
        let (_, parts) = self.parts_of(expr, option, "the operand of `?`")?;
        match parts.first().copied() {
            Some(payload) => Ok(payload),
            None => {
                self.leaving = Some(self.make(CompositeKind::Option, Vec::new()));
                Err(ConstFault::Leaves { expression: expr, exit: FaultExit::Return })
            }
        }
    }

    /// `unwrap` and `expect` of an `Option` (H.4 rule 2), the intrinsic methods of `Option`: the payload of `Some`, a panic on
    /// `None`; `None` for any other method.
    pub(super) fn option_row(&mut self, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        if !matches!(method, CalleeMethod::Unwrap | CalleeMethod::Expect) {
            return None;
        }
        Some(self.run_option_row(expr, recv, bindings))
    }

    /// `unwrap` or `expect` of the `Option` `recv`.
    fn run_option_row(&mut self, expr: BodyExpressionId, recv: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let receiver = self.fold(recv, bindings)?;
        let (_, parts) = self.parts_of(expr, receiver, "an `Option` row over a value")?;
        match parts.first().copied() {
            Some(value) => Ok(value),
            None => Err(ConstFault::Panic { expression: expr, what: "`unwrap` of a `None` (H.4 rule 2)".to_string() }),
        }
    }
}
