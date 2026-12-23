//! `CancelFlags`: the flags that stop one run. Several holders may each have one of their own, as a session has beside its
//! caller's; the run stops while any of them is set.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The flags a run reads to know that its host stops it: it is cancelled while any of them is set. A clone reads the same
/// flags.
#[derive(Debug, Clone)]
pub struct CancelFlags {
    /// The flags, each set and reset by its own holder.
    flags: Arc<[Arc<AtomicBool>]>,
}

impl CancelFlags {
    /// A run every one of `flags` stops.
    pub fn any_of(flags: Vec<Arc<AtomicBool>>) -> CancelFlags {
        CancelFlags { flags: flags.into() }
    }

    /// Whether a flag is set.
    pub fn is_set(&self) -> bool {
        self.flags.iter().any(|flag| flag.load(Ordering::Relaxed))
    }

    /// The flags themselves, for a side that reads them during a look-ahead.
    pub(crate) fn shared(&self) -> Arc<[Arc<AtomicBool>]> {
        Arc::clone(&self.flags)
    }
}

impl From<Arc<AtomicBool>> for CancelFlags {
    /// The one flag `flag`.
    fn from(flag: Arc<AtomicBool>) -> CancelFlags {
        CancelFlags::any_of(vec![flag])
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::CancelFlags;

    #[test]
    fn any_flag_stops_the_run_and_each_is_its_holders_own() {
        let (caller, own) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let flags = CancelFlags::any_of(vec![Arc::clone(&own), Arc::clone(&caller)]);
        assert!(!flags.is_set());
        own.store(true, Ordering::Relaxed);
        assert!(flags.is_set());
        assert!(!caller.load(Ordering::Relaxed), "the caller's flag is untouched");
        caller.store(true, Ordering::Relaxed);
        own.store(false, Ordering::Relaxed);
        assert!(flags.is_set(), "the caller's cancel is not lost with the other's reset");
        caller.store(false, Ordering::Relaxed);
        assert!(!flags.clone().is_set());
    }
}
