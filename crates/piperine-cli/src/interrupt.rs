//! `Interrupt`: what an interrupt of the terminal does to the command that runs. While a run is watched, the first one
//! cancels the run's token, and the run stops where it is with what it made; a second one, and one with no run to stop,
//! ends the process. A shell keeps itself at an interrupt with no run to stop (`Interrupt::keep_idle`).

use std::io::{self, Write};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use piperine_api::{CancelToken, Failure};

use crate::exit::CliExit;
use crate::render::status_line::StatusLine;

/// The one handler of the process.
static HANDLED: OnceLock<Result<Interrupt, String>> = OnceLock::new();

/// The token the handler cancels, and whether a run is there to stop.
pub(crate) struct Interrupt {
    /// Cancelled by the first interrupt of a watched run.
    token: CancelToken,
    /// Whether a run is being watched.
    is_running: AtomicBool,
    /// What an interrupt with no run to stop writes to standard output in place of ending the process.
    idle: OnceLock<String>,
}

impl Interrupt {
    /// The handler of the process, installed at the first call, its token not cancelled.
    pub(crate) fn handled() -> Result<&'static Interrupt, Failure> {
        let installed = HANDLED.get_or_init(|| {
            let token = CancelToken::new();
            let installed = ctrlc::try_set_handler(|| {
                if let Some(Ok(interrupt)) = HANDLED.get() {
                    interrupt.receive();
                }
            });
            // a shell starts a job in the background with the interrupt ignored: it stays so
            let installed = if let Err(ctrlc::Error::MultipleHandlers) = installed { Ok(()) } else { installed };
            installed.map(|()| Interrupt { token, is_running: AtomicBool::new(false), idle: OnceLock::new() }).map_err(|error| error.to_string())
        });
        let interrupt = installed.as_ref().map_err(|why| Failure::Backend(format!("no interrupt handler can be installed: {why}")))?;
        interrupt.token.reset();
        Ok(interrupt)
    }

    /// The token a run takes to be stopped by an interrupt.
    pub(crate) fn token(&self) -> CancelToken {
        self.token.clone()
    }

    /// Watches a run until the value given is dropped, the token not cancelled.
    pub(crate) fn watch(&'static self) -> WatchedRun {
        self.token.reset();
        self.is_running.store(true, Ordering::SeqCst);
        WatchedRun(self)
    }

    /// From now on an interrupt with no run to stop writes `notice` and the process goes on.
    pub(crate) fn keep_idle(&self, notice: String) {
        // the first notice stays: a process has one shell
        let _ = self.idle.set(notice);
    }

    /// One interrupt.
    fn receive(&self) {
        if !self.is_running.load(Ordering::SeqCst)
            && let Some(notice) = self.idle.get()
        {
            let mut out = io::stdout();
            // a closed standard output leaves nothing to tell; the shell ends at its next line
            let _ = out.write_all(notice.as_bytes()).and_then(|()| out.flush());
            return;
        }
        if !self.is_running.load(Ordering::SeqCst) || self.token.is_cancelled() {
            // the process ends here, past every `Drop`: the status line is taken off the screen first
            StatusLine::clear_screen();
            std::process::exit(CliExit::Interrupted.code());
        }
        self.token.cancel();
    }
}

/// A run being watched.
pub(crate) struct WatchedRun(&'static Interrupt);

impl Drop for WatchedRun {
    fn drop(&mut self) {
        self.0.is_running.store(false, Ordering::SeqCst);
    }
}
