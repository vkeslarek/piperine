//! `SchedulePrinter` (design.md §8.3): a domain's `FusedSchedule` as tables. A run of the schedule (one kernel over
//! consecutive members of one body) is one table, one row per member: the places in the flat state of the member's
//! reads and writes (`KernelColumns`). The rows are a section of the table file (design.md §6.1); the unit reads them
//! once and walks a table with a loop the compiler inlines the kernel into, so code size follows the bodies and data
//! the instances.

use std::collections::BTreeSet;
use std::rc::Rc;

use piperine_ir::{InstanceId, Ir};
use piperine_plan::{BodyPlan, FusedDomainPlan, FusedUnitPlan, ScheduleRun};

use crate::TranspileError;
use crate::print::{PrintFacts, SectionRows, Text};
use crate::runtime::tables::TableSection;
use crate::print::fused::kernel::KernelPrinter;
use crate::print::fused::layout::{MemberPlaces, WorkLayout};
use crate::print::fused::place_index::PlaceIndex;

/// The kind of a schedule run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunKind {
    /// A definition: a function that writes a slot.
    Definition,
    /// An event head: a function that sets a fired byte.
    Event,
    /// A member reaction.
    Reaction,
}

impl RunKind {
    /// The kind of the sections of its runs in the table file.
    pub fn section(self) -> u32 {
        match self {
            RunKind::Definition => TableSection::DEFINITIONS,
            RunKind::Event => TableSection::EVENTS,
            RunKind::Reaction => TableSection::REACTIONS,
        }
    }
}

/// One run as a table: the kernel it runs and one row per member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleTable {
    /// The table's name in the unit's module.
    pub name: String,
    /// The kind of its section in the table file (`TableSection::run`).
    pub section: u32,
    /// Its position among the tables the unit reads (`runtime::UnitRows::table`), set by the unit.
    pub position: usize,
    /// The name of the kernel it runs.
    pub kernel: String,
    /// The number of columns of a row.
    pub width: usize,
    /// The column of a row that holds its write, or a reaction's statement 0.
    pub writes: usize,
    /// The rows, one per member in the run's order, one after the other: row `k` is `cells[k * width..(k + 1) * width]`.
    pub cells: Vec<u32>,
    /// The number of rows.
    pub count: usize,
    /// The ordinal of its first row among the rows of every table of its kind, in schedule order; row `k` is `first +
    /// k`. For a definition, its position in the domain's static order, which `evaluate_fault` names a definition that
    /// faulted by.
    pub first: u32,
    /// The first byte each statement of a reaction commits inside its target (`StatementPlan::range`): the same for
    /// every member, the rows being of one body. Empty when every statement commits from the first byte.
    pub offsets: Vec<u32>,
    /// The body's name and the kernel's index, for the comment.
    pub about: String,
}

impl ScheduleTable {
    /// The name of the static that holds `offsets`.
    pub fn offsets_name(&self) -> String {
        format!("{}_OFFSETS", self.name)
    }

    /// The call that starts a member reaction of this table on the row `row_`: `begin`, or `begin_within` when a
    /// statement commits a field.
    pub fn begin_text(&self) -> String {
        if self.offsets.is_empty() {
            format!("commits_.begin(&row_[{}..]);", self.writes)
        } else {
            format!("commits_.begin_within(&row_[{}..], &{});", self.writes, self.offsets_name())
        }
    }

    /// The rows, in the run's order, each `width` places.
    pub fn rows(&self) -> impl Iterator<Item = &[u32]> {
        (0..self.count).map(|k| &self.cells[k * self.width..(k + 1) * self.width])
    }

    /// The loop head over the rows of the table: `row_` each row, an array of the table's width, so the kernel inlined
    /// into the loop indexes it with no bound check, as it indexed the rows of a `static`; with `ordinals`, `of_` each
    /// row's ordinal.
    pub fn loop_text(&self, ordinals: bool) -> String {
        let rows = self.rows_text(self.position);
        if ordinals { format!("for (row_, of_) in {rows}.iter().zip({}u32..) {{", self.first) } else { format!("for row_ in {rows} {{") }
    }

    /// The rows of the table the unit reads at `position`, as arrays of this table's width (`runtime::UnitRows::read`
    /// checked the width): the run's rows, or at another position its guards, which are as wide.
    pub fn rows_text(&self, position: usize) -> String {
        format!("Self::rows_().table({position}).cells().as_chunks::<{}>().0", self.width)
    }

    /// The rows as the section of the table file the unit owns as `owner`.
    pub fn rows_of(&self, owner: u32) -> SectionRows {
        SectionRows { section: TableSection::new(owner, self.section), width: self.width as u32, cells: self.cells.clone() }
    }

    /// The comment that names the table, its rows in the table file, and the statement offsets of a reaction.
    pub fn text(&self) -> String {
        let mut t = Text::new();
        t.line(&format!("// {} ({}): {} member{}, rows of {} words @ the table file, kind {:#x}", self.about, self.name, self.count, if self.count == 1 { "" } else { "s" }, self.width, self.section));
        if !self.offsets.is_empty() {
            t.line(&format!("static {}: [u32; {}] = [{}];", self.offsets_name(), self.offsets.len(), self.offsets.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")));
        }
        let mut text = t.finish();
        text.pop();
        text
    }
}

/// Prints the tables and the kernels of one unit.
#[derive(Debug)]
pub struct SchedulePrinter<'a> {
    /// The design.
    pub ir: &'a Ir,
    /// What the printers of the design share.
    pub facts: Rc<PrintFacts<'a>>,
    /// The plan of each body, by body index.
    pub plans: &'a [Option<BodyPlan>],
    /// The domain.
    pub domain: &'a FusedDomainPlan,
    /// Its unit.
    pub unit: &'a FusedUnitPlan,
    /// Its flat state.
    pub layout: &'a WorkLayout,
    /// The places of its nets, params, members, sites and triggers, by key.
    pub places: &'a PlaceIndex,
}

impl<'a> SchedulePrinter<'a> {
    /// The plan of `member`'s body.
    fn plan(&self, member: InstanceId) -> Result<&'a BodyPlan, TranspileError> {
        let instance = self.ir.instance(member);
        self.plans.get(instance.body().id().index()).and_then(Option::as_ref).ok_or_else(|| self.unsupported(member, "a member with no plan"))
    }

    /// The places of `member`.
    fn places(&self, member: InstanceId) -> Result<MemberPlaces<'a>, TranspileError> {
        Ok(MemberPlaces { domain: self.domain, layout: self.layout, unit: self.unit, instance: self.ir.instance(member), plan: self.plan(member)?, index: self.places })
    }

    /// A form of `member` the unit does not hold, refused by name.
    fn unsupported(&self, member: InstanceId, form: &str) -> TranspileError {
        let instance = self.ir.instance(member);
        TranspileError::Unsupported { form: form.to_string(), path: format!("fused member {}", instance.path()), origin: instance.body().origin().clone() }
    }

    /// The kernel printer of the body of `run`.
    fn kernels(&self, run: &ScheduleRun) -> Result<KernelPrinter<'a>, TranspileError> {
        let member = run.rows.first().copied().ok_or_else(|| TranspileError::Unsupported { form: "a run with no member".to_string(), path: "fused unit".to_string(), origin: self.ir.top().body().origin().clone() })?;
        Ok(KernelPrinter::new(self.facts.clone(), self.ir.body(run.body), self.plan(member)?))
    }

    /// The row of `member` in a run of function `k`: its reads, then its write.
    fn function_row(&self, member: InstanceId, k: u32) -> Result<Vec<u32>, TranspileError> {
        let places = self.places(member)?;
        let function = places.plan.functions().get(k as usize).ok_or_else(|| self.unsupported(member, &format!("function {k}")))?;
        let mut row = Vec::with_capacity(function.reads.len() + 1);
        for read in &function.reads {
            row.push(places.read(*read).ok_or_else(|| self.unsupported(member, &format!("the read {read:?} of function {k} in a fused unit")))?);
        }
        row.push(places.write(k).ok_or_else(|| self.unsupported(member, &format!("the write of function {k} in a fused unit")))?);
        Ok(row)
    }

    /// The row of `member` in a run of reaction `r`: its ordinal, its trigger byte, its reads, then where each statement
    /// goes.
    fn reaction_row(&self, member: InstanceId, r: u32) -> Result<Vec<u32>, TranspileError> {
        let places = self.places(member)?;
        let reaction = places.plan.reactions().get(r as usize).ok_or_else(|| self.unsupported(member, &format!("reaction {r}")))?;
        let trigger = places.trigger(r).ok_or_else(|| self.unsupported(member, &format!("the trigger of reaction {r}")))?;
        let mut row = vec![places.ordinal(), trigger];
        for read in &reaction.reads {
            row.push(places.read(*read).ok_or_else(|| self.unsupported(member, &format!("the read {read:?} of reaction {r} in a fused unit")))?);
        }
        for s in 0..reaction.statements.len() as u32 {
            row.push(places.statement(r, s).ok_or_else(|| self.unsupported(member, &format!("statement {s} of reaction {r} in a fused unit")))?);
        }
        Ok(row)
    }

    /// The first byte each statement of the reaction `run` runs commits inside its target; empty when each commits from
    /// the first byte.
    fn statement_offsets(&self, run: &ScheduleRun) -> Result<Vec<u32>, TranspileError> {
        let Some(member) = run.rows.first() else { return Ok(Vec::new()) };
        let places = self.places(*member)?;
        let reaction = places.plan.reactions().get(run.kernel as usize).ok_or_else(|| self.unsupported(*member, &format!("reaction {}", run.kernel)))?;
        let offsets: Vec<u32> = reaction.statements.iter().map(|statement| statement.range.map_or(0, |(offset, _)| offset)).collect();
        Ok(if offsets.iter().all(|offset| *offset == 0) { Vec::new() } else { offsets })
    }

    /// The table of `run`, the `index`-th run of its `kind`, whose first row is the `first`-th row of its kind.
    pub fn table(&self, run: &ScheduleRun, kind: RunKind, index: usize, first: u32) -> Result<ScheduleTable, TranspileError> {
        let kernels = self.kernels(run)?;
        let k = run.kernel as usize;
        let (prefix, kernel, columns) = match kind {
            RunKind::Definition => ("DEFINITIONS", kernels.function_name(k)?, kernels.function_columns(k)?),
            RunKind::Event => ("EVENTS", kernels.function_name(k)?, kernels.function_columns(k)?),
            RunKind::Reaction => ("REACTIONS", kernels.reaction_name(k)?, kernels.reaction_columns(k)?),
        };
        let mut cells = Vec::with_capacity(run.rows.len() * columns.width);
        for member in &run.rows {
            let row = match kind {
                RunKind::Reaction => self.reaction_row(*member, run.kernel)?,
                RunKind::Definition | RunKind::Event => self.function_row(*member, run.kernel)?,
            };
            if row.len() != columns.width {
                return Err(self.unsupported(run.rows[0], &format!("a row of {} columns for a kernel of {}", row.len(), columns.width)));
            }
            cells.extend(row);
        }
        let about = format!("{} {} of body {}", match kind { RunKind::Reaction => "reaction", RunKind::Definition | RunKind::Event => "function" }, run.kernel, Text::body_label(self.ir.body(run.body).name()));
        let offsets = match kind {
            RunKind::Reaction => self.statement_offsets(run)?,
            RunKind::Definition | RunKind::Event => Vec::new(),
        };
        let section = TableSection::run(kind.section(), index as u32);
        Ok(ScheduleTable { name: format!("{prefix}{index}"), section, position: 0, kernel, width: columns.width, writes: columns.writes, cells, count: run.rows.len(), first, offsets, about })
    }

    /// The runs of `kind`, in schedule order.
    fn runs(&self, kind: RunKind) -> &'a [ScheduleRun] {
        let schedule = &self.domain.schedule;
        match kind {
            RunKind::Definition => &schedule.definitions,
            RunKind::Event => &schedule.events,
            RunKind::Reaction => &schedule.reactions,
        }
    }

    /// The tables of the runs of `kind`, in schedule order.
    pub fn tables(&self, kind: RunKind) -> Result<Vec<ScheduleTable>, TranspileError> {
        let mut first = 0u32;
        let mut tables = Vec::new();
        for (index, run) in self.runs(kind).iter().enumerate() {
            tables.push(self.table(run, kind, index, first)?);
            first += run.rows.len() as u32;
        }
        Ok(tables)
    }

    /// The text of every kernel the runs of `kinds` name, each once, in the order first named.
    pub fn kernel_texts(&self, kinds: &[RunKind]) -> Result<Vec<String>, TranspileError> {
        let mut seen = BTreeSet::new();
        let mut texts = Vec::new();
        for kind in kinds {
            for run in self.runs(*kind) {
                let kernels = self.kernels(run)?;
                let k = run.kernel as usize;
                let (name, text) = match kind {
                    RunKind::Reaction => (kernels.reaction_name(k)?, kernels.reaction_kernel(k)?),
                    RunKind::Definition | RunKind::Event => (kernels.function_name(k)?, kernels.function_kernel(k)?),
                };
                if seen.insert(name) {
                    texts.push(text);
                }
            }
        }
        Ok(texts)
    }
}
