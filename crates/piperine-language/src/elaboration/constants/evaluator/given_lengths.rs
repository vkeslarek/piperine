//! The lengths of the values a placement or a template gives to the params and ports of a module (§8.1.2), read where the values are
//! written: the module that takes them may be placed in another one, which reads none of the names a length there is written over.

use super::{Bindings, ConstEval};
use crate::msl::Span;
use crate::pom::{BodyExpressionId, FileId};
use crate::types::{ConstTerm, Length, Obligation};

/// A length of a value given to a param or a port of a placed module, with the one the module declares there.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::elaboration) struct GivenLength {
    /// The file of the place the two lengths met.
    pub(in crate::elaboration) file: FileId,
    /// The place they met.
    pub(in crate::elaboration) span: Span,
    /// The value given.
    pub(in crate::elaboration) value: BodyExpressionId,
    /// The length declared, read through the placement that gives `value`.
    pub(in crate::elaboration) wanted: ConstTerm,
    /// The length the value has where it is written.
    pub(in crate::elaboration) found: i128,
}

impl ConstEval<'_, '_> {
    /// The lengths `values`, given to params or ports of a module, have where they are written, `params` bound: each is compared where
    /// the module is placed. A length with no value here is refused where its type is lowered.
    pub(in crate::elaboration) fn given_lengths(&mut self, values: &[BodyExpressionId], params: &Bindings) -> Vec<GivenLength> {
        let outer = self.set_frame_params(self.frame_params().overlaid(params));
        let mut lengths = Vec::new();
        for value in values {
            for obligation in self.types.given_obligations(*value).to_vec() {
                let Obligation::SameLength { file, span, expected, found, .. } = obligation else { continue };
                let [expected, found] = [expected, found].map(Length::into_term);
                let is_declared = |term: &ConstTerm| term.placed_terms().iter().any(|placed| placed.placement() == *value);
                let (wanted, own) = if is_declared(&expected) { (expected, found) } else { (found, expected) };
                if let Some(found) = self.term_value(&own, params) {
                    lengths.push(GivenLength { file, span, value: *value, wanted: self.settled_here(&wanted), found });
                }
            }
        }
        self.set_frame_params(outer);
        lengths
    }

    /// `term` with each argument it is given that has a value here replaced by it: another body reads none of its names.
    fn settled_here(&self, term: &ConstTerm) -> ConstTerm {
        match term {
            ConstTerm::Given(given) => ConstTerm::Given(Box::new(given.with_arguments(&|argument| argument.replacing_terms(&|held| Some(self.number_of(held).map_or_else(|| self.settled_here(held), ConstTerm::Value)))))),
            _ => term.clone(),
        }
    }
}
