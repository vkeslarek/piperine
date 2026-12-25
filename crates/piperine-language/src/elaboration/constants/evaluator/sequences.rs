//! Sequences in a const expression: ranges and arrays read as iterators, and the adapters and reductions of Appendix H.7.

use piperine_ir::{TypeConstant};
use super::control::{ControlArgument, FnValue};
use super::{CompositeKind, Bindings, ConstEval, ConstFault};
use crate::pom::{BodyExpressionId, BodyExpressionKind};
use std::cmp::Ordering;
use piperine_numbers::dynamic::DynamicInteger;
use crate::types::{CalleeMethod, CheckedType};

/// The most iterations a loop over a range has (§1 rule 11).
const MOST_ITERATIONS: usize = 1 << 24;

/// The integers a loop over a range with constant bounds counts.
pub(in crate::elaboration) enum CountedRange {
    /// Each integer, in order.
    Values(Vec<TypeConstant>),
    /// There are more than 2^24: how many, as a message says it.
    TooMany(String),
}

impl ConstEval<'_, '_> {
    /// The integers of the range from `first` to `last`, `last` among them when `inclusive`: the bounds are integers of any width, what
    /// the expression `low` and the other bound of the range fold to (§1.8.9).
    pub(in crate::elaboration) fn counted_range(&mut self, low: BodyExpressionId, (first, last): (TypeConstant, TypeConstant), inclusive: bool) -> Result<CountedRange, ConstFault> {
        if let (TypeConstant::Integer(first), TypeConstant::Integer(last)) = (first, last) {
            let end = last + i128::from(inclusive);
            if end - first > MOST_ITERATIONS as i128 {
                return Ok(CountedRange::TooMany((end - first).to_string()));
            }
            return Ok(CountedRange::Values((first..end).map(TypeConstant::Integer).collect()));
        }
        let ty = self.typed(low).ok_or_else(|| ConstFault::internal(low, "a bound of a range the checker gave no type"))?;
        let values = self.wide_values(low, &ty, (first, last), inclusive)?;
        let Some(values) = values else {
            let distance = self.integer_of(&ty, last).zip(self.integer_of(&ty, first)).and_then(|(last, first)| last.wrapping_sub(&first).to_i128());
            let count = distance.filter(|distance| *distance > 0).map(|distance| distance.saturating_add(i128::from(inclusive)));
            return Ok(CountedRange::TooMany(count.map_or_else(|| "past 2^64".to_string(), |count| count.to_string())));
        };
        Ok(CountedRange::Values(values))
    }

    /// The elements of the iterator, array or range `value` is, in order. `iterated` is the expression whose value `value` is,
    /// and `expr` the one a fault names. A range without both bounds, or over floats, is not an iterator (H.6 rule 3).
    pub(super) fn elements_of(&mut self, expr: BodyExpressionId, iterated: BodyExpressionId, value: TypeConstant) -> Result<Vec<TypeConstant>, ConstFault> {
        let (kind, parts) = self.parts_of(expr, value, "an iteration over a value")?;
        match kind {
            CompositeKind::Array => Ok(parts),
            CompositeKind::Range { low: true, high: true, inclusive } => match (parts[0], parts[1]) {
                (TypeConstant::Integer(first), TypeConstant::Integer(last)) => {
                    let end = if inclusive { last + 1 } else { last };
                    if end.saturating_sub(first) > (1 << 24) {
                        return Err(ConstFault::Panic { expression: expr, what: "an iteration over more than 2^24 values (§1 rule 11)".to_string() });
                    }
                    Ok((first..end).map(|v| TypeConstant::Integer(v)).collect())
                }
                (first, last) => self.wide_elements(expr, iterated, (first, last), inclusive),
            },
            _ => Err(ConstFault::mistyped(expr, "an iteration over a value that is not an array, a range or an iterator")),
        }
    }

    /// The integers of a range whose bounds are wider than 64 bits, in order, at most 2^24 of them as of any range.
    fn wide_elements(&mut self, expr: BodyExpressionId, iterated: BodyExpressionId, (first, last): (TypeConstant, TypeConstant), inclusive: bool) -> Result<Vec<TypeConstant>, ConstFault> {
        let ty = self.range_element(iterated).ok_or_else(|| ConstFault::internal(expr, "a range the checker gave no element type"))?;
        self.wide_values(expr, &ty, (first, last), inclusive)?.ok_or_else(|| ConstFault::Panic { expression: expr, what: "an iteration over more than 2^24 values (§1 rule 11)".to_string() })
    }

    /// The integers of type `ty`, wider than 64 bits, from `first` to `last`, in order, `expr` the expression a fault names; `None` for
    /// more than 2^24 of them.
    fn wide_values(&mut self, expr: BodyExpressionId, ty: &CheckedType, (first, last): (TypeConstant, TypeConstant), inclusive: bool) -> Result<Option<Vec<TypeConstant>>, ConstFault> {
        let (Some(first), Some(last), Some((width, signed))) = (self.integer_of(ty, first), self.integer_of(ty, last), ty.integer_shape()) else {
            return Err(ConstFault::mistyped(expr, "a range whose bounds are not integers"));
        };
        let one = DynamicInteger::from_i128(width, signed, 1);
        // the value 2^24 places past the first, unless the type has no such value
        let limit = first.wrapping_add(&DynamicInteger::from_i128(width, signed, MOST_ITERATIONS as i128));
        let past = limit.compare(&last);
        if limit.compare(&first) == Ordering::Greater && (past == Ordering::Less || (past == Ordering::Equal && inclusive)) {
            return Ok(None);
        }
        let (mut next, mut values) = (first, Vec::new());
        loop {
            let order = next.compare(&last);
            if order == Ordering::Greater || (order == Ordering::Equal && !inclusive) {
                return Ok(Some(values));
            }
            values.push(self.integer_constant(&next));
            if order == Ordering::Equal {
                return Ok(Some(values));
            }
            next = next.wrapping_add(&one);
        }
    }

    /// The type of the bounds of the range `expr` is, or of the receiver of the row `expr` calls.
    pub(super) fn range_element(&self, expr: BodyExpressionId) -> Option<CheckedType> {
        let element = |of: BodyExpressionId| match self.typed(of) {
            Some(CheckedType::Range { element, .. } | CheckedType::Iterator { element, .. }) => Some(*element),
            _ => None,
        };
        element(expr).or_else(|| match &self.design.expression_node(expr).kind {
            // the range of a `for` has its bounds' type alone
            BodyExpressionKind::Range { low: Some(bound), .. } | BodyExpressionKind::Range { high: Some(bound), .. } => self.typed(*bound),
            BodyExpressionKind::MethodCall { receiver, .. } => element(*receiver),
            BodyExpressionKind::Call { arguments, .. } => element(arguments.first()?.value),
            _ => None,
        })
    }

    /// A row of Appendix H.5 to H.7 over an array, a range or an iterator: `Some` result, `None`
    /// when `method` is not one of those rows.
    pub(super) fn sequence_row(&mut self, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Option<Result<TypeConstant, ConstFault>> {
        let is_row = matches!(
            method,
            CalleeMethod::ArrayLen | CalleeMethod::ArrayIter | CalleeMethod::RangeContains | CalleeMethod::RangeIsEmpty | CalleeMethod::IteratorMap | CalleeMethod::IteratorFilter | CalleeMethod::IteratorFold | CalleeMethod::IteratorZip | CalleeMethod::IteratorEnumerate | CalleeMethod::IteratorRev | CalleeMethod::IteratorAny | CalleeMethod::IteratorAll
        );
        is_row.then(|| self.run_row(expr, method, recv, args, bindings))
    }

    /// The function an argument of a row is: any value of a function type, a closure written in place, a `fn` name, a local
    /// that holds one, a field read, an `if` that chooses one or a tuple part alike (§22.10).
    pub(super) fn closure_argument(&mut self, expr: BodyExpressionId, arg: BodyExpressionId, bindings: &Bindings) -> Result<FnValue, ConstFault> {
        self.function_value(arg, bindings)?.ok_or(ConstFault::mistyped(expr, "an argument that is not a closure or a function"))
    }

    /// `function` called on `values`.
    pub(super) fn call_with(&mut self, expr: BodyExpressionId, function: &FnValue, values: Vec<TypeConstant>, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let arguments = values.into_iter().map(|value| ControlArgument { value: value }).collect();
        self.apply_value(expr, function.clone(), arguments, bindings)
    }

    /// `function` called on `values`, its result a `bool`.
    pub(super) fn test_with(&mut self, expr: BodyExpressionId, function: &FnValue, values: Vec<TypeConstant>, bindings: &Bindings) -> Result<bool, ConstFault> {
        match self.call_with(expr, function, values, bindings)? {
            TypeConstant::Bool(holds) => Ok(holds),
            _ => Err(ConstFault::mistyped(expr, "a closure that does not give a `bool`")),
        }
    }

    /// The type of the elements of the array, range or iterator `recv`, or else the type of `element`, an expression of that type.
    fn element_type(&self, recv: BodyExpressionId, element: BodyExpressionId) -> Option<CheckedType> {
        match self.typed(recv) {
            Some(CheckedType::Array(element, _) | CheckedType::Range { element, .. } | CheckedType::Iterator { element, .. }) => Some(*element),
            _ => self.typed(element),
        }
    }

    /// The `Some`/`None` of an optional element.
    pub(super) fn optional(&mut self, element: Option<TypeConstant>) -> TypeConstant {
        self.make(CompositeKind::optional(self.design, element.is_some()), element.into_iter().collect())
    }

    /// One row, its receiver and arguments evaluated here.
    pub(super) fn run_row(&mut self, expr: BodyExpressionId, method: CalleeMethod, recv: BodyExpressionId, args: &[BodyExpressionId], bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let receiver = self.fold(recv, bindings)?;
        let known = |value: bool| Ok(TypeConstant::Bool(value));
        let count = |value: usize| Ok(TypeConstant::Integer(value as i128));
        match method {
            CalleeMethod::ArrayLen => count(self.elements_of(expr, recv, receiver)?.len()),
            CalleeMethod::ArrayIter => {
                let elements = self.elements_of(expr, recv, receiver)?;
                Ok(self.make(CompositeKind::Array, elements))
            }
            CalleeMethod::RangeContains => {
                let own = self.element_type(recv, args[0]);
                self.range_contains(expr, receiver, own.as_ref(), args[0], bindings)
            }
            CalleeMethod::RangeIsEmpty => {
                let (kind, parts) = self.parts_of(expr, receiver, "`is_empty` of a value")?;
                let own = self.element_type(recv, recv);
                match (kind, parts.as_slice()) {
                    (CompositeKind::Range { low: true, high: true, inclusive }, [lo, hi]) => match self.ordering_of(expr, own.as_ref(), *lo, *hi)? {
                        Some(order) => known(!(if inclusive { order.is_le() } else { order.is_lt() })),
                        None => known(true),
                    },
                    // a range that lacks a bound has no end there to cross (H.6 rule 2)
                    _ => known(false),
                }
            }
            CalleeMethod::IteratorMap | CalleeMethod::IteratorFilter | CalleeMethod::IteratorAny | CalleeMethod::IteratorAll => {
                let function = self.closure_argument(expr, args[0], bindings)?;
                let elements = self.elements_of(expr, recv, receiver)?;
                self.adapt(expr, method, &function, elements, bindings)
            }
            CalleeMethod::IteratorFold => {
                let mut accumulator = self.fold(args[0], bindings)?;
                let function = self.closure_argument(expr, args[1], bindings)?;
                for element in self.elements_of(expr, recv, receiver)? {
                    accumulator = self.call_with(expr, &function, vec![accumulator, element], bindings)?;
                }
                Ok(accumulator)
            }
            CalleeMethod::IteratorZip => {
                let other = self.fold(args[0], bindings)?;
                let (first, second) = (self.elements_of(expr, recv, receiver)?, self.elements_of(args[0], args[0], other)?);
                let pairs = first.into_iter().zip(second).map(|(a, b)| self.make(CompositeKind::Tuple, vec![a, b])).collect();
                Ok(self.make(CompositeKind::Array, pairs))
            }
            CalleeMethod::IteratorEnumerate => {
                let elements = self.elements_of(expr, recv, receiver)?;
                let pairs = elements.into_iter().enumerate().map(|(k, x)| self.make(CompositeKind::Tuple, vec![TypeConstant::Integer(k as i128), x])).collect();
                Ok(self.make(CompositeKind::Array, pairs))
            }
            CalleeMethod::IteratorRev => {
                let mut elements = self.elements_of(expr, recv, receiver)?;
                elements.reverse();
                Ok(self.make(CompositeKind::Array, elements))
            }
            _ => Err(ConstFault::without_row(expr, "a row outside Appendix H.5 to H.7")),
        }
    }

    /// `map`, `filter`, `any` and `all`: the closure runs once per element in order; `any` and `all`
    /// stop at the element that decides (H.7 rule 10).
    pub(super) fn adapt(&mut self, expr: BodyExpressionId, method: CalleeMethod, function: &FnValue, elements: Vec<TypeConstant>, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        match method {
            CalleeMethod::IteratorMap => {
                let mut mapped = Vec::with_capacity(elements.len());
                for element in elements {
                    mapped.push(self.call_with(expr, function, vec![element], bindings)?);
                }
                Ok(self.make(CompositeKind::Array, mapped))
            }
            CalleeMethod::IteratorFilter => {
                let mut kept = Vec::new();
                for element in elements {
                    if self.test_with(expr, function, vec![element], bindings)? {
                        kept.push(element);
                    }
                }
                Ok(self.make(CompositeKind::Array, kept))
            }
            CalleeMethod::IteratorAny => {
                for element in elements {
                    if self.test_with(expr, function, vec![element], bindings)? {
                        return Ok(TypeConstant::Bool(true));
                    }
                }
                Ok(TypeConstant::Bool(false))
            }
            _ => {
                for element in elements {
                    if !self.test_with(expr, function, vec![element], bindings)? {
                        return Ok(TypeConstant::Bool(false));
                    }
                }
                Ok(TypeConstant::Bool(true))
            }
        }
    }

    /// `r.contains(x)` (H.6 rule 1): each bound the range has is tested; no float is in a range
    /// with a NaN bound.
    /// `own` is the type of the range's bounds.
    pub(super) fn range_contains(&mut self, expr: BodyExpressionId, range: TypeConstant, own: Option<&CheckedType>, sought: BodyExpressionId, bindings: &Bindings) -> Result<TypeConstant, ConstFault> {
        let value = self.fold(sought, bindings)?;
        let (kind, parts) = self.parts_of(expr, range, "`contains` of a value")?;
        let CompositeKind::Range { low, high, inclusive } = kind else {
            return Err(ConstFault::mistyped(expr, "`contains` of a value that is not a range"));
        };
        let mut holds = true;
        let mut bounds = parts.into_iter();
        if low {
            let lo = bounds.next().ok_or(ConstFault::mistyped(expr, "a range with no low bound"))?;
            holds &= self.ordering_of(expr, own, lo, value)?.is_some_and(|o| o.is_le());
        }
        if high {
            let hi = bounds.next().ok_or(ConstFault::mistyped(expr, "a range with no high bound"))?;
            holds &= self.ordering_of(expr, own, value, hi)?.is_some_and(|o| if inclusive { o.is_le() } else { o.is_lt() });
        }
        Ok(TypeConstant::Bool(holds))
    }
}
