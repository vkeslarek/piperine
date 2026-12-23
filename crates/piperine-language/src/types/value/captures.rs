//! The capture of a function type (§1.2.10, §1.2.11): only a closure that captures nothing has a type `fn(..) -> R`, so a
//! value whose type may be that of a closure that captures is refused where a written function pointer is wanted: it has
//! not the type the position requires (`E0180`). The capture is part of the type ([`Capture`]): a closure gives its own, a named `fn` none. Where values meet
//! (a local and every value assigned to it, the arms of an `if` or a `match`, the elements of an array, a generic argument
//! inferred from several values) the type takes a fresh variable that each value feeds, so the place has the capturing type
//! when one of them has it, whatever their order in the text. Every place a value takes a type it is checked against is a
//! coercion: where the type wanted is a written function pointer, a value that may capture is refused once every variable is
//! fed, at the end of the check.

use std::collections::BTreeSet;

use crate::msl::Span;
use crate::pom::{BodyExpressionId, FileId};
use crate::stack::Stack;

use super::ExpressionTyping;
use crate::types::{Capture, CaptureSource, CheckedType, GenericValue};

/// A value that may be a closure that captures, met where a written function pointer is wanted.
#[derive(Debug, Clone)]
struct PointerConversion {
    /// The file of the value.
    file: FileId,
    /// Where the value is written.
    span: Span,
    /// The capture of its function type.
    capture: Capture,
    /// The function pointer type wanted.
    wanted: CheckedType,
}

/// The capture variables of the check and the conversions to a function pointer that wait for them.
#[derive(Debug, Default)]
pub(in crate::types) struct CaptureVariables {
    /// What feeds each variable, by its number: the captures of the values that meet there.
    feeds: Vec<Vec<Capture>>,
    /// The conversions to a function pointer whose value is not known to capture nothing.
    conversions: Vec<PointerConversion>,
}

impl CaptureVariables {
    /// A variable nothing feeds yet.
    fn fresh(&mut self) -> CaptureSource {
        self.feeds.push(Vec::new());
        CaptureSource::Variable((self.feeds.len() - 1) as u32)
    }

    /// `ty` with the capture of each function type in it replaced by a fresh variable fed by that capture: the type of a
    /// place where other values may meet it, which they feed without feeding the value it came from.
    fn opened(&mut self, ty: &CheckedType) -> CheckedType {
        Stack::deep(|| self.opened_now(ty))
    }

    /// [`CaptureVariables::opened`] of one level of `ty`, on the stack there is.
    fn opened_now(&mut self, ty: &CheckedType) -> CheckedType {
        match ty {
            CheckedType::Fn(params, ret, capture) => {
                let variable = self.fresh();
                self.feed(variable, capture.clone());
                CheckedType::Fn(params.clone(), ret.clone(), Capture::Found(BTreeSet::from([variable])))
            }
            CheckedType::Array(element, length) => CheckedType::Array(Box::new(self.opened(element)), length.clone()),
            CheckedType::Tuple(items) => CheckedType::Tuple(items.iter().map(|item| self.opened(item)).collect()),
            CheckedType::Struct(nominal) | CheckedType::Enum(nominal) => {
                let mut opened = nominal.clone();
                opened.arguments = nominal.arguments.iter().map(|argument| self.opened_argument(argument)).collect();
                if matches!(ty, CheckedType::Struct(_)) { CheckedType::Struct(opened) } else { CheckedType::Enum(opened) }
            }
            other => other.clone(),
        }
    }

    /// A generic argument with its type opened.
    fn opened_argument(&mut self, argument: &GenericValue) -> GenericValue {
        match argument {
            GenericValue::Type(ty) => GenericValue::Type(self.opened(ty)),
            other => other.clone(),
        }
    }

    /// `capture` feeds `variable`.
    fn feed(&mut self, variable: CaptureSource, capture: Capture) {
        if let CaptureSource::Variable(index) = variable
            && let Some(feeds) = self.feeds.get_mut(index as usize)
        {
            feeds.push(capture);
        }
    }

    /// A value of type `found` takes the type `wanted`: each function type of `found` meets the one at the same place in
    /// `wanted`. A written function pointer waits to refuse a value that may capture; any other feeds its variables.
    fn convert(&mut self, file: FileId, span: Span, found: &CheckedType, wanted: &CheckedType) {
        Stack::deep(|| self.convert_now(file, span, found, wanted));
    }

    /// [`CaptureVariables::convert`] of one level of the two types, on the stack there is.
    fn convert_now(&mut self, file: FileId, span: Span, found: &CheckedType, wanted: &CheckedType) {
        match (found, wanted) {
            (CheckedType::Fn(.., capture), CheckedType::Fn(.., Capture::Pointer)) => {
                if capture.sources().next().is_some() {
                    self.conversions.push(PointerConversion { file, span, capture: capture.clone(), wanted: wanted.clone() });
                }
            }
            (CheckedType::Fn(.., capture), CheckedType::Fn(.., Capture::Found(sources))) => {
                for source in sources {
                    self.feed(*source, capture.clone());
                }
            }
            (CheckedType::Array(found, _), CheckedType::Array(wanted, _)) => self.convert(file, span, found, wanted),
            (CheckedType::Tuple(found), CheckedType::Tuple(wanted)) => found.iter().zip(wanted).for_each(|(found, wanted)| self.convert(file, span, found, wanted)),
            (CheckedType::Struct(found), CheckedType::Struct(wanted)) | (CheckedType::Enum(found), CheckedType::Enum(wanted)) => {
                for pair in found.arguments.iter().zip(&wanted.arguments) {
                    if let (GenericValue::Type(found), GenericValue::Type(wanted)) = pair {
                        self.convert(file, span, found, wanted);
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether a value of a function type with `capture` may be a closure that captures: a source is a closure that
    /// captures, or a variable something that captures feeds. `visited` holds the variables on the way, so a cycle ends.
    fn captures(&self, capture: &Capture, visited: &mut BTreeSet<u32>) -> bool {
        capture.sources().any(|source| match source {
            CaptureSource::Closure => true,
            CaptureSource::Variable(index) => visited.insert(index) && self.feeds.get(index as usize).is_some_and(|feeds| feeds.iter().any(|feed| self.captures(feed, visited))),
        })
    }

    /// Whether a value of type `found` may be a closure that captures, from what has fed its variables so far.
    fn may_capture(&self, found: &CheckedType) -> bool {
        matches!(found, CheckedType::Fn(.., capture) if self.captures(capture, &mut BTreeSet::new()))
    }

    /// The conversions whose value may capture, once every variable is fed: where each is written and the type wanted.
    fn refused(&self) -> Vec<(FileId, Span, CheckedType)> {
        self.conversions.iter().filter(|conversion| self.captures(&conversion.capture, &mut BTreeSet::new())).map(|conversion| (conversion.file, conversion.span, conversion.wanted.clone())).collect()
    }
}

impl ExpressionTyping<'_, '_> {
    /// The type of a place where values meet, from the type of the first: see [`CaptureVariables::opened`].
    pub(in crate::types) fn opened(&mut self, ty: &CheckedType) -> CheckedType {
        self.state.values.captures.opened(ty)
    }

    /// The type of a choice, from the type of the first of its values that gives one: see [`CheckedType::of_a_choice`].
    pub(super) fn opened_choice(&mut self, ty: &CheckedType) -> CheckedType {
        self.opened(ty).of_a_choice()
    }

    /// The value `expr`, found of type `found`, takes the type `wanted` it is checked against: a coercion (§1.2.11).
    pub(super) fn convert_capture(&mut self, expr: BodyExpressionId, found: &CheckedType, wanted: &CheckedType) {
        let file = self.file_of_expression(expr);
        let span = self.state.design.expression_node(expr).span;
        self.state.values.captures.convert(file, span, found, wanted);
    }

    /// Whether a value of type `found` may be a closure that captures: such a value has no function pointer type, so a
    /// cast to one is not a cast to its own type.
    pub(super) fn may_capture(&self, found: &CheckedType) -> bool {
        self.state.values.captures.may_capture(found)
    }

    /// `E0180` for each value that may be a closure that captures where a written function pointer `fn(..) -> R` is wanted
    /// (§1.2.10, §1.2.11): judged once the whole check has fed every variable.
    pub(in crate::types) fn refuse_capturing_pointers(&mut self) {
        for (file, span, wanted) in self.state.values.captures.refused() {
            let expected = wanted.name(self.state.design);
            let found = format!("a closure that captures, which has no function pointer type `{expected}`");
            self.mismatch_text(file, span, &expected, &found);
        }
    }
}
