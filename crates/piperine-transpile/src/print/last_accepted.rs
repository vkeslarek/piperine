//! `LastAcceptedPrinter`: the last-accepted sites of a body (§14.15, ABI §6.1.2).
//!
//! A site's input is the argument of a core module, evaluated at every accepted solution whatever control flow
//! surrounds the call (§14 rule 9): `terms_block` binds it first, as `last_accepted<k>_input_`, before the block and
//! outside every condition. The site's two terms write the output pin `last_accepted<k>.value` (its own value `u`) and
//! `-last_accepted<k>_input_`: the solver adds the value the second wrote at the last accepted solution, and the first
//! makes the pin equal to it. No function of its own and no partial: the contribution is a constant of the solve.

use std::collections::BTreeSet;

use piperine_plan::{PlanMode, PlanSource};

use crate::TranspileError;
use crate::print::{AnalogPrinter, Text};

/// The bindings of a body's last-accepted inputs: the lines, and the reads they use.
#[derive(Debug, Default)]
pub struct LastAcceptedStates {
    /// The `let` of every site's input, in site order.
    pub lines: Vec<String>,
    /// The reads the bindings use.
    pub sources: BTreeSet<PlanSource>,
}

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

    /// The `let` of each site's input, in site order, and what it reads. None reads a local: the elaborator lowers the
    /// input standalone.
    pub fn states(&self) -> Result<LastAcceptedStates, TranspileError> {
        let body = self.printer.body;
        let mut states = LastAcceptedStates::default();
        for (k, site) in body.last_accepted().iter().enumerate() {
            let k = k as u32;
            let mut locals = BTreeSet::new();
            self.printer.reads(site.input, PlanMode::Terms, &mut locals, &mut states.sources);
            if !locals.is_empty() {
                return Err(self.printer.unsupported(&format!("the input of last-accepted site {k}, which reads a local")));
            }
            states.lines.push(format!("let {} = {};", Self::input_name(k), self.printer.values.expression(site.input)?));
        }
        Ok(states)
    }
}
