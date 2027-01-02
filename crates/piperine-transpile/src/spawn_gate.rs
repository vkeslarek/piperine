//! `SpawnGate`: the child processes this crate starts, and the cache's checks of whether a lock is held, kept apart.
//!
//! A child starts as a copy of its parent: between the fork and the `exec`, it holds a copy of every descriptor the
//! parent has open, its other threads' included, and a copy of a lock file's descriptor holds that file's `flock` (the
//! lock belongs to the open file description, which the copies share). Every descriptor Rust opens is close-on-exec, so
//! the copies close when the child runs its program, but until then an entry a thread of this process has just
//! released still looks held, and the cache would keep it over its bound. A start takes the gate shared and returns once
//! the child has run its program (the standard library's spawn waits for the `exec`); a check of a lock takes it exclusive, so no
//! child of this process is between its fork and its `exec` while the check looks. A child of another process holds
//! only that process's locks: those are held, and the check is right to see them so.

use std::process::{Child, Command, Output, Stdio};
use std::sync::{PoisonError, RwLock};

/// Shared while a child of this process starts, exclusive while the cache checks a lock.
static GATE: RwLock<()> = RwLock::new(());

/// Starts the child processes of this crate and runs the cache's lock checks between their starts.
#[derive(Debug)]
pub struct SpawnGate;

impl SpawnGate {
    /// Windows' `CREATE_NO_WINDOW`.
    #[cfg(windows)]
    const NO_WINDOW: u32 = 0x0800_0000;

    /// Starts `command`, returning once the child runs its program: no copy of a descriptor of this process outlives the
    /// call in it.
    pub fn spawn(command: &mut Command) -> std::io::Result<Child> {
        // A compiler started by a program with no console would open one in front of the person, and so would its
        // linker: it gets one that is not shown, which its own children share.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(command, SpawnGate::NO_WINDOW);
        let _starting = GATE.read().unwrap_or_else(PoisonError::into_inner);
        command.spawn()
    }

    /// Runs `command` to its end, as the standard library's `output` does (no input, its output and errors kept), started through
    /// [`SpawnGate::spawn`]: the gate is held only while it starts.
    pub fn output(command: &mut Command) -> std::io::Result<Output> {
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        SpawnGate::spawn(command)?.wait_with_output()
    }

    /// Runs `check` while no child of this process is starting: a lock it finds held is held by a value of this process
    /// or by another process, never by a copy a starting child keeps.
    pub(crate) fn settled<R>(check: impl FnOnce() -> R) -> R {
        let _settled = GATE.write().unwrap_or_else(PoisonError::into_inner);
        check()
    }
}
