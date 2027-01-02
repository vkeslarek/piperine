//! `RecordPrinter`: the record writes of the IR as Rust: a trace (`emit` in `analog`), an
//! `emit` of a reaction, and a commit of a reaction to a carrier. Each write of a reaction goes
//! through a statement of the shape (`StatementPlan`), numbered in printing order; the printer
//! keeps that order (`committed`) and whether an `emit` ends the analysis (`finishes`). The
//! values a write holds print through the owner's `ExpressionPrinter`.

use std::cell::{Cell, RefCell};

use piperine_ir::{Body, CommitTarget, EmitField, ExpressionId, ReservedField, ReservedStream, StatementId, Stream};
use piperine_plan::{RecordLayout, StatementPlan, PlanTarget, TraceLog};

use crate::TranspileError;
use crate::print::{ExpressionPrinter, RealLift};

/// Prints the record writes of one owner: the record streams and trace sites of its body, the
/// carriers a reaction commits to, and what the code printed so far commits.
#[derive(Debug)]
pub struct RecordPrinter {
    /// The number of carriers of the owner's body; zero for a function.
    carriers: usize,
    /// The record streams of the owner's body, by index; empty for a function.
    streams: Vec<Stream>,
    /// The stream each trace site of the owner's body writes, by site; empty for a function.
    traces: Vec<u32>,
    /// Whether a loop of the body writes records: a trace then adds its record to the log of the evaluation (`TraceLog`).
    logs: bool,
    /// Whether a commit has a place to go: the code of a reaction.
    commits: bool,
    /// The carrier and `min_after` of each commit printed so far, in printing order: the order
    /// of the reaction's statements in the shape.
    committed: RefCell<Vec<StatementPlan>>,
    /// Whether the code printed so far holds an `emit` on the stream `sim` that sets `finish`:
    /// the reaction then asks its `Commits` for the outcome (`Commits::finish`, `Commits::outcome`, §19 Resolution).
    finishes: Cell<bool>,
    /// Whether the code printed so far commits one element or a drive: a fused kernel has no place for either.
    beside_the_kernel: Cell<bool>,
    /// Whether a closure of the code printed so far makes commits, through a handle it shares with the reaction.
    shared: Cell<bool>,
}

/// The fields of one `emit!` as the reaction prints them.
struct PrintedFields {
    /// The bindings of the values whose evaluation makes a call, evaluated before the record.
    evaluated: Vec<String>,
    /// The writes of the values into the record, and the `finish` of a field that asks it.
    writes: Vec<String>,
    /// The text fields, which stay in the IR.
    texts: Vec<String>,
}

impl RecordPrinter {
    /// The name of the buffer `terms_block` fills with the records of its trace sites.
    pub const TRACES: &'static str = "traces_";

    /// The printer of the record writes of an owner with no body: a function or a type item, which has none.
    pub(crate) fn of_function() -> RecordPrinter {
        RecordPrinter { carriers: 0, streams: Vec::new(), traces: Vec::new(), logs: false, commits: false, committed: RefCell::new(Vec::new()), finishes: Cell::new(false), beside_the_kernel: Cell::new(false), shared: Cell::new(false) }
    }

    /// The printer of the record writes of the code of `body`: its streams, trace sites and carriers, no commit.
    pub(crate) fn of_body(body: Body<'_>) -> RecordPrinter {
        RecordPrinter {
            carriers: body.carriers().len(),
            streams: body.streams().to_vec(),
            traces: body.traces().iter().map(|t| t.stream).collect(),
            logs: body.repeats_traces(),
            commits: false,
            committed: RefCell::new(Vec::new()),
            finishes: Cell::new(false),
            beside_the_kernel: Cell::new(false),
            shared: Cell::new(false),
        }
    }

    /// This printer where a commit has a place to go: the code of a reaction.
    pub(crate) fn committing(self) -> RecordPrinter {
        RecordPrinter { commits: true, ..self }
    }

    /// The carrier and `min_after` of each commit printed so far, in printing order.
    pub fn committed(&self) -> Vec<StatementPlan> {
        self.committed.borrow().clone()
    }

    /// Whether the code printed so far ends the analysis: an `emit` on `sim` with a `finish` field.
    pub fn finishes(&self) -> bool {
        self.finishes.get()
    }

    /// How many commits and records the code printed so far makes: code that raised it holds a call on `commits_`.
    pub(crate) fn calls(&self) -> usize {
        self.committed.borrow().len()
    }

    /// Whether the code printed so far commits one element or a drive.
    pub(crate) fn commits_beside_the_kernel(&self) -> bool {
        self.beside_the_kernel.get()
    }

    /// Notes a closure that makes commits.
    pub(crate) fn share(&self) {
        self.shared.set(true);
    }

    /// Whether a closure of the code printed so far makes commits.
    pub(crate) fn shares(&self) -> bool {
        self.shared.get()
    }

    /// The commit of statement `s` of a reaction: `value` (from `after`, `0.0` when none) to `carrier` through
    /// `target`, numbered as the next statement of the shape.
    pub(crate) fn commit(&self, expressions: &ExpressionPrinter<'_>, s: StatementId, carrier: u32, value: ExpressionId, after: Option<ExpressionId>, target: Option<&CommitTarget>) -> Result<String, TranspileError> {
        if !self.commits {
            return Err(TranspileError::Unsupported {
                form: "commit".into(),
                path: format!("{} s{}", expressions.path, s.index()),
                origin: expressions.ir.expression_origin(value).clone(),
            });
        }
        if carrier as usize >= self.carriers {
            return Err(expressions.unsupported(value, "a commit to a carrier out of range"));
        }
        let statement = Self::commit_statement(expressions, value, carrier, after, target)?;
        let calls = self.calls();
        let value = expressions.expression(value)?;
        let after = match after {
            Some(a) => expressions.expression(a)?,
            None => "0.0".to_string(),
        };
        let emits = self.calls() > calls;
        let index = {
            let mut done = self.committed.borrow_mut();
            done.push(statement);
            done.len() - 1
        };
        if emits {
            // a value that emits (a block that holds an `emit`) borrows `commits_`
            // mutably: as an argument of `commits_.commit(..)` it would borrow it twice.
            // The arguments are evaluated first, in the order they print
            let (value, after) = (ExpressionPrinter::indent(&value), ExpressionPrinter::indent(&after));
            let call = self.commit_call(expressions, index, carrier, target, "value_", "after_")?;
            return Ok(format!("{{\n    let value_ =\n{value};\n    let after_ =\n{after};\n    {call}\n}}"));
        }
        self.commit_call(expressions, index, carrier, target, &value, &after)
    }

    /// The statement a commit of `carrier` through `target` goes through: the whole pin, one element, or the range of
    /// a field (what `piperine-plan` declares for the same commit).
    fn commit_statement(expressions: &ExpressionPrinter<'_>, e: ExpressionId, carrier: u32, after: Option<ExpressionId>, target: Option<&CommitTarget>) -> Result<StatementPlan, TranspileError> {
        let Some(held) = expressions.names.facts.get(carrier as usize) else {
            return Err(expressions.unsupported(e, "a commit to a carrier out of range"));
        };
        let path = target.map_or(&[][..], |t| t.path.as_slice());
        let Some(body) = expressions.body else {
            return Err(expressions.unsupported(e, "a commit in the code of no body"));
        };
        let statement = StatementPlan::commit_through(body, carrier, &held.value_type, held.count, after, path);
        // a commit of a resolved carrier writes its drive pin
        Ok(if held.resolved { StatementPlan { target: PlanTarget::ResolvedDrive(carrier), ..statement } } else { statement })
    }

    /// The call that makes a commit through statement number `index`: an element commit names the element, checked
    /// against the count, every other commit goes through the statement's range.
    fn commit_call(&self, expressions: &ExpressionPrinter<'_>, index: usize, carrier: u32, target: Option<&CommitTarget>, value: &str, after: &str) -> Result<String, TranspileError> {
        match target.and_then(|t| t.element) {
            Some(element) => {
                let facts = &expressions.names.facts[carrier as usize];
                let count = facts.count.unwrap_or(0);
                self.beside_the_kernel.set(true);
                Ok(format!("commits_.commit_element({index}, {}, {count}, {:?}, {value}, {after});", expressions.index_value(element)?, facts.path))
            }
            // a field is committed alone: the drive is present since its initial value
            None if expressions.names.facts[carrier as usize].resolved && target.is_none_or(|t| t.path.is_empty()) => {
                self.beside_the_kernel.set(true);
                Ok(format!("commits_.commit_drive({index}, {value}, {after});"))
            }
            None => Ok(format!("commits_.commit({index}, {value}, {after});")),
        }
    }

    /// A trace (`emit` in `analog`, §19 rule 4): the record of its stream, its `BOOL` presence byte
    /// set and each value field written where the layout puts it, stored in the `traces_` buffer of
    /// the site; `terms` copies the buffer to the site's `TRACE` watch. A statement that does not
    /// execute leaves the buffer empty, which is the empty record (ABI §6.6). In a body whose loops
    /// write records it is added to the log instead, after the records written before it. The text
    /// fields stay in the IR.
    pub(crate) fn trace(&self, expressions: &ExpressionPrinter<'_>, s: StatementId, site: u32, fields: &[EmitField]) -> Result<String, TranspileError> {
        let origin = fields
            .iter()
            .find_map(|f| match f {
                EmitField::Value { value, .. } => Some(expressions.ir.expression_origin(*value).clone()),
                EmitField::Text { .. } => None,
            })
            .unwrap_or_else(|| expressions.origin.clone());
        let unsupported = |form: &str| TranspileError::Unsupported { form: form.to_string(), path: format!("{} s{}", expressions.path, s.index()), origin: origin.clone() };
        let Some(declared) = self.traces.get(site as usize).and_then(|stream| self.streams.get(*stream as usize)) else {
            return Err(unsupported("a trace of a site the body does not have"));
        };
        let Some(layout) = RecordLayout::in_ir(expressions.ir, declared) else {
            return Err(unsupported(&format!("a trace to stream `{}`, whose fields no pin holds", declared.name)));
        };
        let start = layout.trace_start();
        let mut writes = Vec::new();
        let mut texts = Vec::new();
        for f in fields {
            match f {
                EmitField::Value { field, value } => {
                    let (Some((offset, _)), Some(field_type)) = (layout.fields.get(*field as usize), declared.fields.get(*field as usize)) else {
                        return Err(unsupported(&format!("a trace of field {field} of stream `{}`, out of range", declared.name)));
                    };
                    let mut text = expressions.expression(*value)?;
                    // a real is an `R` in a generic block, one inside a tuple, an array or a struct as well: its value is what the
                    // record holds
                    if !expressions.plain {
                        text = RealLift::new(expressions.ir, expressions.facts.types()).value(&field_type.value_type, &text);
                    }
                    writes.push(format!("runtime::Carried::write_pin({text}, &mut record_[{}..]); // {}", start + offset, field_type.name));
                }
                EmitField::Text { name, text } => texts.push(format!("{name} = {text:?}")),
            }
        }
        let note = if texts.is_empty() { String::new() } else { format!("; its text {} stays in the IR", texts.join(", ")) };
        let mut lines = vec![format!("// trace to stream `{}` @ {}:{}:{}{note}", declared.name, origin.file, origin.line, origin.column)];
        lines.push(format!("let mut record_ = [0u8; {}];", layout.trace_size()));
        lines.push("record_[0] = 1;".to_string());
        lines.extend(writes);
        lines.push(if self.logs {
            let at = format!("{}:{}:{}", origin.file, origin.line, origin.column);
            format!("{}.push({site}, &record_, {}, {at:?});", Self::TRACES, TraceLog::CAPACITY)
        } else {
            format!("{}[{site}] = Some(record_.to_vec());", Self::TRACES)
        });
        Ok(lines.join("\n"))
    }

    /// The value fields of an `emit!` to `declared`, written at their offsets in `layout`.
    fn printed_fields(
        &self,
        expressions: &ExpressionPrinter<'_>,
        (declared, layout): (&Stream, &RecordLayout),
        fields: &[EmitField],
        unsupported: &impl Fn(&str) -> TranspileError,
    ) -> Result<PrintedFields, TranspileError> {
        let stream_name = declared.name.as_str();
        let mut evaluated = Vec::new();
        let mut writes = Vec::new();
        let mut texts = Vec::new();
        for f in fields {
            match f {
                EmitField::Value { field, value } => {
                    let (Some((offset, _)), Some(declared)) = (layout.fields.get(*field as usize), declared.fields.get(*field as usize)) else {
                        return Err(unsupported(&format!("emit of field {field} of stream `{}`, out of range", declared.name)));
                    };
                    let calls = self.calls();
                    let mut value = expressions.expression(*value)?;
                    if self.calls() > calls {
                        // a value that emits is evaluated before the record's own `commits_`
                        // calls, so that two never borrow it at once
                        let name = format!("field{field}_");
                        evaluated.push(format!("let {name} =\n{};", ExpressionPrinter::indent(&value)));
                        value = name;
                    }
                    writes.push(format!("runtime::Carried::write_pin({value}, &mut record_[{offset}..]); // {}", declared.name));
                    if ReservedField::Finish.is(&declared.name) && ReservedStream::Simulation.is(stream_name) {
                        writes.push(format!("commits_.finish({value});"));
                        self.finishes.set(true);
                    }
                }
                EmitField::Text { name, text } => texts.push(format!("{name} = {text:?}")),
            }
        }
        Ok(PrintedFields { evaluated, writes, texts })
    }

    /// An emit site (msl-digital A4): the record's bytes in its stream's layout (`RecordLayout`),
    /// all zero first so a field the site leaves out has its zero (ABI §4.2), each value
    /// field written where the layout puts it, and the record committed through the site's
    /// statement. The text fields stay in the IR (`Body::record_site`): a comment names them.
    pub(crate) fn emit(&self, expressions: &ExpressionPrinter<'_>, s: StatementId, stream: u32, fields: &[EmitField]) -> Result<String, TranspileError> {
        let origin = fields
            .iter()
            .find_map(|f| match f {
                EmitField::Value { value, .. } => Some(expressions.ir.expression_origin(*value).clone()),
                EmitField::Text { .. } => None,
            })
            .unwrap_or_else(|| expressions.origin.clone());
        let unsupported = |form: &str| TranspileError::Unsupported { form: form.to_string(), path: format!("{} s{}", expressions.path, s.index()), origin: origin.clone() };
        if !self.commits {
            return Err(unsupported("emit outside a reaction"));
        }
        let Some(declared) = self.streams.get(stream as usize) else {
            return Err(unsupported("emit to a stream out of range"));
        };
        let Some(layout) = RecordLayout::in_ir(expressions.ir, declared) else {
            return Err(unsupported(&format!("emit to stream `{}`, whose fields no pin holds", declared.name)));
        };
        let PrintedFields { evaluated, writes, texts } = self.printed_fields(expressions, (declared, &layout), fields, &unsupported)?;
        let index = {
            let mut done = self.committed.borrow_mut();
            done.push(StatementPlan::record(stream));
            done.len() - 1
        };
        let text = if texts.is_empty() { String::new() } else { format!("; its text {} stays in the IR", texts.join(", ")) };
        let mut lines = vec![format!("// emit to stream `{}` @ {}:{}:{}{text}", declared.name, origin.file, origin.line, origin.column)];
        lines.extend(evaluated);
        // a stream with no value field writes nothing into its zero bytes
        let binding = if writes.is_empty() { "let" } else { "let mut" };
        lines.push(format!("{binding} record_ = [0u8; {}];", layout.size));
        lines.extend(writes);
        lines.push(format!("commits_.record({index}, &record_);"));
        Ok(lines.join("\n"))
    }

}
