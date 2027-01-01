//! `DigitalPrinter::reaction`: a reaction of a body's shape as one Rust `fn` over `ReactionFrameLens` (design "Phase B: generated digital code"; spec ; ABI §8.5, §8.6).
//! The function binds the reads its statements use (a carrier's pin decoded into its `T`, a
//! param, a probed node as a plain `f64`), collects every commit in an
//! `runtime::Commits` and hands them to the lens only after the last statement has run. So a fault
//! halfway makes no commit, and the commits go out in the order their statements were
//! made.
//! **Statement order.** The shape's statement `i` is the `i`-th commit of a depth-first walk of
//! the reaction (operands in order, a block's statements before its value, `then` before
//! `else`, `piperine-plan`'s `Commits`); the printer numbers each commit by the order it prints
//! them, which is the same walk, and refuses the reaction when the carriers it numbered are
//! not the plan's (a transpiler defect, never a commit through the wrong statement).
//! A `finish` is told to `Commits::finish`, and the reaction returns `Commits::outcome`.
//! The reaction of a drive with an `after` commits the undelayed value its `.now`
//! pin holds to the carrier after the delay.
//! The arming reaction of an `at(t)` event (msl-digital A3) evaluates `t` and hands it to
//! `Commits::arm` with the instant's `TIME`: one `REPLACE` firing of the timer's pin, `t - now`
//! later, at the next microstep when `t` is now, never when `t` is past. One whose time reads a carrier goes to
//! `Commits::rearm` instead, which arms no time its timer fired for already and keeps the time it fires for.

use piperine_ir::{ValueAnalysisKind, ValueEnvironment, EventSource};
use piperine_plan::{ReactionMode, ReactionPlan, PlanSource, PlanTarget, StatementPlan};

use crate::TranspileError;
use crate::print::{DigitalPrinter, Text, ExpressionPrinter};

/// What printing the body of one reaction gives: the printer that numbered its reads and commits,
/// the statement lines, and where the reaction was written.
pub(crate) struct ReactionLines<'a> {
    /// The printer of the body's values, which holds the reads and commits the lines made.
    pub(crate) values: ExpressionPrinter<'a>,
    /// The statement lines, in order.
    pub(crate) lines: Vec<String>,
    /// The source position of the reaction, the drive or the event.
    pub(crate) origin: piperine_ir::IrOrigin,
}

impl<'a> DigitalPrinter<'a> {
    /// The name of the Rust function that runs reaction `plan`: `reaction<k>`, or
    /// `<carrier>_drive_after` for the reaction of a delayed drive.
    pub fn reaction_name(&self, plan: &ReactionPlan) -> String {
        match plan.mode {
            ReactionMode::Reaction(k) => format!("reaction{k}"),
            ReactionMode::Delayed(k) => format!("{}_drive_after", Text::identifier(&self.names.driven_name(k))),
            ReactionMode::Arm(k) => format!("at{k}_arm"),
        }
    }

    /// Reaction `k` of the plan as one Rust `fn` over `ReactionFrameLens`.
    pub fn reaction(&self, k: usize) -> Result<String, TranspileError> {
        let Some(plan) = self.plan.reactions().get(k) else {
            return Err(self.reaction_unsupported(&format!("reaction {k}")));
        };
        let ReactionLines { values, lines, origin } = self.reaction_lines(plan)?;
        let committed = self.committed(plan, &values);
        self.check_statements(k, plan, &committed)?;
        let forced = Self::forced_sources(plan);
        let mut binds = self.binds(&values, &crate::print::frame::ReadAccess::Frame("cx_"), &plan.reads, &forced)?;
        // `freq()` read through a function: no `FREQ` cell in a reaction, the value is 0 (§14.4.4)
        let freq = ExpressionPrinter::environment_name(ValueEnvironment::Frequency);
        if values.uses(freq) {
            binds.push(format!("let {freq} = 0.0;"));
        }
        let name = self.plan.shape().reactions.get(k).map_or("", |r| r.name.as_str());
        let mut t = Text::new();
        t.line(&self.reaction_header(k, plan, &committed));
        t.line(&format!("fn {}(cx_: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {{", self.reaction_name(plan)));
        t.indented(|t| {
            for line in &binds {
                t.line(line);
            }
            t.comment(&format!("{} of body {}: the commits are made here and flushed after the last statement", name, Text::body_label(self.body.name())), &origin);
            // a closure that makes commits holds a handle to the reaction's, which the commits are then made through
            let shared = values.records().shares();
            let mutable = !shared && (!committed.is_empty() || values.records().finishes());
            let kind = if shared { "SharedCommits" } else { "Commits" };
            t.line(&format!("let {}commits_ = runtime::{kind}::new();", if mutable { "mut " } else { "" }));
            for line in &lines {
                t.line(line);
            }
            if values.records().finishes() {
                t.line("let outcome_ = commits_.outcome();");
            }
            t.line("commits_.flush(cx_)?;");
            t.line(if values.records().finishes() { "Ok(outcome_)" } else { "Ok(ReactionOutcome::Continue)" });
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// The printer, the statement lines and the origin of the body of reaction `plan`, by its
    /// mode: a reaction's statements, a delayed drive's one commit or an arming's one `arm`.
    pub(crate) fn reaction_lines(&self, plan: &ReactionPlan) -> Result<ReactionLines<'a>, TranspileError> {
        match plan.mode {
            ReactionMode::Reaction(r) => self.body_lines(r),
            ReactionMode::Delayed(d) => self.delayed_lines(d),
            ReactionMode::Arm(e) => self.arm_lines(e),
        }
    }

    /// The lines of reaction `r` of the body: its statements, printed in order.
    fn body_lines(&self, r: u32) -> Result<ReactionLines<'a>, TranspileError> {
        let Some(reaction) = self.body.reactions().get(r as usize) else {
            return Err(self.reaction_unsupported(&format!("reaction {r}")));
        };
        let values = ExpressionPrinter::of_reaction(self.names.values.facts.clone(), self.body, r as usize, self.body_names.clone()).with_reads(self.reads.clone());
        let mut lines = Vec::with_capacity(reaction.statements.len());
        for s in &reaction.statements {
            lines.push(values.statement(*s)?);
        }
        Ok(ReactionLines { values, lines, origin: reaction.origin.clone() })
    }

    /// The one commit of the reaction of drive `d`: the undelayed value its `.now` pin holds, after
    /// the drive's delay.
    fn delayed_lines(&self, d: u32) -> Result<ReactionLines<'a>, TranspileError> {
        let Some(drive) = self.body.drives().get(d as usize) else {
            return Err(self.reaction_unsupported(&format!("drive {d}")));
        };
        let values = ExpressionPrinter::of_drive(self.names.values.facts.clone(), self.body, self.body_names.clone()).with_reads(self.reads.clone());
        let delay = match drive.after {
            Some(after) => values.expression(after)?,
            None => return Err(self.reaction_unsupported(&format!("drive {d} without an `after`"))),
        };
        // the undelayed value is read from the `.now` pin and committed as it is
        let now = self.names.read_name(PlanSource::Delayed(d));
        let held = self.body.carriers().get(drive.carrier as usize);
        let commit = match (drive.element, held) {
            (Some(element), Some(held)) => format!("commits_.commit_element(0, {element}i128, {}, {:?}, {now}, {delay});", held.count.unwrap_or(0), format!("{}.{}", self.body.name(), held.name)),
            // a drive of a resolved carrier commits the drive net's bytes: the value, then `driving` set to 1 (ABI §9.1)
            (None, Some(held)) if matches!(held.role, piperine_ir::CarrierRole::Resolved { .. }) => format!("commits_.commit_drive(0, {now}, {delay});"),
            _ => format!("commits_.commit(0, {now}, {delay});"),
        };
        Ok(ReactionLines { values, lines: vec![commit], origin: drive.origin.clone() })
    }

    /// The one `arm` of the reaction of the `at(t)` event `e`.
    fn arm_lines(&self, e: u32) -> Result<ReactionLines<'a>, TranspileError> {
        let Some(event) = self.body.events().get(e as usize) else {
            return Err(self.reaction_unsupported(&format!("event {e}")));
        };
        let EventSource::At(time) = event.source else {
            return Err(self.reaction_unsupported(&format!("event {e} as a timer")));
        };
        let values = ExpressionPrinter::of_drive(self.names.values.facts.clone(), self.body, self.body_names.clone()).with_reads(self.reads.clone());
        let at = values.expression(time)?;
        // the time is compared with the instant's own `TIME` (ABI §7.1); outside a transient nothing is armed (§16.1)
        let now = self.names.read_name(PlanSource::Time);
        let timed = self.names.read_name(PlanSource::Analysis(ValueAnalysisKind::Transient));
        // a time a carrier or a param moves is armed once for each value (§13 rule 4): the timer's own pin holds the one it fired for
        let (tick, alone) = (self.names.read_name(PlanSource::Tick), self.names.values.facts.discrete_alone());
        let line = if self.is_rearmed(e) {
            let (reached, resolution) = (self.names.read_name(PlanSource::Reached(e)), self.names.read_name(PlanSource::Resolution));
            format!("commits_.rearm({at}, runtime::TimerClock {{ alone: {alone}, tick: {tick}, now: {now}, resolution: {resolution}, reached: {reached} }}, {timed});")
        } else {
            let resolution = self.names.read_name(PlanSource::Resolution);
            format!("commits_.arm(0, {at}, runtime::TimerClock {{ alone: {alone}, tick: {tick}, now: {now}, resolution: {resolution}, reached: f64::NEG_INFINITY }}, {timed});")
        };
        Ok(ReactionLines { values, lines: vec![line], origin: event.origin.clone() })
    }

    /// Whether something re-arms the timer of `at` event `e`: its arming reaction commits the time it fires for.
    fn is_rearmed(&self, e: u32) -> bool {
        StatementPlan::arm(self.body, e).iter().any(|statement| statement.target == PlanTarget::Reached(e))
    }

    /// The statements `plan`'s reaction commits through, as the printer numbered them.
    pub(crate) fn committed(&self, plan: &ReactionPlan, values: &ExpressionPrinter<'_>) -> Vec<StatementPlan> {
        match plan.mode {
            ReactionMode::Reaction(_) => values.records().committed(),
            ReactionMode::Delayed(d) => vec![StatementPlan::of_delayed(self.body, d)],
            ReactionMode::Arm(e) => StatementPlan::arm(self.body, e),
        }
    }

    /// The statement number each commit prints with is its place in the plan, so the plan and the
    /// printer must agree on the carrier and the `LATER` bound of every statement: a difference is
    /// a transpiler defect.
    pub(crate) fn check_statements(&self, k: usize, plan: &ReactionPlan, committed: &[StatementPlan]) -> Result<(), TranspileError> {
        if committed == plan.statements {
            return Ok(());
        }
        Err(self.reaction_unsupported(&format!(
            "reaction {k} whose commits {committed:?} are not the plan's statements {:?} (a transpiler defect)",
            plan.statements
        )))
    }

    /// The sources the reaction binds whatever its statements read: a drive's `.now` pin, an
    /// arming's `TIME` and whether a transient is running, and the time its timer fired for and the tick.
    pub(crate) fn forced_sources(plan: &ReactionPlan) -> Vec<PlanSource> {
        match plan.mode {
            ReactionMode::Delayed(d) => vec![PlanSource::Delayed(d)],
            ReactionMode::Arm(e) => vec![PlanSource::Time, PlanSource::Analysis(ValueAnalysisKind::Transient), PlanSource::Reached(e), PlanSource::Resolution, PlanSource::Tick],
            ReactionMode::Reaction(_) => Vec::new(),
        }
    }

    /// The comment line above the `fn`: the reaction's head, reads and commits.
    pub(crate) fn reaction_header(&self, k: usize, plan: &ReactionPlan, committed: &[StatementPlan]) -> String {
        let shape = self.plan.shape();
        let reaction = shape.reactions.get(k);
        let name = reaction.map_or("", |r| r.name.as_str());
        let on: Vec<String> = plan
            .on
            .iter()
            .enumerate()
            .map(|(at, p)| {
                let event = reaction.and_then(|r| r.triggering_events.get(at)).and_then(|event| shape.event_pins.get(*event as usize));
                event.map_or_else(|| format!("pin {p}"), |x| x.name.as_str().to_string())
            })
            .collect();
        let reads: Vec<String> = plan.reads.iter().map(|s| self.names.read_name(*s)).collect();
        let writes: Vec<String> = committed.iter().map(|s| self.names.write_name(s.target)).collect();
        format!(
            "// reaction {k} `{name}`: on {}; reads {}; commits {} @ {}",
            on.join(", "),
            reads.join(", "),
            writes.join(", "),
            reaction.map_or("", |r| r.origin.as_str())
        )
    }

    /// The refusal of `form` as a transpiler `Unsupported`, at this body.
    fn reaction_unsupported(&self, form: &str) -> TranspileError {
        TranspileError::Unsupported { form: form.to_string(), path: format!("body {}", self.body.name()), origin: self.body.origin().clone() }
    }
}
