//! A read of an item of a placed instance in a const expression (`g.n`, §8.2.8): the value its placement fixes, held by the bindings of
//! the body that reads it.

use piperine_ir::TypeConstant;

use super::composite::ConstTree;
use super::{Bindings, ConstEval, ConstFault};
use crate::elaboration::constants::{HeldConstant, InstanceItem, InstanceValue};
use crate::pom::{BodyExpressionId, BodyExpressionKind, DeclarationId, PomResolution};

impl ConstEval<'_, '_> {
    /// The value of the item of an instance `expression` reads; `None` for an expression that reads none the body knows of.
    pub(super) fn instance_item(&mut self, expression: BodyExpressionId, bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        let item = bindings.instance_item(expression).or_else(|| self.frame_params.instance_item(expression))?.clone();
        Some(match item {
            InstanceItem::Values(values) => self.value_in_the_instance(expression, &values, bindings),
            InstanceItem::Waiting => Err(ConstFault::Waiting { expression }),
            InstanceItem::Refused(fault) => Err(fault),
        })
    }

    /// The one of `values` that the instance `expression` names has: one it does not tell apart by its iteration must have the value
    /// of every other.
    fn value_in_the_instance(&mut self, expression: BodyExpressionId, values: &[InstanceValue], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let levels = values.first().map_or(0, |value| value.ordinals.len());
        let named = self.named_ordinals(expression, levels, bindings);
        let mut found = values.iter().filter(|value| value.is_of(&named)).map(|value| &value.value);
        let written = self.design.written_text(expression);
        let Some(first) = found.next() else {
            return Err(ConstFault::Ungenerated { expression, message: format!("`{written}` names an instance the generation does not make (§8.2.23)") });
        };
        if found.any(|other| other != first) {
            return Err(ConstFault::Dynamic { expression, what: format!("`{written}`, which is not the same in every instance it names") });
        }
        self.held_value(expression, first.clone())
    }

    /// The iteration of each of the `levels` generation `for`s around the instance `expression` reads an item of, where it is known: the
    /// reader's own, for the loops it stands in, then each index written.
    fn named_ordinals(&mut self, expression: BodyExpressionId, levels: usize, bindings: &Bindings) -> Vec<Option<i128>> {
        let mut indexes = Vec::new();
        let mut at = expression;
        let around = loop {
            match &self.design.expression_node(at).kind {
                BodyExpressionKind::Field { expression, .. } | BodyExpressionKind::Parenthesized(expression) => at = *expression,
                BodyExpressionKind::Index { expression, index } => {
                    let (index, instances) = (*index, *expression);
                    let ordinal = self.fold(index, bindings).ok().and_then(|folded| self.saturated_integer(index, folded));
                    indexes.push(ordinal);
                    at = instances;
                }
                BodyExpressionKind::Path(path) => {
                    break match self.design.path_node(*path).segments.last().map(|segment| segment.resolution) {
                        Some(PomResolution::Declaration(binding)) => self.ordinals_around(binding, bindings),
                        _ => Vec::new(),
                    };
                }
                _ => break Vec::new(),
            }
        };
        let mut named: Vec<Option<i128>> = around.into_iter().map(Some).collect();
        named.resize(levels.saturating_sub(indexes.len()).max(named.len()), None);
        named.extend(indexes.into_iter().rev());
        named
    }

    /// The value the module-body `let` `item` has over `bindings`, those of the instance `expression` reads it of.
    pub(in crate::elaboration) fn item_value(&mut self, expression: BodyExpressionId, item: DeclarationId, bindings: &Bindings) -> Result<HeldConstant, ConstFault> {
        let value = self.required(|this| this.body_let(expression, item, bindings))?;
        if self.holds_function(value) {
            return Err(ConstFault::Dynamic { expression, what: "a function value".to_string() });
        }
        Ok(match self.export(value) {
            ConstTree::Scalar(constant) => HeldConstant::Known(constant),
            tree => HeldConstant::Composite(tree),
        })
    }

    /// The read `read` of an item of an instance is `item` for the frame being lowered from here on.
    pub(in crate::elaboration) fn hold_instance_item(&mut self, read: BodyExpressionId, item: InstanceItem) {
        self.frame_params.hold_instance_item(read, item);
    }

    /// The frame being lowered knows nothing of the read `read` of an item of an instance.
    pub(in crate::elaboration) fn forget_instance_item(&mut self, read: BodyExpressionId) {
        self.frame_params.forget_instance_item(read);
    }
}
