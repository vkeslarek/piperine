//! `LastAcceptedPrinter`: the last-accepted sites of a body (§14.15, ABI §6.1.2).
//!
//! A site's input is the argument of a core module, evaluated at every accepted solution whatever control flow
//! surrounds the call (§14 rule 9): `terms_block` binds it as `last_accepted<k>_input_`, outside every condition
//! (`InputBindings`). The site's two terms write the output pin `last_accepted<k>.value` (its own value `u`) and
//! `-last_accepted<k>_input_`: the solver adds the value the second wrote at the last accepted solution, and the first
//! makes the pin equal to it. No function of its own and no partial: the contribution is a constant of the solve.

use piperine_plan::PlanSource;

use crate::TranspileError;
use crate::print::analog::inputs::InputBindings;
use crate::print::{AnalogPrinter, Text};

/// Prints the last-accepted sites of one body from its plan.
#[derive(Debug)]
pub struct LastAcceptedPrinter<'p, 'a> {
    printer: &'p AnalogPrinter<'a>,
}

impl<'p, 'a> LastAcceptedPrinter<'p, 'a> {
    /// The printer of `printer`'s body.
    pub fn new(printer: &'p AnalogPrinter<'a>) -> LastAcceptedPrinter<'p, 'a> {
        LastAcceptedPrinter { printer }
    }

    /// The variable that holds the input of site `k`: `last_accepted0_input_`.
    pub fn input_name(k: u32) -> String {
        Text::generated(&format!("last_accepted{k}_input"))
    }

    /// The `let` of each site's input, in site order, and what it reads.
    pub fn states(&self) -> Result<InputBindings, TranspileError> {
        let mut states = InputBindings::default();
        for (k, site) in self.printer.body.last_accepted().iter().enumerate().filter(|(k, _)| self.printer.is_solved(PlanSource::LastAccepted(*k as u32))) {
            states.bind(self.printer, &Self::input_name(k as u32), &[], site.input)?;
        }
        Ok(states)
    }
}
