//! Assignment into a composite constant: a field, an element or a tuple item written in a const function (§1.5.12).

use piperine_ir::{TypeConstant};
use super::{Bindings, ConstEval, ConstFault};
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
        let Some(op) = op else { return self.carried(rhs, bindings) };
        match self.operator_implementation(expr, target) {
            Some(OperatorImplementation::Written) => return self.method(expr, target, &[rhs], bindings),
            Some(OperatorImplementation::Missing) => return Err(ConstFault::internal(expr, "the checker met this bound with an impl the instance does not have")),
            Some(OperatorImplementation::Structural) | None => {}
        }
        // `place op= rhs` is `place = place op rhs`: the old value is read before `rhs` runs, which may write it (§1.5.12)
        let current = self.fold(target, bindings)?;
        let value = self.fold(rhs, bindings)?;
        self.known_binary(target, op, (target, current), (rhs, value))
    }

    /// Evaluates `rhs` and writes it into `local` at `steps`.
    pub(super) fn write_place(&mut self, expr: BodyExpressionId, local: DeclarationId, steps: &[PlaceStep], target: BodyExpressionId, op: Option<BinaryOperator>, rhs: BodyExpressionId, bindings: &Bindings) -> Result<(), ConstFault> {
        // the place of `op=` is evaluated once, before `rhs` runs: its old value is read from the positions the new one is written at
        let before = match op {
            Some(_) => Some(self.positions(steps, bindings)?),
            None => None,
        };
        let assigned = match (op, &before) {
            (Some(op), Some(positions)) if !matches!(self.operator_implementation(expr, target), Some(OperatorImplementation::Written | OperatorImplementation::Missing)) => {
                let root = self.assigned_root(expr, local)?;
                let current = self.part_at(expr, root, positions)?;
                let value = self.fold(rhs, bindings)?;
                self.known_binary(target, op, (target, current), (rhs, value))?
            }
            _ => self.assigned_value(expr, op, target, rhs, bindings)?,
        };
        let positions = match before {
            Some(positions) => positions,
            None => self.positions(steps, bindings)?,
        };
        // read after `rhs` and the indexes ran: either may write another part of the local
        let root = self.assigned_root(expr, local)?;
        let rebuilt = self.replaced(expr, root, &positions, assigned)?;
        self.locals.insert(local, rebuilt);
        Ok(())
    }

    /// The value `local`, which the assignment `expr` writes into, holds now.
    fn assigned_root(&self, expr: BodyExpressionId, local: DeclarationId) -> Result<TypeConstant, ConstFault> {
        self.locals.get(&local).copied().ok_or_else(|| ConstFault::Dynamic { expression: expr, what: "a local whose value the run gives".to_string() })
    }

    /// The part of `whole` at `positions`.
    fn part_at(&self, expr: BodyExpressionId, whole: TypeConstant, positions: &[usize]) -> Result<TypeConstant, ConstFault> {
        let mut value = whole;
        for at in positions {
            let (_, parts) = self.parts_of(expr, value, "an assignment into a value")?;
            value = parts.get(*at).copied().ok_or_else(|| ConstFault::Panic { expression: expr, what: format!("the index {at} is out of range for an array of {} elements (§1.5.25)", parts.len()) })?;
        }
        Ok(value)
    }

    /// The position each step of a place names, the index expressions folded in order.
    fn positions(&mut self, steps: &[PlaceStep], bindings: &Bindings) -> Result<Vec<usize>, ConstFault> {
        let mut positions = Vec::new();
        for step in steps {
            positions.push(match step {
                PlaceStep::Field(at) => *at,
                PlaceStep::Element(index) => {
                    let folded = self.fold(*index, bindings)?;
                    match self.saturated_integer(*index, folded) {
                        Some(at) if at >= 0 => usize::try_from(at).unwrap_or(usize::MAX),
                        _ => return Err(ConstFault::panicked(*index, "an element index below zero")),
                    }
                }
            });
        }
        Ok(positions)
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
