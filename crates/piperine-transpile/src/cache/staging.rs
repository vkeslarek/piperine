//! The directories a build works in before its entry is placed, and the probes of a cache: how each names the process that
//! made it, and so how one that was abandoned is told from one in use.

use std::path::Path;

/// A process as a staging directory names it: its id, and the time it started where the system tells it, so an id used
/// again is not taken for the process that had it.
pub(super) struct ProcessMark {
    /// The process id.
    process: u32,
    /// The start of the process, in the clock ticks of `/proc/<pid>/stat`.
    started: Option<u64>,
}

impl ProcessMark {
    /// The mark of the running process.
    pub(super) fn current() -> ProcessMark {
        let process = std::process::id();
        ProcessMark { process, started: Self::start_time(process) }
    }

    /// The mark as a name holds it: `<pid>.<start>`, or `<pid>` where the start is not told.
    pub(super) fn render(&self) -> String {
        match self.started {
            Some(started) => format!("{}.{started}", self.process),
            None => self.process.to_string(),
        }
    }

    /// The mark in the name of a staging directory (`.staging-<name>-<mark>-<n>`) or of a probe (`.probe-<mark>-<n>`);
    /// `None` for a name that is neither.
    pub(super) fn of_directory(name: &str) -> Option<ProcessMark> {
        let held = if let Some(rest) = name.strip_prefix(".probe-") {
            rest.split('-').next()
        } else if name.starts_with(".staging-") {
            name.rsplitn(3, '-').nth(1)
        } else {
            None
        };
        held.and_then(Self::parse)
    }

    /// Reads what [`ProcessMark::render`] writes.
    fn parse(text: &str) -> Option<ProcessMark> {
        match text.split_once('.') {
            Some((process, started)) => Some(ProcessMark { process: process.parse().ok()?, started: Some(started.parse().ok()?) }),
            None => Some(ProcessMark { process: text.parse().ok()?, started: None }),
        }
    }

    /// Whether the process is no longer seen: no process has its id, or the one that has it started at another time.
    #[cfg(target_os = "linux")]
    pub(super) fn ended(&self) -> bool {
        if !Path::new("/proc").join(self.process.to_string()).exists() {
            return true;
        }
        matches!((self.started, Self::start_time(self.process)), (Some(then), Some(now)) if then != now)
    }

    /// Without a process list every process counts as running.
    #[cfg(not(target_os = "linux"))]
    pub(super) fn ended(&self) -> bool {
        false
    }

    /// The start time of `process`: field 22 of its `stat`, counted after the command name, which may itself hold spaces
    /// and parentheses.
    #[cfg(target_os = "linux")]
    fn start_time(process: u32) -> Option<u64> {
        let stat = std::fs::read_to_string(Path::new("/proc").join(process.to_string()).join("stat")).ok()?;
        stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()
    }

    /// Without a process list no start time is told.
    #[cfg(not(target_os = "linux"))]
    fn start_time(_process: u32) -> Option<u64> {
        None
    }
}
