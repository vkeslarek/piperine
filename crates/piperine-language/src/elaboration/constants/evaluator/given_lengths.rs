//! The lengths of the values a placement or a template gives to the params and ports of a module (§8.1.2), read where the values are
//! written: the module that takes them may be placed in another one, which reads none of the names a length there is written over.

use super::{Bindings, ConstEval, PlacedLength};
use crate::elaboration::constants::PlacedLengths;
use crate::msl::Span;
use crate::pom::{BodyExpressionId, BodyFieldInitializer, DeclarationId, DeclarationKind, FileId, PomResolution};
use crate::types::{CheckedType, ConstTerm, GenericValue, Length, LengthMeasure, LengthMeeting, Obligation, Substitution};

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
    /// The length of the value, as it is written there.
    pub(in crate::elaboration) own: ConstTerm,
    /// The number it is there, `None` for one with no value.
    pub(in crate::elaboration) found: Option<i128>,
    /// What the two count.
    pub(in crate::elaboration) measure: LengthMeasure,
    /// Which rule compares them.
    pub(in crate::elaboration) meeting: LengthMeeting,
}

/// What a placement, or a template, gives the params the lengths of its module are over.
pub(in crate::elaboration) struct GivenParams<'a> {
    /// The block it writes.
    pub(in crate::elaboration) fields: &'a [BodyFieldInitializer],
    /// The params known already: those of the template it goes through.
    pub(in crate::elaboration) known: &'a Bindings,
    /// The generic arguments of the module.
    pub(in crate::elaboration) substitution: &'a Substitution,
    /// What the caller's names stand for.
    pub(in crate::elaboration) caller: &'a Bindings,
}

impl ConstEval<'_, '_> {
    /// The lengths wanted of `values`, what a placement gives: the expected type of a value fixes a generic argument no argument of
    /// a call does (`t: make()` of `t: [f64; n]`, §3.8.5), and the `n` it is over is the one the placement gives.
    pub(in crate::elaboration) fn wanted_lengths(&mut self, values: impl Iterator<Item = BodyExpressionId>, given: &GivenParams<'_>) -> PlacedLengths {
        let mut lengths = PlacedLengths::new();
        for value in values {
            for placed in self.types.given_terms(value).to_vec() {
                let mut params = given.known.clone();
                for param in placed.term().module_params(self.design) {
                    self.bind_given_param(param, given, &mut params, &mut Vec::new());
                }
                let outer = (self.set_frame_params(params.clone()), self.set_substitution(given.substitution.clone()));
                let number = self.term_value(placed.term(), &params);
                self.set_frame_params(outer.0);
                self.set_substitution(outer.1);
                if let Some(number) = number {
                    lengths.insert(placed, PlacedLength::One(number));
                }
            }
        }
        lengths
    }

    /// Folds the lengths wanted of the values of the template block `fields`, whose names `bindings` binds, for the frame being lowered.
    pub(in crate::elaboration) fn hold_template_lengths(&mut self, fields: &[BodyFieldInitializer], bindings: &Bindings) {
        let substitution = self.substitution().clone();
        let given = GivenParams { fields, known: &Bindings::new(), substitution: &substitution, caller: bindings };
        let lengths = self.wanted_lengths(fields.iter().map(|field| field.value), &given);
        self.hold_placed(lengths);
    }

    /// Binds `param` in `params` to what the placement gives it, else to its default over the params it reads. One that does not fold
    /// stays unbound: its own fold reports it. `open` are the params whose defaults are being read.
    fn bind_given_param(&mut self, param: DeclarationId, given: &GivenParams<'_>, params: &mut Bindings, open: &mut Vec<DeclarationId>) {
        if params.get(param).is_some() || open.contains(&param) {
            return;
        }
        if let Some(field) = given.fields.iter().find(|field| field.resolution == PomResolution::Declaration(param)) {
            if let Ok(value) = self.value(field.value, given.caller) {
                params.bind(param, value);
            }
            return;
        }
        let DeclarationKind::Param(declared) = &self.design.declaration_data(param).kind else { return };
        let Some(default) = declared.default else { return };
        open.push(param);
        for read in ConstTerm::Expression(default).module_params(self.design) {
            self.bind_given_param(read, given, params, open);
        }
        open.pop();
        let outer = (self.set_frame_params(params.clone()), self.set_substitution(given.substitution.clone()));
        let value = self.value(default, params);
        self.set_frame_params(outer.0);
        self.set_substitution(outer.1);
        if let Ok(value) = value {
            params.bind(param, value);
        }
    }

    /// The lengths `lengths`, read through placements, are known to the frame being lowered from here on.
    pub(in crate::elaboration) fn hold_placed(&mut self, lengths: PlacedLengths) {
        self.frame_params.hold_placed(lengths);
    }

    /// The lengths `values`, given to params or ports of a module, have where they are written, `params` bound: each is compared where
    /// the module is placed, one with no value here too, which that comparison refuses.
    pub(in crate::elaboration) fn given_lengths(&mut self, values: &[BodyExpressionId], params: &Bindings) -> Vec<GivenLength> {
        let outer = self.set_frame_params(self.frame_params().overlaid(params));
        let mut lengths = Vec::new();
        for value in values {
            for obligation in self.types.given_obligations(*value).to_vec() {
                let Obligation::SameLength { file, span, expected, found, measure, meeting, .. } = obligation else { continue };
                let [expected, found] = [expected, found].map(Length::into_term);
                let is_declared = |term: &ConstTerm| term.placed_terms().iter().any(|placed| placed.placement() == *value);
                let (wanted, own) = if is_declared(&expected) { (expected, found) } else { (found, expected) };
                let found = self.term_value(&own, params);
                lengths.push(GivenLength { file, span, value: *value, wanted: self.settled_here(&wanted), own, found, measure, meeting });
            }
        }
        self.set_frame_params(outer);
        lengths
    }

    /// `term` with each argument it is given that has a value here replaced by it: another body reads none of its names.
    ///
    /// The walk recurses by calls the compiler sees, never through a closure lent as `dyn Fn`: a release build inlines a
    /// cycle hidden that way into its caller without end.
    fn settled_here(&self, term: &ConstTerm) -> ConstTerm {
        let ConstTerm::Given(given) = term else { return term.clone() };
        let arguments = given.arguments().map(|argument| self.settled_argument(argument)).collect();
        ConstTerm::Given(Box::new(given.taking(arguments)))
    }

    /// The generic argument `argument` with each const term it is or holds settled here.
    fn settled_argument(&self, argument: &GenericValue) -> GenericValue {
        match argument {
            GenericValue::Const(term) => GenericValue::Const(self.settled_term(term)),
            GenericValue::Type(held) => GenericValue::Type(self.settled_within(held)),
            GenericValue::Function(_) | GenericValue::Closure(_) => argument.clone(),
        }
    }

    /// The type `held` with each const term it holds settled here: the terms are settled first, then put in their places.
    fn settled_within(&self, held: &CheckedType) -> CheckedType {
        let settled: Vec<(ConstTerm, ConstTerm)> = held.const_terms().into_iter().map(|written| (self.settled_term(&written), written)).collect();
        held.replacing_terms(&|term| settled.iter().find(|(_, written)| written == term).map(|(settled, _)| settled.clone()))
    }

    /// The const term `held` as its number here, else with its own arguments settled.
    fn settled_term(&self, held: &ConstTerm) -> ConstTerm {
        self.number_of(held).map_or_else(|| self.settled_here(held), ConstTerm::Value)
    }
}
