//! The directories a build works in before its entry is placed, and the probes of a cache: how each names the process that
//! made it, and so how one that was abandoned is told from one in use.

use std::fs::File;
use std::path::{Path, PathBuf};

use crate::spawn_gate::SpawnGate;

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

/// A directory of the cache a build works in, its lock held while this value lives. The lock is what shows the build alive
/// to a process that cannot see the builder: one in another PID namespace, or behind `/proc` mounted `hidepid`.
pub(super) struct StagingDirectory {
    /// The directory.
    path: PathBuf,
    /// The lock file in it, locked exclusive; `None` once released.
    held: Option<File>,
}

impl StagingDirectory {
    /// The file in a staging directory that its build holds locked.
    const LOCK: &'static str = "lock";

    /// Creates the directory `path` and holds it. Another process can sweep it between its creation and the lock, taking
    /// it for abandoned: the lock waits for that removal to end, and the directory is made again.
    pub(super) fn create(path: PathBuf) -> std::io::Result<StagingDirectory> {
        loop {
            match std::fs::create_dir(&path) {
                // a removal that left the directory behind (a file made while it went) is not a failure: it is the same staging
                Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => return Err(error),
                _ => {}
            }
            let lock = path.join(Self::LOCK);
            let file = match Self::open(&lock) {
                Ok(file) => file,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            file.lock()?;
            if Self::is_named(&file, &lock) {
                return Ok(StagingDirectory { path, held: Some(file) });
            }
        }
    }

    /// The directory.
    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    /// Releases the lock before the directory is renamed, where an open file keeps its directory from being renamed. Those
    /// systems list no process either, so nothing is swept there.
    pub(super) fn release_to_rename(&mut self) {
        if cfg!(not(unix)) {
            self.held = None;
        }
    }

    /// Takes the lock file out of the entry the directory became, at `target`.
    pub(super) fn placed_at(self, target: &Path) {
        // best effort: a lock file left in an entry is never read
        let _ = std::fs::remove_file(target.join(Self::LOCK));
        drop(self.held);
    }

    /// Removes the directory `path` when no build holds its lock; held while it is removed.
    pub(super) fn remove_unless_held(path: &Path) {
        let lock = path.join(Self::LOCK);
        let Ok(file) = Self::open(&lock) else { return };
        // a starting child of this process would keep a copy of a released lock: the check waits for it to run its program
        if SpawnGate::settled(|| file.try_lock().is_ok()) && Self::is_named(&file, &lock) {
            let _ = std::fs::remove_dir_all(path);
        }
    }

    /// The lock file at `path`, created when absent.
    fn open(path: &Path) -> std::io::Result<File> {
        File::options().create(true).truncate(false).write(true).open(path)
    }

    /// Whether `file` is the file `path` names now.
    fn is_named(file: &File, path: &Path) -> bool {
        let opened = file.metadata().ok().and_then(|metadata| super::Cache::identity(&metadata));
        opened.is_some() && opened == std::fs::metadata(path).ok().and_then(|metadata| super::Cache::identity(&metadata))
    }
}
