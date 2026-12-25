//! `NoisePrinter`: the noise sources of a body (analog-operators, design mechanism 3).
//!
//! A source is the `NOISE` input `noise:<k>`. Every read of its result is a read of the input's
//! `VALUE` (`ExpressionPrinter` prints the variable `noise<k>_input_`; a reaction or a guard prints
//! `0.0`, the value at every accepted solution). The one function `noise` writes the
//! `PSD` of every input from the densities, an array a block gives over the cone they read: the
//! statements of the `analog` block that bind what they read come first, each once however many
//! densities read it (one may read
//! `freq()`: the assembly runs the function only in a noise sweep, so `k / freq().powf(e)` is never
//! evaluated at `freq() == 0`, §14.8.3). A density that is negative or not finite is the fault
//! 454 naming the source and the frequency it was read at.

use piperine_ir::ExpressionId;
use piperine_plan::{FunctionPlan, PlanMode, PlanSource, PlanTarget};

use crate::print::frame::FrameAccess;
use crate::TranspileError;
use crate::print::{AnalogPrinter, Text};

/// Prints the noise sources of one body from its plan.
#[derive(Debug)]
pub struct NoisePrinter<'p, 'a> {
    printer: &'p AnalogPrinter<'a>,
}

impl<'p, 'a> NoisePrinter<'p, 'a> {
    /// The printer of `printer`'s body.
    pub fn new(printer: &'p AnalogPrinter<'a>) -> NoisePrinter<'p, 'a> {
        NoisePrinter { printer }
    }

    /// The variable that holds the input value of source `k`: `noise0_input_`.
    pub fn input_name(k: u32) -> String {
        Text::generated(&format!("noise{k}_input"))
    }

    /// `noise_densities_block` and `noise_densities`, for function `k` of the plan, which runs
    /// `PlanMode::Noise`: the densities of the sources, a block over the params and the frequency run over
    /// `f64`, each written to its input's `PSD`, with the fault 454 for a density that is negative or
    /// not finite.
    pub fn densities(&self, k: usize) -> Result<String, TranspileError> {
        let printer = self.printer;
        let Some(f) = printer.plan.functions().get(k).filter(|f| f.mode == PlanMode::Noise) else {
            return Err(printer.unsupported(&format!("function {k} as the noise density function")));
        };
        let densities: Vec<ExpressionId> = printer.body.noise_sources().iter().map(|source| source.density).collect();
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().collect();
        // the block takes what the densities read; the frequency a fault names stays with the function
        let used = printer.input_slice(f.mode, &densities).sources;
        let block_reads: Vec<(usize, PlanSource)> = reads.iter().copied().filter(|(_, s)| used.contains(s)).collect();
        let mut t = Text::new();
        self.block(&mut t, f, &densities, &block_reads)?;
        let names: Vec<String> = f.reads.iter().map(|s| printer.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| printer.write_name(*w)).collect();
        t.line(&format!("// function {k} `noise`: reads {}; writes {} @ {}", names.join(", "), writes.join(", "), printer.function_origin(k)));
        t.line("fn noise_densities(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {");
        let bound: Vec<(usize, PlanSource)> = reads.iter().copied().filter(|(_, s)| used.contains(s) || *s == PlanSource::Frequency).collect();
        let mut body = printer.bind_reads(f, &bound)?;
        body.push(format!("let densities_ = Self::noise_densities_block::<f64>({});", printer.block_arguments(&block_reads)));
        body.extend(self.write_lines(f)?);
        body.push("Ok(())".to_string());
        t.indented(|t| body.iter().for_each(|line| t.line(line)));
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// `noise_densities_block`, generic over the real: the statements the `densities` read, then the densities as an array.
    fn block(&self, t: &mut Text, f: &FunctionPlan, densities: &[ExpressionId], reads: &[(usize, PlanSource)]) -> Result<(), TranspileError> {
        let printer = self.printer;
        let values = densities.iter().map(|density| printer.values_in(f.mode).expression(*density)).collect::<Result<Vec<_>, _>>()?;
        t.comment(&format!("{}: the densities of its noise sources", Text::body_label(printer.body.name())), printer.body.origin());
        t.line(&format!("fn noise_densities_block<R: RuntimeReal>({}) -> [R; {}] {{", printer.block_params(reads)?, densities.len()));
        printer.input_block(t, f.mode, densities, format!("[{}]", values.join(", ")))?;
        t.line("}");
        t.line("");
        Ok(())
    }

    /// The lines that judge each density of `f` and write it, in write order.
    fn write_lines(&self, f: &FunctionPlan) -> Result<Vec<String>, TranspileError> {
        let printer = self.printer;
        let mut lines = Vec::with_capacity(2 * f.writes.len());
        for (j, write) in f.writes.iter().enumerate() {
            let PlanTarget::NoiseDensity(source) = write else {
                return Err(printer.unsupported(&format!("the write {write:?} of the noise density function")));
            };
            let Some(noise) = printer.body.noise_sources().get(*source as usize) else {
                return Err(printer.unsupported(&format!("noise source {source}, which the body does not have")));
            };
            let label = noise.group.as_ref().map_or_else(|| source.to_string(), |group| format!("{source} `{}`", Text::in_format(group)));
            let density = format!("densities_[{j}]");
            // the frequency the density was read at, which every fault names
            let frequency = printer.read_name(PlanSource::Frequency);
            lines.push(format!("if !({density} >= 0.0 && {density}.is_finite()) {{ return Err(Fault::new(454, format!(\"E0454: noise source {label} has the density {{}} at {{}} Hz\", {density}, {frequency}))); }}"));
            lines.push(FrameAccess::write(j, &density));
        }
        Ok(lines)
    }
}
