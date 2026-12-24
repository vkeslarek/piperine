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

use piperine_abi::raw::{RawFunction, RawReaction, RawShape, aspect};
use piperine_ir::Ir;
use piperine_plan::{BodyPlan, FusedDomainPlan, FusedSites, FusedUnitPlan, FusionMode, SlotWriter};

use crate::TranspileError;
use crate::print::fused::layout::{BlockRegion, WorkLayout};
use crate::print::fused::place_index::{NetPlace, PlaceIndex};
use crate::print::fused::schedule::{RunKind, ScheduleTable, SchedulePrinter};
use crate::print::fused::tracked_ranges::TrackedRanges;
use crate::print::{LibraryPrinter, ShapePrinter, SectionRows, Text};
use crate::runtime::fused::{OutputPlace, RegisterSlot, UnitPlaces};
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
    pub rows: Vec<SectionRows>,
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

    /// The places of the cells function `function` reads.
    fn read_places(&self, function: &RawFunction<'_>) -> Result<Vec<u32>, TranspileError> {
        let layout = self.schedule.layout;
        let mut places = Vec::new();
        for read in function.reads.iter() {
            places.push(layout.frame_read(self.schedule.unit, read).ok_or_else(|| self.unsupported(&format!("a read of aspect {} of entry {}", read.aspect, read.index)))?);
        }
        Ok(places)
    }

    /// The places of the cells `evaluate` reads (the section `EVALUATE_READS`), but its last, the pin `replay`, which
    /// loads into no place and is read at its position (`EVALUATE_REPLAY`, the count of the others); a function whose
    /// last read is not `replay` is refused.
    fn evaluate_reads(&self, function: &RawFunction<'_>) -> Result<Vec<u32>, TranspileError> {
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
        Ok(places)
    }

    /// The places of the cells `evaluate` writes: `derived`, then each output a definition drives.
    fn write_places(&self) -> Vec<u32> {
        let layout = self.schedule.layout;
        let pins = &self.schedule.unit.pins;
        let mut places: Vec<u32> = pins.derived.map(|_| layout.derived.value).into_iter().collect();
        places.extend(pins.outputs.iter().zip(&layout.outputs).filter(|((_, writer), _)| *writer == SlotWriter::Definition).map(|(_, edge)| edge.value));
        places
    }

    /// The blocks whose initial write `events` marks: `registers` and `derived`, each the unit has, as block rows.
    fn blocks(&self) -> Vec<u32> {
        let layout = self.schedule.layout;
        let pins = &self.schedule.unit.pins;
        pins.registers.map(|_| Self::block(&layout.registers)).into_iter().chain(pins.derived.map(|_| Self::block(&layout.derived))).flatten().collect()
    }

    /// A block as a row (`UnitPlaces::BLOCK_WIDTH`).
    fn block(region: &BlockRegion) -> [u32; 4] {
        [region.value, region.previous, region.length, region.flags]
    }

    /// The `changed` byte of each internal net a member reads the `CHANGED` of, and what it is computed from, as change
    /// rows (`UnitPlaces::CHANGE_WIDTH`).
    fn changes(&self) -> Result<Vec<u32>, TranspileError> {
        let layout = self.schedule.layout;
        let state = &self.schedule.domain.state;
        let mut changes = Vec::new();
        for byte in &state.changed {
            let (region, slot, initial) = match self.schedule.places.net_place(&byte.about) {
                Some(NetPlace::Register(k)) => (&layout.registers, &state.registers[k], state.registers[k].initial.is_some()),
                Some(NetPlace::Derived(k)) => (&layout.derived, &state.derived[k], true),
                Some(NetPlace::Input(_) | NetPlace::Output(_)) | None => return Err(self.unsupported("a `changed` byte of a net with no slot")),
            };
            changes.extend([layout.derived.value + byte.offset, region.value + slot.offset, region.previous + slot.offset, slot.length, region.flags, u32::from(initial)]);
        }
        Ok(changes)
    }

    /// The trigger byte of each member reaction and the fired bytes of the event heads of its `on`: the trigger rows
    /// (`UnitPlaces::TRIGGER_WIDTH`) and the fired bytes they name.
    fn triggers(&self) -> Result<(Vec<u32>, Vec<u32>), TranspileError> {
        let schedule = &self.schedule;
        let (mut triggers, mut all_fired) = (Vec::new(), Vec::new());
        for byte in &schedule.domain.state.triggers {
            let instance = schedule.ir.instance(byte.about.instance);
            let plan = schedule.plans.get(instance.body().id().index()).and_then(Option::as_ref).ok_or_else(|| self.unsupported("a member with no plan"))?;
            let places = crate::print::fused::layout::MemberPlaces { domain: schedule.domain, layout: schedule.layout, unit: schedule.unit, instance, plan, index: schedule.places };
            let fired = places.on(byte.about.reaction).ok_or_else(|| self.unsupported(&format!("the `on` of reaction {} of {}", byte.about.reaction, instance.path())))?;
            triggers.extend([schedule.layout.derived.value + byte.offset, all_fired.len() as u32, fired.len() as u32]);
            all_fired.extend(fired.iter().copied());
        }
        Ok((triggers, all_fired))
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
            t.line("runtime::FlatState::load_function(work_, cx_, &Self::places_().evaluate_reads)?;");
            t.line("runtime::FusedGuard::defining(cx_, EVALUATE_FAULT, |member_| Self::definitions_(work_, memo, member_))?;");
            t.line("runtime::FlatState::store_function(work_, cx_, &Self::places_().evaluate_writes)");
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
            t.line("runtime::FlatState::load_function(work_, cx_, &Self::places_().evaluate_reads)?;");
            t.line("runtime::FusedGuard::defining(cx_, EVALUATE_FAULT, |member_| Self::marked_(work_, &marks_, member_))?;");
            t.line("runtime::FlatState::store_function(work_, cx_, &Self::places_().evaluate_writes)");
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
                t.line("let places_ = Self::places_();");
                t.line("memo_.begin(work_, &places_.tracked_ranges, &places_.written_ranges);");
                for (index, table) in definitions.iter().enumerate() {
                    t.line(&format!("for ((row_, guard_), of_) in {}.iter().zip({}).zip({}u32..) {{", table.rows_text(table.position), table.rows_text(guards + index), table.first));
                    t.indented(|t| {
                        t.line("*member_ = of_;");
                        t.line(&format!("memo_.run(work_, &places_.tracked_ranges, guard_, |work_| {}(work_, row_))?;", table.kernel));
                    });
                    t.line("}");
                }
                t.line("memo_.end(work_, &places_.tracked_ranges);");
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
            t.line("let places_ = Self::places_();");
            t.line("runtime::FlatState::blocks(work_, &places_.blocks);");
            t.line("runtime::FlatState::changes(work_, &places_.changes);");
            for table in events {
                Self::run_text(t, table);
            }
            t.line("Ok(runtime::FlatState::triggers(work_, &places_.triggers, &places_.fired))");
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
            t.line("runtime::FlatState::load_function(work_, cx_, &Self::places_().events_reads)?;");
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
            t.line("runtime::FlatState::load_reaction(work_, cx_, &Self::places_().react_reads)?;");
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
            t.line("let later_ = Self::places_().later()?;");
            t.line("runtime::FlatState::advance(work_, later_, groups_);");
            t.line("Self::definitions_(work_, memo_, &mut 0)?;");
            t.line("runtime::FlatState::settle(work_, later_);");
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

    /// What a later pass moves, as the rows of the sections `LATER` (one row, `UnitPlaces::LATER_WIDTH`),
    /// `LATER_INPUTS` (the `CHANGED` byte of each boundary input) and `LATER_OUTPUTS` (each boundary output,
    /// `UnitPlaces::OUTPUT_WIDTH`) of the unit `owner`.
    fn later_places(&self, owner: u32) -> [SectionRows; 3] {
        let layout = self.schedule.layout;
        let domain = self.schedule.domain;
        let mut committed = 0;
        let mut outputs = Vec::new();
        for ((output, edge), before) in domain.boundary.outputs.iter().zip(&layout.outputs).zip(&layout.output_before) {
            let statement = if output.writer == SlotWriter::Register {
                committed += 1;
                FusedSites::FAULT + committed
            } else {
                OutputPlace::DEFINED
            };
            outputs.extend([edge.value, edge.previous, edge.changed, *before, edge.length, statement]);
        }
        let mut later = Vec::from(Self::block(&layout.registers));
        later.extend([layout.next, domain.state.mask.0, domain.state.mask.1]);
        later.extend(Self::block(&layout.derived));
        later.push(layout.derived_before);
        [
            Self::place_rows(owner, TableSection::LATER, UnitPlaces::LATER_WIDTH, later),
            Self::place_rows(owner, TableSection::LATER_INPUTS, 1, layout.inputs.iter().map(|edge| edge.changed).collect()),
            Self::place_rows(owner, TableSection::LATER_OUTPUTS, UnitPlaces::OUTPUT_WIDTH, outputs),
        ]
    }

    /// The rows of the place section `kind` of the unit `owner`, each `width` words.
    fn place_rows(owner: u32, kind: u32, width: u32, cells: Vec<u32>) -> SectionRows {
        SectionRows { section: TableSection::new(owner, kind), width, cells }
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
            t.line("commits_.apply(next_, &Self::places_().slots, &mut |statement_, offset_, bytes_| groups_.push(statement_, offset_, bytes_))?;");
            if keeps_previous {
                t.line("runtime::MemberCommits::settle_previous(&state_[REGISTERS..REGISTERS + REGISTERS_SIZE], next_, &Self::places_().previous_slots);");
            }
            t.line("groups_.close(mark_, next_, MASK);");
            t.line("Ok(commits_.finished())");
        });
        t.line("}");
    }

    /// The register slots as `runtime::MemberCommits::apply` lands commits on them, in register order, and those a member
    /// reads the `PREVIOUS` of, as slot rows (`UnitPlaces::SLOT_WIDTH`).
    fn slots(&self) -> (Vec<u32>, Vec<u32>) {
        let state = &self.schedule.domain.state;
        let (mut slots, mut kept) = (Vec::new(), Vec::new());
        for (k, slot) in state.registers.iter().enumerate() {
            let previous = self.schedule.places.previous(&slot.net);
            let row = [slot.offset, slot.length, previous.unwrap_or(RegisterSlot::NO_PREVIOUS), state.mask.0 + k as u32 / 8, k as u32 % 8];
            slots.extend(row);
            if previous.is_some() {
                kept.extend(row);
            }
        }
        (slots, kept)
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

    /// The sections of the tracked form the unit `owner` reads: its places, every range a definition reads or writes
    /// (`TRACKED_RANGES`) and the ranges a definition writes (`WRITTEN_RANGES`); and its run tables, per definition
    /// table a guard per row, its write's range then the range of each read (`GUARDS<k>`).
    fn tracked(&self, owner: u32, definitions: &[ScheduleTable]) -> Result<(Vec<SectionRows>, Vec<SectionRows>), TranspileError> {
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
            guards.push(Self::place_rows(owner, TableSection::run(TableSection::GUARDS, index as u32), table.width as u32, cells));
        }
        written.sort_unstable();
        written.dedup();
        let tracked = ranges.ranges().iter().flat_map(|(at, length)| [*at, *length]).collect();
        Ok((vec![Self::place_rows(owner, TableSection::TRACKED_RANGES, UnitPlaces::RANGE_WIDTH, tracked), Self::place_rows(owner, TableSection::WRITTEN_RANGES, 1, written)], guards))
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
        let mut rows: Vec<SectionRows> = definitions.iter().chain(&events).chain(&reactions).map(|table| table.rows_of(owner)).collect();
        let guards = rows.len();
        let kernels = self.schedule.kernel_texts(&[RunKind::Definition, RunKind::Event, RunKind::Reaction])?;
        let evaluate = self.function(FusedUnitPlan::EVALUATE);
        let heads = self.function(FusedUnitPlan::EVENTS);
        let react = self.shape().reactions.iter().find(|r| r.name.as_str() == FusedUnitPlan::REACT).copied();
        let mut items = vec![format!("const WORK_SIZE: usize = {};", self.schedule.layout.size)];
        if let Some((_, function)) = &evaluate {
            items.push(format!("const EVALUATE_REPLAY: u32 = {};", self.evaluate_reads(function)?.len()));
            items.push(format!("const EVALUATE_FAULT: u32 = {};", self.write_places().len()));
        }
        let mut places = self.place_sections(owner, (evaluate.as_ref().map(|(_, f)| f), heads.as_ref().map(|(_, f)| f), react.as_ref()))?;
        if Self::defines(evaluate.is_some(), react.is_some(), self.schedule.domain.stability.is_closed()) {
            let (ranges, guard_rows) = self.tracked(owner, &definitions)?;
            places.extend(ranges);
            rows.extend(guard_rows);
        }
        if react.is_some() {
            items.push(self.registers_text());
            if self.schedule.domain.stability.is_closed() {
                items.push(format!("const PASS_LIMIT: usize = {};", self.schedule.layout.pass_limit));
                places.extend(self.later_places(owner));
            }
        }
        items.extend(definitions.iter().chain(&events).chain(&reactions).map(ScheduleTable::text));
        items.push(Self::row_kinds_text(owner, &rows));
        let read_rows = !rows.is_empty();
        rows.extend(places);
        for path in ["std::cell::RefCell", "piperine_abi::shape::index::WritePosition"] {
            uses.insert(path);
        }
        let mut arms: Vec<String> = Vec::new();
        arms.extend(evaluate.map(|(k, _)| format!("{k} => self.evaluate_(cx),")));
        arms.extend(heads.map(|(k, _)| format!("{k} => self.events_(cx),")));
        let parts = ModuleParts { kernels, items, arms, definitions, events, reactions, guards, read_rows, reacts: react.is_some(), closed: self.schedule.domain.stability.is_closed(), shape: shapes.prototype(&self.schedule.unit.builder, owner) };
        Ok(FusedModule { module: Self::module_name(self.index), name: Self::device_name(self.index, FusionMode::Full), text: self.module_text(&parts), rows })
    }

    /// The owner of the unit's sections and, when it reads run tables, the kind of each, at the position its loops
    /// name it by.
    fn row_kinds_text(owner: u32, rows: &[SectionRows]) -> String {
        let kinds: Vec<String> = rows.iter().map(|written| format!("{:#x}", written.section.kind())).collect();
        let widths: Vec<String> = rows.iter().map(|written| written.width.to_string()).collect();
        let owner = format!("const ROWS_OWNER: u32 = {owner:#x};");
        if kinds.is_empty() {
            owner
        } else {
            format!("{owner}\nstatic ROW_KINDS: [u32; {}] = [{}];\nstatic ROW_WIDTHS: [u32; {}] = [{}];", kinds.len(), kinds.join(", "), widths.len(), widths.join(", "))
        }
    }

    /// The place sections of the unit `owner` that `runtime::UnitPlaces` reads, each written, empty when the unit has
    /// no such place: the read lists of `evaluate`, `events` and `react` (given when the unit has them), the cells
    /// `evaluate` writes, the blocks, `changed` bytes and triggers of the event heads, and the register slots.
    fn place_sections(&self, owner: u32, (evaluate, heads, react): (Option<&RawFunction<'_>>, Option<&RawFunction<'_>>, Option<&RawReaction<'_>>)) -> Result<Vec<SectionRows>, TranspileError> {
        let words = |kind: u32, cells: Vec<u32>| Self::place_rows(owner, kind, 1, cells);
        let (mut evaluate_reads, mut evaluate_writes, mut events_reads, mut react_reads) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut blocks, mut changes, mut triggers, mut fired) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        if let Some(function) = evaluate {
            evaluate_reads = self.evaluate_reads(function)?;
            evaluate_writes = self.write_places();
        }
        if let Some(function) = heads {
            events_reads = self.read_places(function)?;
            (blocks, changes) = (self.blocks(), self.changes()?);
            (triggers, fired) = self.triggers()?;
        }
        if let Some(reaction) = react {
            for read in reaction.reads.iter() {
                react_reads.push(self.schedule.layout.frame_read(self.schedule.unit, read).ok_or_else(|| self.unsupported(&format!("a read of aspect {} of entry {} in `react`", read.aspect, read.index)))?);
            }
        }
        let (slots, previous_slots) = self.slots();
        let mut sections = vec![
            words(TableSection::EVALUATE_READS, evaluate_reads),
            words(TableSection::EVALUATE_WRITES, evaluate_writes),
            words(TableSection::EVENTS_READS, events_reads),
            words(TableSection::REACT_READS, react_reads),
            Self::place_rows(owner, TableSection::BLOCKS, UnitPlaces::BLOCK_WIDTH, blocks),
            Self::place_rows(owner, TableSection::CHANGES, UnitPlaces::CHANGE_WIDTH, changes),
            Self::place_rows(owner, TableSection::TRIGGERS, UnitPlaces::TRIGGER_WIDTH, triggers),
            words(TableSection::FIRED, fired),
            Self::place_rows(owner, TableSection::SLOTS, UnitPlaces::SLOT_WIDTH, slots),
            Self::place_rows(owner, TableSection::PREVIOUS_SLOTS, UnitPlaces::SLOT_WIDTH, previous_slots),
        ];
        if !Self::defines(evaluate.is_some(), react.is_some(), self.schedule.domain.stability.is_closed()) {
            sections.extend([Self::place_rows(owner, TableSection::TRACKED_RANGES, UnitPlaces::RANGE_WIDTH, Vec::new()), words(TableSection::WRITTEN_RANGES, Vec::new())]);
        }
        Ok(sections)
    }

    /// The associated function `places_`: the unit's places, read once from the table file.
    fn places_text(t: &mut Text) {
        t.line("/// The places of the unit, read once from the table file: its read lists, blocks, triggers, slots and ranges.");
        t.line("fn places_() -> &'static runtime::UnitPlaces {");
        t.indented(|t| {
            t.line("static PLACES: OnceLock<runtime::UnitPlaces> = OnceLock::new();");
            t.line(&format!(
                "PLACES.get_or_init(|| runtime::UnitPlaces::read({}(), ROWS_OWNER).unwrap_or_else(|fault| panic!(\"the places of the table file are refused: {{}}\", fault.message)))",
                Text::generated(LibraryPrinter::TABLES)
            ));
        });
        t.line("}");
    }

    /// The associated function `rows_`: the unit's run tables, read once from the table file.
    fn rows_text(t: &mut Text) {
        t.line("/// The run tables of the unit, read once from the table file: the rows of each section `ROW_KINDS` names, as wide as `ROW_WIDTHS` says.");
        t.line("fn rows_() -> &'static runtime::UnitRows {");
        t.indented(|t| {
            t.line("static ROWS: OnceLock<runtime::UnitRows> = OnceLock::new();");
            t.line(&format!(
                "ROWS.get_or_init(|| runtime::UnitRows::read({}(), ROWS_OWNER, &ROW_KINDS, &ROW_WIDTHS).unwrap_or_else(|fault| panic!(\"the run tables of the table file are refused: {{}}\", fault.message)))",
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
        t.line("");
        Self::places_text(t);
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
                t.line(&format!("k => Err(Fault::new(2, format!(\"{}: function {{k}} does not exist\"))),", Text::in_format(&name)));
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
                t.line(&format!("k => Err(Fault::new(2, format!(\"{}: reaction {{k}} does not exist\"))),", Text::in_format(&name)));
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
