//! The device ABI checked from outside: what a library that exports device types is held to, one line per check.
//!
//! - `shape_checks`: the library, its shapes and `create`.
//! - `evaluate_checks`: the rules common to every entry, and `evaluate`.
//! - `reaction_checks`: `react`, `destroy` and threads.
//! - `frame_rules`: how the rules common to every entry are judged, for functions and reactions alike.
//! - `operands`: the bytes the checks give the entries.
//! - `parameter_cone`: which values of a parameter the device admits, and the points an entry is called at.
//! - `instance`: making instances, and why `create` gave none.
//! - `entry_trial`: one entry called many times on one instance.
//! - `guarded_call`: one call over buffers whose surroundings are watched.
//!
//! The host opens the library and hands its device types to `LibraryConformance`, which runs the checks of the three modules in order and tells a
//! `ConformanceSink` of each one before it starts and after it ends: a device that ends the process is then named by the last check that started. After the
//! last device type come the sections no check of the kit can see, each with the reason.
//!
//! The kit calls a device through `DeviceHandle`, as the solvers do, and holds no `unsafe`. A check that needs a section another check judges answers
//! `NotExercised` and names that section, so a device broken in one way fails one section.
//!
//! Data path: `RawDeviceType` → `InstanceRecipe` → `EntryTrial` → `EntryAnswer` → `ConformanceLine`.

#![deny(missing_docs)]

mod entry_trial;
pub mod evaluate_checks;
mod frame_rules;
mod guarded_call;
mod instance;
pub mod operands;
mod parameter_cone;
pub mod reaction_checks;
#[cfg(test)]
mod sample_devices;
pub mod shape_checks;

use piperine_abi::raw::RawDeviceType;

/// What a library is held to: the device types of a library a loader opened.
pub struct LibraryConformance {
    device_types: Vec<&'static RawDeviceType>,
}

/// One check: the section of the ABI it holds, the entries of a device type it looks at, and how it judges one.
pub struct ConformanceCheck {
    /// The section, as `docs/abi/` numbers it: `8.1.3`.
    pub section: &'static str,
    /// What of a device type is judged, one line each: a function or a reaction by its name, `None` for the device type itself.
    pub entries: fn(&'static RawDeviceType) -> Vec<Option<String>>,
    /// Judges one entry.
    pub judge: fn(&'static RawDeviceType, Option<&str>) -> CheckOutcome,
}

/// A section the kit cannot see, and why.
pub struct HiddenSection {
    /// The section, as `docs/abi/` numbers it.
    pub section: &'static str,
    /// Why no call of a device shows whether it is kept.
    pub reason: &'static str,
}

impl HiddenSection {
    /// What a line of a hidden section says in place of a device type.
    pub const DEVICE_TYPE: &'static str = "every device type";

    /// Every hidden section, in the order of the ABI.
    pub const ALL: &'static [HiddenSection] = &[
        HiddenSection { section: "1.1", reason: "a struct laid out otherwise is read as other values, so a wrong layout shows as another failure or as none" },
        HiddenSection { section: "2.1", reason: "the loader finds the symbol; that the library stays valid and unwritten until the process ends is not seen" },
        HiddenSection { section: "11.3", reason: "the loader refuses a library of another minor version or size before the kit has a device type" },
        HiddenSection { section: "11.5", reason: "the loader refuses a library of another revision before the kit has a device type" },
        HiddenSection { section: "12.3", reason: "a commit made after its call returned, or on another thread, reaches no queue the kit still holds" },
        HiddenSection { section: "12.7", reason: "state a library keeps shows only when a result depends on it, which sections 8.4, 8.5 and 12.2 judge" },
        HiddenSection { section: "12.8", reason: "a thread that still runs after `destroy` leaves nothing the kit reads" },
    ];
}

impl HiddenSection {
    /// Tells `report` that the section was not seen.
    fn report_to(&self, report: &mut dyn ConformanceSink) {
        report.starting(CheckName { section: self.section, device_type: Self::DEVICE_TYPE, entry: None });
        let outcome = CheckOutcome::NotExercised(self.reason.to_string());
        report.finished(&ConformanceLine { section: self.section, device_type: Self::DEVICE_TYPE.to_string(), entry: None, outcome });
    }
}

/// A check about to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckName<'a> {
    /// The section it holds.
    pub section: &'static str,
    /// The device type.
    pub device_type: &'a str,
    /// The function or the reaction, `None` for the device type itself.
    pub entry: Option<&'a str>,
}

/// The result of one check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConformanceLine {
    /// The section it held.
    pub section: &'static str,
    /// The device type.
    pub device_type: String,
    /// The function or the reaction, `None` for the device type itself.
    pub entry: Option<String>,
    /// How it ended.
    pub outcome: CheckOutcome,
}

/// How a check ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    /// The device keeps the section.
    Passed,
    /// It breaks it, in the way the text says.
    Failed(String),
    /// The section does not speak of this device, for the reason given.
    NotApplicable(String),
    /// The section could not be seen at any point tried, for the reason given: neither a pass nor a failure.
    NotExercised(String),
}

impl CheckOutcome {
    /// Whether the device broke the section.
    pub fn is_failure(&self) -> bool {
        matches!(self, CheckOutcome::Failed(_))
    }
}

/// Where the checks of a run are told.
pub trait ConformanceSink {
    /// `check` is about to start; the device may end the process inside it.
    fn starting(&mut self, check: CheckName<'_>);
    /// A check ended.
    fn finished(&mut self, line: &ConformanceLine);
}

impl LibraryConformance {
    /// The device types of a library a loader opened and whose descriptor it checked.
    pub fn of(device_types: Vec<&'static RawDeviceType>) -> LibraryConformance {
        LibraryConformance { device_types }
    }

    /// Runs every check of every device type, in the order of the ABI's sections within a device type but for §3.2 and §8.2, which call every entry
    /// and come last. Calls `starting` before each check and `finished` after it; true when none failed. The hidden sections are told last and fail nothing.
    pub fn run(&self, report: &mut dyn ConformanceSink) -> bool {
        let mut conforms = true;
        for device_type in &self.device_types {
            for check in [shape_checks::CHECKS, evaluate_checks::CHECKS, reaction_checks::CHECKS, shape_checks::CHECKS_IN_USE].into_iter().flatten() {
                conforms &= check.hold(device_type, report);
            }
        }
        HiddenSection::ALL.iter().for_each(|hidden| hidden.report_to(report));
        conforms
    }
}

impl ConformanceCheck {
    /// The entries of a check of the device type itself: one, with no name.
    fn whole(_device_type: &'static RawDeviceType) -> Vec<Option<String>> {
        vec![None]
    }

    /// Judges every entry of `device_type`; true when none failed.
    fn hold(&self, device_type: &'static RawDeviceType, report: &mut dyn ConformanceSink) -> bool {
        let name = device_type.name().as_str();
        let mut held = true;
        for entry in (self.entries)(device_type) {
            report.starting(CheckName { section: self.section, device_type: name, entry: entry.as_deref() });
            let outcome = (self.judge)(device_type, entry.as_deref());
            held &= !outcome.is_failure();
            report.finished(&ConformanceLine { section: self.section, device_type: name.to_string(), entry, outcome });
        }
        held
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::sample_devices::{SampleDefect, SampleReport};

    #[test]
    fn a_run_ends_with_the_sections_it_cannot_see() {
        let report = SampleReport::of(SampleDefect::None);
        let last = &report.lines()[report.lines().len() - HiddenSection::ALL.len()..];
        for (line, hidden) in last.iter().zip(HiddenSection::ALL) {
            assert_eq!((line.section, line.device_type.as_str()), (hidden.section, HiddenSection::DEVICE_TYPE));
            assert!(matches!(&line.outcome, CheckOutcome::NotExercised(why) if why == hidden.reason));
        }
        let checked = |section: &str| report.lines()[..report.lines().len() - last.len()].iter().any(|line| line.section == section);
        assert!(HiddenSection::ALL.iter().all(|hidden| !checked(hidden.section)), "a section is judged or hidden, not both");
    }

    #[test]
    fn the_abi_document_lists_every_section_checked_and_every_hidden_one() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/abi/part_iv_conformance.md");
        let text = std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
        let (_, part) = text.split_once("### Checking a library from outside\n").expect("the part on the command");
        let (part, _) = part.split_once("\n## ").expect("the next chapter");
        let sections = |table: &str| table.lines().filter_map(|line| line.strip_prefix("| ")?.split(' ').next()).filter(|cell| cell.starts_with(|letter: char| letter.is_ascii_digit())).map(str::to_string).collect::<BTreeSet<_>>();
        let (judged, hidden) = part.split_once("These sections are never seen").expect("the table of the hidden sections");
        let checks = [shape_checks::CHECKS, evaluate_checks::CHECKS, reaction_checks::CHECKS, shape_checks::CHECKS_IN_USE].into_iter().flatten();
        assert_eq!(sections(judged), checks.map(|check| check.section.to_string()).collect());
        assert_eq!(sections(hidden), HiddenSection::ALL.iter().map(|hidden| hidden.section.to_string()).collect());
    }

    #[test]
    fn only_a_failed_check_fails_a_library() {
        let why = || "a reason".to_string();
        assert!(CheckOutcome::Failed(why()).is_failure());
        for outcome in [CheckOutcome::Passed, CheckOutcome::NotApplicable(why()), CheckOutcome::NotExercised(why())] {
            assert!(!outcome.is_failure(), "{outcome:?}");
        }
    }
}
