//! The function values a value may carry, wherever it is read (§14.2.3, "The refusal of a call"): the named functions a function value
//! can be, and those the values of an enum over the leaves of chosen closures hold as what their closures captured.
//!
//! `held_functions` says what one local holds at one point. Here the question is about every value that can reach an expression,
//! whatever the order the code runs in, but for a read of a function whose value is known where it stands: a closure that wraps itself in a loop holds a value of its own enum, of no known depth, and
//! each of them holds the same functions. The answer follows every write of the locals the value is read from, so it is true at any
//! point; a source it cannot follow leaves no answer, and a call that needs one is refused.
//!
//! The answer goes where the value goes: to what an arm of a dispatch binds, and to the params of a function that calls itself, whose
//! tangent function is made once for each answer it is called with.

use std::collections::{BTreeMap, BTreeSet};

use crate::ids::{ExpressionId, FunctionId, IrTypeId};
use crate::model::{Expression, IrOrigin, ValueType};

use super::shape::TangentShape;
use super::{Differentiation, NotDifferentiable};

/// Where a value holds a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FunctionPlace {
    /// The value is the function.
    Itself,
    /// A field of a variant of an enum the value is of or holds, at any depth.
    Field {
        /// The enum.
        value_type: IrTypeId,
        /// The variant.
        variant: u32,
        /// The position of the field in it.
        field: u32,
    },
}

/// The named functions a value may hold, by place. A place that is not here is one no value that reaches the code has.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CarriedFunctions {
    /// The functions of each place.
    places: BTreeMap<FunctionPlace, BTreeSet<FunctionId>>,
}

impl CarriedFunctions {
    /// The function every value holds at `place`, when it is one.
    fn the_one_at(&self, place: FunctionPlace) -> Option<FunctionId> {
        let mut functions = self.places.get(&place)?.iter();
        functions.next().copied().filter(|_| functions.next().is_none())
    }

    /// Adds what `other`, held at `place`, may hold: a function that is `other` itself is at `place`.
    fn join(&mut self, other: &CarriedFunctions, place: FunctionPlace) {
        for (at, functions) in &other.places {
            let at = if *at == FunctionPlace::Itself { place } else { *at };
            self.places.entry(at).or_default().extend(functions);
        }
    }

    /// Adds the function `function` at `place`.
    fn add(&mut self, place: FunctionPlace, function: FunctionId) {
        self.places.entry(place).or_default().insert(function);
    }
}

/// What a function is known to be given: the functions each param that holds one may hold, by the position of the param.
pub(crate) type GivenFunctions = BTreeMap<u32, CarriedFunctions>;

impl Differentiation<'_> {
    /// The functions `value` may hold wherever it is read; `None` for a value that holds none and where a source of it is not followed.
    pub(crate) fn carried_functions(&self, value: ExpressionId) -> Option<CarriedFunctions> {
        let frame = self.frame.as_ref()?;
        let mut carried = CarriedFunctions::default();
        let mut met = BTreeSet::new();
        // a value, the place it goes to, and the part of the value that goes there, the innermost field first
        let mut open = vec![(value, FunctionPlace::Itself, Vec::new())];
        while let Some((at, place, mut part)) = open.pop() {
            if !met.insert((at, place, part.clone())) {
                continue;
            }
            if part.is_empty() && !matches!(self.builder.expression_type(at)?, ValueType::Fn(..) | ValueType::Enum(_)) {
                return None;
            }
            match self.builder.expression_kind(at)? {
                Expression::FunctionRef(function) if part.is_empty() => carried.add(place, *function),
                Expression::If { then, otherwise, .. } => open.extend([(*then, place, part.clone()), (*otherwise, place, part)]),
                Expression::Block { value: Some(value), .. } => open.push((*value, place, part)),
                Expression::Field { expression, index } => {
                    part.push(*index);
                    open.push((*expression, place, part));
                }
                Expression::Tuple(parts) | Expression::StructOf { fields: parts, .. } => {
                    let held = *parts.get(part.pop()? as usize)?;
                    open.push((held, place, part));
                }
                Expression::Local(_) if part.is_empty() && let Some(function) = frame.function_reads.get(&at) => open.push((*function, place, part)),
                Expression::Local(local) => {
                    if frame.written_in_part.contains(local) {
                        return None;
                    }
                    let given = frame.given.get(local);
                    match given {
                        Some(None) => return None,
                        Some(Some(_)) if !part.is_empty() => return None,
                        Some(Some(given)) => carried.join(given, place),
                        None => {}
                    }
                    let writes = frame.writes.get(local).cloned().or_else(|| frame.bound_once(*local).map(|bound| vec![bound]));
                    if writes.is_none() && given.is_none() {
                        return None;
                    }
                    open.extend(writes.into_iter().flatten().map(|write| (write, place, part.clone())));
                }
                Expression::VariantOf { value_type, variant, fields } if part.is_empty() => {
                    for (field, held) in (0..).zip(fields) {
                        if self.builder.expression_type(*held).is_some_and(|held| TangentShape::holds_function(self.builder, held)) {
                            open.push((*held, FunctionPlace::Field { value_type: *value_type, variant: *variant, field }, Vec::new()));
                        }
                    }
                }
                _ => return None,
            }
        }
        Some(carried)
    }

    /// The functions the arguments of a call are known to give its params.
    pub(crate) fn given_functions(&self, arguments: &[ExpressionId]) -> GivenFunctions {
        let holds = |argument: ExpressionId| self.builder.expression_type(argument).is_some_and(|value_type| TangentShape::holds_function(self.builder, value_type));
        (0..).zip(arguments).filter(|(_, argument)| holds(**argument)).filter_map(|(param, argument)| Some((param, self.carried_functions(*argument)?))).collect()
    }

    /// Notes what the function `local`, a param or what an arm of a dispatch binds, holds: `carried`, or nothing known.
    pub(crate) fn note_carried(&mut self, local: u32, carried: Option<CarriedFunctions>, origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        let local_type = self.frame_mut(origin)?.local_type(local);
        let one = carried.as_ref().and_then(|carried| carried.the_one_at(FunctionPlace::Itself));
        let named = one.map(|function| self.add_expression(Expression::FunctionRef(function), local_type, origin));
        let frame = self.frame_mut(origin)?;
        frame.given.insert(local, carried);
        if !frame.holds(local) {
            frame.function_values.extend(named.map(|named| (local, named)));
        }
        Ok(())
    }

    /// Notes what each of `environment`, the locals the arm of the variant `variant` of a dispatch on `value` binds, holds.
    pub(crate) fn name_captured_functions(&mut self, value: ExpressionId, variant: u32, environment: &[u32], origin: &IrOrigin) -> Result<(), NotDifferentiable> {
        let ValueType::Enum(value_type) = self.type_of(value) else { return Ok(()) };
        if !TangentShape::holds_function(self.builder, &ValueType::Enum(value_type)) {
            return Ok(());
        }
        let carried = self.carried_functions(value);
        for (field, local) in (0..).zip(environment) {
            let local_type = self.frame_mut(origin)?.local_type(*local);
            if !TangentShape::holds_function(self.builder, &local_type) {
                continue;
            }
            let held = carried.as_ref().map(|carried| match local_type {
                ValueType::Fn(..) => {
                    let functions = carried.places.get(&FunctionPlace::Field { value_type, variant, field }).cloned().unwrap_or_default();
                    CarriedFunctions { places: BTreeMap::from([(FunctionPlace::Itself, functions)]) }
                }
                // a value the captured one holds is one the whole holds
                _ => carried.clone(),
            });
            self.note_carried(*local, held, origin)?;
        }
        Ok(())
    }
}
