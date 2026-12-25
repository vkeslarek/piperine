//! `OutputPrinter`: the history sites only the host reads (`PlanMode::Output`, ABI §6.1).
//!
//! Such a site has one function, `<site>_output`, whose block gives the site's input, and for a delay the time too. Its term names no
//! pin, so the input is written as it is and not negated: the solver applies the operator to it and what the host observes reads the
//! output. The block runs the slice of the `analog` block and of the body's observation that the input reaches.

use piperine_ir::{ExpressionId, IrOrigin, Local};
use piperine_plan::{PlanMode, PlanSource, PlanTerm};

use crate::TranspileError;
use crate::print::analog::terms_function::TermsFunction;
use crate::print::{AnalogPrinter, Text};

/// Prints the functions of the history sites of one body that only the host reads.
#[derive(Debug)]
pub struct OutputPrinter<'p, 'a> {
    /// The printer of the body.
    printer: &'p AnalogPrinter<'a>,
}

/// What the function of one site gives.
struct SiteInputs<'a> {
    /// Where the site is written.
    origin: &'a IrOrigin,
    /// The site's own table of locals; empty where its expressions read those of the body.
    locals: &'a [Local],
    /// The input.
    input: ExpressionId,
    /// The time of a delay and its bound.
    delay: Option<(ExpressionId, ExpressionId)>,
}

impl SiteInputs<'_> {
    /// Every expression the function evaluates.
    fn expressions(&self) -> Vec<ExpressionId> {
        std::iter::once(self.input).chain(self.delay.into_iter().flat_map(|(time, bound)| [time, bound])).collect()
    }
}

impl<'p, 'a> OutputPrinter<'p, 'a> {
    /// The printer of `printer`'s body.
    pub fn new(printer: &'p AnalogPrinter<'a>) -> OutputPrinter<'p, 'a> {
        OutputPrinter { printer }
    }

    /// The name of the function of the site whose history term `term` is: `derivative0_output`.
    pub fn function_name(term: PlanTerm) -> String {
        match term {
            PlanTerm::DerivativeState(k) => format!("derivative{k}_output"),
            PlanTerm::DelayHistory(k) => format!("delay{k}_output"),
            PlanTerm::ConvolutionHistory(k) => format!("convolution{k}_output"),
            PlanTerm::LastAcceptedHistory(k) => format!("last_accepted{k}_output"),
            _ => "output".to_string(),
        }
    }

    /// `<name>_block` and `<name>`, for function `k` of the plan.
    pub fn function(&self, k: usize, name: &str) -> Result<String, TranspileError> {
        let printer = self.printer;
        let planned = printer.plan.functions().get(k).and_then(|function| match function.mode {
            PlanMode::Output(term) => Some((function, term)),
            _ => None,
        });
        let Some((function, site)) = planned.and_then(|(function, term)| Some((function, self.site(term)?))) else {
            return Err(printer.unsupported(&format!("function {k} as the function of a site only the host reads")));
        };
        let value = |expression: ExpressionId| printer.site_input(function.mode, site.locals, expression);
        let mut outputs = vec![value(site.input)?];
        if let Some((time, bound)) = site.delay {
            outputs.push(format!("{{ let (time_, bound_): (R, R) = ({}, {}); time_.min(bound_) }}", value(time)?, value(bound)?));
        }
        let expressions = site.expressions();
        let slice = printer.input_slice(function.mode, &expressions);
        let reads: Vec<(usize, PlanSource)> = function.reads.iter().copied().enumerate().filter(|(_, read)| slice.sources.contains(read)).collect();
        let mut text = Text::new();
        text.comment(&format!("{}: the input of a site only the host reads", Text::body_label(printer.body.name())), site.origin);
        text.line(&format!("fn {name}_block<R: RuntimeReal>({}) -> [R; {}] {{", printer.block_params(&reads)?, outputs.len()));
        printer.input_block(&mut text, function.mode, &expressions, format!("[{}]", outputs.join(", ")))?;
        text.line("}");
        text.line("");
        TermsFunction::of_signals(printer, function, &reads, name).print(&mut text, k)?;
        let mut printed = text.finish();
        printed.pop();
        Ok(printed)
    }

    /// What the function of the site whose history term `term` is gives; `None` for a term of no site.
    fn site(&self, term: PlanTerm) -> Option<SiteInputs<'a>> {
        let body = self.printer.body;
        match term {
            PlanTerm::DerivativeState(k) => body.derivatives().get(k as usize).map(|site| SiteInputs { origin: &site.origin, locals: &[], input: site.state, delay: None }),
            PlanTerm::DelayHistory(k) => body.delays().get(k as usize).map(|site| {
                let delay = Some((site.time, site.maximum.unwrap_or(site.time)));
                SiteInputs { origin: &site.origin, locals: &site.locals, input: site.input, delay }
            }),
            PlanTerm::ConvolutionHistory(k) => body.convolutions().get(k as usize).map(|site| SiteInputs { origin: &site.origin, locals: &site.locals, input: site.input, delay: None }),
            PlanTerm::LastAcceptedHistory(k) => body.last_accepted().get(k as usize).map(|site| SiteInputs { origin: &site.origin, locals: &[], input: site.input, delay: None }),
            _ => None,
        }
    }
}
