//! One function or reaction called many times on one instance: the calls every section of chapter 8 is judged by.
//!
//! An `EntryPlan` is an entry with the points it is tried at. An `InstanceTrial` holds an instance and the plans of all its entries, for a result may
//! change because of a call of another one; an `EntryTrial` is an instance with one entry on trial. `steady` says whether equal reads give equal answers, whatever
//! was called before; the checks that compare a call under other conditions (elsewhere in memory, on another thread) start from its answers.

use piperine_abi::caller::DeviceHandle;
use piperine_abi::raw::{RawDeviceType, RawFailureMessage};
use piperine_abi::shape::specification::{CommitSiteSpecification, FunctionSpecification, PartialSpecification, ReactionSpecification, TypedRead, TypedWrite};
use piperine_abi::shape::view::ShapeView;
use piperine_abi::shape::write_floats::WriteFloats;

use crate::CheckOutcome;
use crate::guarded_call::{EntryAnswer, EntryBuffers, PartialDemand, PointReads};
use crate::instance::{DescriptorFields, InstanceRecipe};
use crate::operands::OperandPoint;
use crate::parameter_cone::PointSource;

/// Which of the two tables of code an entry is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// `functions`, run by `evaluate`.
    Function,
    /// `reactions`, run by `react`.
    Reaction,
}

impl EntryKind {
    /// The word for one entry.
    fn name(self) -> &'static str {
        match self {
            EntryKind::Function => "function",
            EntryKind::Reaction => "reaction",
        }
    }

    /// The section that asks equal reads to give equal answers.
    fn repeat_section(self) -> &'static str {
        match self {
            EntryKind::Function => "8.4",
            EntryKind::Reaction => "8.5",
        }
    }

    /// The entries of this kind of `device_type`, each by its label; `None` alone when there is none, or when the default shape cannot be read.
    pub fn entries(self, device_type: &'static RawDeviceType) -> Vec<Option<String>> {
        if DescriptorFields::check(device_type).is_err() {
            return vec![None];
        }
        let labels = self.labels(device_type);
        if labels.is_empty() { vec![None] } else { labels.into_iter().map(Some).collect() }
    }

    /// The label of each entry of this kind, in table order: its name, with its position when the name is empty or came before.
    fn labels(self, device_type: &RawDeviceType) -> Vec<String> {
        let shape = device_type.default_shape();
        let names: Vec<&str> = match self {
            EntryKind::Function => shape.functions.iter().map(|function| function.name.as_str()).collect(),
            EntryKind::Reaction => shape.reactions.iter().map(|reaction| reaction.name.as_str()).collect(),
        };
        let label = |(position, name): (usize, &&str)| {
            if name.is_empty() || names[..position].contains(name) { format!("{name}#{position}") } else { name.to_string() }
        };
        names.iter().enumerate().map(label).collect()
    }
}

/// One entry and the points it is tried at.
#[derive(Clone, Debug)]
pub struct EntryPlan {
    kind: EntryKind,
    position: u32,
    name: String,
    /// Its reads.
    pub reads: Vec<TypedRead>,
    /// Its writes; none for a reaction.
    pub writes: Vec<TypedWrite>,
    /// Where the floating-point values of each write are.
    pub floats: Vec<WriteFloats>,
    /// Its partials; none for a reaction.
    pub partials: Vec<PartialSpecification>,
    /// Its commit sites; none for a function.
    pub commit_sites: Vec<CommitSiteSpecification>,
    /// Whether it is a reaction that must be called once (ABI §8.5).
    pub irreversible: bool,
    /// Whether it is a function of the parameter cone, the only one that may ask for another shape (ABI §9.3).
    pub in_cone: bool,
    /// The points.
    pub points: Vec<OperandPoint>,
}

impl EntryPlan {
    /// The plan of a function.
    fn of_function(position: u32, view: &ShapeView<'_>, function: &FunctionSpecification<'_>, points: &[OperandPoint], in_cone: bool) -> EntryPlan {
        EntryPlan {
            kind: EntryKind::Function,
            position,
            name: function.name.to_string(),
            reads: function.reads.clone(),
            writes: function.writes.clone(),
            floats: function.writes.iter().map(|typed| view.write_floats(typed.write)).collect(),
            partials: function.partials.clone(),
            commit_sites: Vec::new(),
            irreversible: false,
            in_cone,
            points: points.to_vec(),
        }
    }

    /// The plan of a reaction: at each point one of the events that trigger it fired, as ABI §8.5 asks of the caller.
    fn of_reaction(position: u32, reaction: &ReactionSpecification<'_>, points: &[OperandPoint]) -> EntryPlan {
        let mut points = points.to_vec();
        for (point, event) in points.iter_mut().zip(reaction.triggering_events.iter().cycle()) {
            point.fire(event.position());
        }
        EntryPlan {
            kind: EntryKind::Reaction,
            position,
            name: reaction.name.to_string(),
            reads: reaction.reads.clone(),
            writes: Vec::new(),
            floats: Vec::new(),
            partials: Vec::new(),
            commit_sites: reaction.commit_sites.clone(),
            irreversible: reaction.irreversible,
            in_cone: false,
            points,
        }
    }

    /// The entry's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The position of the entry in its table.
    pub fn position(&self) -> u32 {
        self.position
    }

    /// Buffers for one frame of the entry, `offset` bytes after an aligned address.
    pub fn buffers(&self, offset: usize) -> EntryBuffers {
        EntryBuffers::new(&self.reads, &self.writes, self.partials.len(), offset)
    }

    /// The reads of the point at `at`.
    pub fn reads_at(&self, at: usize) -> PointReads<'_> {
        PointReads::of(&self.points[at], &self.reads)
    }

    /// Calls the entry on the instance of `handle` with `reads`, through `buffers`.
    pub fn call(&self, handle: &mut DeviceHandle, buffers: &mut EntryBuffers, reads: &PointReads<'_>, demand: PartialDemand) -> EntryAnswer {
        match self.kind {
            EntryKind::Function => buffers.evaluate(handle, self.position, reads.bytes(), demand).with_one_nan(&self.floats),
            EntryKind::Reaction => buffers.react(handle, self.position, reads.bytes()),
        }
    }

    /// `text` with the reads of the point at `at`, so that the call can be made again.
    pub fn at_point(&self, at: usize, text: &str) -> String {
        let reads = self.reads_at(at);
        let shown = |(typed, bytes): (&TypedRead, &Vec<u8>)| match <[u8; 8]>::try_from(bytes.as_slice()) {
            Ok(eight) => format!("{:?} {} = {:02x?} ({:e} as a real)", typed.read.aspect(), typed.read.index(), bytes, f64::from_le_bytes(eight)),
            Err(_) => format!("{:?} {} = {:02x?}", typed.read.aspect(), typed.read.index(), &bytes[..bytes.len().min(32)]),
        };
        let listed: Vec<String> = self.reads.iter().zip(reads.bytes()).map(shown).collect();
        format!("{text}; the reads: {}", if listed.is_empty() { "none".to_string() } else { listed.join(", ") })
    }
}

/// One instance, the plans of all its entries, functions first, and the buffers each entry is called through.
///
/// An entry keeps its buffers from one call to the next, so a device that keeps a pointer it was lent reads what the last call left there and not freed
/// memory. `FrameRules::pointers` is the check that finds it out.
pub struct InstanceTrial {
    handle: DeviceHandle,
    entries: Vec<EntryPlan>,
    buffers: Vec<EntryBuffers>,
}

impl InstanceTrial {
    /// The trial of the instance `handle` made by `recipe`.
    pub fn of(handle: DeviceHandle, recipe: &InstanceRecipe) -> Result<InstanceTrial, CheckOutcome> {
        let entries = {
            let view = ShapeView::of(handle.shape()).map_err(|unreadable| CheckOutcome::NotExercised(format!("the created shape cannot be read: {unreadable}")))?;
            let mut source = PointSource::new(&handle, &view);
            let points = source.points(&recipe.given());
            let tables = view.tables();
            let functions = (0..).zip(&tables.functions).map(|(position, function)| EntryPlan::of_function(position, &view, function, &points, source.cone().holds(position)));
            let reactions = (0..).zip(&tables.reactions).map(|(position, reaction)| EntryPlan::of_reaction(position, reaction, &points));
            functions.chain(reactions).collect()
        };
        Ok(InstanceTrial::with_plans(handle, entries))
    }

    /// The trial of `handle` by plans already made.
    fn with_plans(handle: DeviceHandle, entries: Vec<EntryPlan>) -> InstanceTrial {
        let buffers = entries.iter().map(|plan| plan.buffers(0)).collect();
        InstanceTrial { handle, entries, buffers }
    }

    /// The trial of another instance, `handle`, by the same plans.
    pub fn of_another(&self, handle: DeviceHandle) -> InstanceTrial {
        InstanceTrial::with_plans(handle, self.entries.clone())
    }

    /// Every plan.
    pub fn entries(&self) -> &[EntryPlan] {
        &self.entries
    }

    /// The instance.
    pub fn handle(&self) -> &DeviceHandle {
        &self.handle
    }

    /// The answer of the entry at `entry` at its point `at`, with the partials `demand` asks for.
    pub fn answer(&mut self, entry: usize, at: usize, demand: PartialDemand) -> EntryAnswer {
        let plan = &self.entries[entry];
        plan.call(&mut self.handle, &mut self.buffers[entry], &plan.reads_at(at), demand)
    }

    /// The answers of the entry at `entry` at the points `order` names, every partial wanted.
    fn answers_in(&mut self, entry: usize, order: &[usize]) -> Vec<EntryAnswer> {
        order.iter().map(|at| self.answer(entry, *at, PartialDemand::Every)).collect()
    }

    /// The answers of the entry at `entry` at every point.
    pub fn answers(&mut self, entry: usize) -> Vec<EntryAnswer> {
        (0..self.entries[entry].points.len()).map(|at| self.answer(entry, at, PartialDemand::Every)).collect()
    }

    /// How the answers of the entry at `entry` differ from `reference`; `None` when they do not.
    pub fn departure(&mut self, entry: usize, reference: &[EntryAnswer]) -> Option<String> {
        let answers = self.answers(entry);
        let difference = reference.iter().zip(&answers).enumerate().find_map(|(at, (one, two))| Some((at, one.difference(two)?)));
        difference.map(|(at, difference)| self.entries[entry].at_point(at, &difference))
    }

    /// The answers of the entry at `entry` when equal reads give equal answers: called again at once, in the other order, and after calls of every other
    /// entry at another point. Otherwise how two of them differ. An irreversible reaction is never called here.
    pub fn steady(&mut self, entry: usize) -> Result<Vec<EntryAnswer>, String> {
        let count = self.entries[entry].points.len();
        let reference = self.answers(entry);
        let orders: [(&str, Vec<usize>); 2] = [("called twice in a row", (0..count).flat_map(|at| [at, at]).collect()), ("called in another order", (0..count).rev().collect())];
        for (how, order) in orders {
            let answers = self.answers_in(entry, &order);
            let differs = order.iter().zip(&answers).find_map(|(at, answer)| Some((*at, reference[*at].difference(answer)?)));
            if let Some((at, difference)) = differs {
                return Err(self.entries[entry].at_point(at, &format!("{how}, {difference}")));
            }
        }
        for (at, answer) in reference.iter().enumerate() {
            self.call_others(entry, (at + 1) % count);
            let again = self.answer(entry, at, PartialDemand::Every);
            if let Some(difference) = answer.difference(&again) {
                return Err(self.entries[entry].at_point(at, &format!("after calls of the instance's other entries, {difference}")));
            }
        }
        Ok(reference)
    }

    /// Calls every entry but the one at `entry`, each at its point `at`.
    fn call_others(&mut self, entry: usize, at: usize) {
        for other in (0..self.entries.len()).filter(|other| *other != entry) {
            if !self.entries[other].irreversible {
                self.answer(other, at, PartialDemand::Every);
            }
        }
    }

    /// The entries whose answers are steady, each with them.
    pub fn steady_entries(&mut self) -> Vec<(usize, Vec<EntryAnswer>)> {
        let repeatable: Vec<usize> = (0..self.entries.len()).filter(|entry| !self.entries[*entry].irreversible).collect();
        repeatable.into_iter().filter_map(|entry| Some((entry, self.steady(entry).ok()?))).collect()
    }
}

/// An instance with one of its entries on trial.
pub struct EntryTrial {
    instance: InstanceTrial,
    chosen: usize,
    /// Buffers of earlier calls, kept because a device may have kept a pointer into them.
    earlier: Vec<EntryBuffers>,
}

impl EntryTrial {
    /// The trial of the entry `label` of `kind`; what the check answers when there is no such entry or no instance.
    pub fn open(device_type: &'static RawDeviceType, kind: EntryKind, label: Option<&str>) -> Result<EntryTrial, CheckOutcome> {
        DescriptorFields::check(device_type)?;
        let Some(label) = label else { return Err(CheckOutcome::NotApplicable(format!("the device type has no {}", kind.name()))) };
        let recipe = InstanceRecipe::working(device_type)?;
        let handle = recipe.create().map_err(|failure| CheckOutcome::NotExercised(failure.reason()))?;
        let instance = InstanceTrial::of(handle, &recipe)?;
        let position = kind.labels(device_type).iter().position(|known| known == label);
        let chosen = position.and_then(|position| instance.entries.iter().position(|plan| plan.kind == kind && plan.position as usize == position));
        let chosen = chosen.ok_or_else(|| CheckOutcome::NotExercised(format!("the created shape has no {} at that position", kind.name())))?;
        Ok(EntryTrial { instance, chosen, earlier: Vec::new() })
    }

    /// As `open`, for a check that calls the entry many times: an irreversible reaction is called once in all, by the check of section 8.5.
    pub fn open_repeatable(device_type: &'static RawDeviceType, kind: EntryKind, label: Option<&str>) -> Result<EntryTrial, CheckOutcome> {
        let trial = EntryTrial::open(device_type, kind, label)?;
        if trial.plan().irreversible {
            return Err(CheckOutcome::NotApplicable("the reaction is IRREVERSIBLE: it is called once, by the check of section 8.5".to_string()));
        }
        Ok(trial)
    }

    /// The plan of the entry on trial.
    pub fn plan(&self) -> &EntryPlan {
        &self.instance.entries[self.chosen]
    }

    /// The instance.
    pub fn handle(&self) -> &DeviceHandle {
        &self.instance.handle
    }

    /// The answers of the entry at every point.
    pub fn answers(&mut self) -> Vec<EntryAnswer> {
        self.instance.answers(self.chosen)
    }

    /// The answer of the entry at every point, each with the failure message the call left.
    pub fn messages(&mut self) -> Vec<(EntryAnswer, RawFailureMessage)> {
        let points = self.plan().points.len();
        let answered = |at| (self.answer(at, PartialDemand::Every), *self.instance.buffers[self.chosen].message());
        (0..points).map(answered).collect()
    }

    /// The answer at the point `at`, with the partials `demand` asks for.
    pub fn answer(&mut self, at: usize, demand: PartialDemand) -> EntryAnswer {
        self.instance.answer(self.chosen, at, demand)
    }

    /// The answer at `point`, which need not be one of the plan's.
    pub fn answer_at(&mut self, point: &OperandPoint) -> EntryAnswer {
        let plan = &self.instance.entries[self.chosen];
        plan.call(&mut self.instance.handle, &mut self.instance.buffers[self.chosen], &PointReads::of(point, &plan.reads), PartialDemand::Every)
    }

    /// The answer at the point `at` through buffers of its own, `offset` bytes after an aligned address, and what the call wrote that is not its own.
    pub fn watched_answer(&mut self, at: usize, offset: usize) -> (EntryAnswer, Option<String>) {
        let plan = &self.instance.entries[self.chosen];
        let (mut buffers, reads) = (plan.buffers(offset), plan.reads_at(at));
        let answer = plan.call(&mut self.instance.handle, &mut buffers, &reads, PartialDemand::Every);
        let outside = buffers.written_outside(reads.bytes());
        self.earlier.push(buffers);
        (answer, outside)
    }

    /// The answer at the point `next` after a call at the point `at` through other buffers, which are filled with another pattern in between.
    pub fn answer_after_reuse(&mut self, at: usize, next: usize) -> EntryAnswer {
        let plan = &self.instance.entries[self.chosen];
        let (earlier_reads, reads) = (plan.reads_at(at), plan.reads_at(next));
        let (mut earlier, mut later) = (plan.buffers(0), plan.buffers(0));
        plan.call(&mut self.instance.handle, &mut earlier, &earlier_reads, PartialDemand::Every);
        earlier.replace_contents();
        let answer = plan.call(&mut self.instance.handle, &mut later, &reads, PartialDemand::Every);
        self.earlier.extend([earlier, later]);
        answer
    }

    /// The answers of the entry when they are steady (`InstanceTrial::steady`).
    pub fn steady(&mut self) -> Result<Vec<EntryAnswer>, String> {
        self.instance.steady(self.chosen)
    }

    /// The steady answers, for a check that compares others with them; what it answers when they are not steady, or when no call did what was asked.
    pub fn reference(&mut self) -> Result<Vec<EntryAnswer>, CheckOutcome> {
        let section = self.plan().kind.repeat_section();
        let answers = self.steady().map_err(|_| CheckOutcome::NotExercised(format!("equal reads do not give equal results: section {section} fails")))?;
        if answers.iter().any(EntryAnswer::is_done) { Ok(answers) } else { Err(EntryTrial::never_done(&answers)) }
    }

    /// The outcome of a check that got no result at any point.
    pub fn never_done(answers: &[EntryAnswer]) -> CheckOutcome {
        let text = answers.iter().find_map(EntryAnswer::failure_text).unwrap_or("");
        CheckOutcome::NotExercised(format!("none of the {} points tried gave a result; the first message is \"{text}\"", answers.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_devices::{SampleDefect, SampleDevice};

    #[test]
    fn a_sound_device_is_steady_and_one_that_keeps_state_is_not() {
        let trial = |defect, label| EntryTrial::open(SampleDevice::device_type(defect), EntryKind::Function, Some(label)).unwrap_or_else(|outcome| panic!("{outcome:?}"));
        assert!(trial(SampleDefect::None, "current").steady().is_ok());
        let counts = trial(SampleDefect::CountsCalls, "current").steady().expect_err("each call adds one");
        assert!(counts.starts_with("called twice in a row, write 0 holds"), "{counts}");
        let uses = trial(SampleDefect::UsesAnotherFunction, "current").steady().expect_err("it uses what `threshold` left");
        assert!(uses.starts_with("after calls of the instance's other entries, write 0 holds"), "{uses}");
        assert!(uses.contains("the reads: ContinuousPinValue 0 = "), "{uses}");
    }

    #[test]
    fn a_device_without_reactions_is_not_judged_by_the_rules_of_reactions() {
        let device_type = SampleDevice::device_type(SampleDefect::NoReaction);
        assert_eq!(EntryKind::Reaction.entries(device_type), [None]);
        let answer = EntryTrial::open(device_type, EntryKind::Reaction, None).err();
        assert_eq!(answer, Some(CheckOutcome::NotApplicable("the device type has no reaction".to_string())));
        assert_eq!(EntryKind::Function.entries(device_type).len(), 3);
    }
}
