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
//!
//! The module holds one struct, `FusedUnit<TRACKED>`, and the library one device type per mode (design.md §9):
//! `FusedUnit<false>`, named `fused:<k>`, runs every definition at every evaluation (`FusionMode::Full`);
//! `FusedUnit<true>`, named `fused:<k>:tracked`, runs a definition only when a value it reads moved
//! (`FusionMode::Tracked`, `runtime::ChangeMemo`). The kernels and the tables are the module's, shared by both.

use std::collections::BTreeSet;

use piperine_abi::raw::{RawFunction, RawShape, aspect};
use piperine_ir::Ir;
use piperine_plan::{BodyPlan, FusedDomainPlan, FusedSites, FusedUnitPlan, FusionMode, SlotWriter};

use crate::TranspileError;
use crate::print::fused::layout::{BlockRegion, WorkLayout};
use crate::print::fused::place_index::{NetPlace, PlaceIndex};
use crate::print::fused::schedule::{RunKind, ScheduleTable, SchedulePrinter};
use crate::print::fused::tracked_ranges::TrackedRanges;
use crate::print::{LibraryPrinter, ShapePrinter, TableRows, Text};
use crate::runtime::tables::TableSection;

/// The text of one unit's module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FusedModule {
    /// The module's Rust name.
    pub module: String,
    /// The name the library gives its device type.
    pub name: String,
    /// The module's text.
    pub text: String,
    /// The run tables the module reads from the table file, each its section.
    pub rows: Vec<TableRows>,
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

    /// The name the library gives the device type of unit `index` in mode `mode`: no MSL name holds a `:`.
    pub fn device_name(index: usize, mode: FusionMode) -> String {
        match mode {
            FusionMode::Full => format!("fused:{index}"),
            FusionMode::Tracked => format!("fused:{index}:tracked"),
        }
    }

    /// The Rust type of the unit's struct in mode `mode`, inside its module.
    pub fn struct_type(mode: FusionMode) -> String {
        format!("{}<{}>", Self::STRUCT, mode == FusionMode::Tracked)
    }

    /// The Rust name of the module of unit `index`.
    pub fn module_name(index: usize) -> String {
        Text::generated(&format!("fused{index}"))
    }

    /// The printer of unit `index` of `domain`, whose shape is `unit`, flat state `layout` and places by key `places`, in
    /// the design `ir` planned as `plans`.
    pub fn new(ir: &'a Ir, plans: &'a [Option<BodyPlan>], (index, domain): (usize, &'a FusedDomainPlan), unit: &'a FusedUnitPlan, (layout, places): (&'a WorkLayout, &'a PlaceIndex)) -> FusedUnitPrinter<'a> {
        FusedUnitPrinter { index, schedule: SchedulePrinter { ir, plans, domain, unit, layout, places } }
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

    /// The places of the cells `evaluate` reads (`EVALUATE_READS`), but its last, the pin `replay`, which loads into no
    /// place and is read at its position (`EVALUATE_REPLAY`); a function whose last read is not `replay` is refused.
    fn evaluate_reads(&self, function: &RawFunction<'_>) -> Result<String, TranspileError> {
        let reads: Vec<_> = function.reads.iter().collect();
        let replay = self.schedule.unit.pins.replay.map(|pin| pin.position());
        let Some((_, loaded)) = reads.split_last().filter(|(last, _)| last.aspect == aspect::DISCRETE_PIN_VALUE && Some(last.index) == replay) else {
            return Err(self.unsupported("an `evaluate` whose last read is not the pin `replay`"));
        };
        let layout = self.schedule.layout;
        let mut places = Vec::with_capacity(loaded.len());
        for read in loaded {
            places.push(layout.frame_read(self.schedule.unit, read).ok_or_else(|| self.unsupported(&format!("a read of aspect {} of entry {}", read.aspect, read.index)))?);
        }
        Ok(format!("{}\nconst EVALUATE_REPLAY: u32 = {};", Self::places_text("EVALUATE_READS", &places), loaded.len()))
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
            let (region, slot, initial) = match self.schedule.places.net_place(&byte.about) {
                Some(NetPlace::Register(k)) => (&layout.registers, &state.registers[k], state.registers[k].initial.is_some()),
                Some(NetPlace::Derived(k)) => (&layout.derived, &state.derived[k], true),
                Some(NetPlace::Input(_) | NetPlace::Output(_)) | None => return Err(self.unsupported("a `changed` byte of a net with no slot")),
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
            let places = crate::print::fused::layout::MemberPlaces { domain: schedule.domain, layout: schedule.layout, unit: schedule.unit, instance, plan, index: schedule.places };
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
        t.line(&table.loop_text(false));
        t.indented(|t| t.line(&format!("{}(work_, row_)?;", table.kernel)));
        t.line("}");
    }

    /// The method `evaluate_`: the definitions in their static order; in a replay (`runtime::DefinitionReplay`), those
    /// `replay` marks.
    fn evaluate_text(t: &mut Text) {
        t.line("/// The definitions, in their static order: each writes its slot of `derived` or its output.");
        t.line("fn evaluate_(&self, cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {");
        t.indented(|t| {
            t.line("let mut scratch_ = self.scratch.borrow_mut();");
            t.line("let runtime::FusedScratch { work, memo, .. } = &mut *scratch_;");
            t.line("let work_ = &mut work[..];");
            t.line("if runtime::DefinitionReplay::asked(cx_, EVALUATE_REPLAY)? {");
            t.indented(|t| t.line("return Self::replay_(work_, cx_);"));
            t.line("}");
            t.line("runtime::FlatState::load_function(work_, cx_, &EVALUATE_READS)?;");
            t.line("runtime::FusedGuard::defining(cx_, EVALUATE_FAULT, |member_| Self::definitions_(work_, memo, member_))?;");
            t.line("runtime::FlatState::store_function(work_, cx_, &EVALUATE_WRITES)");
        });
        t.line("}");
    }

    /// The associated function `replay_`: a call of a replay, which runs the definitions `replay` marks over a flat state
    /// cleared first, so that every slot is written from what the call reads.
    fn replay_text(t: &mut Text) {
        t.line("/// A call of a replay: the definitions `replay` marks, in their static order, over a cleared flat state.");
        t.line("fn replay_(work_: &mut [u8], cx_: &mut FunctionFrameLens<'_>) -> Result<(), Fault> {");
        t.indented(|t| {
            t.line("let marks_ = runtime::DefinitionReplay::marks(cx_, EVALUATE_REPLAY)?;");
            t.line("work_.fill(0);");
            t.line("runtime::FlatState::load_function(work_, cx_, &EVALUATE_READS)?;");
            t.line("runtime::FusedGuard::defining(cx_, EVALUATE_FAULT, |member_| Self::marked_(work_, &marks_, member_))?;");
            t.line("runtime::FlatState::store_function(work_, cx_, &EVALUATE_WRITES)");
        });
        t.line("}");
    }

    /// The associated function `marked_`: the definitions `marks_` marks, in their static order.
    fn marked_text(t: &mut Text, definitions: &[ScheduleTable]) {
        t.line("/// The definitions `marks_` marks, in their static order; `member_` holds the position of the one that runs.");
        t.line("fn marked_(work_: &mut [u8], marks_: &[u8], member_: &mut u32) -> Result<(), Fault> {");
        t.indented(|t| {
            for table in definitions {
                t.line(&table.loop_text(true));
                t.indented(|t| {
                    t.line("if runtime::DefinitionReplay::marked(marks_, of_) {");
                    t.indented(|t| {
                        t.line("*member_ = of_;");
                        t.line(&format!("{}(work_, row_)?;", table.kernel));
                    });
                    t.line("}");
                });
                t.line("}");
            }
            t.line("Ok(())");
        });
        t.line("}");
    }

    /// The associated function `definitions_`: the definitions in their static order, every one (`Full`), or each whose
    /// reads moved since the definitions last ran (`Tracked`).
    fn definitions_text(t: &mut Text, definitions: &[ScheduleTable], guards: usize) {
        t.line("/// The definitions in their static order: all of them, or (tracked) each whose reads moved since they last ran.");
        t.line("/// `member_` holds the position in the static order of the definition that runs: the one a fault is named by.");
        // a closed domain with no definition still has the method, for its later passes: nothing then names a member
        let member = if definitions.is_empty() { "_member_" } else { "member_" };
        t.line(&format!("fn definitions_(work_: &mut [u8], memo_: &mut runtime::ChangeMemo, {member}: &mut u32) -> Result<(), Fault> {{"));
        t.indented(|t| {
            t.line("if TRACKED {");
            t.indented(|t| {
                t.line("memo_.begin(work_, &TRACKED_RANGES, &WRITTEN_RANGES);");
                for (index, table) in definitions.iter().enumerate() {
                    t.line(&format!("for ((row_, guard_), of_) in Self::rows_().table({}).rows().zip(Self::rows_().table({}).rows()).zip({}u32..) {{", table.position, guards + index, table.first));
                    t.indented(|t| {
                        t.line("*member_ = of_;");
                        t.line(&format!("memo_.run(work_, &TRACKED_RANGES, guard_, |work_| {}(work_, row_))?;", table.kernel));
                    });
                    t.line("}");
                }
                t.line("memo_.end(work_, &TRACKED_RANGES);");
            });
            t.line("} else {");
            t.indented(|t| {
                for table in definitions {
                    t.line(&table.loop_text(true));
                    t.indented(|t| {
                        t.line("*member_ = of_;");
                        t.line(&format!("{}(work_, row_)?;", table.kernel));
                    });
                    t.line("}");
                }
            });
            t.line("}");
            t.line("Ok(())");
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
            t.line(if closed { "let runtime::FusedScratch { work, commits, groups, memo } = &mut *scratch_;" } else { "let runtime::FusedScratch { work, commits, groups, .. } = &mut *scratch_;" });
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
            t.line("match runtime::FusedGuard::later(|| Self::later_(work_, commits, groups, memo)) {");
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
    fn later_text(t: &mut Text) {
        t.line("/// A later pass: `next` landed, the definitions and the event heads run again, then the triggered members.");
        t.line("fn later_(work_: &mut [u8], commits_: &mut runtime::MemberCommits, groups_: &mut runtime::PassGroups, memo_: &mut runtime::ChangeMemo) -> Result<runtime::LaterPass, Fault> {");
        t.indented(|t| {
            t.line("runtime::FlatState::advance(work_, &LATER, groups_);");
            t.line("Self::definitions_(work_, memo_, &mut 0)?;");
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
    fn pass_text(t: &mut Text, reactions: &[ScheduleTable], keeps_previous: bool) {
        t.line("/// One pass: every triggered member reaction on the snapshot, then their commits, as one group.");
        t.line("fn pass_(cx_: Option<&ReactionFrameLens<'_>>, work_: &mut [u8], commits_: &mut runtime::MemberCommits, groups_: &mut runtime::PassGroups) -> Result<bool, Fault> {");
        t.indented(|t| {
            t.line("let (state_, next_) = work_.split_at_mut(NEXT);");
            t.line("let next_ = &mut next_[..REGISTERS_SIZE];");
            t.line("next_.copy_from_slice(&state_[REGISTERS..REGISTERS + REGISTERS_SIZE]);");
            t.line("next_[MASK.0 as usize..(MASK.0 + MASK.1) as usize].fill(0);");
            t.line("commits_.clear();");
            for table in reactions {
                t.line(&table.loop_text(false));
                t.indented(|t| {
                    t.line("if state_[row_[1] as usize] != 0 {");
                    t.indented(|t| {
                        t.line(&table.begin_text());
                        t.line(&format!("runtime::FusedGuard::run(cx_, row_[0], || {}(state_, row_, commits_))?;", table.kernel));
                    });
                    t.line("}");
                });
                t.line("}");
            }
            t.line("let mark_ = groups_.open();");
            t.line("commits_.apply(next_, &SLOTS, &mut |statement_, offset_, bytes_| groups_.push(statement_, offset_, bytes_))?;");
            if keeps_previous {
                t.line("runtime::MemberCommits::settle_previous(&state_[REGISTERS..REGISTERS + REGISTERS_SIZE], next_, &PREVIOUS_SLOTS);");
            }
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
                let previous = self.schedule.places.previous(&slot.net).map_or_else(|| "runtime::RegisterSlot::NO_PREVIOUS".to_string(), |offset| offset.to_string());
                format!("runtime::RegisterSlot {{ offset: {}, length: {}, previous: {previous}, mask_byte: {}, mask_bit: {} }}", slot.offset, slot.length, state.mask.0 + k as u32 / 8, k % 8)
            })
            .collect();
        let kept: Vec<String> = state.registers.iter().zip(&slots).filter(|(slot, _)| self.schedule.places.previous(&slot.net).is_some()).map(|(_, text)| text.clone()).collect();
        let mut text = Self::array_text("SLOTS", "runtime::RegisterSlot", &slots);
        if !kept.is_empty() {
            text.push('\n');
            text.push_str(&Self::array_text("PREVIOUS_SLOTS", "runtime::RegisterSlot", &kept));
        }
        text
    }

    /// Whether a member reads the `PREVIOUS` of a register: the pass then settles the previous slots (`PREVIOUS_SLOTS`).
    fn keeps_previous(&self) -> bool {
        !self.schedule.domain.state.register_previous.is_empty()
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

    /// Whether the unit runs its definitions: it has `evaluate`, or a closed domain's later passes run them again.
    fn defines(evaluates: bool, reacts: bool, closed: bool) -> bool {
        evaluates || (reacts && closed)
    }

    /// The tables of the tracked form: every range a definition reads or writes (`TRACKED_RANGES`) and the ranges a
    /// definition writes (`WRITTEN_RANGES`) as text, and per definition table a guard per row, its write's range then
    /// the range of each read (`GUARDS<k>`), as the rows of a section of the table file the unit owns.
    fn tracked_text(&self, definitions: &[ScheduleTable]) -> Result<(String, Vec<TableRows>), TranspileError> {
        let ranges = TrackedRanges::of(self.tracked_ranges());
        let range_of = |place: u32| ranges.range_of(place);
        let mut written: Vec<u32> = Vec::new();
        let mut guards = Vec::new();
        for (index, table) in definitions.iter().enumerate() {
            let mut cells = Vec::with_capacity(table.cells.len());
            for row in table.rows() {
                let mut guard = Vec::with_capacity(row.len());
                for (column, place) in row.iter().enumerate().filter(|(column, _)| *column == table.writes).chain(row.iter().enumerate().filter(|(column, _)| *column != table.writes)) {
                    let range = range_of(*place).ok_or_else(|| self.unsupported(&format!("a place ({place}, column {column} of {}) the tracked form does not compare", table.name)))?;
                    guard.push(range);
                }
                written.push(guard[0]);
                cells.extend(guard);
            }
            let section = TableSection::new(TableSection::unit_owner(self.index as u32), TableSection::run(TableSection::GUARDS, index as u32));
            guards.push(TableRows { section, width: table.width as u32, cells });
        }
        written.sort_unstable();
        written.dedup();
        let tracked: Vec<String> = ranges.ranges().iter().map(|(at, length)| format!("runtime::TrackedRange {{ at: {at}, length: {length} }}")).collect();
        let items = [Self::array_text("TRACKED_RANGES", "runtime::TrackedRange", &tracked), Self::places_text("WRITTEN_RANGES", &written)];
        Ok((items.join("\n\n"), guards))
    }

    /// Every value of the flat state a definition may read or write, as `(first byte, length)`, each once: the register
    /// slots and their previous slots, the definition slots, each boundary pin's value and `PREVIOUS`, the ambient values
    /// and the global pins.
    fn tracked_ranges(&self) -> Vec<(u32, u32)> {
        let layout = self.schedule.layout;
        let state = &self.schedule.domain.state;
        let pin_length = |index: u32| self.shape().discrete_pins.get(index as usize).map_or(0, |pin| pin.layout.size).max(1);
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        ranges.extend(state.registers.iter().chain(&state.register_previous).map(|slot| (layout.registers.value + slot.offset, slot.length)));
        ranges.extend(state.derived.iter().map(|slot| (layout.derived.value + slot.offset, slot.length)));
        ranges.extend(layout.inputs.iter().chain(&layout.outputs).flat_map(|edge| [(edge.value, edge.length), (edge.previous, edge.length)]));
        ranges.extend(layout.ambient.iter().map(|(_, at)| (*at, 8)));
        ranges.extend(layout.globals.iter().map(|(index, at)| (*at, pin_length(*index))));
        ranges.retain(|(_, length)| *length > 0);
        let mut seen = std::collections::BTreeSet::new();
        ranges.retain(|range| seen.insert(*range));
        ranges
    }

    /// The unit's module; `shapes` prints its shape and `uses` gets what its text names.
    pub fn module(&self, shapes: &mut ShapePrinter, uses: &mut BTreeSet<&'static str>) -> Result<FusedModule, TranspileError> {
        if !self.schedule.domain.state.derived_previous.is_empty() {
            return Err(self.unsupported("the previous value of a net a definition writes"));
        }
        let mut definitions = self.schedule.tables(RunKind::Definition)?;
        let mut events = self.schedule.tables(RunKind::Event)?;
        let mut reactions = self.schedule.tables(RunKind::Reaction)?;
        for (position, table) in definitions.iter_mut().chain(&mut events).chain(&mut reactions).enumerate() {
            table.position = position;
        }
        let owner = TableSection::unit_owner(self.index as u32);
        let mut rows: Vec<TableRows> = definitions.iter().chain(&events).chain(&reactions).map(|table| table.rows_of(owner)).collect();
        let guards = rows.len();
        let kernels = self.schedule.kernel_texts(&[RunKind::Definition, RunKind::Event, RunKind::Reaction])?;
        let evaluate = self.function(FusedUnitPlan::EVALUATE);
        let heads = self.function(FusedUnitPlan::EVENTS);
        let react = self.shape().reactions.iter().find(|r| r.name.as_str() == FusedUnitPlan::REACT).copied();
        let mut items = vec![format!("const WORK_SIZE: usize = {};", self.schedule.layout.size)];
        if let Some((_, function)) = &evaluate {
            items.push(self.evaluate_reads(function)?);
            items.push(Self::places_text("EVALUATE_WRITES", &self.write_places()));
            items.push(format!("const EVALUATE_FAULT: u32 = {};", self.write_places().len()));
        }
        if let Some((_, function)) = &heads {
            items.push(self.read_places("EVENTS_READS", function)?);
            items.extend([self.blocks_text(), self.changes_text()?, self.triggers_text()?]);
        }
        if Self::defines(evaluate.is_some(), react.is_some(), self.schedule.domain.stability.is_closed()) {
            let (text, guard_rows) = self.tracked_text(&definitions)?;
            items.push(text);
            rows.extend(guard_rows);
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
        if !rows.is_empty() {
            items.push(Self::row_kinds_text(owner, &rows));
        }
        for path in ["std::cell::RefCell", "piperine_abi::shape::index::WritePosition"] {
            uses.insert(path);
        }
        let mut arms: Vec<String> = Vec::new();
        arms.extend(evaluate.map(|(k, _)| format!("{k} => self.evaluate_(cx),")));
        arms.extend(heads.map(|(k, _)| format!("{k} => self.events_(cx),")));
        let parts = ModuleParts { kernels, items, arms, definitions, events, reactions, guards, read_rows: !rows.is_empty(), reacts: react.is_some(), closed: self.schedule.domain.stability.is_closed(), shape: shapes.prototype(&self.schedule.unit.builder, owner) };
        Ok(FusedModule { module: Self::module_name(self.index), name: Self::device_name(self.index, FusionMode::Full), text: self.module_text(&parts), rows })
    }

    /// The owner of the unit's sections and the kind of each section it reads, at the position its loops name it by.
    fn row_kinds_text(owner: u32, rows: &[TableRows]) -> String {
        let kinds: Vec<String> = rows.iter().map(|written| format!("{:#x}", written.section.kind())).collect();
        format!("const ROWS_OWNER: u32 = {owner:#x};\nstatic ROW_KINDS: [u32; {}] = [{}];", kinds.len(), kinds.join(", "))
    }

    /// The associated function `rows_`: the unit's run tables, read once from the table file.
    fn rows_text(t: &mut Text) {
        t.line("/// The run tables of the unit, read once from the table file: the rows of each section `ROW_KINDS` names.");
        t.line("fn rows_() -> &'static runtime::UnitRows {");
        t.indented(|t| {
            t.line("static ROWS: OnceLock<runtime::UnitRows> = OnceLock::new();");
            t.line(&format!(
                "ROWS.get_or_init(|| runtime::UnitRows::read({}(), ROWS_OWNER, &ROW_KINDS).unwrap_or_else(|fault| panic!(\"the run tables of the table file are refused: {{}}\", fault.message)))",
                Text::generated(LibraryPrinter::TABLES)
            ));
        });
        t.line("}");
    }

    /// The module's text from its parts.
    fn module_text(&self, parts: &ModuleParts) -> String {
        let name = Self::device_name(self.index, FusionMode::Full);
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
            t.line("/// The unit, every definition at every evaluation (`TRACKED` false) or only those whose reads moved: its flat");
            t.line("/// state, kept only to spare an allocation per call, and the memo of the tracked form.");
            t.line(&format!("pub struct {}<const TRACKED: bool> {{", Self::STRUCT));
            t.indented(|t| t.line("scratch: RefCell<runtime::FusedScratch>,"));
            t.line("}");
            t.line("");
            t.line(&format!("impl<const TRACKED: bool> {}<TRACKED> {{", Self::STRUCT));
            t.indented(|t| self.methods_text(t, parts));
            t.line("}");
            t.line("");
            t.line(&format!("impl<const TRACKED: bool> DeviceImplementation for {}<TRACKED> {{", Self::STRUCT));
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
        if parts.read_rows {
            t.line("");
            Self::rows_text(t);
        }
        if Self::defines(self.function(FusedUnitPlan::EVALUATE).is_some(), parts.reacts, parts.closed) {
            t.line("");
            Self::definitions_text(t, &parts.definitions, parts.guards);
        }
        if self.function(FusedUnitPlan::EVALUATE).is_some() {
            t.line("");
            Self::evaluate_text(t);
            t.line("");
            Self::replay_text(t);
            t.line("");
            Self::marked_text(t, &parts.definitions);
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
            Self::pass_text(t, &parts.reactions, self.keeps_previous());
            if parts.closed {
                t.line("");
                Self::later_text(t);
            }
        }
    }

    /// The unit's `DeviceImplementation`.
    fn implementation_text(&self, t: &mut Text, parts: &ModuleParts) {
        let name = Self::device_name(self.index, FusionMode::Full);
        t.line("fn default_shape() -> &'static SharedShape {");
        t.indented(|t| t.line("Self::shape()"));
        t.line("}");
        t.line("");
        t.line("fn create(_values: &ParameterValues<'_>) -> Result<(Self, SharedShape), Fault> {");
        t.indented(|t| t.line("Ok((Self { scratch: RefCell::new(runtime::FusedScratch::new(WORK_SIZE)) }, Self::shape().clone()))"));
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
    /// The position of the first guard table among the tables the unit reads.
    guards: usize,
    /// Whether the unit reads a run table: it then has `rows_`.
    read_rows: bool,
    /// Whether the unit has `react`.
    reacts: bool,
    /// Whether its domain is closed: `react` runs the later passes.
    closed: bool,
    /// The shape's prototype.
    shape: String,
}
