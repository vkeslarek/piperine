//! The array lengths a module writes over its own params (`[f64; n]`, `Tail<{ n }>`, §8.1.2), compared where the params have their
//! values: a pair that met inside the module in each body it is lowered to, and a value given to one of its params or ports where
//! it is placed, the length wanted over the params of the module placed and the one found over those of the body that places it.
//! Two lengths that differ are `E0180`, `E0210` for an initial value, or `E0251` for what a carrier and its port carry. A length with no value is refused where its type is lowered.

use piperine_ir::TypeConstant;

use super::instances::FunctionInstance;
use super::FunctionLowering;
use crate::elaboration::constants::{Bindings, GivenLength, PlacedLength, PlacedLengths};
use crate::msl::Diagnostic;
use crate::pom::DeclarationId;
use crate::types::{ConstTerm, FoldValues, Length, LengthMeasure, LengthMeeting, Obligation, Substitution};

/// What the const parameters and the module params of one body stand for.
struct LengthReading {
    /// The params of the module, as the evaluator reads them.
    params: Bindings,
    /// Every parameter and param by its declaration.
    values: FoldValues,
}

impl LengthReading {
    /// `params` of a module with `generic`, the integers its generic arguments stand for.
    fn new(params: Bindings, generic: FoldValues) -> LengthReading {
        let mut values = generic;
        values.bind_params(&params);
        LengthReading { params, values }
    }
}

impl FunctionLowering<'_, '_, '_> {
    /// Discharges what `module` owes in the body being lowered, whose params are its key values: `E0180` for two lengths that
    /// differ and for one read through the instances of a generation that have different ones, `E0104` for a length over a generic
    /// parameter and a param that does not fold.
    pub(in crate::elaboration) fn discharge_body(&mut self, module: DeclarationId) {
        let mut obligations = self.state.types.body_obligations(module).to_vec();
        obligations.retain(|obligation| !self.is_in_an_untaken_arm(obligation));
        if obligations.is_empty() {
            return;
        }
        let name = self.state.design.declaration_data(module).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let reading = self.reading_of_the_body();
        for obligation in obligations {
            let fault = match &obligation {
                Obligation::SameLength { file, span, expected, found, under, meeting, measure } => {
                    if self.is_read_through_different_instances(expected) || self.is_read_through_different_instances(found) {
                        let message = format!("mismatched types in `{name}`: a {} read here is not the same in every instance of the generation it names", Self::word_of(*measure));
                        self.report(*file, Diagnostic::new(Self::code_of(*meeting), message, *span, Self::label_of(*measure)));
                        continue;
                    }
                    let wanted = LengthReading { params: reading.params.clone(), values: self.values_under(under, &reading.values) };
                    let (wanted, given) = (self.length_read(expected, &wanted), self.length_read(found, &reading));
                    let lengths = self.compared((name.as_str(), *measure), (*file, *span), (expected, wanted), (found, given));
                    lengths.filter(|(wanted, given)| wanted != given).map(|(wanted, given)| (*file, Self::lengths_differ_in((*meeting, *measure), &name, (wanted, given), *span)))
                }
                // folded as the lengths are, by the evaluator of the body, which reads a param of any type
                Obligation::Constant { expression, file, span, under } if under.is_empty() => {
                    let value = self.length_read(&Length::Generic(ConstTerm::Expression(*expression)), &reading);
                    Self::constant_fault(&name, (*file, *span), value.and_then(|value| u128::try_from(value).ok()))
                }
                Obligation::Where { .. } | Obligation::Constant { .. } => self.length_fault(&name, &obligation, &reading.values),
            };
            if let Some((file, fault)) = fault {
                self.report(file, fault);
            }
        }
    }

    /// Whether each of `given`, the lengths of the values a placement of `module` gives its params and ports, is the one the module
    /// declares, its `params` and its generic arguments known: `E0180` at the value that has another.
    pub(in crate::elaboration) fn given_lengths_agree(&mut self, (module, instance): (DeclarationId, Option<&FunctionInstance>), params: &Bindings, given: &[GivenLength]) -> bool {
        if given.is_empty() {
            return true;
        }
        let name = match instance {
            Some(instance) => instance.name(self),
            None => self.state.design.declaration_data(module).name.as_ref().map_or_else(String::new, |name| name.text.clone()),
        };
        let substitution = instance.map_or_else(|| self.state.constants.substitution().clone(), |instance| self.instance_substitution(instance.item, &instance.arguments));
        let mut agree = true;
        for length in given {
            let mut placed = PlacedLengths::new();
            for term in length.wanted.placed_terms().into_iter().filter(|term| term.placement() == length.value) {
                if let Some(number) = self.term_under(term.term(), params, &substitution) {
                    placed.insert(term, PlacedLength::One(number));
                }
            }
            let mut reading = self.state.constants.frame_params().clone();
            reading.hold_placed(placed);
            let outer = self.state.constants.set_frame_params(reading);
            let wanted = self.state.constants.number_of(&length.wanted);
            self.state.constants.set_frame_params(outer);
            let compared = self.compared((name.as_str(), length.measure), (length.file, length.span), (&Length::Generic(length.wanted.clone()), wanted), (&Length::Generic(length.own.clone()), length.found));
            if let Some(differing) = compared.filter(|(wanted, found)| wanted != found) {
                self.report(length.file, Self::lengths_differ_in((length.meeting, length.measure), &name, differing, length.span));
                agree = false;
            }
        }
        agree
    }

    /// The word a message calls a const term of a type by, for what it counts.
    fn word_of(measure: LengthMeasure) -> &'static str {
        match measure {
            LengthMeasure::Elements => "length",
            LengthMeasure::Bits => "width",
        }
    }

    /// The code of two const terms the rule `meeting` compares over the index of a generation, which has no one value.
    fn code_of(meeting: LengthMeeting) -> &'static str {
        match meeting {
            LengthMeeting::Value | LengthMeeting::InitialValue => "E0180",
            LengthMeeting::Connection => "E0251",
        }
    }

    /// The label of two const terms of a type that differ, for what they count.
    pub(super) fn label_of(measure: LengthMeasure) -> &'static str {
        match measure {
            LengthMeasure::Elements => "array lengths that differ",
            LengthMeasure::Bits => "number widths that differ",
        }
    }

    /// The number `term` is in an instance whose params are `params` and whose generic arguments are `substitution`.
    pub(in crate::elaboration) fn term_under(&mut self, term: &ConstTerm, params: &Bindings, substitution: &Substitution) -> Option<i128> {
        let outer = (self.state.constants.set_frame_params(params.clone()), self.elaboration.state.constants.set_substitution(substitution.clone()));
        let number = self.state.constants.term_value(term, params);
        self.state.constants.set_frame_params(outer.0);
        self.state.constants.set_substitution(outer.1);
        number
    }

    /// Whether `obligation` is written in an arm of a generation that this body does not elaborate: its lengths never meet.
    fn is_in_an_untaken_arm(&self, obligation: &Obligation) -> bool {
        let (file, span) = match obligation {
            Obligation::SameLength { file, span, .. } | Obligation::Constant { file, span, .. } => (*file, *span),
            Obligation::Where { .. } => return false,
        };
        self.state.structure.generated.untaken().any(|item| {
            let data = self.state.design.declaration_data(item);
            data.file == file && data.span.start <= span.start && span.end <= data.span.end
        })
    }

    /// Whether `length` is read through instances of a generation that have different ones there, or over the index of a generation,
    /// which gives each iteration its own.
    fn is_read_through_different_instances(&self, length: &Length) -> bool {
        length.term().is_some_and(|term| term.reads_a_generation_index(self.state.design) || term.placed_terms().iter().any(|placed| self.state.constants.frame_params().placed(placed) == Some(PlacedLength::Several)))
    }

    /// What the parameters of the body being lowered stand for: its generic arguments and its key values.
    fn reading_of_the_body(&self) -> LengthReading {
        let mut generic = self.substituted_values();
        generic.extend(self.enclosing_values());
        LengthReading::new(self.state.structure.body_keys.clone(), generic)
    }

    /// The number of elements `length` stands for over `reading`: an expression has the value the evaluator gives it, which wraps
    /// at the type it is written with (§1 rule 6), a `bool` as 0 or 1, else the one it folds to.
    fn length_read(&mut self, length: &Length, reading: &LengthReading) -> Option<i128> {
        if let Length::Generic(ConstTerm::Expression(expression)) = length
        {
            match self.state.constants.value(*expression, &reading.params) {
                Ok(TypeConstant::Integer(count)) => return Some(count),
                Ok(TypeConstant::Bool(flag)) => return Some(i128::from(flag)),
                _ => {}
            }
        }
        self.length_value(length, &reading.values)
    }
}
