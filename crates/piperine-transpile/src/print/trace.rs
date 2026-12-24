//! `TracePrinter`: the trace sites of a body (analog-operators, design mechanism 6).
//!
//! An `emit` in `analog` is a `Statement::Trace` that stands where the block writes it. `terms_block`
//! takes a buffer `traces_` with one slot per site; the statement fills its slot with the record
//! (`RecordPrinter` prints it: a `BOOL` presence byte set, each value field where the watch's
//! layout puts it) wherever it executes, and `terms` copies each filled slot into the site's
//! `TRACE` watch. A slot left empty is the empty record (ABI §6.6), which the solver does not
//! deliver. A body with a trace in a loop takes a log in place of the slots (`runtime::pin::RecordLog`): every
//! statement adds its record to it, and `terms` lays it out in the body's one watch (`TraceLog`). A
//! trace changes no row, so the terms are what they would be without it.

use std::collections::{BTreeSet, HashSet};

use piperine_ir::{Body, Expression, ExpressionId, Ir, Statement, StatementId};

use piperine_plan::{TraceColumn, TraceLog};

use crate::print::{ExpressionPrinter, RecordPrinter};

/// Finds and names the trace sites of one body.
#[derive(Debug)]
pub struct TracePrinter;

impl TracePrinter {
    /// The top-level statements of `body`'s `analog` block that are, or hold, a trace: the
    /// slice of `terms` keeps them whatever they read.
    pub fn holders(body: Body<'_>) -> BTreeSet<StatementId> {
        let ir = body.ir();
        body.analog().unwrap_or(&[]).iter().copied().filter(|id| Self::holds(ir, *id)).collect()
    }

    /// Whether statement `root` is a trace or holds one in an expression.
    fn holds(ir: &Ir, root: StatementId) -> bool {
        let mut stmts = vec![root];
        let mut seen: HashSet<ExpressionId> = HashSet::new();
        while let Some(s) = stmts.pop() {
            if matches!(ir.statement(s), Statement::Trace { .. }) {
                return true;
            }
            let mut exprs = ir.statement(s).operands();
            while let Some(e) = exprs.pop() {
                if !seen.insert(e) {
                    continue;
                }
                match ir.expression(e) {
                    Expression::Block { statements: inner, value } => {
                        stmts.extend(inner);
                        exprs.extend(value);
                    }
                    other => ExpressionPrinter::children(ir, other, &mut exprs),
                }
            }
        }
        false
    }

    /// The parameter of `terms_block` that takes the records of `body`.
    pub fn parameter(body: Body<'_>) -> String {
        format!("{}: &mut {}", RecordPrinter::TRACES, Self::buffer(body))
    }

    /// The declaration of an empty buffer for the records of `body`.
    pub fn declaration(body: Body<'_>) -> String {
        format!("let mut {}: {} = {};", RecordPrinter::TRACES, Self::buffer(body), Self::empty(body))
    }

    /// The type of the buffer: one slot per site, or the log of a body whose loops write records.
    fn buffer(body: Body<'_>) -> String {
        if body.repeats_traces() { "runtime::pin::RecordLog".to_string() } else { format!("[Option<Vec<u8>>; {}]", body.traces().len()) }
    }

    /// The buffer with no record.
    pub fn empty(body: Body<'_>) -> &'static str {
        // an array has a `Default` up to 32 elements alone
        if body.repeats_traces() { "runtime::pin::RecordLog::default()" } else { "std::array::from_fn(|_| None)" }
    }

    /// What writes `TRACE` watch `k` of `body` into `out_`: the record of site `k`, all zero when it wrote none, or the log.
    pub fn write(body: Body<'_>, k: u32) -> String {
        let Some(log) = TraceLog::of(body) else {
            return format!("match &{}[{k}] {{ Some(record_) => out_.copy_from_slice(record_), None => out_.fill(0) }}", RecordPrinter::TRACES);
        };
        let column = |column: &TraceColumn| format!("runtime::pin::RecordColumn {{ from: {}, size: {}, start: {} }}", column.from, column.size, column.start);
        let sites = 0..body.traces().len() as u32;
        let sites: Vec<String> = sites.map(|site| format!("&[{}]", log.columns(site).iter().map(column).collect::<Vec<_>>().join(", "))).collect();
        format!("{}.write(out_, &[{}])", RecordPrinter::TRACES, sites.join(", "))
    }
}
