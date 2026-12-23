//! `CancelToken`: how another thread asks a run or a batch to stop. A run reads it between two accepted steps of its transient,
//! a batch between two points; a stop is `Failure::Cancelled`, and for `Session::run_until` a pause the run goes on from. A turn of a firmware (`extern "cosim"`) is part of a step: the run reads
//! the token once the firmware answers, or fails at its `watchdog` when it never does.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use piperine_solver::prelude::CancelFlags;

/// The one object another thread may touch: asks a run or a batch to stop. A clone is another handle on the same request to
/// stop, and a token once cancelled stays so until `reset`.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    /// The request made on this token.
    flag: Arc<AtomicBool>,
    /// The requests of the tokens this one is nested in, which stop its holders too.
    outer: Vec<Arc<AtomicBool>>,
}

impl CancelToken {
    /// A token nothing has cancelled.
    pub fn new() -> CancelToken {
        CancelToken::default()
    }

    /// A new token nested in this one: a cancel of this token stops its holders too, and what is asked and taken back on the
    /// new one no holder of this one sees. A host that stops one session alone gives it such a token.
    pub fn nested(&self) -> CancelToken {
        let outer = std::iter::once(&self.flag).chain(&self.outer).map(Arc::clone).collect();
        CancelToken { flag: Arc::default(), outer }
    }

    /// Asks every run and batch that holds this token to stop.
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Relaxed);
    }

    /// Takes the request back, for every holder of this token: a transient a cancel suspended goes on at the next call. A
    /// cancel of a token this one is nested in stays.
    pub fn reset(&self) {
        self.flag.store(false, Ordering::Relaxed);
    }

    /// Whether the token was cancelled, or one it is nested in.
    pub fn is_cancelled(&self) -> bool {
        self.flags().is_set()
    }

    /// The flags the solver reads after each accepted step.
    pub(crate) fn flags(&self) -> CancelFlags {
        CancelFlags::any_of(std::iter::once(&self.flag).chain(&self.outer).map(Arc::clone).collect())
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

    #[test]
    fn a_nested_token_is_stopped_by_the_outer_one_and_never_touches_it() {
        let shared = CancelToken::new();
        let (first, second) = (shared.nested(), shared.nested());
        assert_ne!(first, shared);
        first.cancel();
        assert!(first.is_cancelled());
        assert!(!shared.is_cancelled() && !second.is_cancelled(), "a cancel of one is its own");
        shared.cancel();
        first.reset();
        assert!(first.is_cancelled(), "the outer cancel is not taken back with the inner one");
        assert!(second.nested().is_cancelled(), "at any depth");
        shared.reset();
        assert!(!first.is_cancelled() && !second.is_cancelled());
    }
}
