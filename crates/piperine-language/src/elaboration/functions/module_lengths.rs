//! The array lengths a module writes over its own params (`[f64; n]`, `Tail<{ n }>`, §8.1.2), compared where the params have their
//! values: a pair that met inside the module in each body it is lowered to, and a value given to one of its params or ports where
//! it is placed, the length wanted over the params of the module placed and the one found over those of the body that places it.
//! Two lengths that differ are `E0180`. A length with no value is refused where its type is lowered.

use std::collections::BTreeMap;

use piperine_ir::TypeConstant;

use super::instances::FunctionInstance;
use super::FunctionLowering;
use crate::elaboration::constants::Bindings;
use crate::pom::{BodyExpressionId, DeclarationId};
use crate::types::{ConstTerm, Length, Obligation};

/// What the const parameters and the module params of one body stand for.
struct LengthReading {
    /// The params of the module, as the evaluator reads them.
    params: Bindings,
    /// Every integer parameter and param by its declaration.
    values: BTreeMap<DeclarationId, u128>,
}

impl LengthReading {
    /// `params` of a module with `generic`, the integers its generic arguments stand for.
    fn new(params: Bindings, generic: BTreeMap<DeclarationId, u128>) -> LengthReading {
        let mut values = generic;
        values.extend(params.integers().into_iter().filter_map(|(param, number)| u128::try_from(number).ok().map(|number| (param, number))));
        LengthReading { params, values }
    }
}

impl FunctionLowering<'_, '_, '_> {
    /// Discharges what `module` owes in the body being lowered, whose params are its key values: `E0180` for two lengths that
    /// differ, `E0104` for a length over a generic parameter and a param that does not fold.
    pub(in crate::elaboration) fn discharge_body(&mut self, module: DeclarationId) {
        let obligations = self.state.types.body_obligations(module).to_vec();
        if obligations.is_empty() {
            return;
        }
        let name = self.state.design.declaration_data(module).name.as_ref().map_or_else(String::new, |name| name.text.clone());
        let reading = self.reading_of_the_body();
        for obligation in obligations {
            let fault = match &obligation {
                Obligation::SameLength { file, span, expected, found, under } => {
                    let wanted = LengthReading { params: reading.params.clone(), values: self.values_under(under, &reading.values) };
                    let lengths = self.length_read(expected, &wanted).zip(self.length_read(found, &reading));
                    lengths.filter(|(wanted, given)| wanted != given).map(|(wanted, given)| (*file, Self::lengths_differ(&name, wanted, given, *span)))
                }
                Obligation::Where { .. } | Obligation::Constant { .. } => self.length_fault(&name, &obligation, &reading.values),
            };
            if let Some((file, fault)) = fault {
                self.report(file, fault);
            }
        }
    }

    /// Whether each of `given`, the values a placement of `module` gives its params and ports, has the lengths the module declares,
    /// its `params` and its generic arguments known: `E0180` at the value that has not. The values read the params `caller` of the
    /// frame that places it.
    pub(in crate::elaboration) fn given_lengths_agree(&mut self, (module, instance): (DeclarationId, Option<&FunctionInstance>), (caller, params): (&Bindings, &Bindings), given: &[BodyExpressionId]) -> bool {
        let owed: Vec<Obligation> = given.iter().flat_map(|value| self.state.types.given_obligations(*value)).cloned().collect();
        if owed.is_empty() {
            return true;
        }
        let name = match instance {
            Some(instance) => instance.name(self),
            None => self.state.design.declaration_data(module).name.as_ref().map_or_else(String::new, |name| name.text.clone()),
        };
        let caller = LengthReading::new(caller.clone(), self.reading_of_the_body().values);
        let placed = LengthReading::new(params.clone(), instance.map(|instance| self.instance_values(instance)).unwrap_or_default());
        let mut agree = true;
        for obligation in owed {
            let Obligation::SameLength { file, span, expected, found, .. } = &obligation else { continue };
            let given = self.length_read(found, &caller);
            // the length the module writes is read under its own generic arguments
            let outer = instance.map(|instance| self.elaboration.state.constants.set_substitution(self.instance_substitution(instance.item, &instance.arguments)));
            let wanted = self.length_read(expected, &placed);
            if let Some(outer) = outer {
                self.state.constants.set_substitution(outer);
            }
            if let Some((wanted, given)) = wanted.zip(given).filter(|(wanted, given)| wanted != given) {
                self.report(*file, Self::lengths_differ(&name, wanted, given, *span));
                agree = false;
            }
        }
        agree
    }

    /// What the parameters of the body being lowered stand for: its generic arguments and its key values.
    fn reading_of_the_body(&self) -> LengthReading {
        let mut generic = self.substituted_values();
        generic.extend(self.enclosing_values());
        LengthReading::new(self.state.structure.body_keys.clone(), generic)
    }

    /// The number of elements `length` stands for over `reading`: an expression has the value the evaluator gives it, which wraps
    /// at the type it is written with (§1 rule 6), else the one it folds to.
    fn length_read(&mut self, length: &Length, reading: &LengthReading) -> Option<i128> {
        if let Length::Generic(ConstTerm::Expression(expression)) = length
            && let Ok(TypeConstant::Integer(count)) = self.state.constants.value(*expression, &reading.params)
        {
            return Some(count);
        }
        self.length_value(length, &reading.values)
    }
}
