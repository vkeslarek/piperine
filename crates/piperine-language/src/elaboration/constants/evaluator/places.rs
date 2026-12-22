//! Assignment into a composite constant: a field, an element or a tuple item written in a const function (§1.5.12).

use piperine_ir::{TypeConstant};
use super::{Bindings, ConstEval, ConstFault};
use crate::refusal::forms::ConstantForm;
use super::operator_plan::OperatorImplementation;
use crate::pom::{BinaryOperator, DeclarationId, BodyExpressionId, BodyExpressionKind, PomResolution};

/// One step into a composite from a place: a field by position, or an element by value.
pub(super) enum PlaceStep {
    /// The field at this position of a struct or tuple.
    Field(usize),
    /// The element an index expression names.
    Element(BodyExpressionId),
}

impl ConstEval<'_, '_> {
    /// `place = value;` over a field or an element: the local the place starts at takes the
    /// composite built again with that part replaced (§1.5.12, §1.4.6). `None` when the target is
    /// a plain name.
    pub(super) fn assign_into(&mut self, expr: BodyExpressionId, target: BodyExpressionId, op: Option<BinaryOperator>, rhs: BodyExpressionId, bindings: &Bindings) -> Option<Result<(), ConstFault>> {
        let (local, steps) = self.place_steps(target)?;
        Some(self.write_place(expr, local, &steps, target, op, rhs, bindings))
    }

    /// The local and the steps a place expression names, outermost step last; `None` for a name.
    pub(super) fn place_steps(&self, target: BodyExpressionId) -> Option<(DeclarationId, Vec<PlaceStep>)> {
        let mut steps = Vec::new();
        let mut at = target;
        loop {
            match &self.design.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = *inner,
                BodyExpressionKind::Field { expression: recv, name, .. } => {
                    steps.push(PlaceStep::Field(self.field_position(*recv, &name.text)?));
                    at = *recv;
                }
                BodyExpressionKind::Index { expression: base, index } => {
                    steps.push(PlaceStep::Element(*index));
                    at = *base;
                }
                BodyExpressionKind::Path(path) => {
                    let Some(PomResolution::Declaration(local)) = self.design.path_node(*path).segments.last().map(|s| s.resolution) else { return None };
                    if steps.is_empty() {
                        return None;
                    }
                    steps.reverse();
                    return Some((local, steps));
                }
                _ => return None,
            }
        }
    }

    /// The value `place = rhs` or `place op= rhs` (the assignment `expr`, `target` the place) gives the place (§1.5.12): `rhs`, or
    /// the call of the operator's `impl` the check chose over the place and `rhs`, or the built-in operator, which wraps as the
    /// place's type does.
    pub(super) fn assigned_value(&mut self, expr: BodyExpressionId, op: Option<BinaryOperator>, target: BodyExpressionId, rhs: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let Some(op) = op else { return self.fold(rhs, bindings) };
        match self.operator_implementation(expr, target) {
            Some(OperatorImplementation::Written) => return self.method(expr, target, &[rhs], bindings),
            Some(OperatorImplementation::Missing) => return Err(ConstFault::internal(expr, "the checker met this bound with an impl the instance does not have")),
            Some(OperatorImplementation::Structural) | None => {}
        }
        let value = self.fold(rhs, bindings)?;
        let current = self.fold(target, bindings)?;
        self.known_binary(target, op, (target, current), (rhs, value))
    }

    /// Evaluates `rhs` and writes it into `local` at `steps`.
    pub(super) fn write_place(&mut self, expr: BodyExpressionId, local: DeclarationId, steps: &[PlaceStep], target: BodyExpressionId, op: Option<BinaryOperator>, rhs: BodyExpressionId, bindings: &Bindings) -> Result<(), ConstFault> {
        let assigned = self.assigned_value(expr, op, target, rhs, bindings)?;
        let Some(root) = self.locals.get(&local).copied() else {
            return Err(ConstFault::refused(expr, ConstantForm::AssignmentIntoLocalWithNoValue));
        };
        let mut positions = Vec::new();
        for step in steps {
            positions.push(match step {
                PlaceStep::Field(at) => *at,
                PlaceStep::Element(index) => {
                    let folded = self.fold(*index, bindings)?;
                    match self.saturated_integer(*index, folded) {
                        Some(at) if at >= 0 => usize::try_from(at).unwrap_or(usize::MAX),
                        _ => return Err(ConstFault::refused(*index, ConstantForm::ElementIndexThatIsNotNonNegative)),
                    }
                }
            });
        }
        let rebuilt = self.replaced(expr, root, &positions, assigned)?;
        self.locals.insert(local, rebuilt);
        Ok(())
    }

    /// `whole` with the part at `positions` replaced by `value`.
    pub(super) fn replaced(&mut self, expr: BodyExpressionId, whole: TypeConstant, positions: &[usize], value: TypeConstant) -> Result<TypeConstant, ConstFault> {
        let Some((&first, rest)) = positions.split_first() else { return Ok(value) };
        let (kind, mut parts) = self.parts_of(expr, whole, "an assignment into a value")?;
        let Some(part) = parts.get(first).copied() else {
            return Err(ConstFault::Panic { expression: expr, what: format!("the index {first} is out of range for an array of {} elements (§1.5.25)", parts.len()) });
        };
        parts[first] = self.replaced(expr, part, rest, value)?;
        Ok(self.make(kind, parts))
    }
}
