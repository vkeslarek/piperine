//! `OperatingPointPrinter`: the function `operating_point` of a body (§21 rule 5, ABI §6.5).
//!
//! The function writes the operating-point variable of every observable `let` the plan carries, and nothing else.
//! The solver evaluates it at an accepted solution only (ABI Annex D), so no Newton iteration pays for the `let`s it
//! reaches. It is two Rust functions. `operating_point_block<R: RuntimeReal>` is the backward slice of the `analog`
//! block from its end over the values of the observables: the top-level `let`s and assignments they reach, in source
//! order, then the values as a tuple, in the plan's write order. `operating_point` reads the cells the slice uses, runs
//! the block over `f64` and writes each value: an `f64` as a real, any other value as its pin bytes
//! (`runtime::Carried::write_pin`), the layout the plan gave its variable from the value's type. A slice that keeps a
//! statement holding a contribution or a trace gets the sums it adds to and a trace buffer of its own, which nothing reads: a contribution is the business of `terms`, a trace is never recorded by
//! a function that writes no trace (ABI §6.6 rule 4).

use piperine_ir::{ExpressionId, StatementId, ValueType};
use piperine_plan::{PlanMode, PlanSource, PlanTarget};

use crate::TranspileError;
use crate::print::frame::FrameAccess;
use crate::print::analog::Slice;
use crate::print::{AnalogPrinter, RecordPrinter, Text};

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

    /// Whether the declaration `line` (`let mut <name> = ..`) declares a name one of `statements` uses.
    fn declares_one_of(line: &str, statements: &[String]) -> bool {
        let Some(rest) = line.split("let mut ").nth(1) else { return true };
        let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        statements.iter().any(|statement| Self::names(statement, &name))
    }

    /// Whether `text` holds the identifier `name` as a whole word, not as part of a longer identifier.
    fn names(text: &str, name: &str) -> bool {
        let identifier = |c: char| c.is_ascii_alphanumeric() || c == '_';
        text.match_indices(name).any(|(at, _)| {
            let before = text[..at].chars().next_back().is_none_or(|c| !identifier(c));
            let after = text[at + name.len()..].chars().next().is_none_or(|c| !identifier(c));
            before && after
        })
    }

    /// `operating_point_block` and `operating_point`, for function `k` of the plan, which runs `PlanMode::OperatingPoint`.
    pub fn function(&self, k: usize) -> Result<String, TranspileError> {
        let printer = self.printer;
        let Some(f) = printer.plan.functions().get(k).filter(|f| f.mode == PlanMode::OperatingPoint) else {
            return Err(printer.unsupported(&format!("function {k} as the operating-point function")));
        };
        let values = self.values(&f.writes)?;
        let block_length = printer.body.analog().map_or(0, <[StatementId]>::len);
        let slice = printer.slice_before(PlanMode::OperatingPoint, &values, block_length, |_| false);
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().filter(|(_, s)| slice.sources.contains(s)).collect();
        let mut t = Text::new();
        t.comment(&format!("{}: its operating-point variables", printer.body.name()), printer.body.origin());
        self.block(&mut t, &reads, &values, &slice)?;
        t.line("");
        let names: Vec<String> = f.reads.iter().map(|s| printer.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| printer.write_name(*w)).collect();
        t.line(&format!("// function {k} `operating_point`: reads {}; writes {} @ {}", names.join(", "), writes.join(", "), printer.function_origin(k)));
        t.line("fn operating_point(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {");
        let body = self.writer_lines(&reads, &values, &writes)?;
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

    /// `operating_point_block`, generic over the real: the sums and trace buffer the kept statements use, the statements of
    /// `slice`, then the `values` as a tuple.
    fn block(&self, t: &mut Text, reads: &[(usize, PlanSource)], values: &[ExpressionId], slice: &Slice) -> Result<(), TranspileError> {
        let printer = self.printer;
        let mut types = Vec::with_capacity(values.len());
        let mut outputs = Vec::with_capacity(values.len());
        for value in values {
            types.push(printer.values.type_of(printer.ir.expression_type(*value))?);
            outputs.push(printer.values.expression(*value)?);
        }
        let mut statements = Vec::with_capacity(slice.statements.len());
        for id in &slice.statements {
            statements.push(printer.values.statement(*id)?);
        }
        // only the sums and flags a kept statement adds to: the slice keeps no contribution it needs no value of
        let declarations = printer.sums.as_ref().map(|sums| sums.declarations()).unwrap_or_default();
        let mut lines: Vec<String> = declarations.into_iter().filter(|line| Self::declares_one_of(line, &statements)).collect();
        let traces = printer.body.traces().len();
        if traces > 0 && statements.iter().any(|line| Self::names(line, RecordPrinter::TRACES)) {
            lines.push(format!("let mut {}: [Option<Vec<u8>>; {traces}] = Default::default();", RecordPrinter::TRACES));
        }
        lines.extend(statements);
        lines.push(format!("({},)", outputs.join(", ")));
        t.line(&format!("fn operating_point_block<R: RuntimeReal>({}) -> ({},) {{", printer.block_params(reads)?, types.join(", ")));
        t.indented(|t| {
            for line in &lines {
                t.line(line);
            }
        });
        t.line("}");
        Ok(())
    }

    /// The body of `operating_point`: the reads bound, the block run over `f64`, and each value written: an `f64` as a real,
    /// any other value as its pin bytes, which `runtime::Carried` lays out.
    fn writer_lines(&self, reads: &[(usize, PlanSource)], values: &[ExpressionId], writes: &[String]) -> Result<Vec<String>, TranspileError> {
        let printer = self.printer;
        let mut body = printer.bind_reads(reads)?;
        body.push(format!("let values_ = Self::operating_point_block::<f64>({});", printer.block_arguments(reads)));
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
