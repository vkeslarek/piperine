//! `AnalogPrinter`: the functions of a body's shape that run its `analog` block (design "From an
//! IR function to a Rust function").
//! The `terms` function is two Rust functions. `terms_block<R: RuntimeReal>` is the backward slice of the
//! block over its contributions: the top-level `let`s the contributions reach, in source order,
//! each contribution added to its branch's sums, and the terms as an array, in the plan's write
//! order. It takes the function's reads that the slice uses, in the plan's read order. `terms`
//! reads those cells, runs `terms_block` at the iterate, at every continuous pin read as 0, or
//! both, as the plan's `affine` flags ask (the `terms` function), and writes:
//! a term that is not affine as its value at the iterate; an affine term as
//! `c + (0.0 + g0 * x0 + g1 * x1 + …)`, `c` and the pin partials `g` from the evaluation at 0,
//! folded from `0.0` over its pin partials in declared order, the fold the assembly subtracts. A partial of an affine term against a pin comes from the evaluation at 0; every
//! other partial from the evaluation at the iterate.
//! A body with a contribution under an `if` or in a nested block, or with a switch branch, prints
//! `terms_block` in the structured form of `ContributionSums` (`contribution.rs`): the block as
//! written over mutable sums, and for a switch branch that can receive both quantities a
//! `Result` that returns `E0418` (checked at the iterate only, by the `exclusive_` argument).

pub mod carriers;
pub mod chunks;
pub mod inputs;
pub mod limit;
pub(crate) mod unread_parts;
mod open_blocks;
pub(crate) mod read_tangent;
pub mod site;
pub(crate) mod terms_function;
pub(crate) mod written;
mod written_terms;
mod prepared;

use std::collections::BTreeSet;
use std::rc::Rc;

use piperine_ir::{Body, BranchKind, ValueEnvironment, Expression, ExpressionId, ExpressionRead, HistoryRole, HistorySite, HistorySiteId, Ir, Operator, QuantityRole, Statement, StatementId, Terminal, ValueType};
use piperine_plan::{BodyPlan, FunctionPlan, HistoryNames, PlanMode, PlanSource, PlanTarget, PlanTerm, PreparedValues};

use crate::TranspileError;
use crate::print::expression::carrier_array::CarrierReadVariables;
use crate::print::expression::ExpressionReads;
use crate::print::frame::FrameAccess;
use inputs::InputBindings;
use chunks::{BlockArm, BlockChunks, BlockParts, BlockUnit, RunInline};
use open_blocks::OpenBlocks;
use written::WrittenBlock;
use written_terms::BlockRequest;
use read_tangent::TangentCall;
use terms_function::TermsFunction;
use unread_parts::BlockLets;
use crate::print::{ContributionSums, HistoryPrinter, OutputPrinter, TracePrinter, RealLift, Text, TypeItems, ExpressionPrinter, BodyNames, PrintFacts, PrintOptions};

/// Prints the analog functions of one body from its plan.
#[derive(Debug)]
pub struct AnalogPrinter<'a> {
    pub(crate) ir: &'a Ir,
    pub(crate) body: Body<'a>,
    pub(crate) plan: &'a BodyPlan,
    pub(crate) values: ExpressionPrinter<'a>,
    /// As `values`, for the functions other than `terms`: the contributions and the traces of the block are left out.
    apart: ExpressionPrinter<'a>,
    /// As `apart`, for the functions evaluated at a solution alone: a `limit` prints as its input.
    settled: ExpressionPrinter<'a>,
    /// As `apart`, for the functions that compute every value they need: those of the parameter cone, the prepared values'
    /// own among them.
    pub(crate) direct: ExpressionPrinter<'a>,
    /// The accumulators of the structured form of `terms_block`; `None` for a body whose
    /// contributions are all top-level statements and that has no switch branch.
    pub(crate) sums: Option<ContributionSums>,
    /// The most statements one function of the `terms` block holds before the block is split into runs
    /// (`chunks.rs`); `BlockChunks::BOUND` unless a test sets another.
    block_bound: usize,
    /// Whether the partials of `terms` and `signals` are taken from dual numbers whatever the table holds.
    dual_partials: bool,
    /// The block with its partials written, in the printer that prints it; `None` in the printer of the body's own block.
    pub(crate) written: Option<Rc<WrittenBlock<'a>>>,
    /// The locals the block this printer prints reads: the body's, or those of the written block.
    pub(crate) locals: &'a [piperine_ir::Local],
}

/// One argument of a call of a block at a `RealDual`.
pub(crate) struct BlockArgument {
    /// The Rust text of the argument.
    pub(crate) text: String,
    /// Whether it is a `RealDual` of the block's width, which gives Rust the block's number type.
    pub(crate) names_the_real: bool,
}

/// What a slice of the `analog` block holds: its top-level statements in source order, and the
/// reads its expressions use.
#[derive(Debug, Default)]
pub struct Slice {
    /// The retained top-level statements, in source order.
    pub statements: Vec<StatementId>,
    /// The plan reads used by the slice.
    pub sources: BTreeSet<PlanSource>,
}

/// The statements of a terms block: its units, the names they define, the sums declared with their types, and the lines
/// that end them.
type BlockUnits = (Vec<BlockUnit>, BTreeSet<String>, Vec<(String, String)>, Vec<String>);

impl<'a> AnalogPrinter<'a> {
    /// A printer for the body's plan, with analog reads and contribution sums prepared.
    pub fn new(body: Body<'a>, plan: &'a BodyPlan) -> AnalogPrinter<'a> {
        Self::sharing(PrintFacts::of(body.ir()), body, plan)
    }

    /// As [`new`](Self::new), with the facts of the design shared.
    pub fn sharing(facts: Rc<PrintFacts<'a>>, body: Body<'a>, plan: &'a BodyPlan) -> AnalogPrinter<'a> {
        Self::over(facts, body, plan, body.locals(), None)
    }

    /// A printer of the block whose locals are `locals`, with the tangents of `written` where it is the written one.
    fn over(facts: Rc<PrintFacts<'a>>, body: Body<'a>, plan: &'a BodyPlan, locals: &'a [piperine_ir::Local], written: Option<Rc<WrittenBlock<'a>>>) -> AnalogPrinter<'a> {
        let sums = ContributionSums::needed(body).then(|| ContributionSums::of(body));
        let names = Rc::new(BodyNames::of(body));
        let printer = |at_solution: bool| {
            ExpressionPrinter::over(facts.clone(), body, names.clone(), locals).with_reads(ExpressionReads { at_solution, ..Self::expression_reads(body) }).with_differentiated(plan.differentiated_carriers())
        };
        let mut values = match &sums {
            Some(sums) => printer(false).with_contribution_sums(sums.clone()),
            None => printer(false),
        };
        if let Some(written) = &written {
            values = values.with_written(written.clone());
        }
        let values = values.with_prepared(plan.prepared());
        let (apart, settled) = (printer(false).without_terms().with_prepared(plan.prepared()), printer(true).without_terms().with_prepared(plan.prepared()));
        AnalogPrinter { ir: body.ir(), body, plan, values, apart, settled, direct: printer(false).without_terms(), sums, block_bound: BlockChunks::BOUND, dual_partials: false, written, locals }
    }

    /// The printer of the block with its partials written, when the body's table holds them.
    pub(crate) fn written_printer(&self) -> Option<AnalogPrinter<'a>> {
        if self.dual_partials {
            return None;
        }
        let sums = ContributionSums::of(self.body);
        let written = Rc::new(WrittenBlock::of(self.body, &sums)?);
        let locals: &'a [piperine_ir::Local] = &written.code.locals;
        Some(Self::over(self.values.facts.clone(), self.body, self.plan, locals, Some(written)).with_block_bound(self.block_bound))
    }

    /// The printer of the code of the readouts, when the body's table holds it.
    pub(crate) fn explicit_node_printer(&self) -> Option<AnalogPrinter<'a>> {
        if self.dual_partials {
            return None;
        }
        let sums = ContributionSums::of(self.body);
        let written = Rc::new(WrittenBlock::of_explicit_node_values(self.body, &sums)?);
        let locals: &'a [piperine_ir::Local] = &written.code.locals;
        Some(Self::over(self.values.facts.clone(), self.body, self.plan, locals, Some(written)).with_block_bound(self.block_bound))
    }

    /// The printer of the code that reads noise responses as 0, where the body keeps that in place of its written block.
    pub(crate) fn quiet_printer(&self) -> Option<AnalogPrinter<'a>> {
        if self.dual_partials {
            return None;
        }
        let sums = ContributionSums::of(self.body);
        let written = Rc::new(WrittenBlock::quiet_of(self.body, &sums)?);
        let locals: &'a [piperine_ir::Local] = &written.code.locals;
        Some(Self::over(self.values.facts.clone(), self.body, self.plan, locals, Some(written)).with_block_bound(self.block_bound))
    }

    /// The statements of the `analog` block this printer prints.
    pub(crate) fn statement_list(&self) -> Vec<StatementId> {
        match &self.written {
            Some(written) => written.block(),
            None => self.body.analog().unwrap_or(&[]).to_vec(),
        }
    }

    /// What statement `id` reads: its operands, and in the written block the tangents a contribution adds.
    pub(crate) fn operands_of(&self, id: StatementId) -> Vec<ExpressionId> {
        let statement = self.ir.statement(id);
        let Statement::Contribute { addends, .. } = statement else { return statement.operands() };
        let taken = || addends.iter().filter(|addend| self.values.takes(addend));
        let mut operands: Vec<ExpressionId> = taken().map(|addend| addend.value).collect();
        if let Some(written) = &self.written {
            operands.extend(taken().flat_map(|addend| written.tangents_of(addend.value)).map(|(_, tangent)| *tangent));
        }
        operands
    }

    /// The expression printer of a site's own code over `locals`, the site's table of locals (a delay's, a
    /// convolution's closures'): a `Local` read indexes it.
    pub(crate) fn site_values(&self, locals: &[piperine_ir::Local]) -> ExpressionPrinter<'a> {
        ExpressionPrinter::over(self.values.facts.clone(), self.body, self.values.names.clone(), locals).with_reads(Self::expression_reads(self.body)).with_differentiated(self.plan.differentiated_carriers())
    }

    /// The expression printer of the code of a function of `mode`.
    pub(crate) fn values_in(&self, mode: PlanMode) -> &ExpressionPrinter<'a> {
        match mode {
            _ if mode.is_at_solution() => &self.settled,
            PlanMode::Terms => &self.values,
            _ if mode.reads_prepared() => &self.apart,
            _ => &self.direct,
        }
    }

    /// The values a function of `mode` reads from the pin `prepared:values`; `None` when it computes all it needs.
    fn prepared_in(&self, mode: PlanMode) -> Option<&'a PreparedValues> {
        Some(self.plan.prepared()).filter(|prepared| mode.reads_prepared() && !prepared.is_empty())
    }

    /// The input `e` of a site as the code of a function of `mode` spells it, over the site's own table `locals` when it
    /// has one, else over the locals of the body.
    pub(crate) fn site_input(&self, mode: PlanMode, locals: &[piperine_ir::Local], e: ExpressionId) -> Result<String, TranspileError> {
        if locals.is_empty() { self.values_in(mode).expression(e) } else { self.site_values(locals).expression(e) }
    }

    /// The names of the analog read forms of `body`'s expression printers: each site's output, pin or input variable.
    pub(crate) fn expression_reads(body: Body<'a>) -> ExpressionReads {
        ExpressionReads {
            nodes: body.nodes().iter().map(|n| Text::identifier(&n.name)).collect(),
            limits: body.limits().iter().map(|s| Text::generated(&format!("{}_limit", s.name))).collect(),
            stimuli: body.stimuli().iter().map(|s| Text::generated(&format!("{}_stim", s.name))).collect(),
            carriers: body.carriers().iter().map(|c| Text::identifier(&c.name)).collect(),
            flows: (0..body.branches().len() as u32).map(|b| Self::flow_name(b)).collect(),
            histories: body.history_sites().iter().map(|(site, _)| (site, HistoryPrinter::output_name(site))).collect(),
            noises: (0..body.noise_sources().len() as u32).map(crate::print::NoisePrinter::input_name).collect(),
            session_parameters: (0..body.session_parameters().len() as u32).map(|k| Text::generated(&format!("simparam{k}"))).collect(),
            param_previous: (0..body.params().len() as u32).map(|p| Self::param_part(body, p, "previous")).collect(),
            previous: (0..body.carriers().len() as u32).map(|c| Self::carrier_part(body, c, "previous")).collect(),
            others: (0..body.carriers().len() as u32).map(|c| Self::carrier_part(body, c, "others")).collect(),
            driving: (0..body.carriers().len() as u32).map(|c| ExpressionPrinter::driving_name(body, c)).collect(),
            at_solution: false,
        }
    }

    /// The expression printer of the body, its analog reads named.
    pub fn values(&self) -> &ExpressionPrinter<'a> {
        &self.values
    }

    /// The name of what drive `k` of the body defines, for the names the printer makes of it: its carrier, or
    /// `<carrier>_element<n>` for one element of an array of carriers.
    pub(crate) fn driven_name(&self, k: u32) -> String {
        let drive = self.body.drives().get(k as usize);
        let name = drive.and_then(|drive| self.body.carriers().get(drive.carrier as usize)).map_or_else(|| format!("drive{k}"), |carrier| carrier.name.clone());
        match drive.and_then(|drive| drive.element) {
            Some(element) => format!("{name}_element{element}"),
            None => name,
        }
    }

    /// The variable a read of a function is bound to: a node's or a param's MSL name
    /// (`Text::identifier`); for every other read a generated name, the site's MSL name first
    /// (`vd_limit_`, `vd_last_`, `vd_age_`, `ac_stim_`, `b0_flow_`, `is_static_`).
    pub fn read_name(&self, s: PlanSource) -> String {
        let site = |list: &[piperine_ir::AnalogSite], k: u32, role: &str| {
            let name = list.get(k as usize).map_or_else(|| format!("site{k}"), |x| x.name.clone());
            Text::generated(&format!("{name}_{role}"))
        };
        match s {
            PlanSource::Node(i) => {
                self.body.nodes().get(i as usize).map_or_else(|| Text::generated(&format!("node{i}")), |n| Text::identifier(&n.name))
            }
            PlanSource::BranchFlow(b) => Self::flow_name(b),
            PlanSource::History(site) => HistoryPrinter::output_name(site),
            PlanSource::KernelLag(_) => Text::generated("kernel_lag"),
            PlanSource::LimitValue(k) => site(self.body.limits(), k, "limit"),
            PlanSource::StimulusValue(k) => site(self.body.stimuli(), k, "stim"),
            PlanSource::NoiseValue(k) => Text::generated(&format!("noise{k}_input")),
            PlanSource::SessionParameter(k) => Text::generated(&format!("simparam{k}")),
            PlanSource::Param(p) => {
                self.body.params().get(p as usize).map_or_else(|| Text::generated(&format!("param{p}")), |x| Text::identifier(&x.name))
            }
            PlanSource::Carrier(c) => {
                self.body.carriers().get(c as usize).map_or_else(|| Text::generated(&format!("carrier{c}")), |x| Text::identifier(&x.name))
            }
            PlanSource::Others(c) => Self::carrier_part(self.body, c, "others"),
            PlanSource::ParamPrevious(p) => Self::param_part(self.body, p, "previous"),
            PlanSource::ParamChanged(p) => Self::param_part(self.body, p, "changed"),
            PlanSource::CarrierChanged(c) => Self::carrier_part(self.body, c, "changed"),
            PlanSource::CarrierPrevious(c) => Self::carrier_part(self.body, c, "previous"),
            PlanSource::Delayed(k) | PlanSource::DelayedChanged(k) => {
                let part = if matches!(s, PlanSource::Delayed(_)) { "now" } else { "now_changed" };
                Text::generated(&format!("{}_{part}", self.driven_name(k)))
            }
            PlanSource::Crossed(k) => Text::generated(&format!("cross{k}_changed")),
            PlanSource::Timer(k) => Text::generated(&format!("at{k}_changed")),
            PlanSource::Reached(k) => Text::generated(&format!("at{k}_reached")),
            PlanSource::Temperature => ExpressionPrinter::environment_name(ValueEnvironment::Temperature).to_string(),
            PlanSource::TemperatureGiven => ExpressionPrinter::environment_name(ValueEnvironment::TemperatureGiven).to_string(),
            PlanSource::Gmin => ExpressionPrinter::environment_name(ValueEnvironment::Gmin).to_string(),
            PlanSource::SourceScale => ExpressionPrinter::environment_name(ValueEnvironment::SourceScale).to_string(),
            PlanSource::LimitLast(k) => site(self.body.limits(), k, "last"),
            PlanSource::LimitAge(k) => site(self.body.limits(), k, "age"),
            PlanSource::Static => Text::generated("is_static"),
            PlanSource::Time => Text::generated("time"),
            PlanSource::Tick => Text::generated("tick"),
            PlanSource::Resolution => Text::generated("resolution"),
            PlanSource::Fired(k) => Text::generated(&format!("event{k}_fired")),
            PlanSource::Settle => Text::generated("settle_changed"),
            PlanSource::Frequency => ExpressionPrinter::environment_name(ValueEnvironment::Frequency).to_string(),
            PlanSource::Analysis(kind) => ExpressionPrinter::environment_name(ValueEnvironment::Analysis(kind)).to_string(),
            PlanSource::Whole(c) => CarrierReadVariables::whole(&self.carrier_identifier(c)),
            PlanSource::Element(c, element, part) => CarrierReadVariables::element(&self.carrier_identifier(c), element, part),
            PlanSource::Prepared => ExpressionPrinter::prepared_name(),
        }
    }

    /// The printed name of carrier `c` of the body.
    fn carrier_identifier(&self, c: u32) -> String {
        self.body.carriers().get(c as usize).map_or_else(|| format!("carrier{c}"), |x| Text::identifier(&x.name))
    }

    /// The variable of a part of carrier `c`'s pin: `clk_changed_`, `clk_previous_`.
    pub(crate) fn carrier_part(body: Body<'_>, c: u32, part: &str) -> String {
        let name = body.carriers().get(c as usize).map_or_else(|| format!("carrier{c}"), |x| x.name.clone());
        Text::generated(&format!("{name}_{part}"))
    }

    /// The variable of a part of param `p`'s pin: `tol_previous_`, `tol_changed_`.
    pub(crate) fn param_part(body: Body<'_>, p: u32, part: &str) -> String {
        let name = body.params().get(p as usize).map_or_else(|| format!("param{p}"), |x| x.name.clone());
        Text::generated(&format!("{name}_{part}"))
    }

    /// The variable of branch `b`'s flow pin: `b0_flow_`.
    fn flow_name(b: u32) -> String {
        Text::generated(&format!("b{b}_flow"))
    }

    /// `file:line:col` of function `k` of the shape.
    pub(crate) fn function_origin(&self, k: usize) -> String {
        self.plan.shape().functions.get(k).map_or_else(String::new, |f| f.origin.as_str().to_string())
    }

    /// The sign the term of the operator of `site` gives its input: that of the row `u - op(x) = 0` of a site with a pin, which
    /// is written on the pin's row, and none for a site whose one term names no pin.
    pub(crate) fn history_sign(&self, site: HistorySiteId) -> &'static str {
        if self.plan.history_outputs().is_pinned(site) { "-" } else { "" }
    }

    /// The name of term `t` in the shape: `b0.flow`, `b0.eq`, `b0.charge`.
    pub fn term_name(&self, t: PlanTerm) -> String {
        match t {
            PlanTerm::Flow(b) | PlanTerm::Current(b) => format!("b{b}.flow"),
            PlanTerm::Eq(b) => format!("b{b}.eq"),
            PlanTerm::Charge(b) => format!("b{b}.charge"),
            PlanTerm::HistoryOutput(site) => HistoryNames::name(site, HistoryNames::of(site.operator).output),
            PlanTerm::History(site) => self.plan.history_outputs().operator_term_name(site),
            PlanTerm::Signal(k) => BodyPlan::signal_term(&self.body.observables().get(k as usize).map_or_else(|| k.to_string(), |observable| observable.host_name())),
        }
    }

    /// The name of a write of a function, as the shape names its cell.
    pub fn write_name(&self, t: PlanTarget) -> String {
        let site = |list: &[piperine_ir::AnalogSite], k: u32| list.get(k as usize).map_or_else(|| k.to_string(), |x| x.name.clone());
        match t {
            PlanTarget::Term(term) => self.term_name(term),
            PlanTarget::Proposed(k) => format!("{}.PROPOSED", site(self.body.limits(), k)),
            PlanTarget::Limited(k) => format!("{}.LIMITED", site(self.body.limits(), k)),
            PlanTarget::StimulusReal(k) => format!("{}.RE", site(self.body.stimuli(), k)),
            PlanTarget::StimulusImaginary(k) => format!("{}.IM", site(self.body.stimuli(), k)),
            PlanTarget::Check(p) => {
                self.body.params().get(p as usize).map_or_else(|| format!("check:{p}"), |x| x.check_name())
            }
            PlanTarget::Carrier(c) => self.body.carriers().get(c as usize).map_or_else(|| c.to_string(), |x| x.name.clone()),
            PlanTarget::ResolvedDrive(c) => format!("{}.drive", self.body.carriers().get(c as usize).map_or_else(|| c.to_string(), |x| x.name.clone())),
            PlanTarget::EventPin(k) => format!("event:{k}"),
            PlanTarget::Delayed(k) | PlanTarget::DelayedEventPin(k) => {
                let part = if matches!(t, PlanTarget::Delayed(_)) { "now" } else { "changed" };
                format!("drive:{}.{part}", self.driven_name(k))
            }
            PlanTarget::ElementDrive(k) => format!("drive:{k}[element]"),
            PlanTarget::Watch(k) => format!("cross:{k}"),
            PlanTarget::Timer(k) => format!("at:{k}"),
            PlanTarget::Reached(k) => format!("at:{k}:reached"),
            PlanTarget::Rearm { event, cause } => format!("at:{event}.{}", cause.name(self.body)),
            PlanTarget::Record(r) => self.body.streams().get(r as usize).map_or_else(|| format!("stream {r}"), |x| x.name.clone()),
            PlanTarget::Cap(site) => format!("cap:{site}"),
            PlanTarget::Ttol(k) => format!("ttol:{k}"),
            PlanTarget::Etol(k) => format!("etol:{k}"),
            PlanTarget::HistoryArgument(site, role) => HistoryNames::argument(site, role),
            PlanTarget::NoiseDensity(k) => format!("noise:{k}.PSD"),
            PlanTarget::Trace(k) => format!("trace:{k}"),
            PlanTarget::OperatingPointVariable(k) => self.body.observables().get(k as usize).map_or_else(|| format!("observable {k}"), |x| x.host_name()),
            PlanTarget::Prepared => "prepared:values".to_string(),
            PlanTarget::LeastDelay(after) => format!("after:{}", after.index()),
        }
    }

    /// The backward slice of the `analog` block from the top-level statements `roots` keeps:
    /// those statements and every top-level `let` they reach, in source order. In `mode`, the
    /// arguments of the mode's own site are evaluated (`Limit(k)`, `Stimulus(k)`); every other site
    /// reads its held value and evaluates nothing.
    pub fn slice(&self, mode: PlanMode, roots: impl Fn(StatementId) -> bool) -> Slice {
        let block = self.body.analog().unwrap_or(&[]);
        self.slice_before(mode, &[], block.len(), roots)
    }

    /// The top-level `let`s before statement `before` of the block that `exprs` reach, in
    /// source order, and the reads they and `exprs` use: the slice of a site's own arguments.
    pub fn slice_of(&self, mode: PlanMode, exprs: &[ExpressionId], before: usize) -> Slice {
        self.slice_before(mode, exprs, before, |_| false)
    }

    /// The slice of the inputs `exprs` of a site: the top-level statements of the whole block they reach, for an input is
    /// read where the block ends (the elaborator binds one that reads the block's locals to a local of its own where the
    /// call stands). An input that reads no local reaches none.
    pub(crate) fn input_slice(&self, mode: PlanMode, exprs: &[ExpressionId]) -> Slice {
        self.slice_before(mode, exprs, self.block(mode).len(), |_| false)
    }

    /// The statements a function of `mode` runs a slice of: the `analog` block, then, for what the host observes, the statements of
    /// the body's observation.
    fn block(&self, mode: PlanMode) -> Vec<StatementId> {
        if let Some(written) = &self.written {
            return if mode.is_observation() { written.observed() } else { written.block() };
        }
        let mut block = self.body.analog().unwrap_or(&[]).to_vec();
        if mode.is_observation() {
            block.extend_from_slice(self.body.observation());
        }
        block
    }

    /// The lines of `slice` in a function of its own of `mode`: its statements. One kept for a local may hold a contribution or a
    /// trace: they are the business of `terms` (ABI §6.6 rule 4), and what they read is no read of this function, so they are left out.
    pub(crate) fn slice_lines(&self, mode: PlanMode, slice: &Slice) -> Result<Vec<String>, TranspileError> {
        slice.statements.iter().map(|id| self.values_in(mode).statement(*id)).collect()
    }

    /// The body of the function of `mode` that gives `value`, the text of the site inputs `exprs`: the lines of their slice,
    /// then the value.
    pub(crate) fn input_block(&self, t: &mut Text, mode: PlanMode, exprs: &[ExpressionId], value: String) -> Result<(), TranspileError> {
        let mut lines = self.slice_lines(mode, &self.input_slice(mode, exprs))?;
        lines.push(value);
        t.indented(|t| lines.iter().for_each(|line| t.line(line)));
        Ok(())
    }

    /// The backward slice of the selected roots and expressions before the given statement.
    pub(crate) fn slice_before(&self, mode: PlanMode, exprs: &[ExpressionId], before: usize, roots: impl Fn(StatementId) -> bool) -> Slice {
        let (block, prepared) = (self.block(mode), self.prepared_in(mode));
        let mut needed = BTreeSet::new();
        let mut kept = Vec::new();
        let mut sources = BTreeSet::new();
        for e in exprs {
            self.reads(*e, mode, &mut needed, &mut sources);
            needed.extend(self.ir.written_locals(*e));
        }
        for id in block[..before.min(block.len())].iter().rev() {
            // a statement the function leaves out stays as the raise of the fault it held
            if let Some(slot) = prepared.and_then(|prepared| prepared.omitted(*id)) {
                if slot.is_some() && roots(*id) {
                    sources.insert(PlanSource::Prepared);
                    kept.push(*id);
                }
                continue;
            }
            let stmt = self.ir.statement(*id);
            // a `let` is kept for the later reads of its local; an assignment, or any statement that assigns in a block, a loop
            // or an `if` of its value, for those of a local it writes (§1.5.12), and is kept as one
            let written = self.ir.locals_written_by(stmt);
            let bound = matches!(stmt, Statement::Let { local, .. } if needed.contains(local));
            let keep = bound || written.iter().any(|local| needed.contains(local)) || roots(*id);
            if !keep {
                continue;
            }
            for e in self.operands_of(*id) {
                self.reads(e, mode, &mut needed, &mut sources);
            }
            // a kept statement writes every local it assigns, read later or not: each one's `let` is kept with it
            needed.extend(written);
            kept.push(*id);
        }
        kept.reverse();
        Slice { statements: kept, sources }
    }

    /// The locals and the reads `e` uses in `mode`: a prepared value is a read of the pin, whatever computed it.
    pub(crate) fn reads(&self, e: ExpressionId, mode: PlanMode, locals: &mut BTreeSet<u32>, sources: &mut BTreeSet<PlanSource>) {
        let prepared = self.prepared_in(mode);
        let mut blocks = OpenBlocks::default();
        let mut open = vec![(e, None)];
        while let Some((e, mut block)) = open.pop() {
            if prepared.is_some_and(|prepared| prepared.item(e).is_some()) {
                sources.insert(PlanSource::Prepared);
                continue;
            }
            let mut stack = Vec::new();
            let form = self.ir.expression(e);
            // a value printed without some parts reads what the parts kept read (`unread_parts`)
            if mode == PlanMode::Terms && let Some(out) = self.values.left_out_of(e) {
                match form {
                    Expression::Tuple(parts) => open.extend((0..).zip(parts).filter(|(at, _)| !out.contains(at)).map(|(_, part)| (*part, block))),
                    Expression::Call { function, arguments } => {
                        if let Some(original) = self.ir.function(*function).tangent_of() {
                            sources.extend(self.values.facts.environment_reads(original).iter().copied().filter_map(Self::environment_source));
                            open.extend(arguments.iter().take(self.ir.function(original).params().len()).map(|argument| (*argument, block)));
                        }
                    }
                    _ => {}
                }
                continue;
            }
            if let Expression::Field { expression, index } = form
                && let Expression::Local(local) = self.ir.expression(*expression)
            {
                let restored = self.values.demand_part(*local, *index);
                if !blocks.binds(block, *local) {
                    locals.insert(*local);
                }
                open.extend(self.operands_run(prepared, &restored, sources).into_iter().map(|operand| (operand, block)));
                continue;
            }
            match form.own_read() {
                ExpressionRead::Nothing => {}
                ExpressionRead::Local(i) => {
                    let restored = self.values.demand_whole(i);
                    stack.extend(self.operands_run(prepared, &restored, sources));
                    if !blocks.binds(block, i) {
                        locals.insert(i);
                    }
                }
                ExpressionRead::Param(p) => {
                    sources.insert(PlanSource::Param(p));
                }
                ExpressionRead::ParamPrevious(p) => {
                    sources.insert(PlanSource::ParamPrevious(p));
                }
                ExpressionRead::Environment(env) => sources.extend(Self::environment_source(env)),
                ExpressionRead::Probe { plus, minus } => {
                    for t in [plus, minus] {
                        if let Terminal::Node(i) = t {
                            sources.insert(PlanSource::Node(i));
                        }
                    }
                }
                ExpressionRead::Flow(branch) => {
                    sources.insert(PlanSource::BranchFlow(branch));
                }
                ExpressionRead::Carrier(c) | ExpressionRead::CarrierChanged(c) => {
                    sources.insert(PlanSource::Carrier(c));
                }
                ExpressionRead::CarrierPrevious(c) => {
                    sources.insert(PlanSource::CarrierPrevious(c));
                }
                // what the other drives of a resolved net hold is its own pin, not the net's value
                ExpressionRead::Others(c) => {
                    sources.insert(PlanSource::Others(c));
                }
                ExpressionRead::Drives(drives) => sources.extend(drives.iter().map(|c| PlanSource::Carrier(*c))),
                // a function used as a value reads the environment its closure passes on
                ExpressionRead::Called(function) | ExpressionRead::Named(function) => sources.extend(self.values.facts.environment_reads(function).iter().copied().filter_map(Self::environment_source)),
                // what a site reads depends on the mode: it is told with the operands the mode walks, below
                ExpressionRead::Limit(_) | ExpressionRead::Stimulus(_) => {}
                ExpressionRead::History(site) => {
                    sources.insert(PlanSource::History(site));
                }
                ExpressionRead::Noise(k) => {
                    sources.insert(PlanSource::NoiseValue(k));
                }
                ExpressionRead::SessionParameter(parameter) => {
                    sources.insert(PlanSource::SessionParameter(parameter));
                }
                ExpressionRead::Fired(_) => {}
            }
            match form {
                Expression::Limit { site, unlimited: x, limiter: f, seed } => {
                    if mode == PlanMode::Limit(*site) {
                        stack.extend([*x, *f].into_iter().chain(*seed));
                    } else if mode.is_at_solution() {
                        stack.push(*x);
                    } else {
                        sources.insert(PlanSource::LimitValue(*site));
                    }
                }
                Expression::Stimulus { site, magnitude: mag, phase } => {
                    if mode == PlanMode::Stimulus(*site) {
                        stack.extend([*mag].into_iter().chain(*phase));
                    } else {
                        sources.insert(PlanSource::StimulusValue(*site));
                    }
                }
                Expression::Block { statements: stmts, value } => {
                    block = Some(blocks.enter(block, self.ir, stmts));
                    stack.extend(self.operands_run(prepared, stmts, sources));
                    stack.extend(value);
                }
                // every other form walks its operands and its statements
                other => {
                    stack.extend(other.operands());
                    stack.extend(self.operands_run(prepared, other.statements(), sources));
                }
            }
            open.extend(stack.into_iter().map(|under| (under, block)));
        }
    }

    /// The operands of the statements `run` a function runs, those it leaves out aside: one with a fault to raise is a read of
    /// the pin.
    fn operands_run(&self, prepared: Option<&PreparedValues>, run: &[StatementId], sources: &mut BTreeSet<PlanSource>) -> Vec<ExpressionId> {
        let mut operands = Vec::new();
        for statement in run.iter().filter(|statement| !self.values.drops(**statement)) {
            match prepared.and_then(|prepared| prepared.omitted(*statement)) {
                Some(Some(_)) => {
                    sources.insert(PlanSource::Prepared);
                }
                Some(None) => {}
                None => operands.extend(self.operands_of(*statement)),
            }
        }
        operands
    }

    /// The plan read of an environment read.
    fn environment_source(env: ValueEnvironment) -> Option<PlanSource> {
        Some(match env {
            ValueEnvironment::Temperature => PlanSource::Temperature,
            ValueEnvironment::TemperatureGiven => PlanSource::TemperatureGiven,
            ValueEnvironment::Gmin => PlanSource::Gmin,
            ValueEnvironment::SourceScale => PlanSource::SourceScale,
            ValueEnvironment::Time => PlanSource::Time,
            ValueEnvironment::Static => PlanSource::Static,
            ValueEnvironment::Frequency => PlanSource::Frequency,
            ValueEnvironment::Analysis(kind) => PlanSource::Analysis(kind),
        })
    }

    /// This printer as `options` asks.
    pub(crate) fn with_options(self, options: PrintOptions) -> AnalogPrinter<'a> {
        AnalogPrinter { block_bound: options.block_bound, dual_partials: options.dual_partials, ..self }
    }

    /// This printer with `bound` statements at most in one function of the `terms` block.
    pub fn with_block_bound(self, bound: usize) -> AnalogPrinter<'a> {
        AnalogPrinter { block_bound: bound, ..self }
    }

    /// The type of the value of read `s`, when a generic block takes the reals in it as its own: a param, and a carrier a build
    /// with gradients differentiates against.
    fn generic_value(&self, s: PlanSource) -> Option<&'a ValueType> {
        match s {
            PlanSource::Param(p) | PlanSource::ParamPrevious(p) => self.body.params().get(p as usize).map(|param| &param.value_type),
            PlanSource::Carrier(c) if self.values.is_differentiated(c) => self.body.carriers().get(c as usize).map(|carrier| &carrier.value_type),
            _ => None,
        }
    }

    /// The read `s` named `name` at the real `RealDual<slots>`, when it is a param of a float of another width or a composite one that holds
    /// a real (or such a carrier a build with gradients differentiates against): it decodes at `f64` and the block takes it at its
    /// own real (`lift.rs`).
    pub(crate) fn lifted(&self, s: PlanSource, name: &str, slots: usize) -> Option<String> {
        let ty = self.generic_value(s)?;
        if !self.body.ir().is_composite_value(ty) && !ty.is_other_float() {
            return None;
        }
        let items = self.type_items();
        items.holds_real(ty).then(|| RealLift::new(self.body.ir(), items).expression(ty, name, &format!("RealDual<{slots}>"), 0))
    }

    /// The type items of the design.
    fn type_items(&self) -> &TypeItems<'a> {
        self.values.facts.types()
    }

    /// How many tables of type items the printer's facts hold: none until a composite param or a unit
    /// enum param is read, then one.
    pub fn type_item_tables(&self) -> usize {
        usize::from(self.values.facts.types_are_built())
    }

    /// Writes to `t` function `k` of the body, planned as `f`, as the Rust `fn` `name` over its frame, under its comment, which
    /// names it `label`: `body` holds its lines.
    pub(crate) fn frame_function(&self, t: &mut Text, k: usize, f: &FunctionPlan, label: &str, name: &str, body: &[String]) {
        let reads: Vec<String> = f.reads.iter().map(|s| self.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| self.write_name(*w)).collect();
        t.line(&format!("// function {k} `{label}`: reads {}; writes {} @ {}", reads.join(", "), writes.join(", "), self.function_origin(k)));
        t.line(&format!("fn {name}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        t.indented(|t| body.iter().for_each(|line| t.line(line)));
        t.line("}");
    }

    /// The argument of a block for read `s`, named `name`, the read `i` of the plan: a real of its own slot when the block
    /// differentiates by it, else its value at the block's real.
    pub(crate) fn block_argument(&self, i: usize, s: PlanSource, name: &str, slots: usize) -> BlockArgument {
        if i < slots {
            BlockArgument { text: format!("RealDual::<{slots}>::seeded({name}, {i})"), names_the_real: true }
        } else {
            self.argument_beyond_slots(s, name, slots)
        }
    }

    /// The argument of a block for read `s`, named `name`, that the block does not differentiate by, at `RealDual<slots>`:
    /// lifted (`lifted`), as it is (`is_plain`) or a constant.
    pub(crate) fn argument_beyond_slots(&self, s: PlanSource, name: &str, slots: usize) -> BlockArgument {
        match self.lifted(s, name, slots) {
            Some(text) => BlockArgument { text, names_the_real: false },
            None if self.is_plain(s) => BlockArgument { text: name.to_string(), names_the_real: false },
            None => BlockArgument { text: format!("RealDual::<{slots}>::constant({name})"), names_the_real: true },
        }
    }

    /// Whether a generic block takes read `s` as it is rather than as a `RuntimeReal` (so it is no
    /// `RealDual`): a bool or integer param, a carrier, `is_static()`.
    pub(crate) fn is_plain(&self, s: PlanSource) -> bool {
        match s {
            PlanSource::Param(p) | PlanSource::ParamPrevious(p) => self.body.params().get(p as usize).is_some_and(|x| x.value_type != ValueType::F64),
            PlanSource::Carrier(c) if self.values.is_differentiated(c) => self.generic_value(s) != Some(&ValueType::F64),
            PlanSource::Carrier(_) | PlanSource::Others(_) | PlanSource::CarrierPrevious(_) | PlanSource::Static | PlanSource::Analysis(_) | PlanSource::TemperatureGiven | PlanSource::SessionParameter(_) | PlanSource::Prepared => true,
            _ => false,
        }
    }

    /// The type of read `s` in a generic block: `R`, `bool` (a `bool` param, `is_static()`),
    /// an integer, or for a carrier the `T` its pin decodes to.
    pub(crate) fn block_type(&self, s: PlanSource) -> Result<String, TranspileError> {
        match s {
            PlanSource::Param(p) | PlanSource::ParamPrevious(p) => match self.body.params().get(p as usize).map(|x| &x.value_type) {
                Some(ty) if *ty != ValueType::F64 => self.values.type_of(ty),
                _ => Ok("R".to_string()),
            },
            PlanSource::Carrier(c) if self.values.is_differentiated(c) => match self.generic_value(s) {
                Some(ty) if *ty != ValueType::F64 => self.values.type_of(ty),
                _ => Ok("R".to_string()),
            },
            PlanSource::Carrier(c) | PlanSource::Others(c) | PlanSource::CarrierPrevious(c) => match self.body.carriers().get(c as usize) {
                Some(carrier) => self.values.pin_type(&carrier.value_type),
                None => Err(self.unsupported(&format!("a read of carrier {c}"))),
            },
            PlanSource::Static | PlanSource::Analysis(_) | PlanSource::TemperatureGiven => Ok("bool".to_string()),
            PlanSource::SessionParameter(_) => Ok("Option<f64>".to_string()),
            PlanSource::Prepared => Ok(format!("&{}", self.prepared_pin())),
            _ => Ok("R".to_string()),
        }
    }

    /// The `let` that binds read `i` of a function from its lens `cx`: a real as an `f64`, a
    /// `bool` param as a `bool`, an integer param decoded (an unwritten one is 0), a carrier's
    /// pin decoded into its value.
    pub(crate) fn decode(&self, cx: &str, frame: &[PlanSource], i: usize, s: PlanSource) -> Result<String, TranspileError> {
        let name = self.read_name(s);
        Ok(match s {
            PlanSource::Param(p) | PlanSource::ParamPrevious(p) => match self.body.params().get(p as usize).map(|x| &x.value_type) {
                Some(ValueType::Bool) => format!("let {name} = {};", FrameAccess::flag(cx, i)),
                Some(ty @ (ValueType::UnsignedInteger(_) | ValueType::Integer(_))) => {
                    format!("let {name} = {};", FrameAccess::pin(&self.values.pin_type(ty)?, cx, i))
                }
                // an `f32`, `f16`, `f128` or an integer wider than 64 bits is its own bytes
                Some(ty) if ExpressionPrinter::is_number_width(ty) => format!("let {name} = {};", FrameAccess::pin(&self.values.pin_type(ty)?, cx, i)),
                // a composite param is the bytes of a composite pin, and a unit enum param its tag's
                Some(ty) if self.body.ir().is_composite_value(ty) || matches!(ty, ValueType::Enum(_)) => {
                    let concrete = RealLift::new(self.body.ir(), self.type_items()).concrete_type(ty);
                    format!("let {name} = {};", FrameAccess::pin(&concrete, cx, i))
                }
                // a `str` param is the index of its text
                Some(ty @ ValueType::Text) => format!("let {name} = {};", FrameAccess::pin(&self.values.pin_type(ty)?, cx, i)),
                Some(ValueType::F64) | None => format!("let {name} = {};", FrameAccess::real(cx, i)),
                Some(ty) => return Err(self.unsupported(&format!("a read of a param of type {ty}"))),
            },
            PlanSource::Carrier(c) | PlanSource::Others(c) | PlanSource::CarrierPrevious(c) => match self.body.carriers().get(c as usize) {
                Some(carrier) => format!("let {name} = {};", FrameAccess::pin(&self.values.pin_type(&carrier.value_type)?, cx, i)),
                None => return Err(self.unsupported(&format!("a read of carrier {c}"))),
            },
            // ABI §7.1: `STATIC` is one `BOOL` byte, `TIME` an `F64`
            PlanSource::Static | PlanSource::Analysis(_) | PlanSource::TemperatureGiven => format!("let {name} = {};", FrameAccess::flag(cx, i)),
            // the pin of a session parameter holds an `Option<f64>`: known when the host gave it
            PlanSource::SessionParameter(_) => format!("let {name} = {};", FrameAccess::decoded(cx, i, "(pin_[8] != 0).then(|| f64::from_le_bytes([pin_[0], pin_[1], pin_[2], pin_[3], pin_[4], pin_[5], pin_[6], pin_[7]]))")),
            PlanSource::Prepared => self.decode_prepared(cx, frame, i)?,
            _ => format!("let {name} = {};", FrameAccess::real(cx, i)),
        })
    }

    /// The variable of a branch's direct sum in the shadowed form: `b0_flow_` on a flow branch,
    /// `b0_potential_` on a potential branch (whose `b0_flow_` is its flow pin).
    fn direct_sum(&self, branch: u32) -> String {
        match self.body.branches().get(branch as usize).map(|b| b.kind) {
            Some(BranchKind::Potential) => Text::generated(&format!("b{branch}_potential")),
            _ => Text::generated(&format!("b{branch}_flow")),
        }
    }

    /// The variable of a branch's charge sum: `b0_charge_`.
    fn charge_sum(branch: u32) -> String {
        Text::generated(&format!("b{branch}_charge"))
    }

    /// The history sites a solve reads, whose inputs `terms` writes; the others have a function of their own (`PlanMode::Output`).
    pub(crate) fn solved_sites(&self) -> impl Iterator<Item = (HistorySiteId, &'a HistorySite)> + '_ {
        let is_output = |id: HistorySiteId| self.plan.functions().iter().any(|function| function.mode == PlanMode::Output(id));
        self.body.history_sites().iter().filter(move |(id, _)| !is_output(*id))
    }

    /// The function `name` that writes the history term of a site only the host reads, for function `k` of the plan, which runs
    /// `PlanMode::Output`.
    pub(crate) fn output(&self, k: usize, name: &str) -> Result<String, TranspileError> {
        OutputPrinter::new(self).function(k, name)
    }

    /// `terms_block` and `terms`, for function `k` of the plan, which runs `PlanMode::Terms`; where the body's table holds
    /// the partials, the blocks that compute them too (`written_terms.rs`).
    pub fn terms(&self, k: usize) -> Result<String, TranspileError> {
        let Some(f) = self.plan.functions().get(k).filter(|f| f.mode == PlanMode::Terms) else {
            return Err(self.unsupported(&format!("function {k} as the terms function")));
        };
        if let Some(quiet) = self.quiet_printer() {
            return self.split_terms(&quiet, f, k);
        }
        match self.written_printer() {
            Some(written) => self.written_terms(&written, f, k, None),
            None => {
                let mut t = Text::new();
                let reads = self.print_terms_block(&mut t, f, &BlockRequest::values(f))?;
                t.line("");
                TermsFunction::new(self, f, &reads).print(&mut t, k)?;
                Ok(t.item())
            }
        }
    }

    /// Writes the block `request` asks of the terms function `f`, and returns the reads it takes.
    pub(crate) fn print_terms_block(&self, t: &mut Text, f: &FunctionPlan, request: &BlockRequest) -> Result<Vec<(usize, PlanSource)>, TranspileError> {
        // the block at 0 gives no charge: its slice reaches nothing a `ddt` addend alone reads
        self.values.leave_out_charges(request.affine_branches.is_some());
        let holders = self.holders(request);
        let statements = self.statement_list();
        // the inputs of the sites that read locals of the block root it too: each is read where the block ends
        let block_length = statements.len();
        let roots = self.input_roots(request);
        let unread_parts = BlockLets::of(self.ir, &self.block(PlanMode::Terms), self.prepared_in(PlanMode::Terms)).settle(|unread_parts| {
            self.values.narrow(unread_parts);
            let slice = self.slice_before(PlanMode::Terms, &roots, block_length, |id| holders.contains(&id));
            self.locals_read_in(&slice);
            self.values.demand()
        });
        self.values.narrow(unread_parts);
        let slice = self.slice_before(PlanMode::Terms, &roots, block_length, |id| holders.contains(&id));
        let inputs = if request.inputs { HistoryPrinter::new(self).inputs()? } else { InputBindings::default() };
        let mut used: BTreeSet<PlanSource> = BTreeSet::new();
        used.extend(inputs.sources.iter().copied());
        used.extend(self.written_reads(&request.writes_of(f)));
        // The reads the slice uses, in the plan's order, each with its index in the plan.
        used.extend(slice.sources.iter().copied());
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().filter(|(_, s)| used.contains(s)).collect();
        let printed = self.terms_block(t, f, request, &slice, &inputs, &reads);
        // what is left out is left out of this function alone
        self.values.narrow(Default::default());
        self.values.leave_out_charges(false);
        printed?;
        Ok(reads)
    }

    /// The top-level statements the block `request` asks keeps whatever reads them.
    fn holders(&self, request: &BlockRequest) -> BTreeSet<StatementId> {
        let statements = self.statement_list();
        let ir = self.ir;
        let holds = |id: StatementId, wanted: &dyn Fn(&Statement) -> bool| crate::print::contribution::StatementTree::holds(ir, id, |statement| wanted(ir.statement(statement)));
        let kept = |id: &StatementId| match &request.affine_branches {
            // the block at 0 gives the constants and slopes of the affine terms: the contributions to their branches that
            // add to more than a charge
            Some(branches) => holds(*id, &|statement| matches!(statement, Statement::Contribute { branch, addends, .. } if branches.contains(branch) && addends.iter().any(|addend| self.values.takes(addend)))),
            // a trace is kept as a contribution is: it writes what the block's conditions let it; and a statement that can
            // fault, a `let` no one reads included: it runs for that effect (§1 rule 11)
            None => holds(*id, &|statement| matches!(statement, Statement::Contribute { .. } | Statement::Trace { .. })) || ir.statement_can_fault(*id),
        };
        statements.iter().copied().filter(kept).collect()
    }

    /// The inputs of the history sites the block `request` asks writes terms from, and their tangents in the written one.
    fn input_roots(&self, request: &BlockRequest) -> Vec<ExpressionId> {
        if !request.inputs {
            return Vec::new();
        }
        let mut roots = Vec::new();
        for (id, site) in self.solved_sites() {
            for (_, argument) in HistoryPrinter::term_inputs(id, site) {
                match &self.written {
                    Some(written) => {
                        roots.push(written.value(argument));
                        roots.extend(written.tangents_of(written.value(argument)).iter().map(|(_, tangent)| *tangent));
                    }
                    None => roots.push(argument),
                }
            }
        }
        roots
    }

    /// `signals_block` and `signals`, for function `k` of the plan, which runs `PlanMode::Signals`: the slice of the block and of the
    /// body's observation that the explicit nodes the host reads reach, evaluated at a solution, and each value with its partials.
    pub(crate) fn signals(&self, k: usize) -> Result<String, TranspileError> {
        let Some(f) = self.plan.functions().get(k).filter(|f| f.mode == PlanMode::Signals) else {
            return Err(self.unsupported(&format!("function {k} as the function of the readouts")));
        };
        let mut t = Text::new();
        let reads = self.print_signals_block(&mut t, f, None)?;
        t.line("");
        match self.explicit_node_printer() {
            Some(written) => self.written_signals(&written, &mut t, f, k, &reads)?,
            None => TermsFunction::of_signals(self, f, &reads, "signals").print(&mut t, k)?,
        }
        Ok(t.item())
    }

    /// Writes the block of the readouts `f`, with the partials `partials` of its values where they are asked, and returns
    /// the reads it takes.
    pub(crate) fn print_signals_block(&self, t: &mut Text, f: &FunctionPlan, partials: Option<&[usize]>) -> Result<Vec<(usize, PlanSource)>, TranspileError> {
        let values = self.signal_values(f)?;
        let tangents: Vec<Option<ExpressionId>> = partials.unwrap_or(&[]).iter().map(|p| self.signal_tangent(f, &values, *p)).collect::<Result<_, _>>()?;
        let mut roots = values.clone();
        roots.extend(tangents.iter().flatten());
        let slice = self.input_slice(PlanMode::Signals, &roots);
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().filter(|(_, s)| slice.sources.contains(s)).collect();
        let printer = self.values_in(PlanMode::Signals);
        let outputs = values.iter().map(|value| printer.expression(*value)).collect::<Result<Vec<_>, _>>()?;
        t.comment(&format!("{}: the explicit nodes the host reads", Text::body_label(self.body.name())), self.body.origin());
        let (name, returns, result) = match partials {
            None => ("signals_block", format!("[R; {}]", values.len()), format!("[{}]", outputs.join(", "))),
            Some(partials) => {
                let derived = tangents.iter().map(|tangent| match tangent {
                    Some(tangent) => printer.expression(*tangent),
                    None => Ok("R::constant(0.0)".to_string()),
                });
                let derived = derived.collect::<Result<Vec<_>, _>>()?;
                ("signals_partials_block", format!("([R; {}], [R; {}])", values.len(), partials.len()), format!("([{}], [{}])", outputs.join(", "), derived.join(", ")))
            }
        };
        if partials.is_some() {
            t.line("#[allow(unused_variables, unused_mut, unused_assignments, unused_parens)]");
        }
        t.line(&format!("fn {name}<R: RuntimeReal>({}) -> {returns} {{", self.block_params(&reads)?));
        self.input_block(t, PlanMode::Signals, &roots, result)?;
        t.line("}");
        Ok(reads)
    }

    /// The tangent of partial `p` of the readouts `f`, whose values are `values`, `None` where it is 0.
    fn signal_tangent(&self, f: &FunctionPlan, values: &[ExpressionId], p: usize) -> Result<Option<ExpressionId>, TranspileError> {
        let (w, slot) = f.partials[p];
        let (Some(written), Some(column)) = (self.written.as_ref(), WrittenBlock::column(f.reads[slot])) else { return Ok(None) };
        // a value the table holds no root of has no tangent in it: 0 there would be a silent wrong value
        if !written.holds_root(values[w]) {
            return Err(self.unsupported(&format!("a partial of the write {:?}, whose value the written partials hold no root of", f.writes[w])));
        }
        Ok(written.tangent(values[w], column))
    }

    /// The value of each explicit node `f` writes the readout of, in write order; any other write is refused.
    fn signal_values(&self, f: &FunctionPlan) -> Result<Vec<ExpressionId>, TranspileError> {
        let of = |write: &PlanTarget| match write {
            PlanTarget::Term(PlanTerm::Signal(k)) => self.body.observables().get(*k as usize).map(|observable| observable.expression),
            _ => None,
        };
        let value = |expression| self.written.as_ref().map_or(expression, |written| written.value(expression));
        f.writes.iter().map(|write| of(write).map(value).ok_or_else(|| self.unsupported(&format!("the write {write:?} of the function of the readouts")))).collect()
    }

    /// The reads the writes of `f` ask for besides the slice's: the flow a current term passes on, the pins the
    /// output terms of the history sites pass on, and the nodes (and a switch branch's own flow) an equation reads.
    fn written_reads(&self, writes: &[PlanTarget]) -> BTreeSet<PlanSource> {
        let mut reads = BTreeSet::new();
        for w in writes {
            match w {
                PlanTarget::Term(PlanTerm::Current(b)) => {
                    reads.insert(PlanSource::BranchFlow(*b));
                }
                PlanTarget::Term(PlanTerm::HistoryOutput(site)) => {
                    reads.insert(PlanSource::History(*site));
                }
                PlanTarget::Term(PlanTerm::Eq(b)) => {
                    if let Some(branch) = self.body.branches().get(*b as usize) {
                        for t in [branch.plus, branch.minus] {
                            if let Terminal::Node(i) = t {
                                reads.insert(PlanSource::Node(i));
                            }
                        }
                        // a switch branch's equations read its own flow pin (design mechanism 2)
                        if branch.kind == BranchKind::Switch {
                            reads.insert(PlanSource::BranchFlow(*b));
                        }
                    }
                }
                _ => {}
            }
        }
        reads
    }

    /// Whether `terms_block` returns a `Result`: a switch branch that receives both quantities
    /// can fault with `E0418`.
    fn block_faults(&self) -> bool {
        self.sums.as_ref().is_some_and(ContributionSums::faults)
    }

    /// The parameters of a block that reads `reads`: each with its type.
    fn block_parameters(&self, reads: &[(usize, PlanSource)]) -> Result<Vec<(String, String)>, TranspileError> {
        let mut params: Vec<(String, String)> = Vec::with_capacity(reads.len());
        for (_, s) in reads {
            params.push((self.read_name(*s), self.block_type(*s)?));
        }
        // E0418 is a fault of the solve at the iterate: the evaluation at 0 that gives an affine
        // term its constant and slopes reads every pin as 0 and must not raise it
        if self.block_faults() {
            params.push((Self::exclusive(), "bool".to_string()));
        }
        // the records of the trace sites
        if !self.body.traces().is_empty() {
            params.push(TracePrinter::parameter(self.body));
        }
        Ok(params)
    }

    /// The statements of a block over `slice`, the names they define, the sums they declare and what ends them; the
    /// declarations of the sums are added to `lines`.
    fn block_units(&self, slice: &Slice, lines: &mut Vec<String>) -> Result<BlockUnits, TranspileError> {
        Ok(match &self.sums {
            Some(sums) => {
                let mut declared: Vec<(String, String)> = sums.declared().into_iter().map(|(name, rust_type)| (name, rust_type.to_string())).collect();
                let mut declarations = sums.declarations();
                for (name, rust_type) in sums.declared() {
                    for column in self.written.iter().flat_map(|written| written.columns_of_sum(&name)).filter(|_| rust_type == "R") {
                        let tangent = WrittenBlock::variable(&name, column);
                        declarations.push(format!("let mut {tangent} = R::constant(0.0);"));
                        declared.push((tangent, "R".to_string()));
                    }
                }
                lines.extend(declarations);
                (self.structured_lines(slice)?, BTreeSet::new(), declared, sums.exclusivity_checks(&Self::exclusive()))
            }
            None => {
                let (units, defined) = self.shadowed_lines(slice)?;
                (units, defined, Vec::new(), Vec::new())
            }
        })
    }

    /// Writes the generic block `request` asks: the inputs of the history sites, then the contributions.
    fn terms_block(&self, t: &mut Text, f: &FunctionPlan, request: &BlockRequest, slice: &Slice, inputs: &InputBindings, reads: &[(usize, PlanSource)]) -> Result<(), TranspileError> {
        let params = self.block_parameters(reads)?;
        t.comment(&format!("{}.analog{}", Text::body_label(self.body.name()), request.about), self.body.origin());
        let values = format!("[R; {}]", request.writes.len());
        let pair = request.partials.as_ref().map_or_else(|| values.clone(), |partials| format!("({values}, [R; {}])", partials.len()));
        let returns = if self.block_faults() { format!("Result<{pair}, Fault>") } else { pair };
        // the inputs of the history sites come first, outside every condition (§14 rule 9); one that reads a local of the block comes
        // after the block, which computes the local once
        let mut lines = inputs.lines.clone();
        // the structured form declares its sums and flags before the statements and checks `E0418` after them
        let (units, defined, declared, mut tail) = self.block_units(slice, &mut lines)?;
        tail = inputs.after_block.iter().cloned().chain(tail).collect();
        let outputs = self.outputs(&request.writes_of(f), &defined, &mut tail)?;
        let mut result = format!("[{}]", outputs.join(", "));
        if let Some(partials) = &request.partials {
            let derived = self.partial_outputs(f, partials, &defined)?;
            result = format!("({result}, [{}])", derived.join(", "));
        }
        tail.push(if self.block_faults() { format!("Ok({result})") } else { result });
        let signature = params.iter().map(|(name, ty)| format!("{name}: {ty}")).collect::<Vec<_>>().join(", ");
        let name = request.name;
        if request.partials.is_some() {
            t.line("#[allow(unused_variables, unused_mut, unused_assignments, unused_parens)]");
        }
        // a block over the bound is printed in runs, each a function of its own (`chunks.rs`)
        if BlockChunks::splits(&units, self.block_bound) {
            // a block with partials is the written one, called in `f64` alone: its runs are one function at run time
            let inline = if request.partials.is_some() { RunInline::Always } else { RunInline::Never };
            let block = BlockChunks::new(self, name, inline, &BlockParts { params: &params, declared: &declared, prelude: &lines, units: &units, tail: &tail })?;
            t.line(&format!("fn {name}<R: RuntimeReal>({signature}) -> {returns} {{"));
            return block.print(t);
        }
        lines.extend(BlockChunks::whole(units));
        lines.extend(tail);
        t.line(&format!("fn {name}<R: RuntimeReal>({signature}) -> {returns} {{"));
        t.indented(|t| {
            for l in &lines {
                t.line(l);
            }
        });
        t.line("}");
        Ok(())
    }

    /// The name of the parameter that says whether `terms_block` checks `E0418`.
    fn exclusive() -> String {
        Text::generated("exclusive")
    }

    /// The statements of a block whose contributions are all top-level statements, each as its lines: the slice in
    /// source order, each branch's first contribution defining its sum and each later one shadowing it with the sum
    /// plus its value (one statement per addend, its comment with the first). Returns the sums defined.
    fn shadowed_lines(&self, slice: &Slice) -> Result<(Vec<BlockUnit>, BTreeSet<String>), TranspileError> {
        let mut lines: Vec<BlockUnit> = Vec::new();
        let mut defined: BTreeSet<String> = BTreeSet::new();
        let read = self.locals_read_in(slice);
        for id in &slice.statements {
            match self.ir.statement(*id) {
                Statement::Contribute { branch, quantity, addends } => {
                    let mut comment = None;
                    if let Some(first) = addends.first() {
                        let at = self.ir.expression_origin(first.value);
                        comment = Some(format!(
                            "// contribution to {}, branch b{branch} @ {}:{}:{}",
                            ContributionSums::branch_text(self.body, *branch, *quantity),
                            at.file,
                            at.line,
                            at.column
                        ));
                    }
                    for a in addends.iter().filter(|a| self.values.takes(a)) {
                        let sum = match a.operator {
                            Operator::Direct => self.direct_sum(*branch),
                            Operator::Ddt => Self::charge_sum(*branch),
                        };
                        let tangents = self.shadowed_tangents(&sum, a, &mut defined)?;
                        if defined.insert(sum.clone()) {
                            let value = if a.negated { self.values.negated(a.value)? } else { self.values.expression(a.value)? };
                            lines.push(BlockUnit::Lines(comment.take().into_iter().chain([format!("let {sum} = {value};")]).collect()));
                        } else {
                            let value = if a.negated { self.values.negated(a.value)? } else { self.values.right_of_add(a.value)? };
                            lines.push(BlockUnit::Lines(comment.take().into_iter().chain([format!("let {sum} = {sum} + {value};")]).collect()));
                        }
                        lines.extend(tangents.into_iter().map(|line| BlockUnit::Lines(vec![line])));
                    }
                }
                _ => lines.push(self.slice_unit(*id, &read)?),
            }
        }
        Ok((lines, defined))
    }

    /// The lines that add the tangents of `addend` to those of the sum `sum`, in the shadowed form: a column's first
    /// defines it, each later one adds to it. None in the body's own block.
    fn shadowed_tangents(&self, sum: &str, addend: &piperine_ir::Addend, defined: &mut BTreeSet<String>) -> Result<Vec<String>, TranspileError> {
        let Some(written) = &self.written else { return Ok(Vec::new()) };
        let mut lines = Vec::new();
        for (column, tangent) in written.tangents_of(addend.value) {
            let name = WrittenBlock::variable(sum, *column);
            let first = defined.insert(name.clone());
            let value = match (addend.negated, first) {
                (true, _) => self.values.negated(*tangent)?,
                (false, true) => self.values.expression(*tangent)?,
                (false, false) => self.values.right_of_add(*tangent)?,
            };
            lines.push(if first { format!("let {name} = {value};") } else { format!("let {name} = {name} + {value};") });
        }
        Ok(lines)
    }

    /// The statements of a block with a nested contribution or a switch branch (`ContributionSums`), each as its
    /// lines: the slice as written, every contribution an addition to its sum where it stands. The accumulators before
    /// them and the `E0418` checks after them are printed by `terms_block`.
    fn structured_lines(&self, slice: &Slice) -> Result<Vec<BlockUnit>, TranspileError> {
        let read = self.locals_read_in(slice);
        slice.statements.iter().map(|id| self.slice_unit(*id, &read)).collect()
    }

    /// The locals the statements of `slice` read in `terms`: a site's own arguments are not among them.
    fn locals_read_in(&self, slice: &Slice) -> BTreeSet<u32> {
        let (mut read, mut sources) = (BTreeSet::new(), BTreeSet::new());
        for operand in self.operands_run(self.prepared_in(PlanMode::Terms), &slice.statements, &mut sources) {
            self.reads(operand, PlanMode::Terms, &mut read, &mut sources);
        }
        read
    }

    /// The unit of the statement `id` of a slice whose statements read the locals `read`. A `let` none of them reads is
    /// kept for the fault its value can raise, and its name is unused.
    fn slice_unit(&self, id: StatementId, read: &BTreeSet<u32>) -> Result<BlockUnit, TranspileError> {
        let unit = self.block_unit(id)?;
        match (self.ir.statement(id), unit) {
            (Statement::Let { local, .. }, BlockUnit::Lines(lines)) if !read.contains(local) && !self.values.allows_unread(*local) && self.plan.prepared().omitted(id).is_none() => {
                Ok(BlockUnit::Lines(lines.into_iter().map(|line| format!("#[allow(unused_variables)] {line}")).collect()))
            }
            (_, unit) => Ok(unit),
        }
    }

    /// Statement `id` as a unit of a block that may be split: an `if` of more statements than the bound as its arms,
    /// each statement of an arm a unit again; any other statement as its lines.
    fn block_unit(&self, id: StatementId) -> Result<BlockUnit, TranspileError> {
        if self.plan.prepared().omitted(id).is_none()
            && let Statement::Expression(e) = self.ir.statement(id)
            && let Expression::If { condition, then, otherwise } = self.ir.expression(*e)
            && *self.ir.expression_type(*e) == ValueType::Unit
            && self.statements_within(*e) > self.block_bound
        {
            let mut arms = Vec::new();
            self.arms(&mut arms, format!("if {} {{", self.values.if_condition(*condition)?), *then, *otherwise)?;
            return Ok(BlockUnit::Branches(arms));
        }
        Ok(BlockUnit::Lines(vec![self.values.statement(id)?]))
    }

    /// Adds to `arms` the arm opened by `opening` that runs `then`, and the arms of `otherwise`: an `if` chains as
    /// `} else if`, an empty unit arm adds none.
    fn arms(&self, arms: &mut Vec<BlockArm>, opening: String, then: ExpressionId, otherwise: ExpressionId) -> Result<(), TranspileError> {
        arms.push(BlockArm { opening, units: self.arm_units(then)? });
        match self.ir.expression(otherwise) {
            Expression::Unit => Ok(()),
            Expression::Block { statements, value: None } if statements.is_empty() => Ok(()),
            Expression::If { condition, then, otherwise: next } => self.arms(arms, format!("}} else if {} {{", self.values.if_condition(*condition)?), *then, *next),
            _ => {
                arms.push(BlockArm { opening: "} else {".to_string(), units: self.arm_units(otherwise)? });
                Ok(())
            }
        }
    }

    /// The units of arm `e`: each statement of a block, then its value; any other expression as its line.
    fn arm_units(&self, e: ExpressionId) -> Result<Vec<BlockUnit>, TranspileError> {
        match self.ir.expression(e) {
            Expression::Block { statements, value } => {
                let mut units = statements.iter().filter(|id| !self.values.leaves_out(**id)).map(|id| self.block_unit(*id)).collect::<Result<Vec<_>, _>>()?;
                if let Some(value) = value {
                    units.push(BlockUnit::Lines(vec![self.values.expression(*value)?]));
                }
                Ok(units)
            }
            _ => Ok(vec![BlockUnit::Lines(vec![self.values.arm(e)?])]),
        }
    }

    /// The statements under `e`, in every block it holds, counted once each.
    fn statements_within(&self, e: ExpressionId) -> usize {
        match self.ir.expression(e) {
            Expression::If { then, otherwise, .. } => self.statements_within(*then) + self.statements_within(*otherwise),
            Expression::Block { statements, .. } => statements
                .iter()
                .map(|id| match self.ir.statement(*id) {
                    Statement::Expression(inner) => self.statements_within(*inner).max(1),
                    _ => 1,
                })
                .sum(),
            _ => 0,
        }
    }

    /// The value of each term `f` writes, in the plan's write order. `defined` holds the sums the
    /// shadowed form defined; the structured form defines every sum its branch receives. The
    /// equation of a branch of the structured form is bound first, as `b0_eq_`, in `lines`.
    fn outputs(&self, writes: &[PlanTarget], defined: &BTreeSet<String>, lines: &mut Vec<String>) -> Result<Vec<String>, TranspileError> {
        let mut outputs = Vec::with_capacity(writes.len());
        for w in writes {
            let term = match *w {
                PlanTarget::Term(term) => term,
                other => {
                    outputs.push(self.other_output(other)?);
                    continue;
                }
            };
            outputs.push(match term {
                PlanTerm::Flow(b) => match &self.sums {
                    Some(sums) => sums.sum(b, QuantityRole::Flow, Operator::Direct),
                    None => self.direct_sum(b),
                },
                PlanTerm::Charge(b) => {
                    let negated = self.body.branches().get(b as usize).is_some_and(|x| x.kind != BranchKind::Flow);
                    if negated { format!("-{}", Self::charge_sum(b)) } else { Self::charge_sum(b) }
                }
                PlanTerm::Current(b) => self.read_name(PlanSource::BranchFlow(b)),
                PlanTerm::HistoryOutput(site) => self.read_name(PlanSource::History(site)),
                PlanTerm::History(site) => format!("{}{}", self.history_sign(site), HistoryPrinter::input_name(site)),
                PlanTerm::Signal(k) => return Err(self.unsupported(&format!("the readout of observable {k} as a write of the terms"))),
                PlanTerm::Eq(b) => {
                    let Some(branch) = self.body.branches().get(b as usize) else {
                        return Err(self.unsupported(&format!("the equation term of branch {b}")));
                    };
                    let Some(probe) = self.values.probe(branch.plus, branch.minus) else {
                        return Err(self.unsupported(&format!("the probe of branch {b}")));
                    };
                    match &self.sums {
                        Some(sums) => {
                            let equation = Text::generated(&format!("b{b}_eq"));
                            lines.push(format!("let {equation} = {};", sums.equation(b, &probe, &self.read_name(PlanSource::BranchFlow(b)))));
                            equation
                        }
                        None if defined.contains(&self.direct_sum(b)) => format!("{probe} - {}", self.direct_sum(b)),
                        None => probe,
                    }
                }
            });
        }
        Ok(outputs)
    }

    /// The value of a write of the terms function that is no term: a delay's `TIME`, a trace's placeholder.
    fn other_output(&self, w: PlanTarget) -> Result<String, TranspileError> {
        match w {
            // the `TIME` of a delay's history term: the delay held to its bound (§14.6.4)
            PlanTarget::HistoryArgument(site, HistoryRole::Time) => Ok(HistoryPrinter::time_value(site)),
            // a trace writes bytes, not a number: its record is in the buffer `terms` copies
            PlanTarget::Trace(_) => Ok("R::default()".to_string()),
            _ => Err(self.unsupported(&format!("the write {w:?} of the terms function"))),
        }
    }

    /// How a tangent of `terms` calls the block: `E0418` was checked at the iterate, and the records of the traces are those of
    /// that evaluation, so these are dropped.
    fn terms_tangent(&self) -> TangentCall {
        let mut trailing = Vec::new();
        if self.block_faults() {
            trailing.push("false".to_string());
        }
        if !self.body.traces().is_empty() {
            trailing.push("&mut Default::default()".to_string());
        }
        TangentCall { block: "terms_block".to_string(), trailing, fallible: self.block_faults(), binding: "tangent_".to_string(), indexed: true }
    }

    /// Names an unsupported form with the current body's path and origin.
    pub(crate) fn unsupported(&self, form: &str) -> TranspileError {
        TranspileError::Unsupported { form: form.to_string(), path: format!("body {}", self.body.name()), origin: self.body.origin().clone() }
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{BodyId, Ir, IrBuilder, Terminal};
    use piperine_plan::{BodyPlan, PlanMode};

    use super::AnalogPrinter;
    use piperine_ir_fixtures::devices::Devices;

    /// The device bodies whose terms the tests print.
    struct AnalogLibrary;

    impl AnalogLibrary {
        /// The five M1 bodies in one `Ir`.
        fn library() -> (Ir, [BodyId; 5]) {
            let mut b = IrBuilder::new();
            let r = Devices::resistor(&mut b);
            let c = Devices::capacitor(&mut b);
            let v = Devices::voltage_source(&mut b);
            let i = Devices::current_source(&mut b);
            let d = Devices::diode(&mut b);
            let top = Devices::alone(&mut b, r, "R", 1, vec![1000.0]);
            (b.finish(top), [r, c, v, i, d])
        }
    }

    /// The terms function of a body as printed text.
    struct TermsPrint;

    impl TermsPrint {
        /// The text of the `terms` function of `body`.
        fn terms(ir: &Ir, body: BodyId) -> String {
            let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
            let k = plan.functions().iter().position(|f| f.mode == PlanMode::Terms).expect("a terms function");
            AnalogPrinter::new(ir.body(body), &plan).terms(k).unwrap_or_else(|e| panic!("{e}"))
        }
    }

    /// A probe that ends on an own terminal, which `check()` keeps out of a branch, has no text: the
    /// printer answers `None` (a refused probe) where it used to panic.
    #[test]
    fn a_probe_on_an_own_terminal_has_no_text_not_a_panic() {
        let (ir, [resistor, ..]) = AnalogLibrary::library();
        let plan = BodyPlan::build(ir.body(resistor)).expect("the body plans");
        let printer = AnalogPrinter::new(ir.body(resistor), &plan);
        assert_eq!(printer.values().probe(Terminal::Own(0), Terminal::Ground), None);
    }

    #[test]
    fn an_affine_term_is_printed_as_constant_plus_fold() {
        let (ir, [r, c, ..]) = AnalogLibrary::library();
        // Functions run limit sites, stimuli, the terms, then the checks: a body with neither site
        // has `terms` at index 0.
        // `i(p, n) +> v(p, n) / r` (devices.msl:8): reads p, n (the pins, slots 0 and 1), r; the
        // term is affine in the pins, so it is evaluated once, with the pins read as 0, and
        // written as c + (0.0 + g0 * p + g1 * n)
        let resistor = "\
// Resistor.analog @ devices.msl:5:1
fn terms_block<R: RuntimeReal>(p: R, n: R, r: R) -> [R; 1] {
    // contribution to i(p, n), branch b0 @ devices.msl:8:32
    let b0_flow_ = (p - n) / r;
    [b0_flow_]
}

// function 0 `terms`: reads p, n, r; writes b0.flow @ devices.msl:5:1
fn terms(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let p = cx_.read::<f64>(ReadPosition::at(0))?;
    let n = cx_.read::<f64>(ReadPosition::at(1))?;
    let r = cx_.read::<f64>(ReadPosition::at(2))?;
    // the evaluation with every continuous pin read as 0 (the affine rule)
    let at_zero_ = Self::terms_block(RealDual::<2>::seeded(0.0, 0), RealDual::<2>::seeded(0.0, 1), RealDual::<2>::constant(r));
    // term 0 `b0.flow`: affine, c + Σ g·x from the evaluation at 0, folded from 0.0
    cx_.write(WritePosition::at(0), &(at_zero_[0].value + (0.0 + at_zero_[0].derivatives[0] * p + at_zero_[0].derivatives[1] * n)))?;
    // partial 0: d b0.flow / d p
    if cx_.wanted(0) {
        cx_.partial(0, at_zero_[0].derivatives[0])?;
    }
    // partial 1: d b0.flow / d n
    if cx_.wanted(1) {
        cx_.partial(1, at_zero_[0].derivatives[1])?;
    }
    Ok(())
}";
        assert_eq!(TermsPrint::terms(&ir, r), resistor);

        // `i(p, n) +> ddt(c * v(p, n))` (devices.msl:14): a charge is never affine, so it is
        // written as its value at the iterate
        let capacitor = "\
// Capacitor.analog @ devices.msl:11:1
fn terms_block<R: RuntimeReal>(p: R, n: R, c: R) -> [R; 1] {
    // contribution to i(p, n), branch b0 @ devices.msl:14:40
    let b0_charge_ = c * (p - n);
    [b0_charge_]
}

// function 0 `terms`: reads p, n, c; writes b0.charge @ devices.msl:11:1
fn terms(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let p = cx_.read::<f64>(ReadPosition::at(0))?;
    let n = cx_.read::<f64>(ReadPosition::at(1))?;
    let c = cx_.read::<f64>(ReadPosition::at(2))?;
    // the evaluation at the iterate
    let at_iterate_ = Self::terms_block(RealDual::<2>::seeded(p, 0), RealDual::<2>::seeded(n, 1), RealDual::<2>::constant(c));
    // term 0 `b0.charge`: its value at the iterate
    cx_.write(WritePosition::at(0), &at_iterate_[0].value)?;
    // partial 0: d b0.charge / d p
    if cx_.wanted(0) {
        cx_.partial(0, at_iterate_[0].derivatives[0])?;
    }
    // partial 1: d b0.charge / d n
    if cx_.wanted(1) {
        cx_.partial(1, at_iterate_[0].derivatives[1])?;
    }
    Ok(())
}";
        assert_eq!(TermsPrint::terms(&ir, c), capacitor);
    }

    #[test]
    fn a_slice_holds_only_what_its_outputs_reach() {
        let (ir, [.., d]) = AnalogLibrary::library();
        // re-pinned by T250 (C148): `temperature()` is the `Option<f64>` enum and `unwrap_or` the call of its `std` method
        // devices.msl:36-42. The terms read the limited `vd` (the site's held value, slot 0), not
        // `v(a, k)`; `vcrit` reaches only the `limit` site's seed and closure, so the terms' slice
        // has no `let vcrit`, and `limit(…)` is the held value `vd_limit_`. `nvt` reads params and the temperature alone, so it
        // is a read of the prepared values, its second (`vcrit`, first read by the site's seed, is the first), and the slice has
        // no `let nvt`. Reads in the plan's order: the limit value, the params is, n, cj0, then temperature_ and
        // temperature_given_ (through `vt()`), gmin_ and the prepared pin; the function binds those its block reads. Neither term is affine (`exp` of the limited value; a charge).
        let diode = "\
// Diode.analog @ devices.msl:31:1
fn terms_block<R: RuntimeReal>(vd_limit_: R, is: R, cj0: R, gmin_: R, prepared_: &runtime::PreparedPin<16>) -> [R; 2] {
    let vd = vd_limit_;
    let id = is * ((vd / R::constant(prepared_.at::<f64>(8))).exp() - R::constant(1.0));
    // contribution to i(a, k), branch b0 @ devices.msl:41:17
    let b0_flow_ = id + gmin_ * vd;
    let b0_charge_ = cj0 * vd;
    [b0_flow_, b0_charge_]
}

// function 1 `terms`: reads vd_limit_, is, n, cj0, temperature_, temperature_given_, gmin_, prepared_; writes b0.flow, b0.charge @ devices.msl:31:1
fn terms(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let vd_limit_ = cx_.read::<f64>(ReadPosition::at(0))?;
    let is = cx_.read::<f64>(ReadPosition::at(1))?;
    let cj0 = cx_.read::<f64>(ReadPosition::at(3))?;
    let gmin_ = cx_.read::<f64>(ReadPosition::at(6))?;
    let prepared_pin_ = runtime::PreparedPin::<16>::of(cx_.held_read(ReadPosition::at(7))?);
    let prepared_ = &prepared_pin_;
    // the evaluation at the iterate
    let at_iterate_ = Self::terms_block(RealDual::<1>::seeded(vd_limit_, 0), RealDual::<1>::constant(is), RealDual::<1>::constant(cj0), RealDual::<1>::constant(gmin_), prepared_);
    // term 0 `b0.flow`: its value at the iterate
    cx_.write(WritePosition::at(0), &at_iterate_[0].value)?;
    // term 1 `b0.charge`: its value at the iterate
    cx_.write(WritePosition::at(1), &at_iterate_[1].value)?;
    // partial 0: d b0.flow / d vd_limit_
    if cx_.wanted(0) {
        cx_.partial(0, at_iterate_[0].derivatives[0])?;
    }
    // partial 1: d b0.charge / d vd_limit_
    if cx_.wanted(1) {
        cx_.partial(1, at_iterate_[1].derivatives[0])?;
    }
    Ok(())
}";
        assert_eq!(TermsPrint::terms(&ir, d), diode);
        let text = TermsPrint::terms(&ir, d);
        assert!(!text.contains("vcrit") && !text.contains("pnjlim") && !text.contains("v(a, k)"), "{text}");
    }

    #[test]
    fn a_potential_branch_prints_its_flow_and_equation_terms() {
        let (ir, [_, _, v, ..]) = AnalogLibrary::library();
        // `v(p, n) +> dc * source_scale_() + ac_stim(ac)` (devices.msl:21), ABI §6.1: term 0
        // `b0.flow` is the branch's flow pin, term 1 `b0.eq` is v(p, n) minus the contributed
        // potential. Reads: p, n, the flow pin, the stimulus (slots 0 to 3), dc, ac, source_scale_;
        // `ac` is read for the stimulus's site, not by the terms, so it is not bound. Both terms
        // are affine; the partial of `b0.eq` against the stimulus comes from the iterate.
        let vsource = "\
// Vsource.analog @ devices.msl:17:1
fn terms_block<R: RuntimeReal>(p: R, n: R, b0_flow_: R, ac_stim_: R, dc: R, source_scale_: R) -> [R; 2] {
    // contribution to v(p, n), branch b0 @ devices.msl:21:30
    let b0_potential_ = dc * source_scale_ + ac_stim_;
    [b0_flow_, p - n - b0_potential_]
}

// function 1 `terms`: reads p, n, b0_flow_, ac_stim_, dc, ac, source_scale_; writes b0.flow, b0.eq @ devices.msl:17:1
fn terms(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let p = cx_.read::<f64>(ReadPosition::at(0))?;
    let n = cx_.read::<f64>(ReadPosition::at(1))?;
    let b0_flow_ = cx_.read::<f64>(ReadPosition::at(2))?;
    let ac_stim_ = cx_.read::<f64>(ReadPosition::at(3))?;
    let dc = cx_.read::<f64>(ReadPosition::at(4))?;
    let source_scale_ = cx_.read::<f64>(ReadPosition::at(6))?;
    // the evaluation at the iterate
    let at_iterate_ = Self::terms_block(RealDual::<4>::seeded(p, 0), RealDual::<4>::seeded(n, 1), RealDual::<4>::seeded(b0_flow_, 2), RealDual::<4>::seeded(ac_stim_, 3), RealDual::<4>::constant(dc), RealDual::<4>::constant(source_scale_));
    // the evaluation with every continuous pin read as 0 (the affine rule)
    let at_zero_ = Self::terms_block(RealDual::<4>::seeded(0.0, 0), RealDual::<4>::seeded(0.0, 1), RealDual::<4>::seeded(0.0, 2), RealDual::<4>::seeded(ac_stim_, 3), RealDual::<4>::constant(dc), RealDual::<4>::constant(source_scale_));
    // term 0 `b0.flow`: affine, c + Σ g·x from the evaluation at 0, folded from 0.0
    cx_.write(WritePosition::at(0), &(at_zero_[0].value + (0.0 + at_zero_[0].derivatives[2] * b0_flow_)))?;
    // term 1 `b0.eq`: affine, c + Σ g·x from the evaluation at 0, folded from 0.0
    cx_.write(WritePosition::at(1), &(at_zero_[1].value + (0.0 + at_zero_[1].derivatives[0] * p + at_zero_[1].derivatives[1] * n)))?;
    // partial 0: d b0.flow / d b0_flow_
    if cx_.wanted(0) {
        cx_.partial(0, at_zero_[0].derivatives[2])?;
    }
    // partial 1: d b0.eq / d p
    if cx_.wanted(1) {
        cx_.partial(1, at_zero_[1].derivatives[0])?;
    }
    // partial 2: d b0.eq / d n
    if cx_.wanted(2) {
        cx_.partial(2, at_zero_[1].derivatives[1])?;
    }
    // partial 3: d b0.eq / d ac_stim_
    if cx_.wanted(3) {
        cx_.partial(3, at_iterate_[1].derivatives[3])?;
    }
    Ok(())
}";
        assert_eq!(TermsPrint::terms(&ir, v), vsource);
    }
}
