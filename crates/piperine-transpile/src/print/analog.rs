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
mod open_blocks;
pub(crate) mod read_tangent;
pub mod site;

use std::cell::OnceCell;
use std::collections::BTreeSet;

use piperine_ir::{Body, BranchKind, ValueEnvironment, Expression, ExpressionId, Ir, Operator, QuantityRole, Statement, StatementId, Terminal, ValueType};
use piperine_plan::{BodyPlan, FunctionPlan, PlanMode, PlanSource, PlanTarget, PlanTerm, PreparedValues};

use crate::TranspileError;
use crate::print::expression::carrier_array::CarrierReadVariables;
use crate::print::expression::ExpressionReads;
use crate::print::frame::FrameAccess;
use inputs::InputBindings;
use chunks::{BlockArm, BlockChunks, BlockParts, BlockUnit};
use open_blocks::OpenBlocks;
use read_tangent::{ReadTangent, TangentCall};
use crate::print::{ContributionSums, ConvolutionPrinter, DelayPrinter, LastAcceptedPrinter, DerivativePrinter, TracePrinter, RealLift, Text, TypeItems, ExpressionPrinter, RecordPrinter};

/// Prints the analog functions of one body from its plan.
#[derive(Debug)]
pub struct AnalogPrinter<'a> {
    pub(crate) ir: &'a Ir,
    pub(crate) body: Body<'a>,
    pub(crate) plan: &'a BodyPlan,
    pub(crate) values: ExpressionPrinter<'a>,
    /// As `values`, for the functions evaluated at a solution alone: a `limit` prints as its input.
    settled: ExpressionPrinter<'a>,
    /// As `values`, for the functions that compute every value they need: those of the parameter cone, the prepared values'
    /// own among them.
    pub(crate) direct: ExpressionPrinter<'a>,
    /// The accumulators of the structured form of `terms_block`; `None` for a body whose
    /// contributions are all top-level statements and that has no switch branch.
    pub(crate) sums: Option<ContributionSums>,
    /// The type items of the design, built at the first composite param the printer reads and
    /// kept for the rest: a real param never builds them.
    type_items: OnceCell<TypeItems<'a>>,
    /// The most statements one function of the `terms` block holds before the block is split into runs
    /// (`chunks.rs`); `BlockChunks::BOUND` unless a test sets another.
    block_bound: usize,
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

impl<'a> AnalogPrinter<'a> {
    /// A printer for the body's plan, with analog reads and contribution sums prepared.
    pub fn new(body: Body<'a>, plan: &'a BodyPlan) -> AnalogPrinter<'a> {
        let sums = ContributionSums::needed(body).then(|| ContributionSums::of(body));
        let printer = |at_solution: bool| {
            let values = ExpressionPrinter::of_body(body.ir(), body).with_reads(ExpressionReads { at_solution, ..Self::expression_reads(body) }).with_differentiated(plan.differentiated_carriers());
            match &sums {
                Some(sums) => values.with_contribution_sums(sums.clone()),
                None => values,
            }
        };
        let (values, settled) = (printer(false).with_prepared(plan.prepared()), printer(true).with_prepared(plan.prepared()));
        AnalogPrinter { ir: body.ir(), body, plan, values, settled, direct: printer(false), sums, type_items: OnceCell::new(), block_bound: BlockChunks::BOUND }
    }

    /// The expression printer of a site's own code over `locals`, the site's table of locals (a delay's, a
    /// convolution's closures'): a `Local` read indexes it.
    pub(crate) fn site_values(&self, locals: &[piperine_ir::Local]) -> ExpressionPrinter<'a> {
        ExpressionPrinter::of_body(self.ir, self.body).with_reads(Self::expression_reads(self.body)).with_differentiated(self.plan.differentiated_carriers()).with_locals(self.body, locals)
    }

    /// The expression printer of the code of a function of `mode`.
    pub(crate) fn values_in(&self, mode: PlanMode) -> &ExpressionPrinter<'a> {
        match mode {
            _ if mode.is_at_solution() => &self.settled,
            _ if mode.reads_prepared() => &self.values,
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
            derivatives: (0..body.derivatives().len() as u32).map(Self::derivative_pin).collect(),
            delays: (0..body.delays().len() as u32).map(|k| Text::generated(&format!("delay{k}_value"))).collect(),
            convolutions: (0..body.convolutions().len() as u32).map(|k| Text::generated(&format!("convolution{k}_value"))).collect(),
            last_accepted: (0..body.last_accepted().len() as u32).map(|k| Text::generated(&format!("last_accepted{k}_value"))).collect(),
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
            PlanSource::Derivative(k) => Self::derivative_pin(k),
            PlanSource::Delay(k) => Text::generated(&format!("delay{k}_value")),
            PlanSource::Convolution(k) => Text::generated(&format!("convolution{k}_value")),
            PlanSource::LastAccepted(k) => Text::generated(&format!("last_accepted{k}_value")),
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
            PlanSource::Temperature => ExpressionPrinter::environment_name(ValueEnvironment::Temperature).to_string(),
            PlanSource::TemperatureGiven => ExpressionPrinter::environment_name(ValueEnvironment::TemperatureGiven).to_string(),
            PlanSource::Gmin => ExpressionPrinter::environment_name(ValueEnvironment::Gmin).to_string(),
            PlanSource::SourceScale => ExpressionPrinter::environment_name(ValueEnvironment::SourceScale).to_string(),
            PlanSource::LimitLast(k) => site(self.body.limits(), k, "last"),
            PlanSource::LimitAge(k) => site(self.body.limits(), k, "age"),
            PlanSource::Static => Text::generated("is_static"),
            PlanSource::Time => Text::generated("time"),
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

    /// The variable of derivative site `k`'s rate pin: `d0_rate_`.
    pub(crate) fn derivative_pin(k: u32) -> String {
        Text::generated(&format!("d{k}_rate"))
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

    /// The name of term `t` in the shape: `b0.flow`, `b0.eq`, `b0.charge`.
    pub fn term_name(t: PlanTerm) -> String {
        match t {
            PlanTerm::Flow(b) | PlanTerm::Current(b) => format!("b{b}.flow"),
            PlanTerm::Eq(b) => format!("b{b}.eq"),
            PlanTerm::Charge(b) => format!("b{b}.charge"),
            PlanTerm::DerivativeRate(k) => format!("d{k}.rate"),
            PlanTerm::DerivativeState(k) => format!("d{k}.state"),
            PlanTerm::DelayOutput(k) => format!("delay{k}.value"),
            PlanTerm::DelayHistory(k) => format!("delay{k}.history"),
            PlanTerm::ConvolutionOutput(k) => format!("convolution{k}.value"),
            PlanTerm::ConvolutionHistory(k) => format!("convolution{k}.history"),
            PlanTerm::LastAcceptedOutput(k) => format!("last_accepted{k}.value"),
            PlanTerm::LastAcceptedHistory(k) => format!("last_accepted{k}.history"),
        }
    }

    /// The name of a write of a function, as the shape names its cell.
    pub fn write_name(&self, t: PlanTarget) -> String {
        let site = |list: &[piperine_ir::AnalogSite], k: u32| list.get(k as usize).map_or_else(|| k.to_string(), |x| x.name.clone());
        match t {
            PlanTarget::Term(term) => Self::term_name(term),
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
            PlanTarget::Rearm { event, carrier } => {
                format!("at:{event}.{}", self.body.carriers().get(carrier as usize).map_or_else(|| carrier.to_string(), |x| x.name.clone()))
            }
            PlanTarget::Record(r) => self.body.streams().get(r as usize).map_or_else(|| format!("stream {r}"), |x| x.name.clone()),
            PlanTarget::Cap(site) => format!("cap:{site}"),
            PlanTarget::Ttol(k) => format!("ttol:{k}"),
            PlanTarget::Etol(k) => format!("etol:{k}"),
            PlanTarget::DerivativeAbstol(k) => format!("d{k}.abstol"),
            PlanTarget::NoiseDensity(k) => format!("noise:{k}.PSD"),
            PlanTarget::Trace(k) => format!("trace:{k}"),
            PlanTarget::OperatingPointVariable(k) => self.body.observables().get(k as usize).map_or_else(|| format!("observable {k}"), |x| x.host_name()),
            PlanTarget::Prepared => "prepared:values".to_string(),
            PlanTarget::DelayTime(k) => format!("delay{k}.history.TIME"),
            PlanTarget::DelayMaximum(k) => format!("delay{k}.max"),
            PlanTarget::KernelValue(k) => format!("convolution{k}.history.KERNEL_VALUE"),
            PlanTarget::SteadyGain(k) => format!("convolution{k}.history.STEADY_GAIN"),
            PlanTarget::Response(k) => format!("convolution{k}.history.RESPONSE"),
            PlanTarget::ConvolutionRelativeTolerance(k) => format!("convolution{k}.reltol"),
            PlanTarget::ConvolutionAbsoluteTolerance(k) => format!("convolution{k}.abstol"),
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

    /// The statements a function of `mode` runs a slice of: the `analog` block, then, for the operating-point variables, the
    /// statements of the body's observation.
    fn block(&self, mode: PlanMode) -> Vec<StatementId> {
        let mut block = self.body.analog().unwrap_or(&[]).to_vec();
        if mode == PlanMode::OperatingPoint {
            block.extend_from_slice(self.body.observation());
        }
        block
    }

    /// The lines of `slice` in a function of its own of `mode`: the sums, flags and trace buffer its statements name, then the
    /// statements. A statement kept for a local may hold a contribution or a trace: they are the business of `terms`, so
    /// what they write here nothing reads (ABI §6.6 rule 4).
    pub(crate) fn slice_lines(&self, mode: PlanMode, slice: &Slice) -> Result<Vec<String>, TranspileError> {
        let statements = slice.statements.iter().map(|id| self.values_in(mode).statement(*id)).collect::<Result<Vec<_>, _>>()?;
        let declarations = self.sums.as_ref().map(ContributionSums::declarations).unwrap_or_default();
        let mut lines: Vec<String> = declarations.into_iter().filter(|line| Text::declares_one_of(line, &statements)).collect();
        let traces = self.body.traces().len();
        if traces > 0 && statements.iter().any(|line| Text::names(line, RecordPrinter::TRACES)) {
            lines.push(format!("let mut {}: [Option<Vec<u8>>; {traces}] = Default::default();", RecordPrinter::TRACES));
        }
        lines.extend(statements);
        Ok(lines)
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
            for e in stmt.operands() {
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
            match self.ir.expression(e) {
                Expression::Local(i) => {
                    if !blocks.binds(block, *i) {
                        locals.insert(*i);
                    }
                }
                Expression::Param(p) => {
                    sources.insert(PlanSource::Param(*p));
                }
                Expression::Environment(env) => sources.extend(Self::environment_source(*env)),
                Expression::Probe { plus, minus } => {
                    for t in [plus, minus] {
                        if let Terminal::Node(i) = t {
                            sources.insert(PlanSource::Node(*i));
                        }
                    }
                }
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
                Expression::Call { function, arguments: args } => {
                    sources.extend(ExpressionPrinter::environment_reads(self.ir, *function).into_iter().filter_map(Self::environment_source));
                    stack.extend(args);
                }
                // a function used as a value reads the environment its closure passes on
                Expression::FunctionRef(function) => sources.extend(ExpressionPrinter::environment_reads(self.ir, *function).into_iter().filter_map(Self::environment_source)),
                Expression::Unary { expression: expr, .. } | Expression::Cast { expression: expr, .. } => stack.push(*expr),
                Expression::Same { first: a, second: b } => stack.extend([*a, *b]),
                Expression::LevelCast { expression: expr, .. } => stack.push(*expr),
                Expression::Method { receiver, arguments: args, .. } => stack.extend([*receiver].into_iter().chain(args.iter().copied())),
                Expression::Binary { left: lhs, right: rhs, .. } => stack.extend([*lhs, *rhs]),
                aggregate @ (Expression::Tuple(_) | Expression::Array(_) | Expression::ArrayRepeat { .. } | Expression::StructOf { .. } | Expression::VariantOf { .. } | Expression::Field { .. } | Expression::Index { .. } | Expression::Length(_) | Expression::IsVariant { .. } | Expression::VariantField { .. } | Expression::Unwrap { .. } | Expression::Panic { .. } | Expression::Ddx { .. } | Expression::Default(_)) => stack.extend(aggregate.operands()),
                Expression::If { condition: cond, then, otherwise } => stack.extend([*cond, *then, *otherwise]),
                Expression::Block { statements: stmts, value } => {
                    block = Some(blocks.enter(block, self.ir, stmts));
                    stack.extend(self.operands_run(prepared, stmts, sources));
                    stack.extend(value);
                }
                Expression::Math { arguments: args, .. } => stack.extend(args),
                Expression::Table { abscissa: x, .. } | Expression::TableSlope { abscissa: x, .. } | Expression::TableDerivative { abscissa: x, .. } => stack.push(*x),
                Expression::Closure { body, .. } => stack.push(*body),
                control @ (Expression::Loop { .. } | Expression::While { .. } | Expression::ForRange { .. } | Expression::Break(_) | Expression::Continue | Expression::Return(_) | Expression::CallValue { .. } | Expression::Dispatch { .. }) => {
                    stack.extend(control.operands());
                    stack.extend(self.operands_run(prepared, control.statements(), sources));
                }
                Expression::Carrier(c) => {
                    sources.insert(PlanSource::Carrier(*c));
                }
                // what the other drives of a resolved net hold is its own pin, not the net's value
                Expression::Others(c) => {
                    sources.insert(PlanSource::Others(*c));
                }
                Expression::Resolve { drives, .. } => sources.extend(drives.iter().map(|c| PlanSource::Carrier(*c))),
                Expression::SessionParameter { parameter, .. } => {
                    sources.insert(PlanSource::SessionParameter(*parameter));
                }
                Expression::Delay(k) => {
                    sources.insert(PlanSource::Delay(*k));
                }
                Expression::Convolution(k) => {
                    sources.insert(PlanSource::Convolution(*k));
                }
                Expression::LastAccepted(k) => {
                    sources.insert(PlanSource::LastAccepted(*k));
                }
                Expression::Noise(k) => {
                    sources.insert(PlanSource::NoiseValue(*k));
                }
                Expression::CarrierElement { carrier, index } | Expression::ElementChanged { carrier, index } => {
                    sources.insert(PlanSource::Carrier(*carrier));
                    stack.push(*index);
                }
                Expression::ElementPrevious { carrier, index } => {
                    sources.insert(PlanSource::CarrierPrevious(*carrier));
                    stack.push(*index);
                }
                Expression::Real(_) | Expression::Bool(_) | Expression::Unit | Expression::Integer(_) | Expression::FloatBits(_) | Expression::Wide(_) | Expression::Fired(_) => {}
                Expression::Derivative(k) => {
                    sources.insert(PlanSource::Derivative(*k));
                }
                Expression::ParamPrevious(p) => {
                    sources.insert(PlanSource::ParamPrevious(*p));
                }
                Expression::Flow { branch } => {
                    sources.insert(PlanSource::BranchFlow(*branch));
                }
                Expression::Previous(c) => {
                    sources.insert(PlanSource::CarrierPrevious(*c));
                }
            }
            open.extend(stack.into_iter().map(|under| (under, block)));
        }
    }

    /// The operands of the statements `run` a function runs, those it leaves out aside: one with a fault to raise is a read of
    /// the pin.
    fn operands_run(&self, prepared: Option<&PreparedValues>, run: &[StatementId], sources: &mut BTreeSet<PlanSource>) -> Vec<ExpressionId> {
        let mut operands = Vec::new();
        for statement in run {
            match prepared.and_then(|prepared| prepared.omitted(*statement)) {
                Some(Some(_)) => {
                    sources.insert(PlanSource::Prepared);
                }
                Some(None) => {}
                None => operands.extend(self.ir.statement(*statement).operands()),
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

    /// The read `s` named `name` at the real `RealDual<slots>`, when it is a composite param that holds
    /// a real (or such a carrier a build with gradients differentiates against): it decodes at `f64` and the block takes it at its
    /// own real (`lift.rs`).
    pub(crate) fn lifted(&self, s: PlanSource, name: &str, slots: usize) -> Option<String> {
        let ty = self.generic_value(s)?;
        if !self.body.ir().is_composite_value(ty) {
            return None;
        }
        let items = self.type_items();
        items.holds_real(ty).then(|| RealLift::new(self.body.ir(), items).expression(ty, name, &format!("RealDual<{slots}>"), 0))
    }

    /// The type items of the design, built once per printer at the first read that needs them.
    fn type_items(&self) -> &TypeItems<'a> {
        self.type_items.get_or_init(|| TypeItems::new(self.body.ir()))
    }

    /// How many tables of type items the printer has built: none until a composite param or a unit
    /// enum param is read, then one.
    pub fn type_item_tables(&self) -> usize {
        usize::from(self.type_items.get().is_some())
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
    pub(crate) fn decode(&self, cx: &str, i: usize, s: PlanSource) -> Result<String, TranspileError> {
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
            PlanSource::Prepared => self.decode_prepared(cx, i),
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

    /// The inputs of every delay, convolution and last-accepted site, bound outside every condition (§14 rule 9), and the
    /// reads they use.
    fn site_inputs(&self) -> Result<InputBindings, TranspileError> {
        let mut inputs = DelayPrinter::new(self).states()?;
        inputs.extend(ConvolutionPrinter::new(self).states()?);
        inputs.extend(LastAcceptedPrinter::new(self).states()?);
        Ok(inputs)
    }

    /// The expressions `terms` evaluates for its sites: each derivative state, delay input, time and bound, convolution
    /// input and last-accepted input.
    fn term_inputs(&self) -> Vec<ExpressionId> {
        let body = self.body;
        let mut inputs: Vec<ExpressionId> = body.derivatives().iter().map(|site| site.state).collect();
        inputs.extend(body.delays().iter().flat_map(|site| [site.input, site.time].into_iter().chain(site.maximum)));
        inputs.extend(body.convolutions().iter().map(|site| site.input));
        inputs.extend(body.last_accepted().iter().map(|site| site.input));
        inputs
    }

    /// `terms_block` and `terms`, for function `k` of the plan, which runs `PlanMode::Terms`.
    pub fn terms(&self, k: usize) -> Result<String, TranspileError> {
        let Some(f) = self.plan.functions().get(k).filter(|f| f.mode == PlanMode::Terms) else {
            return Err(self.unsupported(&format!("function {k} as the terms function")));
        };
        let mut holders = ContributionSums::holders(self.body);
        // a trace is kept as a contribution is: it writes what the block's conditions let it
        holders.extend(TracePrinter::holders(self.body));
        // and a statement that can fault, a `let` no one reads included: it runs for that effect (§1 rule 11)
        holders.extend(self.body.analog().unwrap_or(&[]).iter().copied().filter(|id| self.ir.statement_can_fault(*id)));
        // the inputs of the sites that read locals of the block root it too: each is read where the block ends
        let block_length = self.body.analog().map_or(0, <[StatementId]>::len);
        let slice = self.slice_before(PlanMode::Terms, &self.term_inputs(), block_length, |id| holders.contains(&id));
        let states = DerivativePrinter::new(self).states()?;
        let delays = self.site_inputs()?;
        let mut used: BTreeSet<PlanSource> = BTreeSet::new();
        used.extend(states.sources.iter().copied());
        used.extend(delays.sources.iter().copied());
        used.extend(self.written_reads(f));
        // The reads the slice uses, in the plan's order, each with its index in the plan.
        used.extend(slice.sources.iter().copied());
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().filter(|(_, s)| used.contains(s)).collect();
        let mut t = Text::new();
        self.terms_block(&mut t, f, &slice, &states, &delays, &reads)?;
        t.line("");
        self.terms_function(&mut t, k, f, &reads)?;
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// The reads the writes of `f` ask for besides the slice's: the flow a current term passes on, the pins a
    /// derivative, delay or convolution term passes on, and the nodes (and a switch branch's own flow) an equation reads.
    fn written_reads(&self, f: &FunctionPlan) -> BTreeSet<PlanSource> {
        let mut reads = BTreeSet::new();
        for w in &f.writes {
            match w {
                PlanTarget::Term(PlanTerm::Current(b)) => {
                    reads.insert(PlanSource::BranchFlow(*b));
                }
                PlanTarget::Term(PlanTerm::DerivativeRate(k)) => {
                    reads.insert(PlanSource::Derivative(*k));
                }
                PlanTarget::Term(PlanTerm::DelayOutput(k)) => {
                    reads.insert(PlanSource::Delay(*k));
                }
                PlanTarget::Term(PlanTerm::ConvolutionOutput(k)) => {
                    reads.insert(PlanSource::Convolution(*k));
                }
                PlanTarget::Term(PlanTerm::LastAcceptedOutput(k)) => {
                    reads.insert(PlanSource::LastAccepted(*k));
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

    /// Writes the generic terms block, including state, delay and contribution calculations.
    fn terms_block(&self, t: &mut Text, f: &FunctionPlan, slice: &Slice, states: &InputBindings, delays: &InputBindings, reads: &[(usize, PlanSource)]) -> Result<(), TranspileError> {
        let mut params: Vec<String> = Vec::with_capacity(reads.len());
        for (_, s) in reads {
            params.push(format!("{}: {}", self.read_name(*s), self.block_type(*s)?));
        }
        // E0418 is a fault of the solve at the iterate: the evaluation at 0 that gives an affine
        // term its constant and slopes reads every pin as 0 and must not raise it
        if self.block_faults() {
            params.push(format!("{}: bool", Self::exclusive()));
        }
        // the records of the trace sites, one slot each
        if !self.body.traces().is_empty() {
            params.push(TracePrinter::parameter(self.body.traces().len()));
        }
        t.comment(&format!("{}.analog", self.body.name()), self.body.origin());
        let returns = if self.block_faults() { format!("Result<[R; {}], Fault>", f.writes.len()) } else { format!("[R; {}]", f.writes.len()) };
        // the states of the derivative sites come first, outside every condition (§14 rule 9)
        let mut lines = states.lines.clone();
        // the input, time and bound of every delay site, outside every condition too (§14 rule 9)
        lines.extend(delays.lines.iter().cloned());
        // an input that reads a local of the block comes after the block, which computes the local once
        let after_block: Vec<String> = states.after_block.iter().chain(&delays.after_block).cloned().collect();
        // the structured form declares its sums and flags before the statements and checks `E0418` after them
        let (units, defined, declared, mut tail) = match &self.sums {
            Some(sums) => {
                lines.extend(sums.declarations());
                let declared = sums.declared().into_iter().map(|(name, rust_type)| (name, rust_type.to_string())).collect();
                (self.structured_lines(slice)?, BTreeSet::new(), declared, sums.exclusivity_checks(&Self::exclusive()))
            }
            None => {
                let (units, defined) = self.shadowed_lines(slice)?;
                (units, defined, Vec::new(), Vec::new())
            }
        };
        tail = after_block.into_iter().chain(tail).collect();
        let outputs = self.outputs(f, &defined, &mut tail)?;
        tail.push(if self.block_faults() { format!("Ok([{}])", outputs.join(", ")) } else { format!("[{}]", outputs.join(", ")) });
        // a block over the bound is printed in runs, each a function of its own (`chunks.rs`)
        if BlockChunks::splits(&units, self.block_bound) {
            let named: Vec<(String, String)> = params.iter().filter_map(|param| param.split_once(": ").map(|(name, ty)| (name.to_string(), ty.to_string()))).collect();
            let block = BlockChunks::new(self, &BlockParts { params: &named, declared: &declared, prelude: &lines, units: &units, tail: &tail })?;
            t.line(&format!("fn terms_block<R: RuntimeReal>({}) -> {returns} {{", params.join(", ")));
            return block.print(t);
        }
        lines.extend(BlockChunks::whole(units));
        lines.extend(tail);
        t.line(&format!("fn terms_block<R: RuntimeReal>({}) -> {returns} {{", params.join(", ")));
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
                    for a in addends {
                        let sum = match a.operator {
                            Operator::Direct => self.direct_sum(*branch),
                            Operator::Ddt => Self::charge_sum(*branch),
                        };
                        if defined.insert(sum.clone()) {
                            let value = if a.negated { self.values.negated(a.value)? } else { self.values.expression(a.value)? };
                            lines.push(BlockUnit::Lines(comment.take().into_iter().chain([format!("let {sum} = {value};")]).collect()));
                        } else {
                            let value = if a.negated { self.values.negated(a.value)? } else { self.values.right_of_add(a.value)? };
                            lines.push(BlockUnit::Lines(comment.take().into_iter().chain([format!("let {sum} = {sum} + {value};")]).collect()));
                        }
                    }
                }
                _ => lines.push(self.slice_unit(*id, &read)?),
            }
        }
        Ok((lines, defined))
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
            (Statement::Let { local, .. }, BlockUnit::Lines(lines)) if !read.contains(local) => {
                Ok(BlockUnit::Lines(lines.into_iter().map(|line| if line.starts_with("let ") { format!("#[allow(unused_variables)] {line}") } else { line }).collect()))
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
    fn outputs(&self, f: &FunctionPlan, defined: &BTreeSet<String>, lines: &mut Vec<String>) -> Result<Vec<String>, TranspileError> {
        let mut outputs = Vec::with_capacity(f.writes.len());
        for w in &f.writes {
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
                PlanTerm::DerivativeRate(k) => Self::derivative_pin(k),
                PlanTerm::DerivativeState(k) => format!("-{}", DerivativePrinter::state_name(k)),
                PlanTerm::DelayOutput(k) => self.read_name(PlanSource::Delay(k)),
                PlanTerm::DelayHistory(k) => format!("-{}", DelayPrinter::input_name(k)),
                PlanTerm::ConvolutionOutput(k) => self.read_name(PlanSource::Convolution(k)),
                PlanTerm::ConvolutionHistory(k) => format!("-{}", ConvolutionPrinter::input_name(k)),
                PlanTerm::LastAcceptedOutput(k) => self.read_name(PlanSource::LastAccepted(k)),
                PlanTerm::LastAcceptedHistory(k) => format!("-{}", LastAcceptedPrinter::input_name(k)),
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
            PlanTarget::DelayTime(k) => Ok(DelayPrinter::time_value(k)),
            // a trace writes bytes, not a number: its record is in the buffer `terms` copies
            PlanTarget::Trace(_) => Ok("R::default()".to_string()),
            _ => Err(self.unsupported(&format!("the write {w:?} of the terms function"))),
        }
    }

    /// Writes the ABI terms function, evaluating the block and its required partials.
    fn terms_function(&self, t: &mut Text, k: usize, f: &FunctionPlan, reads: &[(usize, PlanSource)]) -> Result<(), TranspileError> {
        let pin = |slot: usize| f.reads.get(slot).is_some_and(|r| r.is_pin());
        // code that can fault runs at the iterate alone: a run with every pin read as 0 would judge a value the solve never had
        let faults = self.body.can_fault();
        let affine = |w: usize| !faults && f.affine.get(w).copied().unwrap_or(false);
        let at_iterate = faults || f.writes.is_empty() || (0..f.writes.len()).any(|w| !affine(w)) || f.partials.iter().any(|(w, slot)| affine(*w) && !pin(*slot));
        let at_zero = (0..f.writes.len()).any(affine);
        let names: Vec<String> = f.reads.iter().map(|s| self.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| self.write_name(*w)).collect();
        t.line(&format!(
            "// function {k} `terms`: reads {}; writes {} @ {}",
            names.join(", "),
            writes.join(", "),
            self.function_origin(k)
        ));
        t.line("fn terms(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {");
        let binds = self.bind_reads(f, reads)?;
        let tangents = ReadTangent::new(self, f, reads).lines(&self.terms_tangent())?;
        t.indented(|t| {
            for line in &binds {
                t.line(line);
            }
            let call = |zero: bool| {
                let mut args: Vec<String> = reads
                    .iter()
                    .map(|(i, s)| {
                        let name = &names[*i];
                        if *i < f.slots {
                            let v = if zero && s.is_pin() { "0.0" } else { name.as_str() };
                            format!("RealDual::<{}>::seeded({v}, {i})", f.slots)
                        } else if let Some(lifted) = self.lifted(*s, name, f.slots) {
                            lifted
                        } else if self.is_plain(*s) {
                            name.clone()
                        } else {
                            format!("RealDual::<{}>::constant({name})", f.slots)
                        }
                    })
                    .collect();
                let named = !args.iter().any(|a| a.starts_with("RealDual::"));
                // E0418 is checked at the iterate, not in the evaluation at 0 (see `terms_block`)
                let fallible = self.block_faults();
                if fallible {
                    args.push((!zero).to_string());
                }
                // the trace buffer: the evaluation at the iterate fills it, the one at 0 only
                // gives the slopes and its records are dropped
                if !self.body.traces().is_empty() {
                    args.push(if zero { "&mut Default::default()".to_string() } else { format!("&mut {}", RecordPrinter::TRACES) });
                }
                let call = if named {
                    // no argument carries the block's number type: name it
                    format!("Self::terms_block::<RealDual<{}>>({})", f.slots, args.join(", "))
                } else {
                    format!("Self::terms_block({})", args.join(", "))
                };
                if fallible { format!("{call}?") } else { call }
            };
            if !self.body.traces().is_empty() {
                t.line(&format!("let mut {}: [Option<Vec<u8>>; {}] = Default::default();", RecordPrinter::TRACES, self.body.traces().len()));
            }
            if at_iterate {
                t.line("// the evaluation at the iterate");
                // a function that writes nothing is called for the fault its block can raise (ABI §7.2)
                let kept = if f.writes.is_empty() { "" } else { "let at_iterate_ = " };
                t.line(&format!("{kept}{};", call(false)));
            }
            if at_zero {
                t.line("// the evaluation with every continuous pin read as 0 (the affine rule)");
                t.line(&format!("let at_zero_ = {};", call(true)));
            }
            for (w, name) in writes.iter().enumerate() {
                if affine(w) {
                    let fold: Vec<String> = f
                        .partials
                        .iter()
                        .filter(|(pw, slot)| *pw == w && pin(*slot))
                        .map(|(_, slot)| format!(" + at_zero_[{w}].derivatives[{slot}] * {}", names[*slot]))
                        .collect();
                    t.line(&format!("// term {w} `{name}`: affine, c + Σ g·x from the evaluation at 0, folded from 0.0"));
                    if fold.is_empty() {
                        t.line(&FrameAccess::write(w, &format!("at_zero_[{w}].value + 0.0")));
                    } else {
                        t.line(&FrameAccess::write(w, &format!("at_zero_[{w}].value + (0.0{})", fold.concat())));
                    }
                } else {
                    t.line(&format!("// term {w} `{name}`: its value at the iterate"));
                    if let PlanTarget::Trace(k) = f.writes[w] {
                        // a record the block wrote is the watch's bytes; none is the empty record, all zero
                        let record = format!("match &{}[{k}] {{ Some(record_) => out_.copy_from_slice(record_), None => out_.fill(0) }}", RecordPrinter::TRACES);
                        t.line(&FrameAccess::write_bytes(w, &record));
                    } else {
                        t.line(&FrameAccess::write(w, &format!("at_iterate_[{w}].value")));
                    }
                    if let PlanTarget::DelayTime(k) = f.writes[w] {
                        t.line(&DelayPrinter::new(self).time_fault(w, k));
                    }
                }
            }
            for (p, (w, slot)) in f.partials.iter().enumerate() {
                let from = if affine(*w) && pin(*slot) { "at_zero_" } else { "at_iterate_" };
                t.line(&format!("// partial {p}: d {} / d {}", writes[*w], names[*slot]));
                t.line(&FrameAccess::partial(p, &format!("{from}[{w}].derivatives[{slot}]")));
            }
            for line in &tangents {
                t.line(line);
            }
            t.line("Ok(())");
        });
        t.line("}");
        Ok(())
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
    let prepared_pin_ = cx_.with_bytes(ReadPosition::at(7), runtime::PreparedPin::<16>::of)?;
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
