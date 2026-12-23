//! `CancelToken`: how another thread asks a run or a batch to stop. A run reads it between two accepted steps of its transient,
//! a batch between two points; a stop is `Failure::Cancelled`, and for `Session::run_until` a pause the run goes on from. A turn of a firmware (`extern "cosim"`) is part of a step: the run reads
//! the token once the firmware answers, or fails at its `watchdog` when it never does.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The one object another thread may touch: asks a run or a batch to stop. A clone is another handle on the same request to
/// stop, and a token once cancelled stays so until `reset`.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    /// A token nothing has cancelled.
    pub fn new() -> CancelToken {
        CancelToken::default()
    }

    /// Asks every run and batch that holds this token to stop.
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Relaxed);
    }

    /// Takes the request back, for every holder of this token: a transient a cancel suspended goes on at the next call.
    pub fn reset(&self) {
        self.flag.store(false, Ordering::Relaxed);
    }

    /// Whether the token was cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }

    /// The flag the solver reads after each accepted step.
    pub(crate) fn flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.flag)
    }
}

impl PartialEq for CancelToken {
    /// Two tokens are equal when they are handles on the same flag, whatever it holds.
    fn eq(&self, other: &CancelToken) -> bool {
        Arc::ptr_eq(&self.flag, &other.flag)
    }
}

#[cfg(test)]
mod tests {
    use super::CancelToken;

    #[test]
    fn a_clone_is_the_same_token_and_a_new_one_is_not() {
        let token = CancelToken::new();
        let held = token.clone();
        assert_eq!(token, held);
        assert_ne!(token, CancelToken::new());
        assert!(!held.is_cancelled());
        token.cancel();
        assert!(held.is_cancelled());
        assert_eq!(token, held);
        held.reset();
        assert!(!token.is_cancelled(), "a reset is seen through every handle");
    }
}
