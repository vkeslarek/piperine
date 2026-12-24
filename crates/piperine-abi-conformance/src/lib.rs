//! The device ABI checked from outside: what a library that exports device types is held to, one line per check.
//!
//! - `shape_checks`: the library, its shapes and `create`.
//! - `operands`: the bytes the checks give the entries.
//! - `evaluate_checks`: the rules common to every entry, and `evaluate`.
//! - `reaction_checks`: `react`, `destroy` and threads.
//!
//! The host opens the library and hands its device types to `LibraryConformance`, which runs the checks of the three modules in order and tells a
//! `ConformanceSink` of each one before it starts and after it ends: a device that ends the process is then named by the last check that started.
//!
//! Data path: `RawDeviceType` → `ConformanceCheck` → `ConformanceLine`.

#![deny(missing_docs)]

pub mod evaluate_checks;
pub mod operands;
pub mod reaction_checks;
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

    /// Runs every check of every device type, in the order of the ABI's sections within a device type. Calls `starting` before each check and `finished` after
    /// it; true when none failed.
    pub fn run(&self, report: &mut dyn ConformanceSink) -> bool {
        let mut conforms = true;
        for device_type in &self.device_types {
            for check in [shape_checks::CHECKS, evaluate_checks::CHECKS, reaction_checks::CHECKS].into_iter().flatten() {
                conforms &= check.hold(device_type, report);
            }
        }
        conforms
    }
}

impl ConformanceCheck {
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
    use super::*;

    #[test]
    fn only_a_failed_check_fails_a_library() {
        let why = || "a reason".to_string();
        assert!(CheckOutcome::Failed(why()).is_failure());
        for outcome in [CheckOutcome::Passed, CheckOutcome::NotApplicable(why()), CheckOutcome::NotExercised(why())] {
            assert!(!outcome.is_failure(), "{outcome:?}");
        }
    }
}
