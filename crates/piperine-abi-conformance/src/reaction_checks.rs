//! The checks common to every entry, made on reactions, and those of `destroy`, `react` and threads (ABI §8.1, §8.3, §8.5, §8.6, §12).

use piperine_abi::seconds::Seconds;
use std::sync::Barrier;

use piperine_abi::caller::DeviceHandle;
use piperine_abi::raw::RawDeviceType;
use piperine_abi::shape::specification::{Aspect, LeastDelay};
use piperine_abi::shape::view::ShapeView;

use crate::entry_trial::{EntryKind, EntryPlan, EntryTrial, InstanceTrial};
use crate::frame_rules::FrameRules;
use crate::guarded_call::{EntryAnswer, PartialDemand, RecordedCommit};
use crate::instance::{CreationFailure, InstanceRecipe};
use crate::{CheckOutcome, ConformanceCheck};

/// The checks of this module, in the order of the sections they hold.
pub const CHECKS: &[ConformanceCheck] = &[
    ConformanceCheck { section: "8.1.1", entries: ReactionRules::reactions, judge: |device_type, label| FrameRules::failures(device_type, EntryKind::Reaction, label) },
    ConformanceCheck { section: "8.1.2", entries: ReactionRules::reactions, judge: |device_type, label| FrameRules::pointers(device_type, EntryKind::Reaction, label) },
    ConformanceCheck { section: "8.1.3", entries: ReactionRules::reactions, judge: |device_type, label| FrameRules::buffers(device_type, EntryKind::Reaction, label) },
    ConformanceCheck { section: "8.1.4", entries: ReactionRules::reactions, judge: |device_type, label| FrameRules::messages(device_type, EntryKind::Reaction, label) },
    ConformanceCheck { section: "8.3", entries: ConformanceCheck::whole, judge: |device_type, _| InstanceRules::destroyed(device_type) },
    ConformanceCheck { section: "8.5", entries: ReactionRules::reactions, judge: ReactionRules::reaction },
    ConformanceCheck { section: "8.6", entries: ReactionRules::reactions, judge: ReactionRules::commits },
    ConformanceCheck { section: "12.2", entries: ConformanceCheck::whole, judge: |device_type, _| InstanceRules::two_threads(device_type) },
    ConformanceCheck { section: "12.5", entries: ConformanceCheck::whole, judge: |device_type, _| InstanceRules::migration(device_type) },
    ConformanceCheck { section: "12.6", entries: ConformanceCheck::whole, judge: |device_type, _| InstanceRules::creation(device_type) },
];

/// How the sections on `react` and on its commits are judged.
struct ReactionRules;

impl ReactionRules {
    /// The reactions of `device_type`, by label.
    fn reactions(device_type: &'static RawDeviceType) -> Vec<Option<String>> {
        EntryKind::Reaction.entries(device_type)
    }

    /// ABI §8.5: equal reads give equal commits, and every commit names a commit site and writes inside its range.
    fn reaction(device_type: &'static RawDeviceType, label: Option<&str>) -> CheckOutcome {
        let mut trial = match EntryTrial::open(device_type, EntryKind::Reaction, label) {
            Ok(trial) => trial,
            Err(outcome) => return outcome,
        };
        if trial.plan().irreversible {
            return Self::irreversible(&mut trial);
        }
        let answers = trial.answers();
        for (at, answer) in answers.iter().enumerate() {
            if let Some(cause) = Self::answer_defect(trial.plan(), answer) {
                return CheckOutcome::Failed(trial.plan().at_point(at, &cause));
            }
        }
        match trial.steady() {
            Err(cause) => CheckOutcome::Failed(format!("its commits depend on more than the bytes it reads: {cause}")),
            Ok(answers) if !answers.iter().any(EntryAnswer::is_done) => EntryTrial::never_done(&answers),
            Ok(_) => CheckOutcome::Passed,
        }
    }

    /// An `IRREVERSIBLE` reaction, called once: its commits are judged, and what a second call would show is said to be unseen.
    fn irreversible(trial: &mut EntryTrial) -> CheckOutcome {
        /// The point of the call: the first of an ordinary size.
        const POINT: usize = 1;
        let answer = trial.answer(POINT, PartialDemand::Every);
        let defect = Self::answer_defect(trial.plan(), &answer);
        match defect.or_else(|| Self::commit_defect(trial.handle(), trial.plan(), answer.commits())) {
            Some(cause) => CheckOutcome::Failed(trial.plan().at_point(POINT, &cause)),
            None => CheckOutcome::NotExercised("the reaction is IRREVERSIBLE and was called once: its commits keep sections 8.5 and 8.6, whether equal reads repeat them is not known".to_string()),
        }
    }

    /// What of `answer` section 8.5 does not allow.
    fn answer_defect(plan: &EntryPlan, answer: &EntryAnswer) -> Option<String> {
        match answer {
            EntryAnswer::Forbidden(refusal) => Some(refusal.clone()),
            EntryAnswer::NeedsAnotherShape(text) => Some(format!("it answers RESHAPE (\"{text}\"), which a reaction may not")),
            _ => answer.commits().iter().find_map(|commit| Self::range_defect(plan, commit)),
        }
    }

    /// Where `commit` leaves the commit sites of `plan`.
    fn range_defect(plan: &EntryPlan, commit: &RecordedCommit) -> Option<String> {
        let Some(site) = plan.commit_sites.get(commit.commit_site as usize) else {
            return Some(format!("a commit names the commit site {}, and the reaction declares {}", commit.commit_site, plan.commit_sites.len()));
        };
        let end = u64::from(commit.offset) + commit.bytes.len() as u64;
        let allowed = u64::from(site.offset)..=u64::from(site.offset) + u64::from(site.length);
        if commit.offset >= site.offset && allowed.contains(&end) {
            return None;
        }
        Some(format!("a commit through the commit site {} writes bytes {} to {end}, outside its range {} to {}", commit.commit_site, commit.offset, site.offset, allowed.end()))
    }

    /// ABI §8.6: each commit names an element its target has, and comes no earlier than its site promises.
    fn commits(device_type: &'static RawDeviceType, label: Option<&str>) -> CheckOutcome {
        let mut trial = match EntryTrial::open_repeatable(device_type, EntryKind::Reaction, label) {
            Ok(trial) => trial,
            Err(outcome) => return outcome,
        };
        let answers = trial.answers();
        for (at, answer) in answers.iter().enumerate() {
            if let Some(cause) = Self::commit_defect(trial.handle(), trial.plan(), answer.commits()) {
                return CheckOutcome::Failed(trial.plan().at_point(at, &cause));
            }
        }
        if answers.iter().all(|answer| answer.commits().is_empty()) {
            return CheckOutcome::NotExercised(format!("the reaction made no commit at the {} points tried", answers.len()));
        }
        CheckOutcome::Passed
    }

    /// The first of `commits` that section 8.6 does not allow. One that names no commit site is left to section 8.5.
    fn commit_defect(handle: &DeviceHandle, plan: &EntryPlan, commits: &[RecordedCommit]) -> Option<String> {
        let view = ShapeView::of(handle.shape()).ok()?;
        commits.iter().find_map(|commit| {
            let site = plan.commit_sites.get(commit.commit_site as usize)?;
            let single = site.target.aspect() != Aspect::DiscretePinValue;
            let elements = if single { None } else { view.tables().discrete_pins.get(site.target.index() as usize).and_then(|pin| pin.element_count) };
            Self::element_defect(commit, elements).or_else(|| Self::delay_defect(commit, Self::constant_promise(&view, site.minimum_delay)))
        })
    }

    /// The seconds a site promises when its pin holds them from the start and no function writes it; 0 for no promise, and
    /// for a promise a function computes from parameters, which the check does not judge: it does not know which values
    /// the function read.
    fn constant_promise(view: &ShapeView<'_>, promise: LeastDelay) -> f64 {
        let LeastDelay::Pin(pin) = promise else { return 0.0 };
        let written = view.functions().any(|(_, function)| function.writes.iter().any(|write| write.write.aspect() == Aspect::DiscretePinValue && write.write.index() == pin.position()));
        let held = view.tables().discrete_pins.get(pin.position() as usize).filter(|_| !written).and_then(|row| row.initial_value);
        held.and_then(|bytes| bytes.get(..8)?.try_into().ok()).map_or(0.0, f64::from_le_bytes)
    }

    /// Whether `commit` names an element its target, an array of `elements` or a single value, does not have.
    fn element_defect(commit: &RecordedCommit, elements: Option<u64>) -> Option<String> {
        let (site, element) = (commit.commit_site, commit.element);
        match elements {
            Some(count) if element >= count => Some(format!("a commit through the commit site {site} names the element {element} of an array of {count}")),
            None if element != 0 => Some(format!("a commit through the commit site {site} names the element {element}, and its target is no array")),
            _ => None,
        }
    }

    /// Whether `commit` has no delay a queue can hold, or a smaller one than its site promises.
    fn delay_defect(commit: &RecordedCommit, promised: f64) -> Option<String> {
        let (site, after) = (commit.commit_site, commit.after);
        if after.is_nan() {
            return Some(format!("a commit through the commit site {site} has the delay NaN"));
        }
        (promised > 0.0 && after < promised).then(|| {
            let [after, promised] = Seconds::apart(after, promised);
            format!("a commit through the commit site {site} comes after {after}, and the site promises at least {promised}")
        })
    }
}

/// The steady answers of one entry, after its place in the trial of its instance.
type SteadyAnswers = (usize, Vec<EntryAnswer>);

/// How the sections on many instances of a device type are judged.
struct InstanceRules;

impl InstanceRules {
    /// The instances created and destroyed beside a living one.
    const OTHER_INSTANCES: usize = 64;
    /// The rounds in which two instances are called at the same time.
    const ROUNDS: usize = 16;

    /// A living instance and its steady entries; what the check answers when there is none, or when nothing it gives repeats.
    fn with_answers(device_type: &'static RawDeviceType) -> Result<(InstanceRecipe, InstanceTrial, Vec<SteadyAnswers>), CheckOutcome> {
        let recipe = InstanceRecipe::working(device_type)?;
        let mut instance = InstanceTrial::of(Self::create(&recipe)?, &recipe)?;
        let steady = instance.steady_entries();
        if instance.entries().iter().all(|plan| plan.irreversible) {
            return Err(CheckOutcome::NotApplicable("the device type has no function, and no reaction that may be called twice".to_string()));
        }
        if steady.is_empty() {
            return Err(CheckOutcome::NotExercised("no entry gives equal results for equal reads: sections 8.4 and 8.5 say which".to_string()));
        }
        Ok((recipe, instance, steady))
    }

    /// One more instance of `recipe`.
    fn create(recipe: &InstanceRecipe) -> Result<DeviceHandle, CheckOutcome> {
        recipe.create().map_err(|failure| CheckOutcome::NotExercised(failure.reason()))
    }

    /// How `instance` departs from the answers in `steady`.
    fn departure(instance: &mut InstanceTrial, steady: &[SteadyAnswers]) -> Option<String> {
        steady.iter().find_map(|(entry, reference)| {
            let difference = instance.departure(*entry, reference)?;
            Some(format!("{}: {difference}", instance.entries()[*entry].name()))
        })
    }

    /// ABI §8.3: an instance destroyed takes nothing with it that another one uses.
    fn destroyed(device_type: &'static RawDeviceType) -> CheckOutcome {
        Self::destroyed_beside_another(device_type).unwrap_or_else(|outcome| outcome)
    }

    /// The outcome of instances created, called and destroyed beside a living one.
    fn destroyed_beside_another(device_type: &'static RawDeviceType) -> Result<CheckOutcome, CheckOutcome> {
        let (recipe, mut living, steady) = Self::with_answers(device_type)?;
        for _ in 0..Self::OTHER_INSTANCES {
            let mut other = living.of_another(Self::create(&recipe)?);
            if let Some((entry, _)) = steady.first() {
                other.answer(*entry, 0, PartialDemand::Every);
            }
            drop(other);
            if ShapeView::of(living.handle().shape()).is_err() {
                return Err(CheckOutcome::NotExercised("the shape of a living instance can no longer be read: section 3.2 fails".to_string()));
            }
        }
        Ok(match Self::departure(&mut living, &steady) {
            Some(difference) => CheckOutcome::Failed(format!("once {} other instances were destroyed, a living one gives other results: {difference}", Self::OTHER_INSTANCES)),
            None => CheckOutcome::Passed,
        })
    }

    /// ABI §12.2: two instances made alike give the same results, one after the other and at the same time on two threads.
    fn two_threads(device_type: &'static RawDeviceType) -> CheckOutcome {
        Self::two_instances(device_type).unwrap_or_else(|outcome| outcome)
    }

    /// The outcome of a second instance beside the first.
    fn two_instances(device_type: &'static RawDeviceType) -> Result<CheckOutcome, CheckOutcome> {
        let (recipe, mut first, steady) = Self::with_answers(device_type)?;
        let mut second = first.of_another(Self::create(&recipe)?);
        if let Some(difference) = Self::departure(&mut second, &steady) {
            return Ok(CheckOutcome::Failed(format!("two instances made with the same values share state, for they give different results: {difference}")));
        }
        let moved = std::thread::scope(|scope| scope.spawn(|| Self::departure(&mut second, &steady)).join());
        if !matches!(moved, Ok(None)) {
            return Err(CheckOutcome::NotExercised("an instance gives other results on another thread than its creator's: section 12.5 fails".to_string()));
        }
        Ok(match Self::at_the_same_time(&mut first, &mut second, &steady) {
            Some(difference) => CheckOutcome::Failed(format!("two instances called at the same time on two threads share state, for one gives other results than alone: {difference}")),
            None => CheckOutcome::Passed,
        })
    }

    /// How one of two instances departs from `steady` while both are called, each on a thread of its own.
    fn at_the_same_time(first: &mut InstanceTrial, second: &mut InstanceTrial, steady: &[SteadyAnswers]) -> Option<String> {
        let start = Barrier::new(2);
        let rounds = |instance: &mut InstanceTrial| {
            let mut found = None;
            for _ in 0..Self::ROUNDS {
                start.wait();
                found = found.or_else(|| Self::departure(instance, steady));
            }
            found
        };
        let ended = "the thread ended without an answer".to_string();
        std::thread::scope(|scope| {
            let other = scope.spawn(|| rounds(second));
            let own = rounds(first);
            own.or_else(|| other.join().unwrap_or(Some(ended)))
        })
    }

    /// ABI §12.6: `create` is called for one device type from two threads at the same time, and every instance answers as the first did.
    fn creation(device_type: &'static RawDeviceType) -> CheckOutcome {
        match Self::with_answers(device_type) {
            Ok((recipe, first, steady)) => Self::created_at_the_same_time(&recipe, &first, &steady),
            Err(outcome) => outcome,
        }
    }

    /// The outcome of instances created on two threads at the same time. Each is called by the thread of the check, once both threads ended.
    fn created_at_the_same_time(recipe: &InstanceRecipe, first: &InstanceTrial, steady: &[SteadyAnswers]) -> CheckOutcome {
        let start = Barrier::new(2);
        let creations = || -> Vec<Result<DeviceHandle, CreationFailure>> {
            (0..Self::ROUNDS)
                .map(|_| {
                    start.wait();
                    recipe.create()
                })
                .collect()
        };
        let created = std::thread::scope(|scope| {
            let other = scope.spawn(creations);
            let mut created = creations();
            other.join().map(|others| {
                created.extend(others);
                created
            })
        });
        let Ok(created) = created else { return CheckOutcome::Failed("a thread that created instances ended without an answer".to_string()) };
        for creation in created {
            let handle = match creation {
                Ok(handle) => handle,
                Err(failure) => return CheckOutcome::Failed(format!("`create` gives an instance on one thread and none while two threads call it: {failure:?}")),
            };
            if let Some(difference) = Self::departure(&mut first.of_another(handle), steady) {
                return CheckOutcome::NotExercised(format!("two instances made with the same values give different results, on one thread or on two: {difference}"));
            }
        }
        CheckOutcome::Passed
    }

    /// ABI §12.5: an instance is called and destroyed on other threads than the one that created it.
    fn migration(device_type: &'static RawDeviceType) -> CheckOutcome {
        match Self::with_answers(device_type) {
            Ok((_, instance, steady)) => Self::moved(instance, &steady),
            Err(outcome) => outcome,
        }
    }

    /// The outcome of `instance` called on one new thread and destroyed on another.
    fn moved(mut instance: InstanceTrial, steady: &[SteadyAnswers]) -> CheckOutcome {
        let (difference, instance) = match std::thread::scope(|scope| scope.spawn(|| (Self::departure(&mut instance, steady), instance)).join()) {
            Ok(called) => called,
            Err(_) => return CheckOutcome::Failed("the thread that called the instance ended without an answer".to_string()),
        };
        if let Some(difference) = difference {
            return CheckOutcome::Failed(format!("the instance gives other results on another thread than its creator's: {difference}"));
        }
        match std::thread::spawn(move || drop(instance)).join() {
            Ok(()) => CheckOutcome::Passed,
            Err(_) => CheckOutcome::Failed("the thread that destroyed the instance ended without an answer".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_devices::{SampleDefect, SampleDevice, SampleReport};

    /// A commit through the first site, of one byte, now.
    struct CommitCases;

    impl CommitCases {
        fn commit() -> RecordedCommit {
            RecordedCommit { commit_site: 0, element: 0, offset: 0, bytes: vec![1], after: 0.0 }
        }
    }

    #[test]
    fn a_reaction_with_memory_is_reported() {
        let report = SampleReport::of(SampleDefect::ReactionKeepsState);
        assert_eq!(report.failed_sections(), ["8.5"]);
        assert!(report.cause("8.5").starts_with("its commits depend on more than the bytes it reads: called twice in a row, it commits "), "{}", report.cause("8.5"));
    }

    #[test]
    fn a_commit_outside_its_site_is_reported() {
        let trial = EntryTrial::open(SampleDevice::device_type(SampleDefect::None), EntryKind::Reaction, Some("compare")).unwrap_or_else(|outcome| panic!("{outcome:?}"));
        let defect = |commit: RecordedCommit| ReactionRules::range_defect(trial.plan(), &commit);
        assert_eq!(defect(CommitCases::commit()), None);
        let beyond = defect(RecordedCommit { offset: 1, ..CommitCases::commit() });
        assert_eq!(beyond.as_deref(), Some("a commit through the commit site 0 writes bytes 1 to 2, outside its range 0 to 1"));
        assert!(defect(RecordedCommit { bytes: vec![1, 2], ..CommitCases::commit() }).is_some());
        assert!(defect(RecordedCommit { commit_site: 1, ..CommitCases::commit() }).is_some_and(|cause| cause.ends_with("the reaction declares 1")));
        let commits = EntryAnswer::Committed { finish: false, commits: vec![RecordedCommit { offset: 1, ..CommitCases::commit() }] };
        assert!(ReactionRules::answer_defect(trial.plan(), &commits).is_some());
        assert!(ReactionRules::answer_defect(trial.plan(), &EntryAnswer::NeedsAnotherShape("no".to_string())).is_some());
    }

    #[test]
    fn an_element_the_target_does_not_have_is_reported() {
        let third = RecordedCommit { element: 3, ..CommitCases::commit() };
        assert!(ReactionRules::element_defect(&third, Some(3)).is_some_and(|cause| cause.ends_with("the element 3 of an array of 3")));
        assert_eq!(ReactionRules::element_defect(&third, Some(4)), None);
        assert!(ReactionRules::element_defect(&third, None).is_some());
        assert!(ReactionRules::delay_defect(&RecordedCommit { after: f64::NAN, ..CommitCases::commit() }, 0.0).is_some());
        assert_eq!(ReactionRules::delay_defect(&RecordedCommit { after: 1e-9, ..CommitCases::commit() }, 1e-9), None);
    }

    #[test]
    fn a_commit_earlier_than_its_site_allows_is_reported() {
        let report = SampleReport::of(SampleDefect::CommitsEarly);
        assert_eq!(report.failed_sections(), ["8.6"]);
        assert!(report.cause("8.6").starts_with("a commit through the commit site 0 comes after 0 s, and the site promises at least 1 ns"), "{}", report.cause("8.6"));
    }

    #[test]
    fn a_device_with_a_global_counter_is_reported() {
        let report = SampleReport::of(SampleDefect::CountsInstances);
        assert_eq!(report.failed_sections(), ["12.2"]);
        assert!(report.cause("12.2").contains("share state"), "{}", report.cause("12.2"));
    }

    #[test]
    fn a_device_bound_to_its_thread_is_reported() {
        let report = SampleReport::of(SampleDefect::KeepsThread);
        assert_eq!(report.failed_sections(), ["12.5"]);
        assert!(matches!(report.outcomes("12.2")[..], [CheckOutcome::NotExercised(why)] if why.ends_with("section 12.5 fails")));
    }

    #[test]
    fn a_device_type_created_on_one_thread_alone_is_reported() {
        let report = SampleReport::of(SampleDefect::CreatesOnOneThread);
        assert_eq!(report.failed_sections(), ["12.6"]);
        assert!(report.cause("12.6").contains("another thread creates instances already"), "{}", report.cause("12.6"));
    }

    #[test]
    fn a_destroyed_instance_that_changes_another_is_reported() {
        let report = SampleReport::of(SampleDefect::DestroyChangesOthers);
        assert_eq!(report.failed_sections(), ["8.3"]);
        assert!(report.cause("8.3").starts_with("once 64 other instances were destroyed, a living one gives other results: current: "), "{}", report.cause("8.3"));
    }

    #[test]
    fn an_irreversible_reaction_is_called_once_and_said_so() {
        let report = SampleReport::of(SampleDefect::Irreversible);
        assert_eq!(report.failed_sections(), Vec::<&str>::new());
        assert_eq!(SampleDevice::irreversible_calls(), 1, "one call in the whole run");
        assert!(matches!(report.outcome("8.5", "compare"), CheckOutcome::NotExercised(why) if why.contains("was called once")));
        assert!(matches!(report.outcome("8.6", "compare"), CheckOutcome::NotApplicable(_)));
    }

    #[test]
    fn a_sound_reaction_passes() {
        let report = SampleReport::of(SampleDefect::None);
        for section in ["8.1.2", "8.1.3", "8.5", "8.6"] {
            assert_eq!(*report.outcome(section, "compare"), CheckOutcome::Passed, "{section}");
        }
        for section in ["8.3", "12.2", "12.5", "12.6"] {
            assert_eq!(report.outcomes(section), [&CheckOutcome::Passed], "{section}");
        }
    }
}
