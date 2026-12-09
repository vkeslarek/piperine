//! `FusedUnitPrinter` (design.md §8.3): a fused domain as one module of the library, one device under the ABI. The
//! module holds the kernels of its member bodies, each once; the tables of its schedule (`SchedulePrinter`); the
//! places of its frames' cells in the flat state; and the unit's `DeviceImplementation`:
//!
//! - `evaluate` loads its frame, runs the definitions in their static order (each writes its slot of `derived`, or its
//!   boundary output), and stores `derived` and the outputs the definitions drive;
//! - `events` loads its frame, marks each block's initial write and each slot's `changed` byte, runs the event heads
//!   (each sets its fired byte), sets one trigger byte per member reaction and fires `trigger` when one is set;
//! - `react` loads its frame, finds the triggered members as `events` does, and runs one pass (two-phase, design.md
//!   §8.3): each triggered member reaction on the snapshot, its commits kept, then applied to `next` in the engine's
//!   order; the pass's group (`registers` or the zero-length marker, then the boundary commits and the records) goes to
//!   the frame. A member that faults names itself through the `fault` statement (`runtime::FusedGuard`). In a closed
//!   domain (design.md §8.4) the passes go on in the same call, each over what the engine would hold at its microstep,
//!   one group each, until no member is triggered, a pass faults or finishes (dropped whole, to run again at its own
//!   microstep), or the passes reach `pass_limit`.
//!
//! The flat state is scratch the unit keeps only to spare an allocation: every call loads what it reads from its own
//! frame.

use std::collections::BTreeSet;

use piperine_abi::raw::{RawFunction, RawShape};
use piperine_ir::Ir;
use piperine_plan::{BodyPlan, FusedDomainPlan, FusedSites, FusedUnitPlan, SlotWriter};

use crate::TranspileError;
use crate::print::fused::layout::{BlockRegion, WorkLayout};
use crate::print::fused::schedule::{RunKind, ScheduleTable, SchedulePrinter};
use crate::print::{ShapePrinter, Text};

/// The text of one unit's module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedModule {
    /// The module's Rust name.
    pub module: String,
    /// The name the library gives its device type.
    pub name: String,
    /// The module's text.
    pub text: String,
}

/// Prints one fused unit.
#[derive(Debug)]
pub struct FusedUnitPrinter<'a> {
    /// The domain's index in the fusion plan.
    pub index: usize,
    /// The tables and the kernels.
    pub schedule: SchedulePrinter<'a>,
}

impl<'a> FusedUnitPrinter<'a> {
    /// The name of the struct of every unit, in its own module.
    pub const STRUCT: &'static str = "FusedUnit";

    /// The name the library gives the device type of unit `index`: no MSL name holds a `:`.
    pub fn device_name(index: usize) -> String {
        format!("fused:{index}")
    }

    /// The Rust name of the module of unit `index`.
    pub fn module_name(index: usize) -> String {
        Text::generated(&format!("fused{index}"))
    }

    /// The printer of unit `index` of `domain`, whose shape is `unit` and flat state `layout`, in the design `ir` planned
    /// as `plans`.
    pub fn new(ir: &'a Ir, plans: &'a [Option<BodyPlan>], (index, domain): (usize, &'a FusedDomainPlan), unit: &'a FusedUnitPlan, layout: &'a WorkLayout) -> FusedUnitPrinter<'a> {
        FusedUnitPrinter { index, schedule: SchedulePrinter { ir, plans, domain, unit, layout } }
    }

    /// The raw shape of the unit.
    fn shape(&self) -> &RawShape<'_> {
        self.schedule.unit.shape.raw()
    }

    /// The unit's function named `name`, with its index.
    fn function(&self, name: &str) -> Option<(usize, RawFunction<'_>)> {
        self.shape().functions.iter().enumerate().find(|(_, f)| f.name.as_str() == name).map(|(k, f)| (k, *f))
    }

    /// A form the unit does not print, refused by name.
    fn unsupported(&self, form: &str) -> TranspileError {
        TranspileError::Unsupported { form: form.to_string(), path: format!("fused unit {}", self.index), origin: self.schedule.ir.top().body().origin().clone() }
    }

    /// The places of the cells function `function` reads, as a `static` named `name`.
    fn read_places(&self, name: &str, function: &RawFunction<'_>) -> Result<String, TranspileError> {
        let layout = self.schedule.layout;
        let mut places = Vec::new();
        for read in function.reads.iter() {
            places.push(layout.frame_read(self.schedule.unit, read).ok_or_else(|| self.unsupported(&format!("a read of aspect {} of entry {}", read.aspect, read.index)))?);
        }
        Ok(Self::places_text(name, &places))
    }

    /// The places of the cells `evaluate` writes: `derived`, then each output a definition drives.
    fn write_places(&self) -> Vec<u32> {
        let layout = self.schedule.layout;
        let pins = &self.schedule.unit.pins;
        let mut places: Vec<u32> = pins.derived.map(|_| layout.derived.value).into_iter().collect();
        places.extend(pins.outputs.iter().zip(&layout.outputs).filter(|((_, writer), _)| *writer == SlotWriter::Definition).map(|(_, edge)| edge.value));
        places
    }

    /// `places` as a `static` array named `name`.
    fn places_text(name: &str, places: &[u32]) -> String {
        format!("static {name}: [u32; {}] = [{}];", places.len(), places.iter().map(u32::to_string).collect::<Vec<_>>().join(", "))
    }

    /// The blocks whose initial write `events` marks: `registers` and `derived`, each the unit has.
    fn blocks_text(&self) -> String {
        let layout = self.schedule.layout;
        let pins = &self.schedule.unit.pins;
        let place = |region: &BlockRegion| format!("runtime::BlockPlace {{ value: {}, previous: {}, length: {}, flags: {} }}", region.value, region.previous, region.length, region.flags);
        let blocks: Vec<String> = pins.registers.map(|_| place(&layout.registers)).into_iter().chain(pins.derived.map(|_| place(&layout.derived))).collect();
        Self::array_text("BLOCKS", "runtime::BlockPlace", &blocks)
    }

    /// The `changed` byte of each internal net a member reads the `CHANGED` of, and what it is computed from.
    fn changes_text(&self) -> Result<String, TranspileError> {
        let layout = self.schedule.layout;
        let state = &self.schedule.domain.state;
        let mut changes = Vec::new();
        for byte in &state.changed {
            let (region, slot, initial) = match (state.registers.iter().find(|s| s.net == byte.about), state.derived.iter().find(|s| s.net == byte.about)) {
                (Some(slot), _) => (&layout.registers, slot, slot.initial.is_some()),
                (None, Some(slot)) => (&layout.derived, slot, true),
                (None, None) => return Err(self.unsupported("a `changed` byte of a net with no slot")),
            };
            changes.push(format!(
                "runtime::ChangePlace {{ changed: {}, value: {}, previous: {}, length: {}, flags: {}, initial: {initial} }}",
                layout.derived.value + byte.offset,
                region.value + slot.offset,
                region.previous + slot.offset,
                slot.length,
                region.flags
            ));
        }
        Ok(Self::array_text("CHANGES", "runtime::ChangePlace", &changes))
    }

    /// The trigger byte of each member reaction and the fired bytes of the event heads of its `on`.
    fn triggers_text(&self) -> Result<String, TranspileError> {
        let schedule = &self.schedule;
        let mut triggers = Vec::new();
        for byte in &schedule.domain.state.triggers {
            let instance = schedule.ir.instance(byte.about.instance);
            let plan = schedule.plans.get(instance.body().id().index()).and_then(Option::as_ref).ok_or_else(|| self.unsupported("a member with no plan"))?;
            let places = crate::print::fused::layout::MemberPlaces { domain: schedule.domain, layout: schedule.layout, unit: schedule.unit, instance, plan };
            let fired = places.on(byte.about.reaction).ok_or_else(|| self.unsupported(&format!("the `on` of reaction {} of {}", byte.about.reaction, instance.path())))?;
            let fired = fired.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
            triggers.push(format!("runtime::TriggerPlace {{ trigger: {}, fired: &[{fired}] }}", schedule.layout.derived.value + byte.offset));
        }
        Ok(Self::array_text("TRIGGERS", "runtime::TriggerPlace", &triggers))
    }

    /// A `static` array named `name` of `items` of type `item`, one per line.
    fn array_text(name: &str, item: &str, items: &[String]) -> String {
        let mut t = Text::new();
        t.line(&format!("static {name}: [{item}; {}] = [", items.len()));
        t.indented(|t| {
            for line in items {
                t.line(&format!("{line},"));
            }
        });
        t.line("];");
        let mut text = t.finish();
        text.pop();
        text
    }

    /// The loop that runs every row of `table` through its kernel.
    fn run_text(t: &mut Text, table: &ScheduleTable) {
        t.line(&format!("for row_ in &{} {{", table.name));
        t.indented(|t| t.line(&format!("{}(work_, row_)?;", table.kernel)));
        t.line("}");
    }

    /// The method `evaluate_`: the definitions in their static order.
    fn evaluate_text(t: &mut Text, definitions: &[ScheduleTable]) {
        t.line("/// The definitions, in their static order: each writes its slot of `derived` or its output.");
        t.line("fn evaluate_(&self, cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {");
        t.indented(|t| {
            t.line("let mut scratch_ = self.scratch.borrow_mut();");
            t.line("let work_ = &mut scratch_.work[..];");
            t.line("runtime::FlatState::load_function(work_, cx_, &EVALUATE_READS)?;");
            for table in definitions {
                Self::run_text(t, table);
            }
            t.line("runtime::FlatState::store_function(work_, cx_, &EVALUATE_WRITES)");
        });
        t.line("}");
    }

    /// The associated function `heads_`: each block's initial write, each slot's `changed` byte, the event heads and the
    /// trigger bytes; whether a member reaction is triggered.
    fn heads_text(t: &mut Text, events: &[ScheduleTable]) {
        t.line("/// Each block's initial write, each slot's `changed` byte, each fired byte, each trigger byte: whether one is set.");
        t.line("fn heads_(work_: &mut [u8]) -> Result<bool, Fault> {");
        t.indented(|t| {
            t.line("runtime::FlatState::blocks(work_, &BLOCKS);");
            t.line("runtime::FlatState::changes(work_, &CHANGES);");
            for table in events {
                Self::run_text(t, table);
            }
            t.line("Ok(runtime::FlatState::triggers(work_, &TRIGGERS))");
        });
        t.line("}");
    }

    /// The method `events_`: the event heads, the trigger bytes and `trigger`.
    fn events_text(t: &mut Text) {
        t.line("/// The event heads: `trigger` fires when a member reaction is triggered.");
        t.line("fn events_(&self, cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {");
        t.indented(|t| {
            t.line("let mut scratch_ = self.scratch.borrow_mut();");
            t.line("let work_ = &mut scratch_.work[..];");
            t.line("runtime::FlatState::load_function(work_, cx_, &EVENTS_READS)?;");
            t.line("let fired_ = Self::heads_(work_)?;");
            t.line("cx_.write(WritePosition::at(0), &u8::from(fired_))");
        });
        t.line("}");
    }

    /// The method `react_`: pass 1, then, in a closed domain, the later passes until one converges, is discarded, or
    /// the passes reach `pass_limit`; every group kept is handed to the frame.
    fn react_text(t: &mut Text, closed: bool) {
        t.line("/// Pass 1 over the triggered members, then (a closed domain) the later passes; the groups go to the frame.");
        t.line("fn react_(&self, cx_: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {");
        t.indented(|t| {
            t.line("let mut scratch_ = self.scratch.borrow_mut();");
            t.line("let runtime::FusedScratch { work, commits, groups } = &mut *scratch_;");
            t.line("let work_ = &mut work[..];");
            t.line("runtime::FlatState::load_reaction(work_, cx_, &REACT_READS)?;");
            t.line("groups.clear();");
            t.line("Self::heads_(work_)?;");
            t.line("let finished_ = Self::pass_(Some(cx_), work_, commits, groups)?;");
            if closed {
                t.line("if !finished_ {");
                t.indented(Self::loop_text);
                t.line("}");
            }
            t.line("groups.flush(cx_)?;");
            t.line("Ok(if finished_ { ReactionOutcome::Finish } else { ReactionOutcome::Continue })");
        });
        t.line("}");
    }

    /// The loop of the later passes of a closed domain.
    fn loop_text(t: &mut Text) {
        t.line("let limit_ = runtime::FlatState::count(work_, PASS_LIMIT);");
        t.line("let mut passes_ = 1;");
        t.line("while passes_ < limit_ {");
        t.indented(|t| {
            t.line("let mark_ = groups.mark();");
            t.line("match runtime::FusedGuard::later(|| Self::later_(work_, commits, groups)) {");
            t.indented(|t| {
                t.line("runtime::LaterPass::Kept => passes_ += 1,");
                t.line("runtime::LaterPass::Converged => break,");
                t.line("runtime::LaterPass::Dropped => {");
                t.indented(|t| {
                    t.line("groups.discard(mark_);");
                    t.line("break;");
                });
                t.line("}");
            });
            t.line("}");
        });
        t.line("}");
    }

    /// The associated function `later_`: one later pass of a closed domain, over what the engine holds at its microstep.
    fn later_text(t: &mut Text, definitions: &[ScheduleTable]) {
        t.line("/// A later pass: `next` landed, the definitions and the event heads run again, then the triggered members.");
        t.line("fn later_(work_: &mut [u8], commits_: &mut runtime::MemberCommits, groups_: &mut runtime::PassGroups) -> Result<runtime::LaterPass, Fault> {");
        t.indented(|t| {
            t.line("runtime::FlatState::advance(work_, &LATER, groups_);");
            for table in definitions {
                Self::run_text(t, table);
            }
            t.line("runtime::FlatState::settle(work_, &LATER);");
            t.line("if !Self::heads_(work_)? {");
            t.indented(|t| t.line("return Ok(runtime::LaterPass::Converged);"));
            t.line("}");
            t.line("if Self::pass_(None, work_, commits_, groups_)? {");
            t.indented(|t| t.line("return Ok(runtime::LaterPass::Dropped);"));
            t.line("}");
            t.line("Ok(runtime::LaterPass::Kept)");
        });
        t.line("}");
    }

    /// What a later pass moves: the `LaterPlaces` of the unit, and the place of `pass_limit`.
    fn later_places_text(&self) -> String {
        let layout = self.schedule.layout;
        let domain = self.schedule.domain;
        let block = |region: &BlockRegion| format!("runtime::BlockPlace {{ value: {}, previous: {}, length: {}, flags: {} }}", region.value, region.previous, region.length, region.flags);
        let inputs = layout.inputs.iter().map(|edge| edge.changed.to_string()).collect::<Vec<_>>().join(", ");
        let mut committed = 0;
        let mut outputs = Vec::new();
        for ((output, edge), before) in domain.boundary.outputs.iter().zip(&layout.outputs).zip(&layout.output_before) {
            let statement = if output.writer == SlotWriter::Register {
                committed += 1;
                (FusedSites::FAULT + committed).to_string()
            } else {
                "runtime::OutputPlace::DEFINED".to_string()
            };
            outputs.push(format!("runtime::OutputPlace {{ value: {}, previous: {}, changed: {}, before: {before}, length: {}, statement: {statement} }}", edge.value, edge.previous, edge.changed, edge.length));
        }
        let mut t = Text::new();
        t.line(&format!("const PASS_LIMIT: usize = {};", layout.pass_limit));
        t.line("");
        t.line("static LATER: runtime::LaterPlaces = runtime::LaterPlaces {");
        t.indented(|t| {
            t.line(&format!("registers: {},", block(&layout.registers)));
            t.line(&format!("next: {},", layout.next));
            t.line(&format!("mask: ({}, {}),", domain.state.mask.0, domain.state.mask.1));
            t.line(&format!("derived: {},", block(&layout.derived)));
            t.line(&format!("derived_before: {},", layout.derived_before));
            t.line(&format!("inputs: &[{inputs}],"));
            t.line("outputs: &[");
            t.indented(|t| {
                for output in &outputs {
                    t.line(&format!("{output},"));
                }
            });
            t.line("],");
        });
        t.line("};");
        let mut text = t.finish();
        text.pop();
        text
    }

    /// The associated function `pass_`: the triggered member reactions on the snapshot, then their commits applied to
    /// `next` and kept as one group; whether a member asked to finish.
    fn pass_text(t: &mut Text, reactions: &[ScheduleTable]) {
        t.line("/// One pass: every triggered member reaction on the snapshot, then their commits, as one group.");
        t.line("fn pass_(cx_: Option<&ReactionFrameLens<'_>>, work_: &mut [u8], commits_: &mut runtime::MemberCommits, groups_: &mut runtime::PassGroups) -> Result<bool, Fault> {");
        t.indented(|t| {
            t.line("let (state_, next_) = work_.split_at_mut(NEXT);");
            t.line("let next_ = &mut next_[..REGISTERS_SIZE];");
            t.line("next_.copy_from_slice(&state_[REGISTERS..REGISTERS + REGISTERS_SIZE]);");
            t.line("next_[MASK.0 as usize..(MASK.0 + MASK.1) as usize].fill(0);");
            t.line("commits_.clear();");
            for table in reactions {
                t.line(&format!("for row_ in &{} {{", table.name));
                t.indented(|t| {
                    t.line("if state_[row_[1] as usize] != 0 {");
                    t.indented(|t| {
                        t.line(&format!("commits_.begin(&row_[{}..]);", table.writes));
                        t.line(&format!("runtime::FusedGuard::run(cx_, row_[0], || {}(state_, row_, commits_))?;", table.kernel));
                    });
                    t.line("}");
                });
                t.line("}");
            }
            t.line("let mark_ = groups_.open();");
            t.line("commits_.apply(next_, &SLOTS, &mut |statement_, offset_, bytes_| groups_.push(statement_, offset_, bytes_))?;");
            t.line("groups_.close(mark_, next_, MASK);");
            t.line("Ok(commits_.finished())");
        });
        t.line("}");
    }

    /// The register slots as `runtime::MemberCommits::apply` lands commits on them, in register order.
    fn slots_text(&self) -> String {
        let state = &self.schedule.domain.state;
        let slots: Vec<String> = state
            .registers
            .iter()
            .enumerate()
            .map(|(k, slot)| {
                let previous = state.register_previous.iter().find(|p| p.net == slot.net).map_or_else(|| "runtime::RegisterSlot::NO_PREVIOUS".to_string(), |p| p.offset.to_string());
                format!("runtime::RegisterSlot {{ offset: {}, length: {}, previous: {previous}, mask_byte: {}, mask_bit: {} }}", slot.offset, slot.length, state.mask.0 + k as u32 / 8, k % 8)
            })
            .collect();
        Self::array_text("SLOTS", "runtime::RegisterSlot", &slots)
    }

    /// The places of `registers` and `next`, and the commit mask.
    fn registers_text(&self) -> String {
        let layout = self.schedule.layout;
        let state = &self.schedule.domain.state;
        format!(
            "const REGISTERS: usize = {};\nconst REGISTERS_SIZE: usize = {};\nconst NEXT: usize = {};\nconst MASK: (u32, u32) = ({}, {});",
            layout.registers.value, state.registers_size, layout.next, state.mask.0, state.mask.1
        )
    }

    /// The unit's module; `shapes` prints its shape and `uses` gets what its text names.
    pub fn module(&self, shapes: &mut ShapePrinter, uses: &mut BTreeSet<&'static str>) -> Result<FusedModule, TranspileError> {
        if !self.schedule.domain.state.derived_previous.is_empty() {
            return Err(self.unsupported("the previous value of a net a definition writes"));
        }
        let definitions = self.schedule.tables(RunKind::Definition)?;
        let events = self.schedule.tables(RunKind::Event)?;
        let reactions = self.schedule.tables(RunKind::Reaction)?;
        let kernels = self.schedule.kernel_texts(&[RunKind::Definition, RunKind::Event, RunKind::Reaction])?;
        let evaluate = self.function(FusedUnitPlan::EVALUATE);
        let heads = self.function(FusedUnitPlan::EVENTS);
        let react = self.shape().reactions.iter().find(|r| r.name.as_str() == FusedUnitPlan::REACT).copied();
        let mut items = vec![format!("const WORK_SIZE: usize = {};", self.schedule.layout.size)];
        if let Some((_, function)) = &evaluate {
            items.push(self.read_places("EVALUATE_READS", function)?);
            items.push(Self::places_text("EVALUATE_WRITES", &self.write_places()));
        }
        if let Some((_, function)) = &heads {
            items.push(self.read_places("EVENTS_READS", function)?);
            items.extend([self.blocks_text(), self.changes_text()?, self.triggers_text()?]);
        }
        if let Some(reaction) = &react {
            let mut places = Vec::new();
            for read in reaction.reads.iter() {
                places.push(self.schedule.layout.frame_read(self.schedule.unit, read).ok_or_else(|| self.unsupported(&format!("a read of aspect {} of entry {} in `react`", read.aspect, read.index)))?);
            }
            items.extend([Self::places_text("REACT_READS", &places), self.registers_text(), self.slots_text()]);
            if self.schedule.domain.stability.is_closed() {
                items.push(self.later_places_text());
            }
        }
        items.extend(definitions.iter().chain(&events).chain(&reactions).map(ScheduleTable::text));
        for path in ["std::cell::RefCell", "piperine_abi::shape::index::WritePosition"] {
            uses.insert(path);
        }
        let mut arms: Vec<String> = Vec::new();
        arms.extend(evaluate.map(|(k, _)| format!("{k} => self.evaluate_(cx),")));
        arms.extend(heads.map(|(k, _)| format!("{k} => self.events_(cx),")));
        let parts = ModuleParts { kernels, items, arms, definitions, events, reactions, reacts: react.is_some(), closed: self.schedule.domain.stability.is_closed(), shape: shapes.prototype(&self.schedule.unit.builder) };
        Ok(FusedModule { module: Self::module_name(self.index), name: Self::device_name(self.index), text: self.module_text(&parts) })
    }

    /// The module's text from its parts.
    fn module_text(&self, parts: &ModuleParts) -> String {
        let name = Self::device_name(self.index);
        let members = &self.schedule.domain.domain.members;
        let at = self.schedule.ir.top().body().origin().clone();
        let mut t = Text::new();
        t.comment(&format!("fused unit {name}: {} member{}, from {}", members.len(), if members.len() == 1 { "" } else { "s" }, members.first().map_or_else(String::new, |m| self.schedule.ir.instance(*m).path().to_string())), &at);
        t.line(&format!("pub mod {} {{", Self::module_name(self.index)));
        t.indented(|t| {
            t.line("use super::*;");
            for text in parts.kernels.iter().chain(&parts.items) {
                t.line("");
                t.line(text);
            }
            t.line("");
            t.line("/// The unit: its flat state, kept only to spare an allocation per call.");
            t.line(&format!("pub struct {} {{", Self::STRUCT));
            t.indented(|t| t.line("scratch: RefCell<runtime::FusedScratch>,"));
            t.line("}");
            t.line("");
            t.line(&format!("impl {} {{", Self::STRUCT));
            t.indented(|t| self.methods_text(t, parts));
            t.line("}");
            t.line("");
            t.line(&format!("impl DeviceImplementation for {} {{", Self::STRUCT));
            t.indented(|t| self.implementation_text(t, parts));
            t.line("}");
        });
        t.line("}");
        let mut text = t.finish();
        text.pop();
        text
    }

    /// The unit's own methods: its shape, `evaluate_` and `events_`.
    fn methods_text(&self, t: &mut Text, parts: &ModuleParts) {
        t.line("/// The shape of the unit, built once.");
        t.line("fn shape() -> &'static SharedShape {");
        t.indented(|t| {
            t.line("static SHAPE: OnceLock<SharedShape> = OnceLock::new();");
            t.line("SHAPE.get_or_init(|| {");
            t.indented(|t| t.line(&parts.shape));
            t.line("})");
        });
        t.line("}");
        if self.function(FusedUnitPlan::EVALUATE).is_some() {
            t.line("");
            Self::evaluate_text(t, &parts.definitions);
        }
        if self.function(FusedUnitPlan::EVENTS).is_some() {
            t.line("");
            Self::heads_text(t, &parts.events);
            t.line("");
            Self::events_text(t);
        }
        if parts.reacts {
            t.line("");
            Self::react_text(t, parts.closed);
            t.line("");
            Self::pass_text(t, &parts.reactions);
            if parts.closed {
                t.line("");
                Self::later_text(t, &parts.definitions);
            }
        }
    }

    /// The unit's `DeviceImplementation`.
    fn implementation_text(&self, t: &mut Text, parts: &ModuleParts) {
        let name = Self::device_name(self.index);
        let strukt = Self::STRUCT;
        t.line("fn default_shape() -> &'static SharedShape {");
        t.indented(|t| t.line("Self::shape()"));
        t.line("}");
        t.line("");
        t.line("fn create(_values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {");
        t.indented(|t| t.line(&format!("Ok(({strukt} {{ scratch: RefCell::new(runtime::FusedScratch::new(WORK_SIZE)) }}, Self::shape().clone()))")));
        t.line("}");
        t.line("");
        let cx = if parts.arms.is_empty() { "_cx" } else { "cx" };
        t.line(&format!("fn evaluate(&self, function: FunctionIndex, {cx}: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {{"));
        t.indented(|t| {
            t.line("match function.position() {");
            t.indented(|t| {
                for arm in &parts.arms {
                    t.line(arm);
                }
                t.line(&format!("k => Err(Fault::new(2, format!(\"{name}: function {{k}} does not exist\"))),"));
            });
            t.line("}");
        });
        t.line("}");
        t.line("");
        let cx = if parts.reacts { "cx" } else { "_cx" };
        t.line(&format!("fn react(&self, reaction: ReactionIndex, {cx}: &mut ReactionFrameLens<'_>) -> Result<ReactionOutcome, Fault> {{"));
        t.indented(|t| {
            t.line("match reaction.position() {");
            t.indented(|t| {
                if parts.reacts {
                    t.line("0 => self.react_(cx),");
                }
                t.line(&format!("k => Err(Fault::new(2, format!(\"{name}: reaction {{k}} does not exist\"))),"));
            });
            t.line("}");
        });
        t.line("}");
    }
}

/// The parts of a unit's module, printed before it is assembled.
#[derive(Debug)]
struct ModuleParts {
    /// The kernels, each once.
    kernels: Vec<String>,
    /// The `static` tables and places.
    items: Vec<String>,
    /// The arms of `evaluate`.
    arms: Vec<String>,
    /// The definition tables, in order.
    definitions: Vec<ScheduleTable>,
    /// The event-head tables, in order.
    events: Vec<ScheduleTable>,
    /// The reaction tables, in order.
    reactions: Vec<ScheduleTable>,
    /// Whether the unit has `react`.
    reacts: bool,
    /// Whether its domain is closed: `react` runs the later passes.
    closed: bool,
    /// The shape's prototype.
    shape: String,
}
