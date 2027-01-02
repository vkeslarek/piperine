//! `OutputPrinter`: the history sites only the host reads (`PlanMode::Output`, ABI §6.1).
//!
//! Such a site has one function, `<site>_output`, whose block gives the site's input, and for a delay the time too. Its term names no
//! pin, so the input is written as it is and not negated: the solver applies the operator to it and what the host observes reads the
//! output. The block runs the slice of the `analog` block and of the body's observation that the input reaches.

use piperine_ir::{ExpressionId, HistoryRole, HistorySiteId};
use piperine_plan::{PlanMode, PlanSource};

use crate::TranspileError;
use crate::print::analog::terms_function::TermsFunction;
use crate::print::{AnalogPrinter, Text};

/// Prints the functions of the history sites of one body that only the host reads.
#[derive(Debug)]
pub struct OutputPrinter<'p, 'a> {
    /// The printer of the body.
    printer: &'p AnalogPrinter<'a>,
}

impl<'p, 'a> OutputPrinter<'p, 'a> {
    /// The printer of `printer`'s body.
    pub fn new(printer: &'p AnalogPrinter<'a>) -> OutputPrinter<'p, 'a> {
        OutputPrinter { printer }
    }

    /// The name of the function of site `id`: `derivative0_output`.
    pub fn function_name(id: HistorySiteId) -> String {
        format!("{id}_output")
    }

    /// `<name>_block` and `<name>`, for function `k` of the plan.
    pub fn function(&self, k: usize, name: &str) -> Result<String, TranspileError> {
        let printer = self.printer;
        let planned = printer.plan.functions().get(k).and_then(|function| match function.mode {
            PlanMode::Output(site) => Some((function, site)),
            _ => None,
        });
        let Some((function, site)) = planned.and_then(|(function, id)| Some((function, printer.body.history_sites().get(id)?))) else {
            return Err(printer.unsupported(&format!("function {k} as the function of a site only the host reads")));
        };
        let value = |expression: ExpressionId| printer.site_input(function.mode, &site.locals, expression);
        let mut outputs = vec![value(site.input)?];
        let [time, bound] = [HistoryRole::Time, HistoryRole::Maximum].map(|role| site.computed(role).map(|(_, argument)| argument));
        if let (Some(time), Some(bound)) = (time, bound) {
            outputs.push(format!("{{ let (time_, bound_): (R, R) = ({}, {}); time_.min(bound_) }}", value(time)?, value(bound)?));
        }
        let expressions: Vec<ExpressionId> = [Some(site.input), time, bound].into_iter().flatten().collect();
        let slice = printer.input_slice(function.mode, &expressions);
        let reads: Vec<(usize, PlanSource)> = function.reads.iter().copied().enumerate().filter(|(_, read)| slice.sources.contains(read)).collect();
        let mut text = Text::new();
        text.comment(&format!("{}: the input of a site only the host reads", Text::body_label(printer.body.name())), &site.origin);
        text.line(&format!("fn {name}_block<R: RuntimeReal>({}) -> [R; {}] {{", printer.block_params(&reads)?, outputs.len()));
        printer.input_block(&mut text, function.mode, &expressions, format!("[{}]", outputs.join(", ")))?;
        text.line("}");
        text.line("");
        TermsFunction::of_signals(printer, function, &reads, name).print(&mut text, k)?;
        let mut printed = text.finish();
        printed.pop();
        Ok(printed)
    }
}
