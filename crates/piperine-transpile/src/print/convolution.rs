//! `ConvolutionPrinter`: the convolution sites of a body (§14.14, ABI §6.1.1).
//!
//! A site's input is the argument of a core module, evaluated at every accepted solution whatever control flow
//! surrounds the call (§14 rule 9): `terms_block` binds it first, as `convolution<k>_input_`, before the block and
//! outside every condition. The site's two terms write the output pin `convolution<k>.value` (its own value `u`)
//! and `-convolution<k>_input_`. Its kernel is written by three functions of its own, each a block generic over
//! `RuntimeReal` run over `f64`: `convolution<k>_kernel` calls the `second_integral` closure at the lag the solver
//! asks for, `convolution<k>_steady` evaluates `steady`, `convolution<k>_response` calls the `response` closure at
//! the analysis frequency and writes its two halves. `convolution<k>_tolerances` writes the tolerance pins the site
//! gives. None declares a partial (ABI §7.3, condition 4); a value that is not finite is the solver's to refuse
//! (`E0507`, §14.14.11).

use std::collections::BTreeSet;

use piperine_ir::{ConvolutionSite, Expression, ExpressionId};
use piperine_plan::{FunctionPlan, PlanMode, PlanSource, PlanTarget};

use crate::TranspileError;
use crate::print::frame::FrameAccess;
use crate::print::{AnalogPrinter, ExpressionPrinter, Text};

/// The bindings of a body's convolution inputs: the lines, and the reads they use.
#[derive(Debug, Default)]
pub struct ConvolutionStates {
    /// The `let` of every site's input, in site order.
    pub lines: Vec<String>,
    /// The reads the bindings use.
    pub sources: BTreeSet<PlanSource>,
}

/// What one kernel function of a site computes, as its block returns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KernelPart {
    /// The second integral at the lag: one real.
    SecondIntegral,
    /// The steady gain: one real.
    Steady,
    /// The frequency response: a real and an imaginary part.
    Response,
}

impl KernelPart {
    /// The part function `f` of the plan computes, with its site; `None` for any other function.
    fn of(f: &FunctionPlan) -> Option<(KernelPart, u32)> {
        match f.mode {
            PlanMode::ConvolutionKernel(k) => Some((KernelPart::SecondIntegral, k)),
            PlanMode::ConvolutionSteady(k) => Some((KernelPart::Steady, k)),
            PlanMode::ConvolutionResponse(k) => Some((KernelPart::Response, k)),
            _ => None,
        }
    }

    /// The suffix of the function's name: `kernel`, `steady`, `response`.
    fn suffix(self) -> &'static str {
        match self {
            KernelPart::SecondIntegral => "kernel",
            KernelPart::Steady => "steady",
            KernelPart::Response => "response",
        }
    }

    /// The expression of `site` the part evaluates.
    fn expression(self, site: &ConvolutionSite) -> ExpressionId {
        match self {
            KernelPart::SecondIntegral => site.second_integral,
            KernelPart::Steady => site.steady,
            KernelPart::Response => site.response,
        }
    }

    /// The read the closure of the part is called at: the lag or the frequency; none for the steady gain.
    fn argument(self, f: &FunctionPlan) -> Option<PlanSource> {
        match self {
            KernelPart::SecondIntegral => f.reads.iter().copied().find(|s| matches!(s, PlanSource::KernelLag(_))),
            KernelPart::Steady => None,
            KernelPart::Response => Some(PlanSource::Frequency),
        }
    }
}

/// Prints the convolution sites of one body from its plan.
#[derive(Debug)]
pub struct ConvolutionPrinter<'p, 'a> {
    printer: &'p AnalogPrinter<'a>,
}

impl<'p, 'a> ConvolutionPrinter<'p, 'a> {
    /// The printer of `printer`'s body.
    pub fn new(printer: &'p AnalogPrinter<'a>) -> ConvolutionPrinter<'p, 'a> {
        ConvolutionPrinter { printer }
    }

    /// The variable that holds the input of site `k`: `convolution0_input_`.
    pub fn input_name(k: u32) -> String {
        Text::generated(&format!("convolution{k}_input"))
    }

    /// The `let` of each site's input, in site order, and what it reads. None reads a local: the elaborator lowers
    /// the input standalone.
    pub fn states(&self) -> Result<ConvolutionStates, TranspileError> {
        let body = self.printer.body;
        let mut states = ConvolutionStates::default();
        for (k, site) in body.convolutions().iter().enumerate() {
            let k = k as u32;
            let mut locals = BTreeSet::new();
            self.printer.reads(site.input, PlanMode::Terms, &mut locals, &mut states.sources);
            if !locals.is_empty() {
                return Err(self.printer.unsupported(&format!("the input of convolution site {k}, which reads a local")));
            }
            states.lines.push(format!("let {} = {};", Self::input_name(k), self.printer.values.expression(site.input)?));
        }
        Ok(states)
    }

    /// The value of the closure or function `e` of `site` called at `argument`, lent as a `&dyn Fn` whose
    /// signature types its parameter: `{ let call_: &dyn Fn(R) -> R = &(move |lag| ..); call_(kernel_lag_) }`,
    /// printed over the site's own locals.
    fn called(&self, site: &ConvolutionSite, e: ExpressionId, argument: &str) -> Result<String, TranspileError> {
        let body = self.printer.body;
        let values = ExpressionPrinter::of_body(self.printer.ir, body).with_reads(AnalogPrinter::expression_reads(body)).with_locals(body, &site.locals);
        let callee = match self.printer.ir.expression(e) {
            Expression::Closure { .. } => values.closure(e)?,
            _ => values.expression(e)?,
        };
        // the closure's parameter takes its type from the `Fn` it is lent as
        let returns = if e == site.response { "(R, R)" } else { "R" };
        Ok(format!("{{ let call_: &dyn Fn(R) -> {returns} = &({callee}); call_({argument}) }}"))
    }

    /// `convolution<k>_<part>_block` and `convolution<k>_<part>`, for function `k` of the plan, which runs
    /// `PlanMode::ConvolutionKernel`, `ConvolutionSteady` or `ConvolutionResponse`.
    pub fn kernel(&self, k: usize) -> Result<String, TranspileError> {
        let printer = self.printer;
        let Some((f, (part, index))) = printer.plan.functions().get(k).and_then(|f| KernelPart::of(f).map(|p| (f, p))) else {
            return Err(printer.unsupported(&format!("function {k} as a convolution kernel function")));
        };
        let Some(site) = printer.body.convolutions().get(index as usize) else {
            return Err(printer.unsupported(&format!("convolution site {index}, which the body does not have")));
        };
        let expression = part.expression(site);
        let value = match part.argument(f) {
            Some(argument) => self.called(site, expression, &printer.read_name(argument))?,
            None => printer.values.expression(expression)?,
        };
        let name = format!("convolution{index}_{}", part.suffix());
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().collect();
        let (mut locals, mut used) = (BTreeSet::new(), BTreeSet::new());
        printer.reads(expression, f.mode, &mut locals, &mut used);
        used.extend(part.argument(f));
        let block_reads: Vec<(usize, PlanSource)> = reads.iter().copied().filter(|(_, s)| used.contains(s)).collect();
        let returns = if part == KernelPart::Response { "(R, R)" } else { "R" };
        let mut t = Text::new();
        t.comment(&format!("{}.convolution {index}: its {}", printer.body.name(), part.suffix()), &site.origin);
        t.line(&format!("fn {name}_block<R: RuntimeReal>({}) -> {returns} {{", printer.block_params(&block_reads)?));
        t.indented(|t| t.line(&value));
        t.line("}");
        t.line("");
        let names: Vec<String> = f.reads.iter().map(|s| printer.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| printer.write_name(*w)).collect();
        t.line(&format!("// function {k} `convolution{index}.{}`: reads {}; writes {} @ {}", part.suffix(), names.join(", "), writes.join(", "), printer.function_origin(k)));
        t.line(&format!("fn {name}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        let mut body = printer.bind_reads(&reads)?;
        let arguments = printer.block_arguments(&block_reads);
        match f.writes.as_slice() {
            [PlanTarget::KernelValue(_) | PlanTarget::SteadyGain(_)] => {
                body.push(format!("let value_ = Self::{name}_block::<f64>({arguments});"));
                body.push(FrameAccess::write(0, "value_"));
            }
            [PlanTarget::Response(_)] => {
                body.push(format!("let (real_, imaginary_) = Self::{name}_block::<f64>({arguments});"));
                body.push(FrameAccess::write(0, "[real_, imaginary_]"));
            }
            other => return Err(printer.unsupported(&format!("the writes {other:?} of a kernel function of convolution site {index}"))),
        }
        body.push("Ok(())".to_string());
        Self::close(t, &body)
    }

    /// `convolution<k>_tolerances`, for function `k` of the plan, which runs `PlanMode::ConvolutionTolerances`: the
    /// tolerances the site gives, a block over the params run over `f64`, written to their pins.
    pub fn tolerances(&self, k: usize) -> Result<String, TranspileError> {
        let printer = self.printer;
        let Some((f, index)) = printer.plan.functions().get(k).and_then(|f| match f.mode {
            PlanMode::ConvolutionTolerances(s) => Some((f, s)),
            _ => None,
        }) else {
            return Err(printer.unsupported(&format!("function {k} as a convolution tolerance function")));
        };
        let Some(site) = printer.body.convolutions().get(index as usize) else {
            return Err(printer.unsupported(&format!("convolution site {index}, which the body does not have")));
        };
        let name = format!("convolution{index}_tolerances");
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().collect();
        let mut values = Vec::with_capacity(f.writes.len());
        for w in &f.writes {
            let given = match w {
                PlanTarget::ConvolutionRelativeTolerance(_) => site.relative_tolerance,
                PlanTarget::ConvolutionAbsoluteTolerance(_) => site.absolute_tolerance,
                _ => None,
            };
            let Some(given) = given else {
                return Err(printer.unsupported(&format!("the write {w:?} of the tolerances of convolution site {index}")));
            };
            values.push(printer.values.expression(given)?);
        }
        let mut t = Text::new();
        t.comment(&format!("{}.convolution {index}: its compaction tolerances", printer.body.name()), &site.origin);
        t.line(&format!("fn {name}_block<R: RuntimeReal>({}) -> [R; {}] {{", printer.block_params(&reads)?, values.len()));
        t.indented(|t| t.line(&format!("[{}]", values.join(", "))));
        t.line("}");
        t.line("");
        let names: Vec<String> = f.reads.iter().map(|s| printer.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| printer.write_name(*w)).collect();
        t.line(&format!("// function {k} `convolution{index}.tolerances`: reads {}; writes {} @ {}", names.join(", "), writes.join(", "), printer.function_origin(k)));
        t.line(&format!("fn {name}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        let mut body = printer.bind_reads(&reads)?;
        body.push(format!("let values_ = Self::{name}_block::<f64>({});", printer.block_arguments(&reads)));
        for j in 0..values.len() {
            body.push(FrameAccess::write(j, &format!("values_[{j}]")));
        }
        body.push("Ok(())".to_string());
        Self::close(t, &body)
    }

    /// Closes the function whose body is `body`, and the text.
    fn close(mut t: Text, body: &[String]) -> Result<String, TranspileError> {
        t.indented(|t| {
            for line in body {
                t.line(line);
            }
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }
}
