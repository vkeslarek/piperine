//! `StatusLine`: the one line of standard error that says where a run is, redrawn while the run goes, there only when a
//! person reads it. What it says is `RunStatus`'s; this draws it, keeps it out of the way of what else is written and
//! takes it off the screen when it is stopped or dropped.

use std::io::{self, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use piperine_api::RunStatus;

/// Whether a line is drawn at this moment.
static ON_SCREEN: AtomicBool = AtomicBool::new(false);

/// The line's state, shared with the thread that redraws it.
struct Drawn {
    status: RunStatus,
    to: Box<dyn Write + Send>,
    since: Instant,
    /// The line is on the screen.
    shown: bool,
}

impl Drawn {
    /// Draws the line over itself, cut at the edge of a narrow terminal: a wrapped line would leave its first rows behind.
    /// A standard error that cannot be written loses the line and nothing else.
    fn draw(&mut self) {
        let line = self.status.line(self.since.elapsed());
        // in one write, so an interrupt never leaves the terminal without its wrapping
        let drawing = format!("\r\x1b[2K\x1b[?7l{line}\x1b[?7h");
        self.shown = self.to.write_all(drawing.as_bytes()).and_then(|()| self.to.flush()).is_ok();
        ON_SCREEN.store(self.shown, Ordering::SeqCst);
    }

    /// Takes the line off the screen.
    fn erase(&mut self) {
        if std::mem::take(&mut self.shown) {
            ON_SCREEN.store(false, Ordering::SeqCst);
            let _ = write!(self.to, "\r\x1b[2K").and_then(|()| self.to.flush());
        }
    }
}

/// A status line that is being drawn.
pub struct StatusLine {
    drawn: Arc<Mutex<Drawn>>,
    /// Dropped to end the redrawing thread.
    redraw: Option<(Sender<()>, JoinHandle<()>)>,
}

impl StatusLine {
    /// Erases the line of this process's screen, for a process that ends without stopping its lines.
    pub(crate) fn clear_screen() {
        if ON_SCREEN.load(Ordering::SeqCst) {
            // a standard error that cannot be written has no line to erase
            let _ = write!(io::stderr(), "\r\x1b[2K").and_then(|()| io::stderr().flush());
        }
    }

    /// How often the line is redrawn, and how long a run is quiet before it has one.
    const EVERY: Duration = Duration::from_millis(200);

    /// The line of this process's standard error; `None` when that is no terminal, or one that cannot redraw a line
    /// (`TERM=dumb`).
    pub fn on_terminal() -> Option<StatusLine> {
        (io::stderr().is_terminal() && std::env::var_os("TERM").is_none_or(|kind| kind != "dumb")).then(|| StatusLine::on(Box::new(io::stderr())))
    }

    /// A line drawn on `to`.
    pub fn on(to: Box<dyn Write + Send>) -> StatusLine {
        let drawn = Arc::new(Mutex::new(Drawn { status: RunStatus::default(), to, since: Instant::now(), shown: false }));
        let (stop, stopped) = mpsc::channel();
        let lent = Arc::clone(&drawn);
        let thread = std::thread::spawn(move || {
            while stopped.recv_timeout(StatusLine::EVERY) == Err(RecvTimeoutError::Timeout) {
                StatusLine::locked(&lent).draw();
            }
        });
        StatusLine { drawn, redraw: Some((stop, thread)) }
    }

    /// What is drawn, for one thread at a time; a panic of the other leaves it as good as it was.
    fn locked(drawn: &Mutex<Drawn>) -> MutexGuard<'_, Drawn> {
        drawn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes what the line says; the next redraw shows it.
    pub fn change(&self, change: impl FnOnce(&mut RunStatus)) {
        change(&mut StatusLine::locked(&self.drawn).status);
    }

    /// Runs `write`, which writes to the same screen, with the line off it until the next redraw.
    pub fn around<T>(&self, write: impl FnOnce() -> T) -> T {
        let mut drawn = StatusLine::locked(&self.drawn);
        drawn.erase();
        write()
    }

    /// Ends the line and gives what it said last.
    pub fn stop(mut self) -> RunStatus {
        self.end();
        std::mem::take(&mut StatusLine::locked(&self.drawn).status)
    }

    /// Ends the redrawing and takes the line off the screen; nothing when it was ended already.
    fn end(&mut self) {
        if let Some((stop, thread)) = self.redraw.take() {
            drop(stop);
            // the thread only draws; one that panicked has nothing to give back
            let _ = thread.join();
            StatusLine::locked(&self.drawn).erase();
        }
    }
}

impl Drop for StatusLine {
    fn drop(&mut self) {
        self.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen the test reads after the line wrote to it.
    #[derive(Clone, Default)]
    struct Screen(Arc<Mutex<Vec<u8>>>);

    impl Write for Screen {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Screen {
        fn text(&self) -> String {
            String::from_utf8_lossy(&self.0.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
        }
    }

    #[test]
    fn the_line_is_drawn_while_it_waits_and_leaves_the_screen() {
        let screen = Screen::default();
        let line = StatusLine::on(Box::new(screen.clone()));
        std::thread::sleep(StatusLine::EVERY * 2);
        assert!(screen.text().starts_with("\r\x1b[2K\x1b[?7lchecking, 0."), "{:?}", screen.text());
        line.around(|| assert!(screen.text().ends_with("\r\x1b[2K"), "nothing of the line is left under what is written"));
        line.change(RunStatus::running);
        std::thread::sleep(StatusLine::EVERY * 2);
        assert!(screen.text().contains("\r\x1b[2K\x1b[?7lrunning, "), "{:?}", screen.text());
        line.stop();
        assert!(screen.text().ends_with("\r\x1b[2K"), "{:?}", screen.text());
    }
}
