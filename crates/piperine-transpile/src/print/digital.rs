//! `DigitalPrinter`: the discrete functions of a body's shape, `drive:<carrier>` and `event:<k>` (design "Phase B: generated digital code"; spec ; ABI §8.4 `evaluate`).
//! Each is one Rust `fn` over `FunctionFrameLens`, named from the MSL name first: `<carrier>_drive`,
//! `event<k>`, `<carrier>_drive_changed`. It binds the cells it reads (decoded: a carrier's pin
//! is a `T` from the pin's bytes, a `CHANGED` byte a `bool`), only those its code uses, and writes
//! its cells: a drive writes the pin's bytes (`Carried::write_pin`); an event writes its `CHANGED`
//! byte, nonzero when it fires (ABI §7.1). An event fires when its source fired and its guard
//! holds; the guard is evaluated only then.

pub(crate) mod commit_checks;
pub mod cross;
pub mod reaction;

use std::collections::BTreeSet;
use std::rc::Rc;

use piperine_abi::raw::aspect;
use piperine_ir::{Body, CarrierRole, EventSource, Statement, ValueType};
use piperine_plan::{BodyPlan, FunctionPlan, PlanMode, PlanSource, PlanTarget};

use crate::TranspileError;
use crate::print::expression::ExpressionReads;
use crate::print::frame::{FrameAccess, ReadAccess};
use crate::print::{AnalogPrinter, HistoryPrinter, OutputPrinter, Text, ExpressionPrinter, BodyNames, PrintFacts};

/// Prints the discrete functions of one body from its plan.
#[derive(Debug)]
pub struct DigitalPrinter<'a> {
    pub(crate) body: Body<'a>,
    pub(crate) plan: &'a BodyPlan,
    /// The names of the reads and writes, shared with the analog printer.
    pub(crate) names: AnalogPrinter<'a>,
    /// The names of the body, shared by the printers of its drives, events and reactions.
    pub(crate) body_names: Rc<BodyNames>,
    /// The reads of those printers: nodes and carriers by their variables.
    pub(crate) reads: Rc<ExpressionReads>,
    /// The carriers the body reads as the drives of a `resolve` (`Body::resolve_drive_carriers`).
    resolve_drives: BTreeSet<u32>,
}

impl<'a> DigitalPrinter<'a> {
    /// A printer for the discrete functions of the body and its plan.
    pub fn new(body: Body<'a>, plan: &'a BodyPlan) -> DigitalPrinter<'a> {
        Self::sharing(PrintFacts::of(body.ir()), body, plan)
    }

    /// As [`new`](Self::new), with the facts of the design shared.
    pub fn sharing(facts: Rc<PrintFacts<'a>>, body: Body<'a>, plan: &'a BodyPlan) -> DigitalPrinter<'a> {
        let names = AnalogPrinter::sharing(facts, body, plan);
        let (body_names, reads) = (names.values.names.clone(), Rc::new(Self::reads(&names)));
        DigitalPrinter { body, plan, names, body_names, reads, resolve_drives: body.resolve_drive_carriers().into_iter().collect() }
    }

    /// The reads of the `ExpressionPrinter`s of the body `names` prints: nodes and carriers by their variables.
    fn reads(names: &AnalogPrinter<'a>) -> ExpressionReads {
        let body = names.body;
        ExpressionReads {
            nodes: body.nodes().iter().map(|n| Text::identifier(&n.name)).collect(),
            limits: Vec::new(),
            stimuli: Vec::new(),
            carriers: body.carriers().iter().map(|c| Text::identifier(&c.name)).collect(),
            flows: (0..body.branches().len() as u32).map(|b| names.read_name(PlanSource::BranchFlow(b))).collect(),
            histories: body.history_sites().iter().map(|(site, _)| (site, HistoryPrinter::output_name(site))).collect(),
            noises: Vec::new(),
            session_parameters: (0..body.session_parameters().len() as u32).map(|k| names.read_name(PlanSource::SessionParameter(k))).collect(),
            param_previous: (0..body.params().len() as u32).map(|p| names.read_name(PlanSource::ParamPrevious(p))).collect(),
            previous: (0..body.carriers().len() as u32).map(|c| AnalogPrinter::carrier_part(body, c, "previous")).collect(),
            others: (0..body.carriers().len() as u32).map(|c| AnalogPrinter::carrier_part(body, c, "others")).collect(),
            driving: (0..body.carriers().len() as u32).map(|c| ExpressionPrinter::driving_name(body, c)).collect(),
            at_solution: false,
        }
    }

    /// The name of the Rust function that runs function `f` of the plan.
    pub fn function_name(&self, f: &FunctionPlan) -> String {
        match f.mode {
            PlanMode::Drive(k) => format!("{}_drive", Text::identifier(&self.names.driven_name(k))),
            PlanMode::DelayedEvent(k) => format!("{}_drive_changed", Text::identifier(&self.names.driven_name(k))),
            PlanMode::Event(k) => format!("event{k}"),
            PlanMode::Cross(k) => format!("cross{k}"),
            PlanMode::Ttol(k) => format!("ttol{k}"),
            PlanMode::LeastDelay(after) => format!("after{}", after.index()),
            PlanMode::Etol(k) => format!("etol{k}"),
            PlanMode::Rearm { event, cause } => format!("at{event}_{}_changed", Text::identifier(&cause.name(self.body))),
            PlanMode::Cap(site) => format!("cap{site}"),
            PlanMode::History(site, function) => format!("{site}_{}", function.what),
            PlanMode::Noise => "noise_densities".to_string(),
            PlanMode::OperatingPoint => "operating_point".to_string(),
            PlanMode::Signals => "signals".to_string(),
            PlanMode::Output(site) => OutputPrinter::function_name(site),
            PlanMode::Prepared => "prepared_values".to_string(),
            PlanMode::Limit(_) | PlanMode::Stimulus(_) | PlanMode::Terms | PlanMode::Check(_) => "terms".to_string(),
        }
    }

    /// The comment over a function: its index and name in the shape, its reads and writes.
    pub(crate) fn header(&self, t: &mut Text, k: usize, f: &FunctionPlan) {
        let name = self.plan.shape().functions.get(k).map_or("", |x| x.name.as_str());
        let reads: Vec<String> = f.reads.iter().map(|s| self.names.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| self.names.write_name(*w)).collect();
        t.line(&format!(
            "// function {k} `{name}`: reads {}; writes {} @ {}",
            reads.join(", "),
            writes.join(", "),
            self.names.function_origin(k)
        ));
    }

    /// The `let` that binds read `i` of a function (or reaction) through `access`: a carrier's
    /// pin decoded into its value, a `CHANGED` byte as a `bool`, a real as an `f64`.
    /// `None` for a read no discrete code has; a read `access` does not hold is refused by name.
    pub(crate) fn bind(&self, values: &ExpressionPrinter<'_>, access: &ReadAccess<'_>, i: usize, s: PlanSource) -> Result<Option<String>, TranspileError> {
        let name = self.names.read_name(s);
        let held = |read: Option<String>| read.ok_or_else(|| self.unsupported(&format!("the read `{name}` in a fused unit")));
        let carrier_of_drive = |k: u32| self.body.drives().get(k as usize).map_or(u32::MAX, |d| d.carrier);
        let pin = |ty: &ValueType| -> Result<String, TranspileError> {
            Ok(format!("let {name} = {};", access.pin(&values.pin_type(ty)?, i)))
        };
        Ok(Some(match s {
            // a previous value is in the carrier's own layout (ABI §7.1)
            // the drive input of a resolver also binds whether the drive is present: the byte after the value (ABI §9.1)
            PlanSource::Carrier(c) if self.resolve_drives.contains(&c) => match self.body.carriers().get(c as usize) {
                Some(carrier) => {
                    let driving = ExpressionPrinter::driving_name(self.body, c);
                    let rust = values.pin_type(&carrier.value_type)?;
                    format!("{} let {driving} = {};", pin(&carrier.value_type)?, held(access.driving(&rust, i))?)
                }
                None => return Ok(None),
            },
            PlanSource::Carrier(c) | PlanSource::Others(c) | PlanSource::CarrierPrevious(c) => match self.body.carriers().get(c as usize) {
                Some(carrier) => pin(&carrier.value_type)?,
                None => return Ok(None),
            },
            // the undelayed value of a resolved carrier's drive has the type it is driven with, not the one it reads (§5.2.15)
            PlanSource::Delayed(k) => match self.body.carriers().get(carrier_of_drive(k) as usize) {
                Some(carrier) => pin(match &carrier.role {
                    CarrierRole::Resolved { driven: Some(driven), .. } => driven,
                    _ => &carrier.value_type,
                })?,
                None => return Ok(None),
            },
            PlanSource::CarrierChanged(_)
            | PlanSource::DelayedChanged(_)
            | PlanSource::Crossed(_)
            | PlanSource::Timer(_)
            | PlanSource::Fired(_)
            | PlanSource::Settle
            | PlanSource::ParamChanged(_) => format!("let {name} = {};", access.flag(i)),
            PlanSource::Node(_)
            | PlanSource::BranchFlow(_)
            | PlanSource::History(_)
            | PlanSource::KernelLag(_)
            | PlanSource::Temperature
            | PlanSource::Gmin
            | PlanSource::SourceScale
            | PlanSource::Time
            | PlanSource::Reached(_)
            | PlanSource::Resolution
            | PlanSource::Frequency => {
                format!("let {name} = {};", access.real(i))
            }
            // ABI §7.1: `TICK` is an `I64`
            PlanSource::Tick => format!("let {name} = {};", access.integer(i)),
            // ABI §7.1: `STATIC` is one `BOOL` byte
            PlanSource::Static | PlanSource::Analysis(_) | PlanSource::TemperatureGiven => format!("let {name} = {};", access.flag(i)),
            // a param's previous bytes are in the param's own layout (ABI §7.1)
            PlanSource::Param(p) | PlanSource::ParamPrevious(p) => match self.body.params().get(p as usize).map(|x| &x.value_type) {
                Some(ValueType::Bool) => format!("let {name} = {};", access.flag(i)),
                Some(ty @ (ValueType::UnsignedInteger(_) | ValueType::Integer(_))) => {
                    let rust = values.type_of(ty)?;
                    format!("let {name} = {};", access.pin(&rust, i))
                }
                // an `f32`, `f16`, `f128` or an integer wider than 64 bits is its own bytes
                Some(ty) if ExpressionPrinter::is_number_width(ty) => format!("let {name} = {};", access.pin(&values.pin_type(ty)?, i)),
                // a composite param is the bytes of a composite pin
                Some(ty) if self.body.ir().is_composite_value(ty) || matches!(ty, ValueType::Enum(_)) => format!("let {name} = {};", access.pin(&values.pin_type(ty)?, i)),
                // a `str` param is the index of its text
                Some(ty @ ValueType::Text) => format!("let {name} = {};", access.pin(&values.pin_type(ty)?, i)),
                Some(ValueType::F64) | None => format!("let {name} = {};", access.real(i)),
                Some(ty) => return Err(self.unsupported(&format!("a read of a param of type {ty}"))),
            },
            // the pin of a session parameter holds an `Option<f64>`: known when the host gave it
            PlanSource::SessionParameter(_) => format!("let {name} = {};", held(access.decoded(i, "(pin_[8] != 0).then(|| f64::from_le_bytes([pin_[0], pin_[1], pin_[2], pin_[3], pin_[4], pin_[5], pin_[6], pin_[7]]))"))?),
            PlanSource::LimitValue(_) | PlanSource::StimulusValue(_) | PlanSource::NoiseValue(_) | PlanSource::LimitLast(_) | PlanSource::LimitAge(_) | PlanSource::Prepared => {
                return Ok(None);
            }
            // the one `CarrierArray` over an array pin, a reaction's read (`print/carrier_array.rs`)
            PlanSource::Whole(c) => match self.body.carriers().get(c as usize) {
                Some(carrier) => format!("let {name} = runtime::CarrierArray::<{}>::new({}, {:?});", values.pin_type(&carrier.value_type)?, held(access.array(i))?, format!("{}.{}", self.body.name(), carrier.name)),
                None => return Ok(None),
            },
            // a constant element is read like a scalar pin: its bytes, or its `CHANGED` byte
            PlanSource::Element(c, _, aspect::DISCRETE_PIN_CHANGED) if self.body.carriers().get(c as usize).is_some() => format!("let {name} = {};", access.flag(i)),
            PlanSource::Element(c, ..) => match self.body.carriers().get(c as usize) {
                Some(carrier) => pin(&carrier.value_type)?,
                None => return Ok(None),
            },
        }))
    }

    /// The `let` lines binding the reads of `f` its code uses (`values` printed them) or in
    /// `forced`, in the plan's read order.
    pub(crate) fn binds(&self, values: &ExpressionPrinter<'_>, access: &ReadAccess<'_>, reads: &[PlanSource], forced: &[PlanSource]) -> Result<Vec<String>, TranspileError> {
        let mut lines = Vec::new();
        for (i, s) in reads.iter().enumerate() {
            if !values.uses(&self.names.read_name(*s)) && !forced.contains(s) {
                continue;
            }
            if let Some(line) = self.bind(values, access, i, *s)? {
                lines.push(line);
            }
        }
        Ok(lines)
    }

    /// The name of carrier `c` of the body.
    fn carrier_name(&self, c: u32) -> String {
        self.body.carriers().get(c as usize).map_or_else(|| format!("carrier{c}"), |x| x.name.clone())
    }

    /// Names an unsupported form with the current body's path and origin.
    pub(crate) fn unsupported(&self, form: &str) -> TranspileError {
        TranspileError::Unsupported { form: form.to_string(), path: format!("body {}", self.body.name()), origin: self.body.origin().clone() }
    }

    /// The function `k` of the plan, which runs `PlanMode::Drive`: the drive's value to the pin of
    /// its carrier (or, with an `after`, to the pin holding the undelayed value).
    pub fn drive(&self, k: usize) -> Result<String, TranspileError> {
        let Some(f) = self.plan.functions().get(k) else {
            return Err(self.unsupported(&format!("function {k} as a drive")));
        };
        let body = self.drive_body(k, &ReadAccess::Frame("cx_"))?;
        let mut t = Text::new();
        self.header(&mut t, k, f);
        t.line(&format!("fn {}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{", self.function_name(f)));
        t.indented(|t| {
            for line in &body.lines {
                t.line(line);
            }
            // a drive of a resolved carrier writes a drive net: the value, then `driving` set to 1 (ABI §9.1)
            if matches!(f.writes.first(), Some(PlanTarget::ResolvedDrive(_))) {
                t.line(&FrameAccess::write_bytes(0, "runtime::Carried::write_drive(value_, out_)"));
            } else {
                t.line(&FrameAccess::write_bytes(0, "runtime::Carried::write_pin(value_, out_)"));
            }
            t.line("Ok(())");
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// The lines of the drive of function `k`, its reads bound through `access`, up to the `let value_` its write
    /// takes.
    pub(crate) fn drive_body(&self, k: usize, access: &ReadAccess<'_>) -> Result<FunctionBody, TranspileError> {
        let Some(f) = self.plan.functions().get(k) else {
            return Err(self.unsupported(&format!("function {k} as a drive")));
        };
        let PlanMode::Drive(d) = f.mode else {
            return Err(self.unsupported(&format!("function {k} as a drive")));
        };
        let Some(drive) = self.body.drives().get(d as usize) else {
            return Err(self.unsupported(&format!("drive {d}")));
        };
        let Some(carrier) = self.body.carriers().get(drive.carrier as usize) else {
            return Err(self.unsupported(&format!("a drive of carrier {}", drive.carrier)));
        };
        // the elaborator makes one drive of the whole value of the definitions of its fields
        if !drive.path.is_empty() {
            return Err(self.unsupported(&format!("a drive of a part of the value of `{}`", carrier.name)));
        }
        let values = ExpressionPrinter::of_drive(self.names.values.facts.clone(), self.body, self.body_names.clone()).with_reads(self.reads.clone());
        let value = values.expression(drive.value)?;
        let mut lines = self.binds(&values, access, &f.reads, &[])?;
        let mut t = Text::new();
        t.comment(&format!("drive of {}.{}: the value its pin takes", Text::body_label(self.body.name()), carrier.name), &drive.origin);
        lines.push(t.finish().trim_end().to_string());
        lines.push(format!("let value_ = {value};"));
        Ok(FunctionBody { lines })
    }

    /// The function `k` of the plan, which runs `PlanMode::LeastDelay`: the delay, computed as the reaction computes it,
    /// to the pin its commit sites promise it from.
    pub fn least_delay(&self, k: usize) -> Result<String, TranspileError> {
        let Some((f, PlanMode::LeastDelay(after))) = self.plan.functions().get(k).map(|f| (f, f.mode)) else {
            return Err(self.unsupported(&format!("function {k} as a least delay")));
        };
        let Some(reads) = self.body.parameter_reads(after) else {
            return Err(self.unsupported(&format!("function {k}: a least delay of a value that is not constant")));
        };
        let (facts, names) = (self.names.values.facts.clone(), self.body_names.clone());
        let values = match reads.reaction {
            Some(reaction) => ExpressionPrinter::of_reaction(facts, self.body, reaction as usize, names),
            None => ExpressionPrinter::of_drive(facts, self.body, names),
        }
        .with_reads(self.reads.clone());
        // the `let`s the delay is computed through, as the reaction binds them
        let mut lets = Vec::new();
        for id in reads.lets {
            if let Statement::Let { local, initial_value } = self.body.ir().statement(id) {
                let Some(name) = values.local(*local) else {
                    return Err(self.unsupported(&format!("a `let` of local {local} in a least delay")));
                };
                lets.push(format!("let {name} = {};", values.expression(*initial_value)?));
            }
        }
        let value = values.expression(after)?;
        let mut lines = self.binds(&values, &ReadAccess::Frame("cx_"), &f.reads, &[])?;
        lines.extend(lets);
        let mut t = Text::new();
        self.header(&mut t, k, f);
        t.line(&format!("fn {}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{", self.function_name(f)));
        t.indented(|t| {
            for line in &lines {
                t.line(line);
            }
            t.line(&format!("let value_ = {value};"));
            t.line(&FrameAccess::write_bytes(0, "runtime::Carried::write_pin(value_, out_)"));
            t.line("Ok(())");
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// The function `k` of the plan, which runs `PlanMode::Event` or `PlanMode::DelayedEvent`: the
    /// event pin's `CHANGED` byte, nonzero when the event's source fired and its guard holds.
    pub fn event(&self, k: usize) -> Result<String, TranspileError> {
        let Some(f) = self.plan.functions().get(k) else {
            return Err(self.unsupported(&format!("function {k} as an event")));
        };
        let body = self.event_body(k, &ReadAccess::Frame("cx_"))?;
        let mut t = Text::new();
        self.header(&mut t, k, f);
        t.line(&format!("fn {}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{", self.function_name(f)));
        t.indented(|t| {
            for line in &body.lines {
                t.line(line);
            }
            t.line(&FrameAccess::write(0, "u8::from(fired_)"));
            t.line("Ok(())");
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// What fired event function `f` (the names of the `CHANGED` reads it gates, any of them), its guard, where it was written and
    /// what it says, by the function's mode.
    fn event_source(&self, k: usize, f: &FunctionPlan) -> Result<(Vec<String>, Option<piperine_ir::ExpressionId>, piperine_ir::IrOrigin, String), TranspileError> {
        Ok(match f.mode {
            PlanMode::Event(e) => {
                let Some(event) = self.body.events().get(e as usize) else {
                    return Err(self.unsupported(&format!("event {e}")));
                };
                let (source, what) = match event.source {
                    EventSource::Changed(c) => {
                        (self.names.read_name(PlanSource::CarrierChanged(c)), format!("carrier {} changed", self.carrier_name(c)))
                    }
                    EventSource::ParamChanged(p) => {
                        let name = self.body.params().get(p as usize).map_or_else(|| format!("param{p}"), |x| x.name.clone());
                        (self.names.read_name(PlanSource::ParamChanged(p)), format!("param {name} changed"))
                    }
                    EventSource::Cross { .. } => (self.names.read_name(PlanSource::Crossed(e)), format!("its crossing fired (event {e})")),
                    // only a guarded timer has an event function: it gates the timer's own pin
                    EventSource::At(_) => (self.names.read_name(PlanSource::Timer(e)), format!("its timer fired (event {e})")),
                    // §13 rule 17: the `SETTLE` pin's `CHANGED` byte, which the engine fires in the settle phase (§15 step 4)
                    EventSource::Settle => (self.names.read_name(PlanSource::Settle), "the settle phase runs".to_string()),
                    // §13 rule 9: the element's own `CHANGED` byte, gated by the guard
                    EventSource::ElementChanged { carrier, element } => (
                        self.names.read_name(PlanSource::Element(carrier, element, aspect::DISCRETE_PIN_CHANGED)),
                        format!("element {element} of carrier {} changed", self.carrier_name(carrier)),
                    ),
                };
                (vec![source], event.guard, event.origin.clone(), what)
            }
            PlanMode::DelayedEvent(d) => {
                let Some(drive) = self.body.drives().get(d as usize) else {
                    return Err(self.unsupported(&format!("drive {d}")));
                };
                let what = format!("the undelayed value of {} changed", self.carrier_name(drive.carrier));
                (vec![self.names.read_name(PlanSource::DelayedChanged(d))], None, drive.origin.clone(), what)
            }
            PlanMode::Rearm { event, cause } => {
                let Some(at) = self.body.events().get(event as usize) else {
                    return Err(self.unsupported(&format!("event {event}")));
                };
                let what = format!("{} changed, which the time of event {event} reads", cause.name(self.body));
                // an array carrier read at a run-time index changes with any of its elements
                let changes: Vec<String> = cause.changes(self.body).into_iter().map(|read| self.names.read_name(read)).collect();
                (changes, None, at.origin.clone(), what)
            }
            _ => return Err(self.unsupported(&format!("function {k} as an event"))),
        })
    }

    /// The lines of event function `k`, its reads bound through `access`, up to the `let fired_` its write takes.
    pub(crate) fn event_body(&self, k: usize, access: &ReadAccess<'_>) -> Result<FunctionBody, TranspileError> {
        let Some(f) = self.plan.functions().get(k) else {
            return Err(self.unsupported(&format!("function {k} as an event")));
        };
        let values = ExpressionPrinter::of_drive(self.names.values.facts.clone(), self.body, self.body_names.clone()).with_reads(self.reads.clone());
        let (fired, guard, origin, what) = self.event_source(k, f)?;
        let condition = match guard {
            Some(g) => Some(values.condition(g)?),
            None => None,
        };
        let forced: Vec<PlanSource> = f.reads.iter().copied().filter(|s| fired.contains(&self.names.read_name(*s))).collect();
        let mut lines = self.binds(&values, access, &f.reads, &forced)?;
        let fired = if fired.len() > 1 { format!("({})", fired.join(" || ")) } else { fired.concat() };
        let mut t = Text::new();
        match &condition {
            Some(guard) => {
                t.comment(&format!("event of {}: it fires when {what} and its guard holds", Text::body_label(self.body.name())), &origin);
                t.line(&format!("let fired_ = {fired} && {guard};"));
            }
            None => {
                t.comment(&format!("event of {}: it fires when {what}", Text::body_label(self.body.name())), &origin);
                t.line(&format!("let fired_ = {fired};"));
            }
        }
        lines.extend(t.finish().lines().map(str::to_string));
        Ok(FunctionBody { lines })
    }
}

/// The lines of a digital function before its write: the reads it binds, then its computation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FunctionBody {
    /// The lines, in order.
    pub(crate) lines: Vec<String>,
}

#[cfg(test)]
mod tests {
    use piperine_ir::{BodyId, IrBuilder};
    use piperine_plan::{BodyPlan, PlanMode};

    use super::DigitalPrinter;
    use piperine_ir_fixtures::single_body::Alone;
    use piperine_ir_fixtures::digital::Buck;

    /// The discrete functions of a body as printed text.
    struct DiscretePrint;

    impl DiscretePrint {
        /// Every discrete function of the body `make` builds, by its name in the shape.
        fn printed(make: fn(&mut IrBuilder) -> BodyId, name: &str) -> String {
            let (ir, body) = Alone::design(make);
            let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
            let printer = DigitalPrinter::new(ir.body(body), &plan);
            let k = plan
                .shape()
                .functions
                .iter()
                .position(|f| f.name.as_str() == name)
                .unwrap_or_else(|| panic!("no function `{name}`"));
            match plan.functions()[k].mode {
                PlanMode::Drive(_) => printer.drive(k),
                _ => printer.event(k),
            }
            .unwrap_or_else(|e| panic!("{e}"))
        }
    }

    #[test]
    fn drives_and_events_print_as_discrete_functions() {
        // dpwm.msl:51 `sample = count == 0;`: `count` is read from its pin as its value; the drive
        // writes the carrier's pin bytes (`Carried::write_pin`)
        let sample = "\
// function 0 `drive:sample`: reads count; writes sample @ dpwm.msl:51:5
fn sample_drive(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let count = cx_.with_bytes(ReadPosition::at(0), <runtime::UnsignedInteger<9> as runtime::Carried>::from_pin)?;
    // drive of Dpwm.sample: the value its pin takes @ dpwm.msl:51:5
    let value_ = count == runtime::UnsignedInteger::<9>::new(0);
    cx_.with_write_bytes(WritePosition::at(0), |out_| runtime::Carried::write_pin(value_, out_))?;
    Ok(())
}";
        assert_eq!(DiscretePrint::printed(Buck::dpwm, "drive:sample"), sample);

        // ABI §7.1: the flip-flop's `rise` is `clk` changed with `clk` high, written as the
        // pin's `CHANGED` byte, nonzero when it fires (the IR's `rise()` reads `[clk.VALUE,
        // clk.CHANGED]`: `PREVIOUS` has no IR form, T32)
        let rise = "\
// function 0 `event:0`: reads clk, clk_changed_; writes event:0 @ dff.msl:2:22
fn event0(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let clk = cx_.with_bytes(ReadPosition::at(0), <bool as runtime::Carried>::from_pin)?;
    let clk_changed_ = cx_.read::<u8>(ReadPosition::at(1))? != 0;
    // event of Dff: it fires when carrier clk changed and its guard holds @ dff.msl:2:22
    let fired_ = clk_changed_ && clk;
    cx_.write(WritePosition::at(0), &u8::from(fired_))?;
    Ok(())
}";
        assert_eq!(DiscretePrint::printed(Buck::dff, "event:0"), rise);

        // dpwm.msl:10 `on clk.changed()`: no guard, so the event is the `CHANGED` byte, and
        // the clock's value is not read at all
        let tick = "\
// function 1 `event:0`: reads clk, clk_changed_; writes event:0 @ dpwm.msl:10:22
fn event0(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let clk_changed_ = cx_.read::<u8>(ReadPosition::at(1))? != 0;
    // event of Osc: it fires when carrier clk changed @ dpwm.msl:10:22
    let fired_ = clk_changed_;
    cx_.write(WritePosition::at(0), &u8::from(fired_))?;
    Ok(())
}";
        assert_eq!(DiscretePrint::printed(Buck::oscillator, "event:0"), tick);

        // power.msl:76 `hs_gate = (hs_cmd & !ls_cmd) after tpd`: an `after` moves the value to the
        // private pin `drive:hs_gate.now` (RS-12 AC 5), the drive's own function writes it, and the
        // `changed` event of that pin (its `CHANGED` byte) fires the reaction that commits it later
        let gate = "\
// function 1 `drive:hs_gate`: reads hs_cmd, ls_cmd; writes drive:hs_gate.now @ power.msl:76:5
fn hs_gate_drive(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let hs_cmd = cx_.with_bytes(ReadPosition::at(0), <bool as runtime::Carried>::from_pin)?;
    let ls_cmd = cx_.with_bytes(ReadPosition::at(1), <bool as runtime::Carried>::from_pin)?;
    // drive of GateDriver.hs_gate: the value its pin takes @ power.msl:76:5
    let value_ = hs_cmd & !ls_cmd;
    cx_.with_write_bytes(WritePosition::at(0), |out_| runtime::Carried::write_pin(value_, out_))?;
    Ok(())
}";
        assert_eq!(DiscretePrint::printed(Buck::gate_driver, "drive:hs_gate"), gate);
        let changed = "\
// function 3 `drive:hs_gate.changed`: reads hs_gate_now_, hs_gate_now_changed_; writes drive:hs_gate.changed @ power.msl:76:5
fn hs_gate_drive_changed(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let hs_gate_now_changed_ = cx_.read::<u8>(ReadPosition::at(1))? != 0;
    // event of GateDriver: it fires when the undelayed value of hs_gate changed @ power.msl:76:5
    let fired_ = hs_gate_now_changed_;
    cx_.write(WritePosition::at(0), &u8::from(fired_))?;
    Ok(())
}";
        assert_eq!(DiscretePrint::printed(Buck::gate_driver, "drive:hs_gate.changed"), changed);

        // control.msl:24 `at_target = reference == target;` over two integers
        let at_target = "\
// function 0 `drive:at_target`: reads target, reference; writes at_target @ control.msl:24:5
fn at_target_drive(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let target = cx_.with_bytes(ReadPosition::at(0), <runtime::UnsignedInteger<10> as runtime::Carried>::from_pin)?;
    let reference = cx_.with_bytes(ReadPosition::at(1), <runtime::UnsignedInteger<10> as runtime::Carried>::from_pin)?;
    // drive of RefRamp.at_target: the value its pin takes @ control.msl:24:5
    let value_ = reference == target;
    cx_.with_write_bytes(WritePosition::at(0), |out_| runtime::Carried::write_pin(value_, out_))?;
    Ok(())
}";
        assert_eq!(DiscretePrint::printed(Buck::ref_ramp, "drive:at_target"), at_target);
    }
}
