//! `PreparedPrinter`: the function `prepared:values` of a body, which computes once per change of the params the values params
//! alone give (`PreparedValues`), and how a function of the body binds the pin they stand in.
//!
//! It is two Rust functions. `prepared_block<R: RuntimeReal>` runs the steps of the plan in source order and returns the values
//! as a tuple; `prepared_values` runs it over `f64` and writes each value's bytes where the plan laid them. The values are those
//! the functions computed before: the same code, at the same real type a site's own block runs over.
//!
//! A step that can fault runs as a `runtime::Attempt`: the function does not fault, for the code that reads the value may not
//! run. What such a step gives is an attempt too (`attempt<k>_` for local `k`), and a step that reads it opens it first, so the
//! message goes with the value. `prepared_block` then returns the faults beside the values, and the pin ends in a mark for each
//! slot that holds one: a function that reads a value so marked runs `prepared_block` again, for the message, and raises it there.
//! One that reads no such value computes nothing again.
//!
//! A block of many lines is printed in runs (`analog/chunks.rs`), as a `terms` block is.

use piperine_ir::ValueType;
use piperine_plan::{FunctionPlan, PlanMode, PlanSource, PreparedCode, PreparedStep};

use crate::TranspileError;
use crate::print::analog::chunks::{BlockChunks, BlockUnit, StepNames};
use crate::print::frame::FrameAccess;
use crate::print::{AnalogPrinter, ExpressionPrinter, Text};

/// Prints the computation of the prepared values of one body.
#[derive(Debug)]
pub struct PreparedPrinter<'p, 'a> {
    printer: &'p AnalogPrinter<'a>,
}

/// The text of the steps, with the variables they bind.
struct PrintedSteps {
    /// The lines of each step.
    units: Vec<BlockUnit>,
    /// Each variable the steps bind outside a step that can fault, with its Rust type.
    names: StepNames,
}

impl<'p, 'a> PreparedPrinter<'p, 'a> {
    /// The printer of the values of `printer`'s body.
    pub fn new(printer: &'p AnalogPrinter<'a>) -> PreparedPrinter<'p, 'a> {
        PreparedPrinter { printer }
    }

    /// `prepared_block` and `prepared_values`, for function `k` of the plan, which runs `PlanMode::Prepared`.
    pub fn function(&self, k: usize) -> Result<String, TranspileError> {
        let printer = self.printer;
        let Some(f) = printer.plan.functions().get(k).filter(|f| f.mode == PlanMode::Prepared) else {
            return Err(printer.unsupported(&format!("function {k} as the function of the prepared values")));
        };
        let reads = Self::reads(f);
        let mut t = Text::new();
        t.comment(&format!("{}: the values its params alone give", printer.body.name()), printer.body.origin());
        self.block(&mut t, &reads)?;
        t.line("");
        let names: Vec<String> = f.reads.iter().map(|s| printer.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| printer.write_name(*w)).collect();
        t.line(&format!("// function {k} `prepared:values`: reads {}; writes {} @ {}", names.join(", "), writes.join(", "), printer.function_origin(k)));
        t.line("fn prepared_values(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {");
        let mut body = printer.bind_reads(f, &reads)?;
        body.extend(self.write_lines(&printer.block_arguments(&reads)));
        t.indented(|t| body.iter().for_each(|line| t.line(line)));
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// The reads of `f`, each with its index.
    fn reads(f: &FunctionPlan) -> Vec<(usize, PlanSource)> {
        f.reads.iter().copied().enumerate().collect()
    }

    /// `prepared_block`: the steps in source order, then the values, with the faults when a step can fault.
    fn block(&self, t: &mut Text, reads: &[(usize, PlanSource)]) -> Result<(), TranspileError> {
        let printer = self.printer;
        let steps = self.steps()?;
        let tail = [self.outputs()];
        t.line("#[allow(unused_variables, unused_mut, unused_assignments, unreachable_code)]");
        t.line(&format!("fn prepared_block<R: RuntimeReal>({}) -> {} {{", printer.block_params(reads)?, self.returns()?));
        if let Some(runs) = BlockChunks::of_steps(printer, reads, &steps.names, &steps.units, &tail)? {
            return runs.print(t);
        }
        t.indented(|t| BlockChunks::whole(steps.units).iter().chain(&tail).for_each(|line| t.line(line)));
        t.line("}");
        Ok(())
    }

    /// The type `prepared_block` returns: the tuple of the values, each an attempt when computing it can fault, with the faults
    /// beside it when some step can.
    fn returns(&self) -> Result<String, TranspileError> {
        let prepared = self.printer.plan.prepared();
        let types = prepared.items().iter().map(|item| self.held_type(self.printer.ir.expression_type(item.expression), item.slot)).collect::<Result<Vec<_>, _>>()?;
        let values = Self::tuple(&types);
        Ok(if prepared.can_fault() { format!("({values}, runtime::PreparedFaults)") } else { values })
    }

    /// The value `prepared_block` ends in, of the type `returns` gives.
    fn outputs(&self) -> String {
        let prepared = self.printer.plan.prepared();
        let values = Self::tuple(&(0..prepared.items().len()).map(|k| Self::item_name(k as u32)).collect::<Vec<_>>());
        if !prepared.can_fault() {
            return values;
        }
        let faults: Vec<String> = prepared.steps().iter().filter_map(|step| step.slot).map(Self::fault_name).collect();
        format!("({values}, runtime::PreparedFaults::of(vec![{}]))", faults.join(", "))
    }

    /// `parts` as a Rust tuple.
    fn tuple(parts: &[String]) -> String {
        if parts.is_empty() { "()".to_string() } else { format!("({},)", parts.join(", ")) }
    }

    /// The Rust type a value of `ty` is held as after a step of slot `slot`.
    fn held_type(&self, ty: &ValueType, slot: Option<u32>) -> Result<String, TranspileError> {
        let value = self.printer.direct.type_of(ty)?;
        Ok(if slot.is_some() { format!("runtime::Attempt<{value}>") } else { value })
    }

    /// The variable of item `k`.
    fn item_name(k: u32) -> String {
        Text::generated(&format!("item{k}"))
    }

    /// The variable of the fault of slot `slot`.
    fn fault_name(slot: u32) -> String {
        Text::generated(&format!("fault{slot}"))
    }

    /// The variable of local `local` once a step that can fault gave it.
    fn attempt_name(local: u32) -> String {
        Text::generated(&format!("attempt{local}"))
    }

    /// Every step as its lines, in order.
    fn steps(&self) -> Result<PrintedSteps, TranspileError> {
        let mut printed = PrintedSteps { units: Vec::new(), names: StepNames::default() };
        for step in self.printer.plan.prepared().steps() {
            let lines = match (step.slot, step.code) {
                (None, PreparedCode::Statement(statement)) => {
                    self.name_plain(step, &mut printed.names)?;
                    vec![self.printer.direct.statement(statement)?]
                }
                (None, PreparedCode::Item(k)) => vec![self.item_line(k, None, &mut printed.names, None)?],
                (Some(slot), PreparedCode::Item(k)) => {
                    let opened = self.opened(step)?;
                    vec![self.item_line(k, Some(slot), &mut printed.names, Some(&opened))?, Self::fault_line(slot, &Self::item_name(k), &mut printed.names)]
                }
                (Some(slot), PreparedCode::Statement(_)) => self.attempted_statement(step, slot, &mut printed.names)?,
            };
            printed.units.push(BlockUnit::Lines(lines));
        }
        Ok(printed)
    }

    /// Adds to `names` the local the plain `step` binds, under its own name.
    fn name_plain(&self, step: &PreparedStep, names: &mut StepNames) -> Result<(), TranspileError> {
        for local in step.given.iter().filter(|local| !step.written.contains(local)) {
            let (name, ty, mutable) = self.local(*local)?;
            names.add(name, self.printer.direct.type_of(ty)?, mutable);
        }
        Ok(())
    }

    /// The `let` of item `k`: its expression, or the attempt at it after `opened`, the values it reads.
    fn item_line(&self, k: u32, slot: Option<u32>, names: &mut StepNames, opened: Option<&str>) -> Result<String, TranspileError> {
        let printer = self.printer;
        let Some(item) = printer.plan.prepared().items().get(k as usize) else {
            return Err(printer.unsupported(&format!("the prepared value {k}")));
        };
        let (name, ty) = (Self::item_name(k), self.held_type(printer.ir.expression_type(item.expression), slot)?);
        let value = printer.direct.expression(item.expression)?;
        names.add(name.clone(), ty.clone(), false);
        Ok(match opened {
            Some(opened) => format!("let {name}: {ty} = runtime::Attempt::of(|| {{ {opened}{value} }});"),
            None => format!("let {name}: {ty} = {value};"),
        })
    }

    /// The `let` that keeps the fault `attempt` ended in, that of slot `slot`.
    fn fault_line(slot: u32, attempt: &str, names: &mut StepNames) -> String {
        let name = Self::fault_name(slot);
        names.add(name.clone(), "Option<String>".to_string(), false);
        format!("let {name} = {attempt}.fault();")
    }

    /// The lines of a statement that can fault or reads what one that can gave: the attempt at it, its fault, and each local it
    /// gives as an attempt of its own.
    fn attempted_statement(&self, step: &PreparedStep, slot: u32, names: &mut StepNames) -> Result<Vec<String>, TranspileError> {
        let PreparedCode::Statement(statement) = step.code else {
            return Err(self.printer.unsupported("a prepared value as a statement"));
        };
        let given = step.given.iter().map(|local| self.local(*local)).collect::<Result<Vec<_>, _>>()?;
        let outputs: Vec<String> = given.iter().map(|(name, _, _)| format!("{name}.clone()")).collect();
        let types = given.iter().map(|(_, ty, _)| self.printer.direct.type_of(ty)).collect::<Result<Vec<_>, _>>()?;
        let attempt = Text::generated(&format!("step{slot}"));
        let mut lines = vec![
            format!("let {attempt}: runtime::Attempt<{}> = runtime::Attempt::of(|| {{ {}{} {} }});", Self::tuple(&types), self.opened(step)?, self.printer.direct.statement(statement)?, Self::tuple(&outputs)),
            Self::fault_line(slot, &attempt, names),
        ];
        for (index, (local, ty)) in step.given.iter().zip(types).enumerate() {
            let name = Self::attempt_name(*local);
            lines.push(format!("let {name} = {attempt}.part(|given_| given_.{index}.clone());"));
            names.add_shared(name, format!("runtime::Attempt<{ty}>"));
        }
        Ok(lines)
    }

    /// The `let`s that open a step inside its attempt: the value of each local an earlier attempt gave, and a copy of each other
    /// local it writes.
    fn opened(&self, step: &PreparedStep) -> Result<String, TranspileError> {
        let mut text = String::new();
        for local in &step.attempted {
            let mutable = if step.written.contains(local) { "mut " } else { "" };
            text.push_str(&format!("let {mutable}{} = {}.value(); ", self.local(*local)?.0, Self::attempt_name(*local)));
        }
        for local in step.written.iter().filter(|local| !step.attempted.contains(local)) {
            let name = self.local(*local)?.0;
            text.push_str(&format!("let mut {name} = {name}.clone(); "));
        }
        Ok(text)
    }

    /// The printed name of local `local`, its type and whether it is mutable.
    fn local(&self, local: u32) -> Result<(String, &'p ValueType, bool), TranspileError> {
        let printer = self.printer;
        match (printer.direct.local(local), printer.body.locals().get(local as usize)) {
            (Some(name), Some(declared)) => Ok((name.to_string(), &declared.value_type, declared.mutable)),
            _ => Err(printer.unsupported(&format!("the local {local} of the prepared values"))),
        }
    }

    /// The lines of `prepared_values` after its reads: the block run over `f64`, and each value written at its bytes. A value
    /// that faulted leaves zeros, which no function reads: its slot is marked.
    fn write_lines(&self, arguments: &str) -> Vec<String> {
        let prepared = self.printer.plan.prepared();
        let bound = match (prepared.items().is_empty(), prepared.can_fault()) {
            (true, _) => "(_, faults_)",
            (false, true) => "(values_, faults_)",
            (false, false) => "values_",
        };
        let mut writes = vec!["out_.fill(0);".to_string()];
        for (k, item) in prepared.items().iter().enumerate() {
            let bytes = format!("&mut out_[{}..{}]", item.offset, item.offset + item.width);
            writes.push(match item.slot {
                Some(_) => format!("if let Some(value_) = values_.{k}.held() {{ runtime::Carried::write_pin(value_, {bytes}); }}"),
                None => format!("runtime::Carried::write_pin(values_.{k}, {bytes});"),
            });
        }
        if prepared.can_fault() {
            let marks = prepared.faults();
            writes.push(format!("faults_.mark(&mut out_[{}..{}]);", marks.start, marks.end));
        }
        let writes: Vec<String> = writes.iter().map(|line| format!("    {line}")).collect();
        vec![format!("let {bound} = Self::prepared_block::<f64>({arguments});"), FrameAccess::write_bytes(0, &format!("{{\n{}\n}}", writes.join("\n"))), "Ok(())".to_string()]
    }
}

impl AnalogPrinter<'_> {
    /// The Rust type of the pin as a function reads it.
    pub(crate) fn prepared_pin(&self) -> String {
        format!("runtime::PreparedPin<{}>", self.plan.prepared().size())
    }

    /// The lines that bind read `i` of a function, the pin of the prepared values, from its lens `cx`: its bytes, with
    /// the computation that says the message of a fault it holds. The reads the values are computed from are bound before it.
    pub(crate) fn decode_prepared(&self, cx: &str, i: usize) -> String {
        let (name, held) = (ExpressionPrinter::prepared_name(), Text::generated("prepared_pin"));
        let mut lines = vec![format!("let {held} = {cx}.with_bytes(ReadPosition::at({i}), runtime::PreparedPin::<{}>::of)?;", self.plan.prepared().size())];
        if self.plan.prepared().can_fault() {
            let arguments: Vec<String> = self.plan.functions().iter().filter(|f| f.mode == PlanMode::Prepared).flat_map(|f| &f.reads).map(|source| self.read_name(*source)).collect();
            let faults = Text::generated("prepared_faults");
            lines.push(format!("let {faults} = || Self::prepared_block::<f64>({}).1;", arguments.join(", ")));
            lines.push(format!("let {held} = {held}.with_faults(&{faults});"));
        }
        lines.push(format!("let {name} = &{held};"));
        lines.join("\n")
    }
}
