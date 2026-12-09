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

use piperine_ir::Body;
use piperine_plan::{BodyPlan, FunctionPlan, PlanMode};

use crate::TranspileError;
use crate::print::frame::{ReadAccess, SlotAccess};
use crate::print::{DigitalPrinter, LibraryPrinter, Text};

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
    pub fn new(body: Body<'a>, plan: &'a BodyPlan) -> KernelPrinter<'a> {
        KernelPrinter { digital: DigitalPrinter::new(body, plan) }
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

}
