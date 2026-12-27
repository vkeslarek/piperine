//! [`Workers`]: the threads the device instances of one solve are evaluated on. How many they are changes no result: each
//! instance writes its own part, and the parts are added in the order of the circuit.

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use rayon::{ThreadPool, ThreadPoolBuilder};

/// The count the host set; 0 while it set none.
static HOST_COUNT: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// Whether the runs of this thread evaluate on it alone.
    static ALONE: AtomicBool = const { AtomicBool::new(false) };
}

/// The threads of a run. A circuit whose instances one thread evaluates in under [`Workers::LEAST_PASS`] is evaluated on
/// the calling thread whatever their number.
#[derive(Clone, Debug)]
pub struct Workers {
    threads: Option<Arc<ThreadPool>>,
    least_pass: Duration,
}

impl Workers {
    /// The least time one thread takes for one evaluation of every instance that repays waking the pool: a wake costs
    /// tens of microseconds, and a solve splits several times.
    pub const LEAST_PASS: Duration = Duration::from_micros(400);

    /// The stack of a thread of the pool: generated device code keeps the values of its equations in its frame, so a
    /// thread has the room a run has.
    const STACK_BYTES: usize = 64 << 20;

    /// The calling thread alone.
    pub fn alone() -> Workers {
        Workers { threads: None, least_pass: Self::LEAST_PASS }
    }

    /// `count` threads, the pool of that count shared by all that ask for it; the calling thread alone for a count of
    /// one or when the system gives no threads.
    pub fn of(count: NonZeroUsize) -> Workers {
        static SHARED: OnceLock<Mutex<HashMap<usize, Arc<ThreadPool>>>> = OnceLock::new();
        let count = count.get();
        if count == 1 {
            return Workers::alone();
        }
        let mut shared = SHARED.get_or_init(Default::default).lock().unwrap_or_else(PoisonError::into_inner);
        let given = shared.get(&count).cloned().or_else(|| {
            let built = Arc::new(ThreadPoolBuilder::new().num_threads(count).stack_size(Self::STACK_BYTES).build().ok()?);
            shared.insert(count, built.clone());
            Some(built)
        });
        Workers { threads: given, least_pass: Self::LEAST_PASS }
    }

    /// The threads a run made on this thread has: those of the host's count, and this thread alone where the host set
    /// none or keeps this thread alone.
    pub fn of_the_run() -> Workers {
        match NonZeroUsize::new(HOST_COUNT.load(Ordering::Relaxed)) {
            Some(count) if !ALONE.with(|alone| alone.load(Ordering::Relaxed)) => Workers::of(count),
            _ => Workers::alone(),
        }
    }

    /// Sets the count of threads of the runs made from now on.
    pub fn set_host_count(count: NonZeroUsize) {
        HOST_COUNT.store(count.get(), Ordering::Relaxed);
    }

    /// [`set_host_count`](Self::set_host_count) from a setting's text; an empty one sets none. The refusal names the text.
    pub fn set_host_count_from(text: &str) -> Result<(), String> {
        if text.is_empty() {
            return Ok(());
        }
        let count = text.parse::<NonZeroUsize>().map_err(|_| format!("`{text}` is no count of threads: a whole number from 1"))?;
        Workers::set_host_count(count);
        Ok(())
    }

    /// Makes the runs of this thread evaluate on it alone: a thread that is itself one of many, such as a worker of a
    /// batch.
    pub fn keep_this_thread_alone() {
        ALONE.with(|alone| alone.store(true, Ordering::Relaxed));
    }

    /// These threads, splitting a circuit whose pass takes `least_pass` or more; zero splits every circuit of two
    /// instances, unmeasured.
    pub fn split_from_passes_of(self, least_pass: Duration) -> Workers {
        Workers { least_pass, ..self }
    }

    /// Whether the time of a pass decides anything: there is a pool, and not every circuit is split over it.
    pub(crate) fn measures_passes(&self) -> bool {
        self.threads.is_some() && !self.least_pass.is_zero()
    }

    /// The pool a circuit of `instances` instances whose pass takes `pass` is split over; `None` where it is evaluated on
    /// the calling thread.
    pub(crate) fn threads_for(&self, instances: usize, pass: Duration) -> Option<Arc<ThreadPool>> {
        self.threads.as_ref().filter(|_| instances > 1 && pass >= self.least_pass).cloned()
    }
}

/// The time one thread takes to evaluate every instance of a circuit: the least of the first passes, so that a pass the
/// system interrupted does not count. It decides where the instances are evaluated and nothing they give.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PassTime {
    least: Option<Duration>,
    taken: u32,
}

impl PassTime {
    /// The passes that are timed.
    const SAMPLES: u32 = 4;

    /// Whether the next pass is to be timed.
    pub(crate) fn wanted(&self) -> bool {
        self.taken < Self::SAMPLES
    }

    /// Takes the time of one pass.
    pub(crate) fn take(&mut self, pass: Duration) {
        self.least = Some(self.least.map_or(pass, |least| least.min(pass)));
        self.taken += 1;
    }

    /// The time of a pass; zero until every timed pass was taken.
    pub(crate) fn of_a_pass(&self) -> Duration {
        self.least.filter(|_| !self.wanted()).unwrap_or(Duration::ZERO)
    }
}
