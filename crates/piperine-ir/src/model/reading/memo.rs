//! [`Memo`]: what an `Ir` works out of itself once, on the first question.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// A value derived from the `Ir` that holds it, and how many times it was derived. It never takes part in equality, cloning or
/// serialization, so an IR compares, clones and round-trips the same whether or not it has been asked.
#[derive(Debug)]
pub(crate) struct Memo<T> {
    value: OnceLock<T>,
    passes: AtomicU64,
}

impl<T> Memo<T> {
    /// The value, which `derive` gives on the first call.
    pub(crate) fn of(&self, derive: impl FnOnce() -> T) -> &T {
        self.value.get_or_init(|| {
            self.passes.fetch_add(1, Ordering::Relaxed);
            derive()
        })
    }

    /// How many times the value was derived: 0 before the first question, 1 after.
    pub(crate) fn passes(&self) -> u64 {
        self.passes.load(Ordering::Relaxed)
    }
}

impl<T> Default for Memo<T> {
    fn default() -> Self {
        Memo { value: OnceLock::new(), passes: AtomicU64::new(0) }
    }
}

impl<T> Clone for Memo<T> {
    fn clone(&self) -> Self {
        Memo::default()
    }
}

impl<T> PartialEq for Memo<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
