//! `KernelPrinter` (design.md §8.3): the code of one member body as kernels over the flat state of a fused unit. A
//! kernel is the body's own definition, event head or reaction, printed by the same `ExpressionPrinter` as the body's
//! function, with every read bound through `SlotAccess` (the bytes of `work_` at the offset its row `row_` names) in
//! place of the frame. One kernel serves every member of its body: the member is its row.
//!
//! **Columns.** A definition's and an event head's row holds one column per read of the function, in the plan's read
//! order, then the place of its one write (the definition's slot, the event's fired byte). A reaction's row holds the
//! member's ordinal, its trigger byte, one column per read of the reaction, then one column per statement of the
//! reaction: where its commit goes (`KernelColumns`).
//!
//! A form the kernels do not print (a read the flat state does not hold) is `TranspileError::Unsupported`, the fusion
//! plan's `FusionExclusion::UnprintedForm` for every instance of the body.

use std::rc::Rc;

use piperine_ir::{Body, ValueEnvironment};
use piperine_plan::{BodyPlan, FunctionPlan, PlanMode, PlanTarget, ReactionMode, ReactionPlan};

use crate::TranspileError;
use crate::print::frame::{ReadAccess, SlotAccess};
use crate::print::{DigitalPrinter, ExpressionPrinter, LibraryPrinter, PrintFacts, Text};

/// Where each part of a kernel's row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KernelColumns {
    /// The column of read 0.
    pub reads: usize,
    /// The column of the write of a definition or an event head, or of statement 0 of a reaction.
    pub writes: usize,
    /// The number of columns.
    pub width: usize,
}

impl KernelColumns {
    /// The column of a reaction row that holds the member's ordinal.
    pub const ORDINAL: usize = 0;
    /// The column of a reaction row that holds the member reaction's trigger byte.
    pub const TRIGGER: usize = 1;

    /// The columns of a function of `reads` reads and one write.
    pub fn function(reads: usize) -> KernelColumns {
        KernelColumns { reads: 0, writes: reads, width: reads + 1 }
    }

    /// The columns of a reaction of `reads` reads and `statements` statements.
    pub fn reaction(reads: usize, statements: usize) -> KernelColumns {
        let first = Self::TRIGGER + 1;
        KernelColumns { reads: first, writes: first + reads, width: first + reads + statements }
    }
}

/// Prints the kernels of one member body.
#[derive(Debug)]
pub struct KernelPrinter<'a> {
    /// The printer of the body's own digital code, whose expressions and binds the kernels share.
    pub(crate) digital: DigitalPrinter<'a>,
}

impl<'a> KernelPrinter<'a> {
    /// The printer of the kernels of `body`, planned as `plan`.
    pub fn new(facts: Rc<PrintFacts<'a>>, body: Body<'a>, plan: &'a BodyPlan) -> KernelPrinter<'a> {
        KernelPrinter { digital: DigitalPrinter::sharing(facts, body, plan) }
    }

    /// The name of the kernel of function `k` of the body: the body's module name and index, then the function's own
    /// name.
    pub fn function_name(&self, k: usize) -> Result<String, TranspileError> {
        let f = self.function(k)?;
        Ok(self.kernel_name(&self.digital.function_name(f)))
    }

    /// The name of the kernel the body's own code names `own`: two bodies never share one, nor a kernel a body's name.
    fn kernel_name(&self, own: &str) -> String {
        let body = self.digital.body;
        Text::generated(&format!("{}{}_{own}", LibraryPrinter::snake(body.name()), body.id().index()))
    }

    /// The columns of the row of function `k`.
    pub fn function_columns(&self, k: usize) -> Result<KernelColumns, TranspileError> {
        Ok(KernelColumns::function(self.function(k)?.reads.len()))
    }

    /// Function `k` of the plan, refused when it is out of range.
    fn function(&self, k: usize) -> Result<&'a FunctionPlan, TranspileError> {
        self.digital.plan.functions().get(k).ok_or_else(|| self.digital.unsupported(&format!("function {k} as a kernel")))
    }

    /// The kernel of function `k`, a definition (`PlanMode::Drive` with no `after`) or an event head (`PlanMode::Event`):
    /// it reads its reads from `work_` through its row and writes its one write there.
    pub fn function_kernel(&self, k: usize) -> Result<String, TranspileError> {
        let f = self.function(k)?;
        let access = ReadAccess::Slots(SlotAccess { base: 0 });
        let columns = KernelColumns::function(f.reads.len());
        let (body, write) = match f.mode {
            PlanMode::Drive(d) if self.digital.body.drives().get(d as usize).is_some_and(|drive| drive.after.is_none() && drive.element.is_none()) => {
                (self.digital.drive_body(k, &access)?, SlotAccess::write_pin(columns.writes, "value_"))
            }
            PlanMode::Event(_) => (self.digital.event_body(k, &access)?, SlotAccess::write_byte(columns.writes, "u8::from(fired_)")),
            _ => return Err(self.digital.unsupported(&format!("function {k} `{}` as a kernel", self.digital.function_name(f)))),
        };
        let mut t = Text::new();
        self.digital.header(&mut t, k, f);
        t.line("#[inline]");
        t.line(&format!("fn {}(work_: &mut [u8], row_: &[u32]) -> Result<(), Fault> {{", self.function_name(k)?));
        t.indented(|t| {
            for line in &body.lines {
                t.line(line);
            }
            t.line(&write);
            t.line("Ok(())");
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }

    /// Reaction `k` of the plan, refused when it is out of range.
    fn reaction(&self, k: usize) -> Result<&'a ReactionPlan, TranspileError> {
        self.digital.plan.reactions().get(k).ok_or_else(|| self.digital.unsupported(&format!("reaction {k} as a kernel")))
    }

    /// The name of the kernel of reaction `k` of the body.
    pub fn reaction_name(&self, k: usize) -> Result<String, TranspileError> {
        Ok(self.kernel_name(&self.digital.reaction_name(self.reaction(k)?)))
    }

    /// The columns of the row of reaction `k`.
    pub fn reaction_columns(&self, k: usize) -> Result<KernelColumns, TranspileError> {
        let plan = self.reaction(k)?;
        Ok(KernelColumns::reaction(plan.reads.len(), plan.statements.len()))
    }

    /// The kernel of reaction `k` (a reaction of the body, `ReactionMode::Reaction`): it reads the snapshot in `work_`
    /// through its row and hands each commit to `commits_` with its member statement, to be applied after every
    /// triggered reaction of the pass ran (two-phase, design.md §8.3). A commit `after 0` is the plain commit of the
    /// next microstep; a statement that is not a commit to a carrier or a record is refused.
    pub fn reaction_kernel(&self, k: usize) -> Result<String, TranspileError> {
        let plan = self.reaction(k)?;
        if !matches!(plan.mode, ReactionMode::Reaction(_)) {
            return Err(self.digital.unsupported(&format!("reaction {k} `{}` as a kernel", self.digital.reaction_name(plan))));
        }
        if let Some(statement) = plan.statements.iter().find(|s| !matches!(s.target, PlanTarget::Carrier(_) | PlanTarget::Record(_)) || s.min_after.is_some_and(|after| after != 0.0) || s.replace) {
            return Err(self.digital.unsupported(&format!("reaction {k} with the statement {statement:?} as a kernel")));
        }
        let lines = self.digital.reaction_lines(plan)?;
        let committed = self.digital.committed(plan, &lines.values);
        self.digital.check_statements(k, plan, &committed)?;
        let columns = KernelColumns::reaction(plan.reads.len(), plan.statements.len());
        let access = ReadAccess::Slots(SlotAccess { base: columns.reads });
        let mut binds = self.digital.binds(&lines.values, &access, &plan.reads, &DigitalPrinter::forced_sources(plan))?;
        // `freq()` read through a function: no `FREQ` cell in a reaction, the value is 0 (§14.4.4)
        let freq = ExpressionPrinter::environment_name(ValueEnvironment::Frequency);
        if lines.values.uses(freq) {
            binds.push(format!("let {freq} = 0.0;"));
        }
        let statements = lines.lines.join("\n");
        if ["commits_.commit_element", "commits_.commit_drive", "commits_.arm", "commits_.rearm"].iter().any(|form| statements.contains(form)) {
            return Err(self.digital.unsupported(&format!("reaction {k} with an element, drive or timer commit as a kernel")));
        }
        let reads = binds.iter().any(|line| line.contains("work_"));
        let (work, row) = if reads { ("work_", "row_") } else { ("_work", "_row") };
        let shared = statements.contains(ExpressionPrinter::SHARE_COMMITS);
        let commits = if shared { "member_commits_" } else if statements.contains("commits_") { "commits_" } else { "_commits" };
        let mut t = Text::new();
        t.line(&self.digital.reaction_header(k, plan, &committed));
        t.line("#[inline]");
        t.line(&format!("fn {}({work}: &[u8], {row}: &[u32], {commits}: &mut runtime::MemberCommits) -> Result<(), Fault> {{", self.reaction_name(k)?));
        t.indented(|t| {
            for line in &binds {
                t.line(line);
            }
            if shared {
                // a closure of the reaction makes commits: they are made in a handle the closure shares and kept for the member at the end
                t.line("let commits_ = runtime::SharedCommits::new();");
            }
            let name = self.digital.plan.shape().reactions.get(k).map_or("", |r| r.name.as_str());
            t.comment(&format!("{name} of body {}: a kernel, its commits applied after every triggered member ran", Text::body_label(self.digital.body.name())), &lines.origin);
            for line in &lines.lines {
                t.line(line);
            }
            t.line(if shared { "member_commits_.absorb(&commits_)" } else { "Ok(())" });
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        Ok(text)
    }
}
