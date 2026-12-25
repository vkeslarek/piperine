//! `AnalogPrinter::{stim, check}`: the two functions of a body's shape that compute plain values.
//!
//! `stim:<k>` is the slice its magnitude and phase reach, as a block generic over `RuntimeReal` run over
//! `f64` (the values the stimulus site reads): `RE = mag·cos(phase)`,
//! `IM = mag·sin(phase)`, and exactly `RE = mag`, `IM = 0` with no phase. `check:<p>` is the
//! param's `where` over the params it reads, as a generic block run over `f64` returning `bool`,
//! written as the known `BIT` `HIGH` or `LOW`.

use std::collections::BTreeSet;

use piperine_ir::{EventSource, Expression, ExpressionId, IrOrigin, Statement};
use piperine_plan::{FunctionPlan, PlanMode, PlanSource, PlanTarget};

use crate::print::frame::FrameAccess;
use crate::TranspileError;
use crate::print::{AnalogPrinter, Text, ExpressionPrinter};

/// The condition under which a `limit` or `bound_step` site runs: the
/// site's `enabled` or `when`, lowered standalone, which the site's function evaluates first.
pub(crate) struct Guard<'f> {
    /// The plan of the site's function: its reads.
    pub function: &'f FunctionPlan,
    /// The mode of that function.
    pub mode: PlanMode,
    /// The top-level statement the site is read in.
    pub statement: usize,
    /// The `bool` expression.
    pub condition: ExpressionId,
}

impl<'a> AnalogPrinter<'a> {
    /// `fn <name>_block<R: RuntimeReal>(reads) -> bool`: the condition of `guard`, a block generic over
    /// `RuntimeReal` run over `f64`. Returns the reads the block uses, with their plan indices.
    pub(crate) fn guard_block(&self, t: &mut Text, name: &str, origin: &IrOrigin, guard: &Guard<'_>) -> Result<Vec<(usize, PlanSource)>, TranspileError> {
        let slice = self.slice_of(guard.mode, &[guard.condition], guard.statement);
        let reads: Vec<(usize, PlanSource)> =
            guard.function.reads.iter().copied().enumerate().filter(|(_, s)| slice.sources.contains(s)).collect();
        t.comment(&format!("{}.analog, the condition of `{name}`", Text::body_label(self.body.name())), origin);
        t.line(&format!("fn {name}_block<R: RuntimeReal>({}) -> bool {{", self.block_params(&reads)?));
        let mut lines = self.slice_lines(guard.mode, &slice)?;
        lines.push(self.values_in(guard.mode).expression(guard.condition)?);
        t.indented(|t| {
            for line in &lines {
                t.line(line);
            }
        });
        t.line("}");
        t.line("");
        Ok(reads)
    }

    /// The site of `ac_stim` `k`: its top-level statement, its magnitude and its phase.
    fn stimulus_site(&self, k: u32) -> Option<(usize, ExpressionId, Option<ExpressionId>)> {
        let block = self.body.analog().unwrap_or(&[]);
        for (stmt, id) in block.iter().enumerate() {
            let mut exprs = self.ir.statement(*id).operands();
            while let Some(e) = exprs.pop() {
                match self.ir.expression(e) {
                    Expression::Stimulus { site, magnitude: mag, phase } if *site == k => return Some((stmt, *mag, *phase)),
                    other => ExpressionPrinter::children(self.ir, other, &mut exprs),
                }
            }
        }
        None
    }

    /// The `let` that binds each read of function `f` its blocks use from `cx_`, as `decode` does: a real, a
    /// `bool`, an integer, or a carrier's pin decoded into its value (ABI §7.2:
    /// an analog function may read discrete pins). With the prepared values come the reads they are computed again from when one
    /// holds a fault.
    pub(crate) fn bind_reads(&self, f: &FunctionPlan, reads: &[(usize, PlanSource)]) -> Result<Vec<String>, TranspileError> {
        let prepared = self.plan.prepared();
        let used: BTreeSet<usize> = reads.iter().map(|(i, _)| *i).collect();
        let recomputes = prepared.can_fault() && reads.iter().any(|(_, source)| *source == PlanSource::Prepared);
        let bound = |i: usize, source: PlanSource| used.contains(&i) || (recomputes && prepared.reads().contains(&source));
        f.reads.iter().copied().enumerate().filter(|(i, source)| bound(*i, *source)).map(|(i, source)| self.decode("cx_", i, source)).collect()
    }

    /// The parameters of a block over the reads it uses, typed as `block_type` types them: `R` for a
    /// real, `bool`, an integer, the carrier's own `T` for a carrier.
    pub(crate) fn block_params(&self, reads: &[(usize, PlanSource)]) -> Result<String, TranspileError> {
        let params: Result<Vec<String>, TranspileError> = reads.iter().map(|(_, s)| Ok(format!("{}: {}", self.read_name(*s), self.block_type(*s)?))).collect();
        Ok(params?.join(", "))
    }

    /// The comma-separated read names passed to a generated site block.
    pub(crate) fn block_arguments(&self, reads: &[(usize, PlanSource)]) -> String {
        reads.iter().map(|(_, s)| self.read_name(*s)).collect::<Vec<_>>().join(", ")
    }

    /// `<site>_stim_block` and `<site>_stim`, for function `k` of the plan, which runs
    /// `PlanMode::Stimulus`.
    pub fn stimulus(&self, k: usize) -> Result<String, TranspileError> {
        let Some((f, site_index)) = self.plan.functions().get(k).and_then(|f| match f.mode {
            PlanMode::Stimulus(s) => Some((f, s)),
            _ => None,
        }) else {
            return Err(self.unsupported(&format!("function {k} as a stimulus function")));
        };
        let Some((stmt, mag, phase)) = self.stimulus_site(site_index) else {
            return Err(self.unsupported(&format!("ac_stim site {site_index}, found in no statement")));
        };
        let site = self.body.stimuli().get(site_index as usize);
        let name = site.map_or_else(|| format!("site{site_index}"), |s| s.name.clone());
        let origin = site.map_or_else(|| self.body.origin(), |s| &s.origin);
        let exprs: Vec<ExpressionId> = [mag].into_iter().chain(phase).collect();
        let slice = self.slice_of(PlanMode::Stimulus(site_index), &exprs, stmt);
        let reads: Vec<(usize, PlanSource)> =
            f.reads.iter().copied().enumerate().filter(|(_, s)| slice.sources.contains(s)).collect();

        let mut t = Text::new();
        let returns = if phase.is_some() { "(R, R)" } else { "R" };
        t.comment(&format!("{}.analog, `ac_stim` site `{name}`: its magnitude and phase", Text::body_label(self.body.name())), origin);
        t.line(&format!("fn {name}_stim_block<R: RuntimeReal>({}) -> {returns} {{", self.block_params(&reads)?));
        let mut lines = self.slice_lines(PlanMode::Stimulus(site_index), &slice)?;
        lines.push(match phase {
            Some(p) => format!("({}, {})", self.values.expression(mag)?, self.values.expression(p)?),
            None => self.values.expression(mag)?,
        });
        t.indented(|t| {
            for l in &lines {
                t.line(l);
            }
        });
        t.line("}");
        t.line("");

        let names: Vec<String> = f.reads.iter().map(|s| self.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| self.write_name(*w)).collect();
        t.line(&format!(
            "// function {k} `stim:{site_index}`: reads {}; writes {} @ {}",
            names.join(", "),
            writes.join(", "),
            self.function_origin(k)
        ));
        t.line(&format!("fn {name}_stim(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        let mut body = self.bind_reads(f, &reads)?;
        let call = format!("Self::{name}_stim_block::<f64>({})", self.block_arguments(&reads));
        let (re, im) = if phase.is_some() {
            body.push(format!("let (mag_, phase_) = {call};"));
            body.push("// RE = mag·cos(phase), IM = mag·sin(phase)".to_string());
            ("mag_ * phase_.cos()", "mag_ * phase_.sin()")
        } else {
            body.push(format!("let mag_ = {call};"));
            body.push("// no phase: RE is the magnitude, IM is 0".to_string());
            ("mag_", "0.0")
        };
        // the strength is one write over its two cells, RE then IM
        match f.writes.as_slice() {
            [PlanTarget::StimulusReal(_), PlanTarget::StimulusImaginary(_)] => body.push(FrameAccess::write(0, &format!("[{re}, {im}]"))),
            other => return Err(self.unsupported(&format!("the writes {other:?} of stimulus {name}"))),
        }
        body.push("Ok(())".to_string());
        t.indented(|t| {
            for l in &body {
                t.line(l);
            }
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// `ttol<e>_block` and `ttol<e>` (or `etol`), for function `k` of the plan, which runs
    /// `PlanMode::Ttol` or `PlanMode::Etol`: the tolerance of `cross` event `e`, a block generic over
    /// `RuntimeReal` run over `f64`, written to the tolerance pin.
    pub fn tolerance(&self, k: usize) -> Result<String, TranspileError> {
        let Some((f, name, e)) = self.plan.functions().get(k).and_then(|f| match f.mode {
            PlanMode::Ttol(e) => Some((f, "ttol", e)),
            PlanMode::Etol(e) => Some((f, "etol", e)),
            _ => None,
        }) else {
            return Err(self.unsupported(&format!("function {k} as a tolerance function")));
        };
        let event = self.body.events().get(e as usize);
        let value = event.and_then(|ev| match ev.source {
            EventSource::Cross { ttol, etol, .. } => if name == "ttol" { ttol } else { etol },
            _ => None,
        });
        let (Some(event), Some(value)) = (event, value) else {
            return Err(self.unsupported(&format!("cross event {e}, which has no {name}")));
        };
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().collect();
        let mut t = Text::new();
        t.comment(&format!("{}.cross {e}: its {name}", Text::body_label(self.body.name())), &event.origin);
        t.line(&format!("fn {name}{e}_block<R: RuntimeReal>({}) -> R {{", self.block_params(&reads)?));
        // the locals it binds are the drives' (`Body::drive_locals`)
        let value = self.site_values(self.body.drive_locals()).expression(value)?;
        t.indented(|t| t.line(&value));
        t.line("}");
        t.line("");
        let names: Vec<String> = f.reads.iter().map(|s| self.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| self.write_name(*w)).collect();
        t.line(&format!(
            "// function {k} `{name}:{e}`: reads {}; writes {} @ {}",
            names.join(", "),
            writes.join(", "),
            self.function_origin(k)
        ));
        t.line(&format!("fn {name}{e}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        let mut body = self.bind_reads(f, &reads)?;
        body.push(format!("let value_ = Self::{name}{e}_block::<f64>({});", self.block_arguments(&reads)));
        for (j, w) in f.writes.iter().enumerate() {
            match w {
                PlanTarget::Ttol(_) | PlanTarget::Etol(_) => body.push(FrameAccess::write(j, "value_")),
                other => return Err(self.unsupported(&format!("the write {other:?} of the {name} of event {e}"))),
            }
        }
        body.push("Ok(())".to_string());
        t.indented(|t| {
            for l in &body {
                t.line(l);
            }
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// The top-level statement of `bound_step` site `k` of the `analog` block, and its value.
    fn cap_site(&self, k: u32) -> Option<(usize, ExpressionId, Option<ExpressionId>)> {
        let block = self.body.analog().unwrap_or(&[]);
        block.iter().enumerate().find_map(|(stmt, id)| match self.ir.statement(*id) {
            Statement::BoundStep { site, value, when } if *site == k => Some((stmt, *value, *when)),
            _ => None,
        })
    }

    /// `cap<k>_block` and `cap<k>`, for function `k` of the plan, which runs `PlanMode::Cap`: the
    /// step `bound_step` site `s` asks for, the slice its value reaches as a block generic over
    /// `RuntimeReal` run over `f64`, written to the `CAP` watch.
    pub fn cap(&self, k: usize) -> Result<String, TranspileError> {
        let Some((f, site)) = self.plan.functions().get(k).and_then(|f| match f.mode {
            PlanMode::Cap(s) => Some((f, s)),
            _ => None,
        }) else {
            return Err(self.unsupported(&format!("function {k} as a step-cap function")));
        };
        let Some((stmt, value, when)) = self.cap_site(site) else {
            return Err(self.unsupported(&format!("bound_step site {site}, found in no top-level statement")));
        };
        let origin = self.ir.expression_origin(value);
        let slice = self.slice_of(PlanMode::Cap(site), &[value], stmt);
        let reads: Vec<(usize, PlanSource)> =
            f.reads.iter().copied().enumerate().filter(|(_, s)| slice.sources.contains(s)).collect();

        let mut t = Text::new();
        t.comment(&format!("{}.analog, `bound_step` site {site}: its value", Text::body_label(self.body.name())), origin);
        t.line(&format!("fn cap{site}_block<R: RuntimeReal>({}) -> R {{", self.block_params(&reads)?));
        let mut lines = self.slice_lines(PlanMode::Cap(site), &slice)?;
        lines.push(self.values.expression(value)?);
        t.indented(|t| {
            for l in &lines {
                t.line(l);
            }
        });
        t.line("}");
        t.line("");
        // `when`: the block that says whether the step is asked for at this solution
        let guard = when.map(|condition| Guard { function: f, mode: PlanMode::Cap(site), statement: stmt, condition });
        let when_reads = match &guard {
            Some(guard) => self.guard_block(&mut t, &format!("cap{site}_when"), origin, guard)?,
            None => Vec::new(),
        };
        let names: Vec<String> = f.reads.iter().map(|s| self.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| self.write_name(*w)).collect();
        t.line(&format!(
            "// function {k} `cap:{site}`: reads {}; writes {} @ {}",
            names.join(", "),
            writes.join(", "),
            self.function_origin(k)
        ));
        t.line(&format!("fn cap{site}(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        // every read either block uses, in the plan's order
        let mut bound: Vec<(usize, PlanSource)> = reads.iter().chain(&when_reads).copied().collect();
        bound.sort_by_key(|(i, _)| *i);
        bound.dedup_by_key(|(i, _)| *i);
        let mut body = self.bind_reads(f, &bound)?;
        let call = format!("Self::cap{site}_block::<f64>({})", self.block_arguments(&reads));
        if guard.is_some() {
            body.push("// §14.10.2: a `bound_step` not executed at this solution caps nothing: +∞ (ABI §7.1, the `STEP_BOUND` aspect)".to_string());
            body.push(format!(
                "let executed_ = Self::cap{site}_when_block::<f64>({});",
                self.block_arguments(&when_reads)
            ));
            body.push(format!("let value_ = if executed_ {{ {call} }} else {{ f64::INFINITY }};"));
            body.push("if executed_ {".to_string());
            body.push(self.step_check(origin));
            body.push("}".to_string());
        } else {
            body.push(format!("let value_ = {call};"));
            body.push(self.step_check(origin));
        }
        for (j, w) in f.writes.iter().enumerate() {
            match w {
                PlanTarget::Cap(_) => body.push(FrameAccess::write(j, "value_")),
                other => return Err(self.unsupported(&format!("the write {other:?} of the cap of site {site}"))),
            }
        }
        body.push("Ok(())".to_string());
        t.indented(|t| {
            for l in &body {
                t.line(l);
            }
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// The line that faults `E0509` when an executed `bound_step` at `origin` asks for a step that
    /// is not finite and positive (§14.10.2 rule 5 and its Resolution). `+∞` written by the
    /// author is such a step; the `+∞` the cap function writes for a call not executed never
    /// reaches this check, it is only the solver's encoding of "no cap" (ABI §7.1, the `STEP_BOUND` aspect).
    fn step_check(&self, origin: &IrOrigin) -> String {
        let at = format!("{}:{}:{}", origin.file, origin.line, origin.column);
        format!(
            "if !(value_.is_finite() && value_ > 0.0) {{ return Err(Fault::new(509, format!(\"E0509: `bound_step` at {{}}: the step {{}} is not finite and positive\", {at:?}, value_))); }}"
        )
    }

    /// `<param>_check_block` and `<param>_check`, for function `k` of the plan, which runs
    /// `PlanMode::Check`.
    pub fn check(&self, k: usize) -> Result<String, TranspileError> {
        let Some((f, p)) = self.plan.functions().get(k).and_then(|f| match f.mode {
            PlanMode::Check(p) => Some((f, p)),
            _ => None,
        }) else {
            return Err(self.unsupported(&format!("function {k} as a check function")));
        };
        let Some((param, condition)) = self.body.params().get(p as usize).and_then(|x| x.check.map(|c| (x, c))) else {
            return Err(self.unsupported(&format!("param {p}, which has no `where`")));
        };
        let name = &param.name;
        let reads: Vec<(usize, PlanSource)> = f.reads.iter().copied().enumerate().collect();
        let mut t = Text::new();
        t.comment(&format!("{}.{name}: its `where`", Text::body_label(self.body.name())), &param.origin);
        t.line(&format!("fn {name}_check_block<R: RuntimeReal>({}) -> bool {{", self.block_params(&reads)?));
        let condition = self.values_in(f.mode).expression(condition)?;
        t.indented(|t| t.line(&condition));
        t.line("}");
        t.line("");
        let names: Vec<String> = f.reads.iter().map(|s| self.read_name(*s)).collect();
        let writes: Vec<String> = f.writes.iter().map(|w| self.write_name(*w)).collect();
        t.line(&format!(
            "// function {k} `{}`: reads {}; writes {} @ {}",
            param.check_name(),
            names.join(", "),
            writes.join(", "),
            self.function_origin(k)
        ));
        t.line(&format!("fn {name}_check(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        let mut body = self.bind_reads(f, &reads)?;
        body.push(format!("let ok_ = Self::{name}_check_block::<f64>({});", self.block_arguments(&reads)));
        for (j, w) in f.writes.iter().enumerate() {
            match w {
                PlanTarget::Check(_) => body.push(FrameAccess::write(j, "if ok_ { HIGH } else { LOW }")),
                other => return Err(self.unsupported(&format!("the write {other:?} of the check of {name}"))),
            }
        }
        body.push("Ok(())".to_string());
        t.indented(|t| {
            for l in &body {
                t.line(l);
            }
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use piperine_ir::{
        Addend, BodyId, BodyNode, BodySpec, Branch, BranchKind, Ir, IrBuilder, NodeRole, Operator, IrOrigin, BodyParam,
        QuantityRole, AnalogSite, Statement, Terminal, ValueType,
    };
    use piperine_plan::{BodyPlan, PlanMode};

    use piperine_ir_fixtures::devices::{Devices, ExpressionBuilder};
    use crate::print::AnalogPrinter;

    /// The text of the function of a body whose mode is picked.
    struct SitePrint;

    impl SitePrint {
        /// The text of the function of `body` whose mode `pick` selects.
        fn printed(ir: &Ir, body: BodyId, pick: impl Fn(PlanMode) -> bool) -> String {
            let plan = BodyPlan::build(ir.body(body)).expect("the body plans");
            let k = plan.functions().iter().position(|f| pick(f.mode)).expect("the function");
            let printer = AnalogPrinter::new(ir.body(body), &plan);
            match plan.functions()[k].mode {
                PlanMode::Stimulus(_) => printer.stimulus(k),
                _ => printer.check(k),
            }
            .unwrap_or_else(|e| panic!("{e}"))
        }
    }

    /// The `Ac` body whose `ac_stim` site the tests print.
    struct AcStimBody;

    impl AcStimBody {
        /// `Ac(p, n) { mag: f64 = 1.0; phase: f64 = 0.0; }` with `i(p, n) +> ac_stim(mag, phase)`.
        fn phased() -> (Ir, BodyId) {
            let mut b = IrBuilder::new();
            let el = Devices::electrical(&mut b);
            let mut e = ExpressionBuilder::new(&mut b, "ac.msl", 4, 20);
            let mag = e.param(0);
            let phase = e.param(1);
            let stim = e.stimulus(0, mag, Some(phase));
            let contribute = b.statement(Statement::Contribute {
                branch: 0,
                quantity: QuantityRole::Flow,
                addends: vec![Addend { operator: Operator::Direct, negated: false, value: stim }],
            });
            let at = |line: u32| IrOrigin { file: "ac.msl".into(), line, column: 1 };
            let real = |name: &str, v: f64, line| BodyParam {
                name: name.into(),
                value_type: ValueType::F64,
                default: Some(piperine_ir::TypeConstant::Real(piperine_ir::IrReal::new(v))),
                check: None,
                check_label: None,
                structural: false,
                origin: at(line),
            };
            let port = |name: &str| BodyNode { name: name.into(), nature: el, role: NodeRole::Port, initial_value: None, origin: at(1) };
            let body = b.body(BodySpec {
                name: "Ac".into(),
                origin: at(1),
                params: vec![real("mag", 1.0, 2), real("phase", 0.0, 3)],
                nodes: vec![port("p"), port("n")],
                branches: vec![Branch { plus: Terminal::Node(0), minus: Terminal::Node(1), kind: BranchKind::Flow }],
                limits: vec![],
                stimuli: vec![AnalogSite { name: "s".into(), origin: at(4), enabled: None }],
                locals: vec![],
                analog: Some(vec![contribute]),
                children: vec![],
            });
            let top = Devices::alone(&mut b, body, "A", 1, vec![1.0, 0.0]);
            (b.finish(top), body)
        }
    }

    #[test]
    fn stimulus_and_check_print_plain_values() {
        let mut b = IrBuilder::new();
        let r = Devices::resistor(&mut b);
        let v = Devices::voltage_source(&mut b);
        let d = Devices::diode(&mut b);
        let top = Devices::alone(&mut b, r, "R", 1, vec![1000.0]);
        let ir = b.finish(top);

        // devices.msl:21: `ac_stim(ac)` reads the param `ac` (pin 1, the function's read 0) and
        // has no phase: RE is the magnitude, IM is 0
        let vsource = "\
// Vsource.analog, `ac_stim` site `ac`: its magnitude and phase @ devices.msl:21:62
fn ac_stim_block<R: RuntimeReal>(ac: R) -> R {
    ac
}

// function 0 `stim:0`: reads ac; writes ac.RE, ac.IM @ devices.msl:21:62
fn ac_stim(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let ac = cx_.read::<f64>(ReadPosition::at(0))?;
    let mag_ = Self::ac_stim_block::<f64>(ac);
    // no phase: RE is the magnitude, IM is 0
    cx_.write(WritePosition::at(0), &[mag_, 0.0])?;
    Ok(())
}";
        assert_eq!(SitePrint::printed(&ir, v, |m| matches!(m, PlanMode::Stimulus(_))), vsource);

        // a stimulus with a phase: RE = mag·cos(phase), IM = mag·sin(phase)
        let (ac, body) = AcStimBody::phased();
        let text = SitePrint::printed(&ac, body, |m| matches!(m, PlanMode::Stimulus(_)));
        assert!(text.contains("fn s_stim_block<R: RuntimeReal>(mag: R, phase: R) -> (R, R) {\n    (mag, phase)\n}"), "{text}");
        assert!(text.contains("let (mag_, phase_) = Self::s_stim_block::<f64>(mag, phase);"), "{text}");
        assert!(text.contains("cx_.write(WritePosition::at(0), &[mag_ * phase_.cos(), mag_ * phase_.sin()])?;"), "{text}");

        // devices.msl:6: `r: f64 where r > 0.0`, read as the function's read 0, written as a BIT
        let resistor = "\
// Resistor.r: its `where` @ devices.msl:6:5
fn r_check_block<R: RuntimeReal>(r: R) -> bool {
    r.value() > 0.0
}

// function 1 `check:r`: reads r; writes check:r @ devices.msl:6:5
fn r_check(cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {
    let r = cx_.read::<f64>(ReadPosition::at(0))?;
    let ok_ = Self::r_check_block::<f64>(r);
    cx_.write(WritePosition::at(0), &(if ok_ { HIGH } else { LOW }))?;
    Ok(())
}";
        assert_eq!(SitePrint::printed(&ir, r, |m| matches!(m, PlanMode::Check(_))), resistor);

        // devices.msl:34: `cj0: f64 = 0.0 where cj0 >= 0.0`, the diode's third check
        let cj0 = SitePrint::printed(&ir, d, |m| m == PlanMode::Check(2));
        assert!(cj0.contains("fn cj0_check_block<R: RuntimeReal>(cj0: R) -> bool {\n    cj0.value() >= 0.0\n}"), "{cj0}");
        assert!(cj0.starts_with("// Diode.cj0: its `where` @ devices.msl:34:5\n"), "{cj0}");
        assert!(cj0.contains("// function 4 `check:cj0`: reads cj0; writes check:cj0 @ devices.msl:34:5"), "{cj0}");
    }
}
