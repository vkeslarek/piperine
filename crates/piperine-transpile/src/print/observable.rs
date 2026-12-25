//! `OperatingPointPrinter`: the function `operating_point` of a body (§21 rule 5, ABI §6.5).
//!
//! The function writes the operating-point variables of one group of the observable `let`s the plan carries, and nothing else: a
//! `let` that can panic apart from the others has a function of its own, `operating_point1` and on.
//! The solver evaluates it at an accepted solution only (ABI Annex D), so no Newton iteration pays for the `let`s it
//! reaches. It is two Rust functions. `operating_point_block<R: RuntimeReal>` is the backward slice of the `analog`
//! block from its end over the values of the observables: the top-level `let`s and assignments they reach, in source
//! order, then the values as a tuple, in the plan's write order. `operating_point` reads the cells the slice uses, runs
//! the block over `f64` and writes each value: an `f64` as a real, any other value as its pin bytes
//! (`runtime::Carried::write_pin`), the layout the plan gave its variable from the value's type. A slice that keeps a
//! statement holding a contribution or a trace leaves both out: a contribution is the business of `terms`, a trace is never
//! recorded by a function that writes no trace (ABI §6.6 rule 4).

use piperine_ir::{ExpressionId, ValueType};
use piperine_plan::{BodyPlan, FunctionPlan, PlanMode, PlanSource, PlanTarget};

use crate::TranspileError;
use crate::print::frame::FrameAccess;
use crate::print::analog::Slice;
use crate::print::{AnalogPrinter, Text};

/// Prints the operating-point variables of one body from its plan.
#[derive(Debug)]
pub struct OperatingPointPrinter<'p, 'a> {
    printer: &'p AnalogPrinter<'a>,
}

impl<'p, 'a> OperatingPointPrinter<'p, 'a> {
    /// The printer of `printer`'s body.
    pub fn new(printer: &'p AnalogPrinter<'a>) -> OperatingPointPrinter<'p, 'a> {
        OperatingPointPrinter { printer }
    }

    /// The name of the Rust function that runs function `k` of the plan, one of `PlanMode::OperatingPoint`.
    pub fn name(&self, k: usize) -> String {
        BodyPlan::operating_point_name(self.printer.plan.functions().iter().take(k).filter(|f| f.mode == PlanMode::OperatingPoint).count())
    }

    /// `operating_point_block` and `operating_point`, for function `k` of the plan, which runs `PlanMode::OperatingPoint`.
    pub fn function(&self, k: usize) -> Result<String, TranspileError> {
        let printer = self.printer;
        let Some(f) = printer.plan.functions().get(k).filter(|f| f.mode == PlanMode::OperatingPoint) else {
            return Err(printer.unsupported(&format!("function {k} as the operating-point function")));
        };
        let (values, name) = (self.values(&f.writes)?, self.name(k));
        let slice = printer.input_slice(PlanMode::OperatingPoint, &values);
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().filter(|(_, s)| slice.sources.contains(s)).collect();
        let mut t = Text::new();
        t.comment(&format!("{}: its operating-point variables", Text::body_label(printer.body.name())), printer.body.origin());
        self.block(&mut t, &name, &reads, &values, &slice)?;
        t.line("");
        let names: Vec<String> = f.reads.iter().map(|s| printer.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| printer.write_name(*w)).collect();
        t.line(&format!("// function {k} `{name}`: reads {}; writes {} @ {}", names.join(", "), writes.join(", "), printer.function_origin(k)));
        t.line(&format!("fn {name}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        let body = self.writer_lines(f, &name, &reads, &values, &writes)?;
        t.indented(|t| {
            for line in &body {
                t.line(line);
            }
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// The block of the function `name`, generic over the real: the statements of
    /// `slice`, then the `values` as a tuple.
    fn block(&self, t: &mut Text, name: &str, reads: &[(usize, PlanSource)], values: &[ExpressionId], slice: &Slice) -> Result<(), TranspileError> {
        let printer = self.printer;
        let mut types = Vec::with_capacity(values.len());
        let mut outputs = Vec::with_capacity(values.len());
        for value in values {
            types.push(printer.values.type_of(printer.ir.expression_type(*value))?);
            outputs.push(printer.values_in(PlanMode::OperatingPoint).expression(*value)?);
        }
        let mut lines = printer.slice_lines(PlanMode::OperatingPoint, slice)?;
        lines.push(format!("({},)", outputs.join(", ")));
        t.line(&format!("fn {name}_block<R: RuntimeReal>({}) -> ({},) {{", printer.block_params(reads)?, types.join(", ")));
        t.indented(|t| {
            for line in &lines {
                t.line(line);
            }
        });
        t.line("}");
        Ok(())
    }

    /// The body of the function `name`: the reads bound, the block run over `f64`, and each value written: an `f64` as a real,
    /// any other value as its pin bytes, which `runtime::Carried` lays out.
    fn writer_lines(&self, f: &FunctionPlan, name: &str, reads: &[(usize, PlanSource)], values: &[ExpressionId], writes: &[String]) -> Result<Vec<String>, TranspileError> {
        let printer = self.printer;
        let mut body = printer.bind_reads(f, reads)?;
        body.push(format!("let values_ = Self::{name}_block::<f64>({});", printer.block_arguments(reads)));
        for (j, value) in values.iter().enumerate() {
            body.push(format!("// write {j} `{}`: the value of its `let` at the accepted solution", writes[j]));
            if *printer.ir.expression_type(*value) == ValueType::F64 {
                body.push(FrameAccess::write(j, &format!("values_.{j}")));
            } else {
                body.push(FrameAccess::write_bytes(j, &format!("runtime::Carried::write_pin(values_.{j}, out_)")));
            }
        }
        body.push("Ok(())".to_string());
        Ok(body)
    }

    /// The value expression of each operating-point variable of `writes`, in write order; any other write is refused.
    fn values(&self, writes: &[PlanTarget]) -> Result<Vec<ExpressionId>, TranspileError> {
        let observables = self.printer.body.observables();
        writes
            .iter()
            .map(|w| match w {
                PlanTarget::OperatingPointVariable(k) => observables.get(*k as usize).map(|observable| observable.expression).ok_or_else(|| self.printer.unsupported(&format!("the operating-point variable of observable {k}"))),
                other => Err(self.printer.unsupported(&format!("the write {other:?} of the operating-point function"))),
            })
            .collect()
    }
}
