//! `SignalWait`: how the calling thread waits for a worker that runs an analysis. It sleeps with the GIL released, wakes at
//! least every [`SIGNAL_INTERVAL`] to read the pending signals, and cancels the worker's token when a signal handler raises, as
//! the default handler of `SIGINT` raises `KeyboardInterrupt`. The token reaches inside every analysis, so a long one stops
//! where it is; the caller keeps waiting for the worker's answer and raises the exception afterwards.
//!
//! Signals are read by the main thread only (`PyErr_CheckSignals`): on another thread the wait is a plain wait.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use piperine_api::CancelToken;
use pyo3::prelude::*;

/// The longest the calling thread sleeps between two reads of the pending signals.
const SIGNAL_INTERVAL: Duration = Duration::from_millis(50);

/// The wait of one call: the token an exception cancels, and the first exception raised. The token of a session is its own,
/// nested in the caller's; that of a batch is the caller's.
pub(crate) struct SignalWait {
    /// The token of the run the worker is in.
    token: CancelToken,
    /// The first exception of a signal handler or of a callback.
    raised: Option<PyErr>,
    /// Whether a callback raised: it is not called again.
    sink_raised: bool,
}

impl SignalWait {
    /// A wait on the run `token` stops.
    pub(crate) fn new(token: CancelToken) -> SignalWait {
        SignalWait { token, raised: None, sink_raised: false }
    }

    /// The next message of `receiver`, the pending signals read while it is waited for and once it is here; `None` when the
    /// worker is gone.
    pub(crate) fn receive<T: Send>(&mut self, py: Python<'_>, receiver: &mut Receiver<T>) -> Option<T> {
        loop {
            let waited = &mut *receiver;
            let received = py.allow_threads(move || waited.recv_timeout(SIGNAL_INTERVAL));
            self.read_signals(py);
            match received {
                Ok(message) => return Some(message),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }

    /// Runs the handlers of the pending signals; after the first exception they are left pending.
    pub(crate) fn read_signals(&mut self, py: Python<'_>) {
        if self.raised.is_none() {
            if let Err(error) = py.check_signals() {
                self.hold(error);
            }
        }
    }

    /// Keeps `error`, the first one, to be raised when the worker has answered, and cancels the run.
    pub(crate) fn hold(&mut self, error: PyErr) {
        self.raised.get_or_insert(error);
        self.token.cancel();
    }

    /// `hold`, for an exception of a callback of the sink.
    pub(crate) fn hold_of_sink(&mut self, error: PyErr) {
        self.sink_raised = true;
        self.hold(error);
    }

    /// Whether a callback of the sink raised.
    pub(crate) fn sink_raised(&self) -> bool {
        self.sink_raised
    }

    /// Takes back the cancel this wait made on a token no other call holds, so that what it suspended can go on; one of the
    /// caller's token stays.
    pub(crate) fn restore(&self) {
        self.token.reset();
    }

    /// Whether an exception is waiting to be raised.
    pub(crate) fn interrupted(&self) -> bool {
        self.raised.is_some()
    }

    /// The exception to raise, if there is one.
    pub(crate) fn finish(self) -> PyResult<()> {
        self.raised.map_or(Ok(()), Err)
    }
}
