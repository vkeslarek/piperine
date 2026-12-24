//! Ranges and iterators: the types of a range expression and of the sequences a `for` and the methods of H.5 to H.7 read
//! (docs/spec Part I §1.5.11, §1.8.9, H.5 to H.7).
//!
//! A range expression is a [`CheckedType::Range`]; `iter()` of an array and the adaptors give a
//! [`CheckedType::Iterator`]. Every element is a value: a closure takes the element, never a reference.
//! Every method of H.5 to H.7 is typed from the signature its `extern "intrinsic"` declaration in `std/sequences.msl` writes.

use crate::msl::Span;
use crate::pom::{BodyExpressionId, FileId, GenericArgumentNode, GenericArgumentsNode, LanguageItem, PathId};

use super::ExpressionTyping;
use crate::types::generics::bounds::BoundCheck;
use crate::types::traits::derives::DerivedTrait;
use crate::types::CheckedType;

impl ExpressionTyping<'_, '_> {
    /// The range expression `lo..hi` with some bounds missing: both bounds one integer or float
    /// type (§1.5.11); it is iterable (H.6 rule 3) when both bounds are there and the type is an
    /// integer. `..` takes its type from a range expected of it (`check`); with none it has no type to give the elements.
    pub(super) fn range_expression(&mut self, file: FileId, span: Span, lo: Option<BodyExpressionId>, hi: Option<BodyExpressionId>) -> Option<CheckedType> {
        let (first, second) = match (lo, hi) {
            (Some(lo), Some(hi)) => self.in_typing_order(lo, hi),
            (Some(only), None) | (None, Some(only)) => (only, only),
            (None, None) => {
                self.coded(file, "E0181", span, "the range `..` has no bound to take the type of its elements from: write the type where it is used (§1.4.4)".to_string(), "element type unknown");
                return None;
            }
        };
        // a float literal's width nothing fixed has its default, `f64` (§1.4.2); a float of a written width keeps it
        let element = self.infer(first)?;
        let element = if element.is_integer() || !self.state.literals.takes(&element, &CheckedType::F64) { element } else { CheckedType::F64 };
        if !(element.is_integer() || element.is_float()) {
            let span = self.state.design.expression_node(first).span;
            self.checker.mismatch_text(file, span, "an integer or a float type", &element.name(self.checker.state.design));
            return None;
        }
        if second != first {
            self.check(second, &element);
        }
        let iterable = lo.is_some() && hi.is_some() && element.is_integer();
        Some(CheckedType::Range { element: Box::new(element), iterable })
    }

    /// `Range<T>` or `Iterator<T>` written as a type (H.9): the range or the iterator over `T`, a range iterable over the
    /// types [`Self::is_iterable_element`] admits and an iterator not known to be reversible. Both are elaboration values: naming
    /// the type gives them the positions of P2.7 and no `Repr`.
    pub(in crate::types) fn sequence_type(&mut self, item: LanguageItem, path: PathId, file: FileId, span: Span) -> Option<CheckedType> {
        let segment = self.state.design.path_node(path).segments.last().cloned();
        let written = segment.as_ref().map_or_else(String::new, |segment| segment.name.text.clone());
        let element = match segment.and_then(|segment| segment.arguments) {
            Some(GenericArgumentsNode::Angle { ref arguments, .. }) if let [GenericArgumentNode::Type(element)] = arguments.as_slice() => self.lower_type(*element)?,
            _ => {
                self.coded(file, "E0187", span, format!("`{written}` takes one generic argument, the type of its elements (H.9)"), "one type argument");
                return None;
            }
        };
        Some(match item {
            LanguageItem::Range => CheckedType::Range { iterable: self.is_iterable_element(&element), element: Box::new(element) },
            _ => CheckedType::Iterator { element: Box::new(element), reversible: false },
        })
    }

    /// Whether a range over `element` with both bounds is an iterator (H.6 rule 3): `element` is an integer type, or a type
    /// parameter whose bound is the total order the integers alone of a range's types have.
    fn is_iterable_element(&mut self, element: &CheckedType) -> bool {
        match element {
            CheckedType::Param(parameter) => BoundCheck::new(self).parameter_has(*parameter, DerivedTrait::Ord.item()),
            other => other.is_integer(),
        }
    }

    /// The element type and reversibility of `ty` read as an iterator (H.6 rule 3, H.7 rule 1): an
    /// iterator, or a range over an integer type with both bounds. `None` for anything else.
    fn sequence_of(ty: &CheckedType) -> Option<(&CheckedType, bool)> {
        match ty {
            CheckedType::Iterator { element, reversible } => Some((element, *reversible)),
            CheckedType::Range { element, iterable: true } => Some((element, true)),
            _ => None,
        }
    }

    /// The element type a `for` binds over `iter`: an array gives its elements by value, a range
    /// and an iterator their elements (§1.8.9). Anything else is `E0180`.
    pub(in crate::types) fn iteration_element(&mut self, iter: BodyExpressionId) -> Option<CheckedType> {
        let found = self.infer(iter)?;
        match &found {
            CheckedType::Array(element, _) => Some((**element).clone()),
            other => match Self::sequence_of(other) {
                Some((element, _)) => Some(element.clone()),
                None => {
                    let file = self.file_of_expression(iter);
                    let span = self.state.design.expression_node(iter).span;
                    self.checker.mismatch_text(file, span, "an array, an integer range or an iterator", &found.name(self.checker.state.design));
                    None
                }
            },
        }
    }
}
