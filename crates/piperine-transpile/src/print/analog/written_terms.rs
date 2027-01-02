//! The `terms` and `signals` functions of a body whose table holds its partials (derivatives design 6.5): the blocks run
//! in `f64`, the one that also computes the partials only where the caller wants one.
//!
//! `terms` has up to three blocks. `terms_block` is the block of the body, run at the iterate for a call that asks no
//! partial. `terms_partials_block` is the written block, run at the iterate for a call that asks one: the values and the
//! partials of the writes. `terms_affine_block` is the written block sliced to the contributions of the affine terms, run
//! with every continuous pin read as 0: their constants and slopes, which every call needs.

use std::collections::{BTreeMap, BTreeSet};

use piperine_ir::{BranchKind, Expression, ExpressionId, HistoryRole, Operator, QuantityRole, StatementId, Terminal};
use piperine_plan::{FunctionPlan, PlanSource, PlanTarget, PlanTerm};

use super::AnalogPrinter;
use super::read_tangent::{ReadTangent, TangentCall};
use super::terms_function::TermsFunction;
use super::written::WrittenBlock;
use crate::TranspileError;
use crate::print::frame::FrameAccess;
use crate::print::static_rows::StaticRows;
use crate::print::{HistoryPrinter, RecordPrinter, Text, TracePrinter};

/// The block to print: which writes of the function it gives, and which partials.
pub(crate) struct BlockRequest {
    /// Its name in the generated code.
    pub(crate) name: &'static str,
    /// What its comment says after the name of the `analog` block.
    pub(crate) about: &'static str,
    /// The writes it gives, by their place in the function's.
    pub(crate) writes: Vec<usize>,
    /// The partials it gives, by their place in the function's; `None` for a block of values alone.
    pub(crate) partials: Option<Vec<usize>>,
    /// For the block run at 0, the branches whose contributions it holds; `None` for a block that holds every statement
    /// that runs.
    pub(crate) affine_branches: Option<BTreeSet<u32>>,
    /// Whether it gives the terms written from the inputs of the history sites.
    pub(crate) inputs: bool,
}

impl BlockRequest {
    /// The block of values of `function`.
    pub(crate) fn values(function: &FunctionPlan) -> BlockRequest {
        BlockRequest { name: "terms_block", about: "", writes: (0..function.writes.len()).collect(), partials: None, affine_branches: None, inputs: true }
    }

    /// The writes of `function` the block gives.
    pub(crate) fn writes_of(&self, function: &FunctionPlan) -> Vec<PlanTarget> {
        self.writes.iter().map(|w| function.writes[*w]).collect()
    }
}

/// Where the written code of a body that reads noise responses as 0 does not stand for the block.
pub(super) struct NoiseArm {
    /// The reads the block of the dual numbers takes.
    value_reads: Vec<(usize, PlanSource)>,
    /// The reads that are noise responses.
    responses: Vec<(usize, PlanSource)>,
    /// The partials against a noise response of a write that is not one's own.
    partials: Vec<usize>,
}

impl NoiseArm {
    /// The arm of the function `f` beside the code `quiet` prints; `value_reads` are those of the arm's block.
    fn of(quiet: &AnalogPrinter<'_>, f: &FunctionPlan, value_reads: Vec<(usize, PlanSource)>) -> NoiseArm {
        let held = quiet.written.as_ref().map(|written| written.code.quiet.clone()).unwrap_or_default();
        let responds = |read: PlanSource| matches!(read, PlanSource::History(site) if held.contains(&site));
        let own = |write: PlanTarget| matches!(write, PlanTarget::Term(PlanTerm::HistoryOutput(site) | PlanTerm::History(site)) if held.contains(&site));
        let responses = f.reads.iter().copied().enumerate().filter(|(_, read)| responds(*read)).collect();
        let partials = (0..f.partials.len()).filter(|p| responds(f.reads[f.partials[*p].1]) && !own(f.writes[f.partials[*p].0])).collect();
        NoiseArm { value_reads, responses, partials }
    }

    /// Writes the call of `noise_terms` in the place of the written code, under its condition.
    fn dispatch(&self, t: &mut Text, names: &[String]) {
        let read = self.responses.iter().map(|(i, _)| format!("{} != 0.0", names[*i]));
        let wanted = self.partials.iter().map(|p| format!("cx_.wanted({p})"));
        let condition = wanted.chain(read).collect::<Vec<_>>().join(" || ");
        if condition.is_empty() {
            return;
        }
        t.line("// a noise analysis: a partial against a noise response is wanted, or one is read other than 0");
        t.line(&format!("if {condition} {{"));
        t.indented(|t| t.line("return Self::noise_terms(cx_);"));
        t.line("}");
    }
}

/// Where a generated function finds the value of a write and of a partial.
struct Results<'f> {
    /// The function.
    function: &'f FunctionPlan,
    /// The name of each read of the plan.
    names: Vec<String>,
    /// The name of each write.
    writes: Vec<String>,
    /// The place of each affine write in the block at 0.
    affine: BTreeMap<usize, usize>,
    /// The place of each partial taken from the block at 0 in its partials.
    slopes: BTreeMap<usize, usize>,
    /// The place of every other partial in those of the block at the iterate.
    partials: BTreeMap<usize, usize>,
}

impl Results<'_> {
    /// Writes every term in write order.
    fn terms(&self, t: &mut Text, printer: &AnalogPrinter<'_>) {
        let plain = |w: usize| !self.affine.contains_key(&w) && !matches!(self.function.writes[w], PlanTarget::Trace(_) | PlanTarget::HistoryArgument(_, HistoryRole::Time));
        let tabled = (0..self.function.writes.len()).filter(|w| plain(*w)).count() > printer.block_bound;
        let mut run = Vec::new();
        for w in 0..self.function.writes.len() {
            if tabled && plain(w) {
                run.push([w as u32]);
                continue;
            }
            Self::value_loop(t, std::mem::take(&mut run));
            match self.affine.get(&w) {
                Some(at) => self.folded(t, w, *at),
                None => self.value_at_iterate(t, printer, w),
            }
        }
        Self::value_loop(t, run);
    }

    /// Writes the affine term `w`, the `at`th of the block at 0: `c + Σ g·x`.
    fn folded(&self, t: &mut Text, w: usize, at: usize) {
        let slopes = self.slopes.iter().filter(|(p, _)| self.function.partials[**p].0 == w);
        let fold: String = slopes.map(|(p, slope)| format!(" + slopes_[{slope}] * {}", self.names[self.function.partials[*p].1])).collect();
        let sum = if fold.is_empty() { "0.0".to_string() } else { format!("(0.0{fold})") };
        t.line(&format!("// term {w} `{}`: affine, c + Σ g·x from the evaluation at 0, folded from 0.0", self.writes[w]));
        t.line(&FrameAccess::write_operation(w, &format!("at_zero_[{at}] + {sum}")));
    }

    /// Writes the term `w` by its value at the iterate.
    fn value_at_iterate(&self, t: &mut Text, printer: &AnalogPrinter<'_>, w: usize) {
        t.line(&format!("// term {w} `{}`: its value at the iterate", self.writes[w]));
        match self.function.writes[w] {
            PlanTarget::Trace(k) => t.line(&FrameAccess::write_bytes(w, &TracePrinter::write(printer.body, k))),
            _ => t.line(&FrameAccess::write(w, &format!("at_iterate_[{w}]"))),
        }
        if let PlanTarget::HistoryArgument(site, HistoryRole::Time) = self.function.writes[w] {
            t.line(&HistoryPrinter::time_fault(&format!("at_iterate_[{w}]"), site));
        }
    }

    /// Writes the loop that gives each term of `run` its value at the iterate, when it has one.
    fn value_loop(t: &mut Text, run: Vec<[u32; 1]>) {
        let run = StaticRows::new(run);
        if run.is_empty() {
            return;
        }
        t.line("// the terms that are their values at the iterate, a row each: the write");
        run.run(t, ["w_"], |t| t.line("cx_.write(WritePosition::at(w_), &at_iterate_[w_ as usize])?;"));
    }

    /// Writes every partial the caller wants, in declared order, or where there are more than the bound as two tables.
    fn partials(&self, t: &mut Text, bound: usize) {
        if self.function.partials.len() > bound {
            for (places, from) in [(&self.partials, "partials_"), (&self.slopes, "slopes_")] {
                let rows = StaticRows::new(places.iter().map(|(p, at)| [*p as u32, *at as u32]).collect());
                if rows.is_empty() {
                    continue;
                }
                t.line("// partials, a row each: the partial and its place in the block's");
                rows.run(t, ["p_", "at_"], |t| t.line(&format!("if cx_.wanted(p_ as usize) {{\n    cx_.partial(p_ as usize, {from}[at_ as usize])?;\n}}")));
            }
            return;
        }
        for (p, (w, slot)) in self.function.partials.iter().enumerate() {
            let value = self.slopes.get(&p).map(|at| format!("slopes_[{at}]")).or_else(|| self.partials.get(&p).map(|at| format!("partials_[{at}]")));
            t.line(&format!("// partial {p}: d {} / d {}", self.writes[*w], self.names[*slot]));
            t.line(&FrameAccess::partial(p, &value.unwrap_or_else(|| "0.0".to_string())));
        }
    }
}

/// The writes and partials of a terms function by the evaluation that gives them.
struct TermsSplit {
    /// The writes the affine rule gives.
    affine: Vec<usize>,
    /// The partials that are slopes of the affine writes.
    slopes: Vec<usize>,
    /// The other partials.
    rest: Vec<usize>,
    /// Whether the function is evaluated at the iterate at all.
    at_iterate: bool,
}

/// The blocks printed for a terms function: what each reads, `None` for one not printed.
struct TermsBlocks {
    /// The block of the values.
    values: Option<Vec<(usize, PlanSource)>>,
    /// The block of the values and partials.
    derived: Option<Vec<(usize, PlanSource)>>,
    /// The block of the constants and slopes of the affine terms.
    at_zero: Option<Vec<(usize, PlanSource)>>,
    /// The reads of the block the tangents read through.
    tangent_reads: Vec<(usize, PlanSource)>,
    /// Every read of a printed block.
    reads: BTreeMap<usize, PlanSource>,
}

impl<'a> AnalogPrinter<'a> {
    /// The `terms` of a body whose written code, which `quiet` prints, reads its noise responses as 0: the function of
    /// the dual numbers as `noise_terms`, then the written `terms`, which calls it where a partial against a noise
    /// response is wanted or one is read other than 0.
    pub(super) fn split_terms(&self, quiet: &AnalogPrinter<'a>, f: &FunctionPlan, k: usize) -> Result<String, TranspileError> {
        let mut t = Text::new();
        let reads = self.print_terms_block(&mut t, f, &BlockRequest::values(f))?;
        t.line("");
        TermsFunction::new(self, f, &reads).beside_the_written("noise_terms").print(&mut t, k)?;
        t.line("");
        let mut printed = t.item();
        printed.push_str(&self.written_terms(quiet, f, k, Some(&NoiseArm::of(quiet, f, reads)))?);
        Ok(printed)
    }

    /// Which writes and partials of the terms function `f` come from the evaluation at the iterate and which from the
    /// affine rule.
    fn terms_split(&self, f: &FunctionPlan) -> TermsSplit {
        let faults = self.body.can_fault();
        let is_affine = |w: usize| !faults && f.affine.get(w).copied().unwrap_or(false);
        let is_slope = |p: &usize| is_affine(f.partials[*p].0) && f.reads[f.partials[*p].1].is_pin();
        let affine: Vec<usize> = (0..f.writes.len()).filter(|w| is_affine(*w)).collect();
        let (slopes, rest): (Vec<usize>, Vec<usize>) = (0..f.partials.len()).partition(is_slope);
        let at_iterate = faults || f.writes.is_empty() || affine.len() < f.writes.len() || rest.iter().any(|p| is_affine(f.partials[*p].0));
        // where the written code tests a value or a tangent for being finite, the values are those of the written block
        // beside a noise arm the block of values is the arm's, whose values are not of the written code
        TermsSplit { affine, slopes, rest, at_iterate }
    }

    /// Prints the blocks the split of the terms function calls for, and gives what each reads.
    fn print_split_blocks(&self, t: &mut Text, written: &AnalogPrinter<'a>, f: &FunctionPlan, split_of: &TermsSplit, noise: Option<&NoiseArm>) -> Result<TermsBlocks, TranspileError> {
        let TermsSplit { affine, slopes, rest, at_iterate } = split_of;
        let at_iterate = *at_iterate;
        let split = noise.is_none() && !written.sets_values_to_zero();
        let mut reads: BTreeMap<usize, PlanSource> = BTreeMap::new();
        let values = if at_iterate && (split || (noise.is_none() && rest.is_empty())) { Some(self.print_terms_block(t, f, &BlockRequest::values(f))?) } else { None };
        // a build with gradients takes its tangents from the block of the body
        let tangent_reads = match &values {
            Some(values) => values.clone(),
            None if noise.is_some() => noise.map(|noise| noise.value_reads.clone()).unwrap_or_default(),
            None if !f.read_partials.is_empty() => self.print_terms_block(t, f, &BlockRequest::values(f))?,
            None => Vec::new(),
        };
        reads.extend(tangent_reads.iter().copied());
        let derived = match at_iterate && (noise.is_some() || !rest.is_empty()) {
            false => None,
            true => {
                t.line("");
                let request = BlockRequest { name: "terms_partials_block", about: ", its values and partials", writes: (0..f.writes.len()).collect(), partials: Some(rest.clone()), affine_branches: None, inputs: true };
                Some(written.print_terms_block(t, f, &request)?)
            }
        };
        reads.extend(derived.iter().flatten().copied());
        let at_zero = match affine.is_empty() {
            true => None,
            false => {
                t.line("");
                let branches = affine.iter().filter_map(|w| match f.writes[*w] {
                    PlanTarget::Term(PlanTerm::Flow(b) | PlanTerm::Eq(b)) => Some(b),
                    _ => None,
                });
                let request = BlockRequest { name: "terms_affine_block", about: ", the constants and slopes of its affine terms", writes: affine.clone(), partials: Some(slopes.clone()), affine_branches: Some(branches.collect()), inputs: false };
                Some(written.print_terms_block(t, f, &request)?)
            }
        };
        reads.extend(at_zero.iter().flatten().copied());
        Ok(TermsBlocks { values, derived, at_zero, tangent_reads, reads })
    }

    /// The lines of the terms function that call the printed blocks: at the iterate, and with every continuous pin at 0.
    fn evaluations(&self, t: &mut Text, f: &FunctionPlan, (split_of, blocks): (&TermsSplit, &TermsBlocks), names: &[String]) {
        let TermsSplit { affine, slopes, rest, at_iterate } = split_of;
        let TermsBlocks { values, derived, at_zero, .. } = blocks;
        let fault = if self.block_faults() { "?" } else { "" };
        let call = |name: &str, reads: &[(usize, PlanSource)], zero: bool| {
            let mut arguments: Vec<String> = reads.iter().map(|(i, read)| if zero && read.is_pin() { "0.0".to_string() } else { names[*i].clone() }).collect();
            if self.block_faults() {
                arguments.push((!zero).to_string());
            }
            if !self.body.traces().is_empty() {
                arguments.push(if zero { format!("&mut {}", TracePrinter::empty(self.body)) } else { format!("&mut {}", RecordPrinter::TRACES) });
            }
            format!("Self::{name}::<f64>({}){fault}", arguments.join(", "))
        };
        if *at_iterate {
            t.line("// the evaluation at the iterate");
            // a function that writes nothing is called for the fault its block can raise (ABI §7.2); a term the affine
            // rule folds is read from the evaluation at 0, a trace record from its buffer
            let read = |w: usize| !affine.contains(&w) && !matches!(f.writes[w], PlanTarget::Trace(_));
            let kept = if (0..f.writes.len()).any(read) { "at_iterate_" } else { "_" };
            let plain = values.as_ref().map(|reads| call("terms_block", reads, false));
            let both = derived.as_ref().map(|reads| call("terms_partials_block", reads, false));
            match (plain, both) {
                (Some(plain), Some(both)) => {
                    t.line(&format!("let ({kept}, partials_) = if (0..{}).any(|p_| cx_.wanted(p_)) {{", f.partials.len()));
                    t.indented(|t| t.line(&both));
                    t.line("} else {");
                    t.indented(|t| t.line(&format!("({plain}, [0.0; {}])", rest.len())));
                    t.line("};");
                }
                (None, Some(both)) => t.line(&format!("let ({kept}, partials_) = {both};")),
                (Some(plain), None) => t.line(&format!("let {kept} = {plain};")),
                (None, None) => {}
            }
        }
        if let Some(reads) = &at_zero {
            t.line("// the evaluation with every continuous pin read as 0 (the affine rule)");
            let sloped = if slopes.is_empty() { "_" } else { "slopes_" };
            t.line(&format!("let (at_zero_, {sloped}) = {};", call("terms_affine_block", reads, true)));
        }
    }

    /// The blocks and the function `terms`, for function `k`, of a body whose written block `written` prints; `noise` is
    /// the function that answers where that code does not.
    pub(super) fn written_terms(&self, written: &AnalogPrinter<'a>, f: &FunctionPlan, k: usize, noise: Option<&NoiseArm>) -> Result<String, TranspileError> {
        let split = self.terms_split(f);
        let mut t = Text::new();
        let blocks = self.print_split_blocks(&mut t, written, f, &split, noise)?;
        let TermsSplit { affine, slopes, rest, .. } = &split;
        let mut reads = blocks.reads.clone();
        let tangent_reads = &blocks.tangent_reads;
        let results = Results {
            function: f,
            names: f.reads.iter().map(|read| self.read_name(*read)).collect(),
            writes: f.writes.iter().map(|write| self.write_name(*write)).collect(),
            affine: affine.iter().copied().zip(0..).collect(),
            slopes: slopes.iter().copied().zip(0..).collect(),
            partials: rest.iter().copied().zip(0..).collect(),
        };
        reads.extend(noise.iter().flat_map(|noise| noise.responses.iter().copied()));
        let reads: Vec<(usize, PlanSource)> = reads.into_iter().collect();
        let binds = self.bind_reads(f, &reads)?;
        let tangents = ReadTangent::new(self, f, tangent_reads).lines(&self.terms_tangent())?;
        t.line("");
        t.line(&format!("// function {k} `terms`: reads {}; writes {} @ {}", results.names.join(", "), results.writes.join(", "), self.function_origin(k)));
        t.line("fn terms(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {");
        t.indented(|t| {
            for line in &binds {
                t.line(line);
            }
            if let Some(noise) = noise {
                noise.dispatch(t, &results.names);
            }
            if !self.body.traces().is_empty() {
                t.line(&TracePrinter::declaration(self.body));
            }
            self.evaluations(t, f, (&split, &blocks), &results.names);
            results.terms(t, self);
            results.partials(t, self.block_bound);
            for line in &tangents {
                t.line(line);
            }
            t.line("Ok(())");
        });
        t.line("}");
        Ok(t.item())
    }

    /// Writes to `t` the block of the partials of the readouts and the function `signals`, for function `k`, whose block of
    /// values, already written, takes `values`.
    pub(super) fn written_signals(&self, written: &AnalogPrinter<'a>, t: &mut Text, f: &FunctionPlan, k: usize, values: &[(usize, PlanSource)]) -> Result<(), TranspileError> {
        let all: Vec<usize> = (0..f.partials.len()).collect();
        let derived = match all.is_empty() {
            true => None,
            false => Some(written.print_signals_block(t, f, Some(&all))?),
        };
        let mut reads: BTreeMap<usize, PlanSource> = values.iter().copied().collect();
        reads.extend(derived.iter().flatten().copied());
        let results = Results {
            function: f,
            names: f.reads.iter().map(|read| self.read_name(*read)).collect(),
            writes: f.writes.iter().map(|write| self.write_name(*write)).collect(),
            affine: BTreeMap::new(),
            slopes: BTreeMap::new(),
            partials: all.iter().map(|p| (*p, *p)).collect(),
        };
        let reads: Vec<(usize, PlanSource)> = reads.into_iter().collect();
        let binds = self.bind_reads(f, &reads)?;
        let tangent = TangentCall::of_block("signals_block".to_string());
        let value_reads = values.to_vec();
        let tangents = ReadTangent::new(self, f, &value_reads).lines(&tangent)?;
        t.line("");
        t.line(&format!("// function {k} `signals`: reads {}; writes {} @ {}", results.names.join(", "), results.writes.join(", "), self.function_origin(k)));
        t.line("fn signals(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {");
        t.indented(|t| {
            for line in &binds {
                t.line(line);
            }
            let call = |name: &str, reads: &[(usize, PlanSource)]| {
                let arguments: Vec<&str> = reads.iter().map(|(i, _)| results.names[*i].as_str()).collect();
                format!("Self::{name}::<f64>({})", arguments.join(", "))
            };
            t.line("// the evaluation at the iterate");
            match &derived {
                Some(derived) => {
                    t.line(&format!("let (at_iterate_, partials_) = if (0..{}).any(|p_| cx_.wanted(p_)) {{", f.partials.len()));
                    t.indented(|t| t.line(&call("signals_partials_block", derived)));
                    t.line("} else {");
                    t.indented(|t| t.line(&format!("({}, [0.0; {}])", call("signals_block", values), f.partials.len())));
                    t.line("};");
                }
                None => t.line(&format!("let at_iterate_ = {};", call("signals_block", values))),
            }
            results.terms(t, self);
            results.partials(t, self.block_bound);
            for line in &tangents {
                t.line(line);
            }
            t.line("Ok(())");
        });
        t.line("}");
        Ok(())
    }

    /// Whether the statements of this block, or a function they call, hold a test the writer put before a value that a
    /// tangent that is not finite zeroes (`finite$`).
    fn sets_values_to_zero(&self) -> bool {
        let tests = |locals: &[piperine_ir::Local]| locals.iter().any(|local| local.name.starts_with("finite$"));
        if tests(self.locals) {
            return true;
        }
        let mut statements: Vec<StatementId> = self.statement_list();
        let mut expressions: Vec<ExpressionId> = Vec::new();
        let (mut met, mut functions) = (BTreeSet::new(), BTreeSet::new());
        loop {
            if let Some(statement) = statements.pop() {
                expressions.extend(self.ir.statement(statement).operands());
            } else if let Some(at) = expressions.pop() {
                if !met.insert(at) {
                    continue;
                }
                let kind = self.ir.expression(at);
                if let Expression::Call { function, .. } = kind
                    && functions.insert(*function)
                {
                    let called = self.ir.function(*function);
                    if tests(called.locals()) {
                        return true;
                    }
                    expressions.push(called.body());
                }
                statements.extend_from_slice(kind.statements());
                expressions.extend(kind.operands());
            } else {
                return false;
            }
        }
    }

    /// The partials `partials` of `f` as the written block gives them: of each, the tangent of its write by its read.
    pub(super) fn partial_outputs(&self, f: &FunctionPlan, partials: &[usize], defined: &BTreeSet<String>) -> Result<Vec<String>, TranspileError> {
        partials.iter().map(|p| {
            let (w, slot) = f.partials[*p];
            self.partial_output(f.writes[w], WrittenBlock::column(f.reads[slot]), defined)
        }).collect()
    }

    /// The tangent of the write `write` by `column`.
    fn partial_output(&self, write: PlanTarget, column: Option<piperine_ir::ReadColumn>, defined: &BTreeSet<String>) -> Result<String, TranspileError> {
        use piperine_ir::ReadColumn;
        let zero = "R::constant(0.0)".to_string();
        let (Some(column), PlanTarget::Term(term)) = (column, write) else { return Ok(zero) };
        let one = |held: bool| if held { "R::constant(1.0)".to_string() } else { "R::constant(0.0)".to_string() };
        Ok(match term {
            PlanTerm::Flow(b) => self.sum_tangent(b, QuantityRole::Flow, Operator::Direct, column, defined).unwrap_or(zero),
            PlanTerm::Charge(b) => {
                let negated = self.body.branches().get(b as usize).is_some_and(|x| x.kind != BranchKind::Flow);
                match self.sum_tangent(b, QuantityRole::Flow, Operator::Ddt, column, defined) {
                    Some(tangent) if negated => format!("-{tangent}"),
                    Some(tangent) => tangent,
                    None => zero,
                }
            }
            PlanTerm::Current(b) => one(column == ReadColumn::Flow(b)),
            PlanTerm::HistoryOutput(site) => one(column == ReadColumn::History(site)),
            PlanTerm::History(site) => {
                let held = self.written.as_ref().zip(self.body.history_sites().get(site)).and_then(|(written, data)| {
                    let (_, argument) = HistoryPrinter::term_inputs(site, data).next()?;
                    written.tangent(written.value(argument), column)
                });
                match held {
                    Some(_) => format!("{}{}", self.history_sign(site), WrittenBlock::variable(&HistoryPrinter::input_name(site), column)),
                    None => zero,
                }
            }
            PlanTerm::Signal(k) => return Err(self.unsupported(&format!("the readout of observable {k} as a write of the terms"))),
            PlanTerm::Eq(b) => {
                let Some(branch) = self.body.branches().get(b as usize) else {
                    return Err(self.unsupported(&format!("the equation term of branch {b}")));
                };
                let node = |end: Terminal| matches!((end, column), (Terminal::Node(n), ReadColumn::Node(held)) if n == held);
                let probe = match (node(branch.plus), node(branch.minus)) {
                    (true, false) => 1.0,
                    (false, true) => -1.0,
                    _ => 0.0,
                };
                let flow = one(column == ReadColumn::Flow(b));
                let potential = self.sum_tangent(b, QuantityRole::Potential, Operator::Direct, column, defined);
                let potential_equation = match potential {
                    Some(potential) if probe == 0.0 => format!("-{potential}"),
                    Some(potential) => format!("R::constant({probe:?}) - {potential}"),
                    None => format!("R::constant({probe:?})"),
                };
                match &self.sums {
                    Some(sums) if branch.kind == BranchKind::Switch => {
                        let flow_equation = match self.sum_tangent(b, QuantityRole::Flow, Operator::Direct, column, defined) {
                            Some(sum) => format!("{flow} - {sum}"),
                            None => flow.clone(),
                        };
                        sums.switched(b, &potential_equation, &flow_equation, &flow)
                    }
                    _ => potential_equation,
                }
            }
        })
    }

    /// The variable of the tangent by `column` of the sum of branch `b`, where the sum has one.
    fn sum_tangent(&self, b: u32, quantity: QuantityRole, operator: Operator, column: piperine_ir::ReadColumn, defined: &BTreeSet<String>) -> Option<String> {
        let sum = match &self.sums {
            Some(sums) => sums.sum(b, quantity, operator),
            None if operator == Operator::Ddt => Self::charge_sum(b),
            // a sum of the other quantity is not this branch's
            None => {
                let potential = self.body.branches().get(b as usize).is_some_and(|x| x.kind == BranchKind::Potential);
                if potential != (quantity == QuantityRole::Potential) {
                    return None;
                }
                self.direct_sum(b)
            }
        };
        let name = WrittenBlock::variable(&sum, column);
        let held = match &self.sums {
            // a sum the written block has a tangent of is one a contribution adds to, which the structured form declares
            Some(_) => self.written.as_ref().is_some_and(|written| written.has_sum(&sum, column)),
            None => defined.contains(&name),
        };
        held.then_some(name)
    }
}
