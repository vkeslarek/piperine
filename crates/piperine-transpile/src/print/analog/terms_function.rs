//! [`TermsFunction`]: an ABI function that writes terms, `terms` or `signals`, printed over its block: the reads, the evaluation of
//! the block, the terms and their partials.
//!
//! A real of the block carries one derivative per differentiable read. A body of more reads than [`TermsFunction::GROUP`] would make
//! each of its reals kilobytes, and the frames of the block more than the stack of a thread, so its block is evaluated once per group of that many reads,
//! each evaluation giving the partials by the reads of its group; the values are those of the first.

use piperine_ir::HistoryRole;
use piperine_plan::{FunctionPlan, PlanSource, PlanTarget};

use super::{AnalogPrinter, BlockArgument};
use super::read_tangent::{ReadTangent, TangentCall};
use crate::TranspileError;
use crate::print::frame::FrameAccess;
use crate::print::{HistoryPrinter, RecordPrinter, Text, TracePrinter};

/// The `terms` or the `signals` function of a body as it is printed.
pub(crate) struct TermsFunction<'p, 'a> {
    /// The printer of the body.
    printer: &'p AnalogPrinter<'a>,
    /// The plan of the function.
    function: &'p FunctionPlan,
    /// The reads the block takes, with their places in the plan.
    reads: &'p [(usize, PlanSource)],
    /// The name of each read of the plan.
    names: Vec<String>,
    /// The name of each write.
    writes: Vec<String>,
    /// Whether code of the body can fault: it then runs at the iterate alone, for a run with every pin read as 0 would judge a value
    /// the solve never had.
    faults: bool,
    /// The name of the function; its block is `<name>_block`.
    name: String,
    /// How a tangent of the function calls its block.
    tangent: TangentCall,
    /// Whether the block returns a `Result`.
    refuses: bool,
    /// Whether the block writes the records of the trace sites.
    traced: bool,
}

impl<'p, 'a> TermsFunction<'p, 'a> {
    /// The most reads one evaluation of the block differentiates by. The frames of a block hold its reals by the thousand: with 32
    /// derivatives in each, those of a HiSIM2 transistor took 2 MB, all a thread has by default, and with 4 they take 0.6 MB. A
    /// narrow group repeats the values more often and moves less memory: of six transistor models none ran slower at 4 than at 32.
    const GROUP: usize = 4;

    /// The function `terms` of the body of `printer`, planned as `function`, whose block takes `reads`.
    pub(crate) fn new(printer: &'p AnalogPrinter<'a>, function: &'p FunctionPlan, reads: &'p [(usize, PlanSource)]) -> Self {
        let traced = !printer.body.traces().is_empty();
        TermsFunction { refuses: printer.block_faults(), traced, tangent: printer.terms_tangent(), ..TermsFunction::of_signals(printer, function, reads, "terms") }
    }

    /// The function `name` that writes the readouts of the body of `printer`, planned as `function`, whose block takes `reads` and
    /// holds no contribution and no trace.
    pub(crate) fn of_signals(printer: &'p AnalogPrinter<'a>, function: &'p FunctionPlan, reads: &'p [(usize, PlanSource)], name: &str) -> Self {
        let names = function.reads.iter().map(|read| printer.read_name(*read)).collect();
        let writes = function.writes.iter().map(|write| printer.write_name(*write)).collect();
        TermsFunction { printer, function, reads, names, writes, faults: printer.body.can_fault(), name: name.to_string(), tangent: TangentCall::of_block(format!("{name}_block")), refuses: false, traced: false }
    }

    /// Writes the function, the function `k` of the body.
    pub(crate) fn print(&self, t: &mut Text, k: usize) -> Result<(), TranspileError> {
        let binds = self.printer.bind_reads(self.function, self.reads)?;
        let tangents = ReadTangent::new(self.printer, self.function, self.reads).lines(&self.tangent)?;
        t.line(&format!("// function {k} `{}`: reads {}; writes {} @ {}", self.name, self.names.join(", "), self.writes.join(", "), self.printer.function_origin(k)));
        t.line(&format!("fn {}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{", self.name));
        t.indented(|t| {
            for line in &binds {
                t.line(line);
            }
            if self.is_grouped() { self.groups(t) } else { self.whole(t) }
            for line in &tangents {
                t.line(line);
            }
            t.line("Ok(())");
        });
        t.line("}");
        Ok(())
    }

    /// Whether the block is evaluated once per group of reads.
    fn is_grouped(&self) -> bool {
        self.function.slots > Self::GROUP
    }

    /// The derivatives a real of the block carries.
    fn width(&self) -> usize {
        if self.is_grouped() { Self::GROUP } else { self.function.slots }
    }

    /// Whether the read in `slot` is a pin.
    fn is_pin(&self, slot: usize) -> bool {
        self.function.reads.get(slot).is_some_and(|read| read.is_pin())
    }

    /// Whether write `w` is affine in the pins and evaluated with them read as 0.
    fn is_affine(&self, w: usize) -> bool {
        !self.faults && self.function.affine.get(w).copied().unwrap_or(false)
    }

    /// Whether the partial of write `w` by the read in `slot` is of the evaluation at 0.
    fn is_slope(&self, w: usize, slot: usize) -> bool {
        self.is_affine(w) && self.is_pin(slot)
    }

    /// Whether the block is evaluated at the iterate.
    fn runs_at_iterate(&self) -> bool {
        let writes = &self.function.writes;
        self.faults || writes.is_empty() || (0..writes.len()).any(|w| !self.is_affine(w)) || self.function.partials.iter().any(|(w, slot)| self.is_affine(*w) && !self.is_pin(*slot))
    }

    /// The call of the block, with every continuous pin read as 0 when `zero`.
    fn call(&self, zero: bool) -> String {
        let (printer, width) = (self.printer, self.width());
        let arguments: Vec<_> = self.reads.iter().map(|(i, read)| self.argument(*i, *read, zero)).collect();
        let named = !arguments.iter().any(|argument| argument.names_the_real);
        let mut arguments: Vec<String> = arguments.into_iter().map(|argument| argument.text).collect();
        // E0418 is checked at the iterate, not in the evaluation at 0 (see `terms_block`)
        if self.refuses {
            arguments.push((!zero).to_string());
        }
        // the trace buffer: the evaluation at the iterate fills it, the one at 0 only gives the slopes and its records are dropped
        if self.traced {
            arguments.push(if zero { format!("&mut {}", TracePrinter::empty(printer.body)) } else { format!("&mut {}", RecordPrinter::TRACES) });
        }
        // where no argument carries the block's number type, the call names it
        let real = if named { format!("::<RealDual<{width}>>") } else { String::new() };
        format!("Self::{}_block{real}({}){}", self.name, arguments.join(", "), if self.refuses { "?" } else { "" })
    }

    /// The argument of the block for the read `read`, the read `i` of the plan.
    fn argument(&self, i: usize, read: PlanSource, zero: bool) -> BlockArgument {
        let (name, width) = (&self.names[i], self.width());
        if i < self.function.slots {
            let value = if zero && read.is_pin() { "0.0" } else { name.as_str() };
            let text = if self.is_grouped() { format!("RealDual::<{width}>::seeded_in_group({value}, {i}, group_)") } else { format!("RealDual::<{width}>::seeded({value}, {i})") };
            return BlockArgument { text, names_the_real: true };
        }
        self.printer.argument_beyond_slots(read, name, width)
    }

    /// Writes the evaluations of the block.
    fn evaluations(&self, t: &mut Text) {
        if self.traced {
            t.line(&TracePrinter::declaration(self.printer.body));
        }
        if self.runs_at_iterate() {
            t.line("// the evaluation at the iterate");
            // a function that writes nothing is called for the fault its block can raise (ABI §7.2)
            let kept = if self.function.writes.is_empty() { "" } else { "let at_iterate_ = " };
            t.line(&format!("{kept}{};", self.call(false)));
        }
        if self.affine_writes().next().is_some() {
            t.line("// the evaluation with every continuous pin read as 0 (the affine rule)");
            t.line(&format!("let at_zero_ = {};", self.call(true)));
        }
    }

    /// The writes evaluated with the pins read as 0.
    fn affine_writes(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.function.writes.len()).filter(|w| self.is_affine(*w))
    }

    /// Writes the body of a function whose block is evaluated once.
    fn whole(&self, t: &mut Text) {
        self.evaluations(t);
        for (w, name) in self.writes.iter().enumerate() {
            if self.is_affine(w) {
                let slopes = self.function.partials.iter().filter(|(written, slot)| *written == w && self.is_pin(*slot));
                let fold: String = slopes.map(|(_, slot)| format!(" + at_zero_[{w}].derivatives[{slot}] * {}", self.names[*slot])).collect();
                let sum = if fold.is_empty() { "0.0".to_string() } else { format!("(0.0{fold})") };
                t.line(&format!("// term {w} `{name}`: affine, c + Σ g·x from the evaluation at 0, folded from 0.0"));
                t.line(&FrameAccess::write_operation(w, &format!("at_zero_[{w}].value + {sum}")));
            } else {
                self.value_at_iterate(t, w);
            }
        }
        for p in 0..self.function.partials.len() {
            self.partial(t, p);
        }
    }

    /// Writes the term `w` by its value at the iterate.
    fn value_at_iterate(&self, t: &mut Text, w: usize) {
        t.line(&format!("// term {w} `{}`: its value at the iterate", self.writes[w]));
        match self.function.writes[w] {
            PlanTarget::Trace(k) => t.line(&FrameAccess::write_bytes(w, &TracePrinter::write(self.printer.body, k))),
            _ => t.line(&FrameAccess::write(w, &format!("at_iterate_[{w}].value"))),
        }
        if let PlanTarget::HistoryArgument(site, HistoryRole::Time) = self.function.writes[w] {
            t.line(&HistoryPrinter::time_fault(w, site));
        }
    }

    /// Writes the partial `p`, from the evaluation that holds it.
    fn partial(&self, t: &mut Text, p: usize) {
        let (w, slot) = self.function.partials[p];
        t.line(&format!("// partial {p}: d {} / d {}", self.writes[w], self.names[slot]));
        t.line(&FrameAccess::partial(p, &self.derivative(w, slot)));
    }

    /// The derivative of the write `w` by the read in `slot`, in the evaluation that holds it.
    fn derivative(&self, w: usize, slot: usize) -> String {
        let from = if self.is_slope(w, slot) { "at_zero_" } else { "at_iterate_" };
        format!("{from}[{w}].derivatives[{}]", slot % self.width())
    }

    /// Writes the body of a function whose block is evaluated once per group of reads. The affine terms are summed over the groups, in
    /// the order of their partials.
    fn groups(&self, t: &mut Text) {
        for w in self.affine_writes() {
            t.line(&format!("let (mut constant_{w}_, mut slopes_{w}_) = (0.0, 0.0);"));
        }
        t.line(&format!("// the evaluations of the block, each with the derivatives by {} reads", Self::GROUP));
        t.line(&format!("for group_ in 0..{} {{", self.function.slots.div_ceil(Self::GROUP)));
        t.indented(|t| {
            self.evaluations(t);
            self.values_of_first_group(t);
            for group in 0..self.function.slots.div_ceil(Self::GROUP) {
                self.partials_of_group(t, group);
            }
        });
        t.line("}");
        for w in self.affine_writes() {
            t.line(&format!("// term {w} `{}`: affine, c + Σ g·x from the evaluations at 0, folded from 0.0", self.writes[w]));
            t.line(&FrameAccess::write_operation(w, &format!("constant_{w}_ + slopes_{w}_")));
        }
    }

    /// Writes what the evaluation of the first group gives: the value of every term.
    fn values_of_first_group(&self, t: &mut Text) {
        if self.function.writes.is_empty() {
            return;
        }
        t.line("if group_ == 0 {");
        t.indented(|t| {
            for w in 0..self.function.writes.len() {
                if self.is_affine(w) { t.line(&format!("constant_{w}_ = at_zero_[{w}].value;")) } else { self.value_at_iterate(t, w) }
            }
        });
        t.line("}");
    }

    /// Writes the partials by the reads of the group `group`, and what those of an affine term add to it, in a closure called
    /// where it stands: the borrow check of `rustc` costs the square of the branches of one body, and a body of a thousand
    /// reads holds tens of thousands.
    fn partials_of_group(&self, t: &mut Text, group: usize) {
        let partials = &self.function.partials;
        let own: Vec<usize> = (0..partials.len()).filter(|p| partials[*p].1 / Self::GROUP == group).collect();
        if own.is_empty() {
            return;
        }
        t.line(&format!("if group_ == {group} {{"));
        t.indented(|t| {
            t.line("(|| -> Result<(), Fault> {");
            t.indented(|t| {
                for p in own {
                    let (w, slot) = partials[p];
                    if self.is_slope(w, slot) {
                        t.line(&format!("slopes_{w}_ += {} * {};", self.derivative(w, slot), self.names[slot]));
                    }
                    self.partial(t, p);
                }
                t.line("Ok(())");
            });
            t.line("})()?;");
        });
        t.line("}");
    }
}
