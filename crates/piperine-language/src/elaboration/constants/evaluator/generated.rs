//! A module-body `let` written in generation, folded (part III §8.2.23, §8.2.24): read inside the generation `for`s that
//! declare it, whose ordinals and names the bindings hold, it is the value of that iteration; read outside a `for`, it is the
//! array of the values of the `for`'s iterations, one per ordinal, nested once for each such `for`. A `let` of a generation
//! `if` exists when its arm is taken: a read of one whose arm is not is `E0342`. One that only some iterations of a `for`
//! elaborate is an array with a gap: an element that exists is read by its index, one that does not is `E0342`, and the array has
//! no value as a whole (§8.2.7).

use piperine_ir::TypeConstant;

use super::composite::CompositeKind;
use super::{ArmValue, Bindings, ConstEval, ConstFault};
use crate::elaboration::digital::carrier_arrays::ArrayShape;
use crate::elaboration::structure::generated_arrays::GeneratedPlaces;
use crate::pom::{PomResolution, DeclarationId, DeclarationKind, BodyExpressionId, BodyExpressionKind, GenerationElseNode, GenerationData, PatternId};

/// One generation around a `let`, outermost first, as the evaluation needs it.
#[derive(Clone, Copy)]
enum GenerationLevel {
    /// The `for` `generation`, which binds `pattern` to each element of `iterable`. The bindings of a reader inside it hold the ordinal
    /// of the iteration under `generation`.
    For { generation: DeclarationId, pattern: PatternId, iterable: BodyExpressionId },
    /// An `if` whose condition is `cond`; the `let` is in its `then` arm when `then`, else in its `else` arm.
    If { condition: BodyExpressionId, then: bool },
}

/// What the iterations of a generation `for` bind.
enum GenerationIterations {
    /// The integers from `first` on, `trips` of them, each the value of every name of the pattern.
    Integers { first: i128, trips: i128 },
    /// What each name holds in each iteration.
    Elements(Vec<Vec<(DeclarationId, ArmValue)>>),
}

impl GenerationIterations {
    /// The number of iterations.
    fn trips(&self) -> i128 {
        match self {
            GenerationIterations::Integers { trips, .. } => *trips,
            GenerationIterations::Elements(elements) => elements.len() as i128,
        }
    }
}

/// One value of a body `let` within one evaluation: the same for every read of the name but for a `let` written in generation,
/// which has one per iteration.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct LetRead {
    /// The binding.
    binding: DeclarationId,
    /// The ordinal of each `for` around the `let`; `None` for one the reader is not inside.
    iteration: Vec<Option<i128>>,
    /// The elements read of the levels the reader is not inside.
    indexes: Vec<i128>,
}

/// A read of a `let` written in generation: what the levels around the `let` are folded for.
#[derive(Clone, Copy)]
pub(super) struct GeneratedRead<'a> {
    /// The expression that reads it.
    pub(super) expression: BodyExpressionId,
    /// The binding.
    pub(super) binding: DeclarationId,
    /// The value it is bound to.
    pub(super) value: BodyExpressionId,
    /// The indexes read of the levels the reader is not inside, outermost first; the levels after them are read whole.
    pub(super) indexes: &'a [i128],
}

impl GeneratedRead<'_> {
    /// `E0342` with the text `message`.
    fn absent(&self, message: String) -> ConstFault {
        ConstFault::Ungenerated { expression: self.expression, message }
    }
}

impl ConstEval<'_, '_> {
    /// The value of the module-body `let` `read` names, over `bindings`.
    pub(super) fn generated_let(&mut self, read: &GeneratedRead<'_>, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let levels = self.generation_levels(read.binding);
        self.fold_level(read, &levels, bindings, &mut Vec::new())
    }

    /// The value of the `let` of `read` under the generations `levels`, outermost first; `iteration` holds the ordinals taken in
    /// the `for`s around them that the reader is not inside (an arm one skips is then a gap, not an item that does not exist).
    fn fold_level(&mut self, read: &GeneratedRead<'_>, levels: &[GenerationLevel], bindings: &Bindings, iteration: &mut Vec<u64>) -> Result<TypeConstant, ConstFault> {
        let Some((level, inner)) = levels.split_first() else { return self.body_let_part(read.binding, read.value, bindings) };
        match *level {
            // the reader is inside this `for`: what it binds is the iteration's already
            GenerationLevel::For { generation, .. } if bindings.get(generation).is_some() => self.fold_level(read, inner, bindings, iteration),
            GenerationLevel::For { generation, pattern, iterable } => {
                let iterations = self.generation_iterations(read.expression, (pattern, iterable), bindings)?;
                let trips = iterations.trips();
                if let Some(index) = read.indexes.get(iteration.len()).copied() {
                    if !(0..trips).contains(&index) {
                        let name = self.binding_name(read.binding);
                        return Err(read.absent(format!("the element {index} of the generated array `{name}` does not exist: it has {trips} (§8.2.23)")));
                    }
                    iteration.push(index as u64);
                    let inside = self.inside_iteration((generation, pattern), &iterations, index, bindings);
                    let value = self.fold_level(read, inner, &inside, iteration);
                    iteration.pop();
                    return value;
                }
                let mut parts = Vec::new();
                for ordinal in 0..trips {
                    iteration.push(ordinal as u64);
                    let inside = self.inside_iteration((generation, pattern), &iterations, ordinal, bindings);
                    parts.push(self.fold_level(read, inner, &inside, iteration)?);
                    iteration.pop();
                }
                Ok(self.make(CompositeKind::Array, parts))
            }
            GenerationLevel::If { condition: cond, then } => match self.fold(cond, bindings)? {
                TypeConstant::Bool(taken) if taken == then => self.fold_level(read, inner, bindings, iteration),
                _ => {
                    let name = self.binding_name(read.binding);
                    if iteration.is_empty() {
                        return Err(read.absent(format!("`{name}` is declared in an arm of a generation that was not elaborated (§8.2.24)")));
                    }
                    let element = format!("{name}{}", ArrayShape::subscript_text(iteration));
                    Err(read.absent(GeneratedPlaces::absent_message(&name, &element, iteration.len() <= read.indexes.len())))
                }
            },
        }
    }

    /// What the iterations of the generation `for` that binds `pattern` to each element of `iterable` bind over `bindings`, for the read at
    /// `expr`.
    fn generation_iterations(&mut self, expr: BodyExpressionId, (pattern, iterable): (PatternId, BodyExpressionId), bindings: &Bindings) -> Result<GenerationIterations, ConstFault> {
        let BodyExpressionKind::Range { low: Some(low), high: Some(high), inclusive } = self.design.expression_node(iterable).kind else {
            return self.bound_elements(pattern, iterable, bindings).map(GenerationIterations::Elements);
        };
        let (first, last) = (self.integer_bound(expr, low, bindings)?, self.integer_bound(expr, high, bindings)?);
        Ok(GenerationIterations::Integers { first, trips: (last + i128::from(inclusive) - first).max(0) })
    }

    /// `bindings` inside the iteration `ordinal` of `iterations`, those of the `for` `generation` whose pattern is `pattern`.
    fn inside_iteration(&mut self, (generation, pattern): (DeclarationId, PatternId), iterations: &GenerationIterations, ordinal: i128, bindings: &Bindings) -> Bindings {
        let mut inside = bindings.clone();
        inside.bind(generation, TypeConstant::Integer(ordinal));
        match iterations {
            GenerationIterations::Integers { first, .. } => {
                for name in self.design.pattern_bindings(pattern) {
                    inside.bind(name, TypeConstant::Integer(first + ordinal));
                }
            }
            GenerationIterations::Elements(elements) => {
                for (name, value) in usize::try_from(ordinal).ok().and_then(|ordinal| elements.get(ordinal)).into_iter().flatten() {
                    match value {
                        ArmValue::Text(text) => self.bind_text(&mut inside, *name, text.clone()),
                        ArmValue::Constant(tree) => self.bind_tree(&mut inside, *name, tree),
                    }
                }
            }
        }
        inside
    }

    /// The iteration `bindings` stand in of each `for` around the `let` that binds `binding`, outermost first, up to the first `for` the
    /// reader is outside of.
    pub(super) fn ordinals_around(&self, binding: DeclarationId, bindings: &Bindings) -> Vec<i128> {
        let loops = self.generation_levels(binding).into_iter().filter_map(|level| match level {
            GenerationLevel::For { generation, .. } => Some(generation),
            GenerationLevel::If { .. } => None,
        });
        loops
            .map_while(|generation| match bindings.get(generation) {
                Some(TypeConstant::Integer(ordinal)) => Some(ordinal),
                _ => None,
            })
            .collect()
    }

    /// The name `binding` declares.
    fn binding_name(&self, binding: DeclarationId) -> String {
        self.design.declaration_data(binding).name.as_ref().map_or_else(String::new, |name| name.text.clone())
    }

    /// Whether the `let` that binds `binding` is written in generation.
    fn is_generated_let(&self, binding: DeclarationId) -> bool {
        Self::body_let_source(self.design, binding).is_some() && !self.generation_levels(binding).is_empty()
    }

    /// What tells a read of the `let` `binding` at the elements `indexes` over `bindings` from another: the iteration the reader
    /// is inside, one value per `for` around the `let`, and the elements.
    pub(super) fn let_read(&self, binding: DeclarationId, indexes: &[i128], bindings: &Bindings) -> LetRead {
        let iteration = self
            .generation_levels(binding)
            .into_iter()
            .filter_map(|level| match level {
                GenerationLevel::For { generation, .. } => Some(match bindings.get(generation) {
                    Some(TypeConstant::Integer(ordinal)) => Some(ordinal),
                    _ => None,
                }),
                GenerationLevel::If { .. } => None,
            })
            .collect();
        LetRead { binding, iteration, indexes: indexes.to_vec() }
    }

    /// The element the chain of indexes `expr` reads of a `let` written in generation, outside loops of its own (`c[1]`,
    /// `c[i][j]`): the value of that iteration alone. `None` for any other expression.
    pub(super) fn generated_element(&mut self, expr: BodyExpressionId, bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        let mut at = expr;
        let mut written = Vec::new();
        loop {
            match self.design.expression_node(at).kind {
                BodyExpressionKind::Parenthesized(inner) => at = inner,
                BodyExpressionKind::Index { index, .. } if matches!(self.design.expression_node(index).kind, BodyExpressionKind::Range { .. }) => return None,
                BodyExpressionKind::Index { expression, index } => {
                    written.push(index);
                    at = expression;
                }
                _ => break,
            }
        }
        let BodyExpressionKind::Path(path) = &self.design.expression_node(at).kind else { return None };
        let PomResolution::Declaration(binding) = self.design.path_node(*path).segments.last()?.resolution else { return None };
        if self.locals.contains_key(&binding) || bindings.get(binding).is_some() || !self.is_generated_let(binding) {
            return None;
        }
        let around = self.generation_levels(binding);
        let outside = around.iter().filter(|level| matches!(level, GenerationLevel::For { generation, .. } if bindings.get(*generation).is_none())).count();
        // an index past the generated levels reads inside an element: the base is folded as the element it is
        if written.is_empty() || written.len() > outside {
            return None;
        }
        written.reverse();
        let mut indexes = Vec::with_capacity(written.len());
        for index in written {
            let folded = match self.fold(index, bindings) {
                Ok(folded) => folded,
                Err(fault) => return Some(Err(fault)),
            };
            // an index that is no integer is the reader of an array's to refuse
            indexes.push(self.saturated_integer(index, folded)?);
        }
        Some(self.body_let_element(at, binding, &indexes, bindings))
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
                    levels.push(GenerationLevel::For { generation: parent, pattern: *pat, iterable: *iter });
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
