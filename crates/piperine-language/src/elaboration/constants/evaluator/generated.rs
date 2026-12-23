//! A module-body `let` written in generation, folded (part III §8.2.23, §8.2.24): read inside the generation `for`s that
//! declare it, whose loop variables the bindings hold, it is the value of that iteration; read outside a `for`, it is the
//! array of the values of the `for`'s iterations, one per ordinal, nested once for each such `for`. A `let` of a generation
//! `if` exists when its arm is taken: a read of one whose arm is not is `E0342`, and one that only some iterations of a
//! `for` elaborate would make an array with gaps, refused by name.

use piperine_ir::TypeConstant;

use super::composite::CompositeKind;
use super::{Bindings, ConstEval, ConstFault};
use crate::refusal::forms::{StructureForm};
use crate::pom::{DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, GenerationElseNode, GenerationData, BodyPatternKind};

/// One generation around a `let`, outermost first, as the evaluation needs it.
#[derive(Clone, Copy)]
enum GenerationLevel {
    /// A `for` over `lo..hi` (`..=` when `inclusive`) whose variable is `variable`.
    For { variable: Option<DeclarationId>, low: BodyExpressionId, high: BodyExpressionId, inclusive: bool },
    /// An `if` whose condition is `cond`; the `let` is in its `then` arm when `then`, else in its `else` arm.
    If { condition: BodyExpressionId, then: bool },
}

impl ConstEval<'_, '_> {
    /// The value of the module-body `let` `binding` (its value `value`) read at `expr` over `bindings`.
    pub(super) fn generated_let(&mut self, expr: BodyExpressionId, binding: DeclarationId, value: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let levels = self.generation_levels(binding);
        self.fold_level(expr, binding, value, &levels, bindings, false)
    }

    /// The value of `value` under the generations `levels`, outermost first; `inside_for` when a `for` around them is being
    /// iterated here (an arm it skips is then a gap, not an item that does not exist).
    fn fold_level(&mut self, expr: BodyExpressionId, binding: DeclarationId, value: BodyExpressionId, levels: &[GenerationLevel], bindings: &Bindings, inside_for: bool) -> Result<TypeConstant, ConstFault> {
        let Some((level, inner)) = levels.split_first() else { return self.body_let_part(binding, value, bindings) };
        match *level {
            // the reader is inside this `for`: its variable is the iteration's constant already
            GenerationLevel::For { variable: Some(variable), .. } if bindings.get(variable).is_some() => self.fold_level(expr, binding, value, inner, bindings, inside_for),
            GenerationLevel::For { variable, low: lo, high: hi, inclusive } => {
                let (first, last) = (self.integer_bound(expr, lo, bindings)?, self.integer_bound(expr, hi, bindings)?);
                let mut parts = Vec::new();
                for at in first..last + i128::from(inclusive) {
                    let mut iteration = bindings.clone();
                    if let Some(variable) = variable {
                        iteration.bind(variable, TypeConstant::Integer(at));
                    }
                    parts.push(self.fold_level(expr, binding, value, inner, &iteration, true)?);
                }
                Ok(self.make(CompositeKind::Array, parts))
            }
            GenerationLevel::If { condition: cond, then } => match self.fold(cond, bindings)? {
                TypeConstant::Bool(taken) if taken == then => self.fold_level(expr, binding, value, inner, bindings, inside_for),
                _ if inside_for => Err(ConstFault::refused(expr, StructureForm::LetDeclaredInGenerationIfThatNot)),
                _ => {
                    let name = self.design.declaration_data(binding).name.as_ref().map_or_else(String::new, |n| n.text.clone());
                    Err(ConstFault::Ungenerated { expression: expr, message: format!("`{name}` is declared in an arm of a generation that was not elaborated (§8.2.24)") })
                }
            },
        }
    }

    /// The integer a bound of a generation range folds to.
    fn integer_bound(&mut self, expr: BodyExpressionId, bound: BodyExpressionId, bindings: &Bindings) -> Result<i128, ConstFault> {
        match self.fold(bound, bindings)? {
            TypeConstant::Integer(value) => Ok(value),
            _ => Err(ConstFault::mistyped(expr, "a generation range whose bound is not an integer")),
        }
    }

    /// The generations around the `let` that binds `binding`, outermost first; empty outside generation.
    fn generation_levels(&self, binding: DeclarationId) -> Vec<GenerationLevel> {
        let mut levels = Vec::new();
        let Some(mut child) = self.design.declaration_data(binding).parent else { return levels };
        while let Some(parent) = self.design.declaration_data(child).parent {
            match &self.design.declaration_data(parent).kind {
                DeclarationKind::Generation(GenerationData::For { pattern: pat, iter, .. }) => {
                    let BodyExpressionKind::Range { low: Some(lo), high: Some(hi), inclusive } = self.design.expression_node(*iter).kind else { break };
                    let variable = match self.design.pattern_node(*pat).kind {
                        BodyPatternKind::Identifier { binding, sub: None, .. } => Some(binding),
                        _ => None,
                    };
                    levels.push(GenerationLevel::For { variable, low: lo, high: hi, inclusive });
                }
                DeclarationKind::Generation(GenerationData::If { condition: cond, then, else_ }) => {
                    let in_then = then.contains(&child);
                    let in_else = matches!(else_, Some(GenerationElseNode::Block(items)) if items.contains(&child)) || matches!(else_, Some(GenerationElseNode::If(next)) if *next == child);
                    if in_then || in_else {
                        levels.push(GenerationLevel::If { condition: *cond, then: in_then });
                    }
                }
                DeclarationKind::Module(_) => break,
                _ => {}
            }
            child = parent;
        }
        levels.reverse();
        levels
    }
}
