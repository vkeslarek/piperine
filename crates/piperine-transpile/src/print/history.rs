//! `HistoryPrinter`: the history sites of a body, a `ddt` that is no whole addend, a `delay`, a `convolve` and a `last_accepted`
//! (ABI §6.1).
//!
//! What a site's operator takes is evaluated at every accepted solution whatever control flow surrounds the call (§14 rule 9). So
//! `terms_block` binds the input of each site, and the time and the bound of a delay, outside every condition: before the block, or
//! after it when one reads a local the block binds (`InputBindings`). The site's two terms write its output pin (its own value `u`)
//! and minus its input; the `TIME` of a delay's history term is `min(td, max)` (§14.6.4, D5).
//!
//! Every function of a site (`HistoryFunction`) is a block generic over `RuntimeReal` run over `f64`, whose value is written to the
//! pin or the part of the kernel it computes. A part of a kernel that is a closure is called with the lag or the frequency the
//! solver asks for, and a response is written as its two halves. None declares a partial (ABI §7.3, condition 4). A negative `td` is
//! the fault 453, and so is a bound that is not positive; a kernel that is not finite is the solver's to refuse (`E0507`, §14.14.11).

use piperine_ir::{Expression, ExpressionId, HistoryRole, HistorySite, HistorySiteId};
use piperine_plan::{FunctionPlan, HistoryNames, PlanSource};

use crate::TranspileError;
use crate::print::analog::inputs::InputBindings;
use crate::print::analog::written::WrittenBlock;
use crate::print::frame::FrameAccess;
use crate::print::{AnalogPrinter, Text};

/// Prints the history sites of one body from its plan.
#[derive(Debug)]
pub struct HistoryPrinter<'p, 'a> {
    /// The printer of the body.
    printer: &'p AnalogPrinter<'a>,
}

/// How the block of a function gives its value and how the function writes it.
struct FunctionValue {
    /// The type the block returns.
    returns: String,
    /// The pattern that binds it.
    pattern: &'static str,
    /// The value of each write.
    writes: Vec<String>,
}

impl FunctionValue {
    /// Of a function that computes the arguments `roles`, all those it may, with `given` of them there to write.
    fn of(roles: &[HistoryRole], given: usize) -> FunctionValue {
        match roles {
            [HistoryRole::Response] => FunctionValue { returns: "(R, R)".to_string(), pattern: "(real_, imaginary_)", writes: vec!["[real_, imaginary_]".to_string()] },
            [_] => FunctionValue { returns: "R".to_string(), pattern: "value_", writes: vec!["value_".to_string()] },
            _ => FunctionValue { returns: format!("[R; {given}]"), pattern: "values_", writes: (0..given).map(|at| format!("values_[{at}]")).collect() },
        }
    }
}

impl<'p, 'a> HistoryPrinter<'p, 'a> {
    /// The printer of `printer`'s body.
    pub fn new(printer: &'p AnalogPrinter<'a>) -> HistoryPrinter<'p, 'a> {
        HistoryPrinter { printer }
    }

    /// The variable that holds the output of site `id`: `d0_rate_`, `delay0_value_`.
    pub fn output_name(id: HistorySiteId) -> String {
        Text::generated(&HistoryNames::variable(id, HistoryNames::of(id.operator).output))
    }

    /// The variable that holds the input of site `id`: `d0_state_`, `delay0_input_`.
    pub fn input_name(id: HistorySiteId) -> String {
        Text::generated(&HistoryNames::variable(id, HistoryNames::of(id.operator).input))
    }

    /// The variable that holds the time of the delay `id`: `delay0_time_`.
    fn time_name(id: HistorySiteId) -> String {
        Text::generated(&HistoryNames::variable(id, "time"))
    }

    /// The variable that holds the bound of the delay `id`: `delay0_max_`.
    fn maximum_name(id: HistorySiteId) -> String {
        Text::generated(&HistoryNames::variable(id, "max"))
    }

    /// The value of the `TIME` write of the delay `id`: the time held to the bound.
    pub fn time_value(id: HistorySiteId) -> String {
        format!("{}.min({})", Self::time_name(id), Self::maximum_name(id))
    }

    /// The fault 453 line of `terms` for the `TIME` write `w` of the delay `id`: the written time is `min(td, max)`, so it is negative
    /// exactly when `td` is (`max` is positive).
    pub fn time_fault(value: &str, id: HistorySiteId) -> String {
        format!("if {value} < 0.0 {{ return Err(Fault::new(453, \"E0453: delay site {} reads a negative td\")); }}", id.index)
    }

    /// What the history term of `site` is written from, each with its variable: the input, and the time and the bound of a delay.
    pub(crate) fn term_inputs(id: HistorySiteId, site: &HistorySite) -> impl Iterator<Item = (String, ExpressionId)> {
        let part = |role: HistoryRole, name: fn(HistorySiteId) -> String| site.computed(role).map(|(_, argument)| (name(id), argument));
        let parts = [part(HistoryRole::Input, Self::input_name), part(HistoryRole::Time, Self::time_name), part(HistoryRole::Maximum, Self::maximum_name)];
        parts.into_iter().flatten()
    }

    /// The `let`s of what the history term of each site a solve reads is written from, in the order of the sites, and what they read.
    pub fn inputs(&self) -> Result<InputBindings, TranspileError> {
        let mut inputs = InputBindings::default();
        for (id, site) in self.printer.solved_sites() {
            for (name, expression) in Self::term_inputs(id, site) {
                match &self.printer.written {
                    Some(written) => {
                        let value = written.value(expression);
                        inputs.bind(self.printer, &name, &site.locals, value)?;
                        for (column, tangent) in written.tangents_of(value) {
                            inputs.bind(self.printer, &WrittenBlock::variable(&name, *column), &site.locals, *tangent)?;
                        }
                    }
                    None => inputs.bind(self.printer, &name, &site.locals, expression)?,
                }
            }
        }
        Ok(inputs)
    }

    /// `<site>_<function>_block` and `<site>_<function>`, for function `k` of the plan, which runs `PlanMode::History`.
    pub fn function(&self, k: usize) -> Result<String, TranspileError> {
        let printer = self.printer;
        let planned = printer.plan.functions().get(k).and_then(|f| f.mode.history().map(|(id, function)| (f, id, function)));
        let Some((f, (id, function), site)) = planned.and_then(|(f, id, function)| Some((f, (id, function), printer.body.history_sites().get(id)?))) else {
            return Err(printer.unsupported(&format!("function {k} as a function of a history site")));
        };
        let computed: Vec<(HistoryRole, ExpressionId)> = function.roles.iter().filter_map(|role| Some((*role, site.computed(*role)?.1))).collect();
        let written = FunctionValue::of(function.roles, computed.len());
        if written.writes.len() != f.writes.len() {
            return Err(printer.unsupported(&format!("the writes {:?} of a function of {id}", f.writes)));
        }
        let values = computed.iter().map(|(role, argument)| self.value(f, site, *role, *argument)).collect::<Result<Vec<_>, _>>()?;
        let roots: Vec<ExpressionId> = computed.iter().map(|(_, argument)| *argument).collect();
        let mut used = printer.input_slice(f.mode, &roots).sources;
        used.extend(computed.iter().filter_map(|(role, _)| Self::called_with(f, *role)));
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().filter(|(_, read)| used.contains(read)).collect();
        let name = format!("{id}_{}", function.what);
        let mut t = Text::new();
        t.comment(&format!("{}.{} {}: its {}", Text::body_label(printer.body.name()), id.operator.name(), id.index, function.what), &site.origin);
        t.line(&format!("fn {name}_block<R: RuntimeReal>({}) -> {} {{", printer.block_params(&reads)?, written.returns));
        printer.input_block(&mut t, f.mode, &roots, if function.roles.len() > 1 { format!("[{}]", values.join(", ")) } else { values.join(", ") })?;
        t.line("}");
        t.line("");
        let mut body = printer.bind_reads(f, &reads)?;
        body.push(format!("let {} = Self::{name}_block::<f64>({});", written.pattern, printer.block_arguments(&reads)));
        body.extend(Self::bound_fault(id, site).filter(|_| function.roles.contains(&HistoryRole::Maximum)));
        body.extend(written.writes.iter().enumerate().map(|(at, value)| FrameAccess::write(at, value)));
        body.push("Ok(())".to_string());
        printer.frame_function(&mut t, k, f, &HistoryNames::name(id, function.name), &name, &body);
        Ok(t.item())
    }

    /// The fault 453 line for the bound of the delay `id`: one the site gives must be positive (D5); without one the bound is `td`,
    /// which may be 0 (D4). `None` for a site that is no delay.
    fn bound_fault(id: HistorySiteId, site: &HistorySite) -> Option<String> {
        site.computed(HistoryRole::Maximum).map(|(role, _)| match role {
            HistoryRole::Maximum => format!("if !(value_ > 0.0) {{ return Err(Fault::new(453, \"E0453: delay site {} has a max that is not positive\")); }}", id.index),
            _ => format!("if value_ < 0.0 {{ return Err(Fault::new(453, \"E0453: delay site {} reads a negative td\")); }}", id.index),
        })
    }

    /// The read the solver calls the argument `role` with, for one that is a closure: the lag or the frequency.
    fn called_with(f: &FunctionPlan, role: HistoryRole) -> Option<PlanSource> {
        role.is_function().then(|| f.reads.iter().copied().find(|read| matches!((role, read), (HistoryRole::SecondIntegral, PlanSource::KernelLag(_)) | (HistoryRole::Response, PlanSource::Frequency)))).flatten()
    }

    /// The value of the argument `role` of `site` as function `f` spells it: the expression, or its closure called with what the solver
    /// asks for.
    fn value(&self, f: &FunctionPlan, site: &HistorySite, role: HistoryRole, argument: ExpressionId) -> Result<String, TranspileError> {
        match Self::called_with(f, role) {
            Some(read) => self.called(site, role, argument, &self.printer.read_name(read)),
            None => self.printer.site_input(f.mode, &site.locals, argument),
        }
    }

    /// The value of the closure or function `e`, the argument `role` of `site`, called at `argument`, lent as a `&dyn Fn` whose
    /// signature types its parameter: `{ let call_: &dyn Fn(R) -> R = &(move |lag| ..); call_(kernel_lag_) }`,
    /// printed over the site's own locals when it has a table of them.
    fn called(&self, site: &HistorySite, role: HistoryRole, e: ExpressionId, argument: &str) -> Result<String, TranspileError> {
        let own;
        let values = if site.locals.is_empty() {
            &self.printer.values
        } else {
            own = self.printer.site_values(&site.locals);
            &own
        };
        let callee = match self.printer.ir.expression(e) {
            Expression::Closure { .. } => values.closure(e)?,
            _ => values.expression(e)?,
        };
        // the closure's parameter takes its type from the `Fn` it is lent as
        let returns = FunctionValue::of(&[role], 1).returns;
        Ok(format!("{{ let call_: &dyn Fn(R) -> {returns} = &({callee}); call_({argument}) }}"))
    }
}
