//! The simulator's executor: futures of the firmware polled on its own thread. While every one is pending the thread is in
//! the one wait of the clock.
//!
//! No wake is lost. Each task has a flag its wakers set; the executor lowers it just before the poll, so a wake that comes
//! during the poll, or between the poll and the wait, leaves it up, and the wait asks the flags before it yields. A flag is
//! the task's own, so a waker kept after its task ended wakes nobody.

use std::future::Future;
use std::panic;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};

use crate::clock::FirmwareClock;
use crate::link::Stopped;
use crate::peripheral::PadMask;
use crate::tick::CallKind;

/// The flag of one task: up from a wake to the poll that follows it.
struct TaskFlag(AtomicBool);

impl Wake for TaskFlag {
    /// Asks for a poll of the task.
    fn wake(self: Arc<TaskFlag>) {
        self.0.store(true, Ordering::Release);
    }

    /// Asks for a poll of the task.
    fn wake_by_ref(self: &Arc<TaskFlag>) {
        self.0.store(true, Ordering::Release);
    }
}

/// A future with its flag, up at first.
struct FlaggedTask<F> {
    /// The future.
    future: Pin<Box<F>>,
    /// Its flag.
    flag: Arc<TaskFlag>,
    /// The waker that raises the flag.
    waker: Waker,
}

impl<F: Future> FlaggedTask<F> {
    /// The task of `future`, to be polled once.
    fn new(future: F) -> FlaggedTask<F> {
        let flag = Arc::new(TaskFlag(AtomicBool::new(true)));
        FlaggedTask { future: Box::pin(future), waker: Waker::from(Arc::clone(&flag)), flag }
    }

    /// Whether the task was woken since its last poll.
    fn is_woken(&self) -> bool {
        self.flag.0.load(Ordering::Acquire)
    }

    /// Polls the task, at the cost of a poll. The call comes first: what it brings is seen by this poll, and what comes
    /// after the flag goes down asks for another.
    fn poll(&mut self, clock: &FirmwareClock) -> Poll<F::Output> {
        clock.call(CallKind::Poll);
        self.flag.0.store(false, Ordering::Release);
        self.future.as_mut().poll(&mut Context::from_waker(&self.waker))
    }
}

/// A fixed set of tasks, polled in the order they were added.
#[derive(Default)]
pub struct TaskSet<'a> {
    /// The tasks that have not ended.
    tasks: Vec<FlaggedTask<Pin<Box<dyn Future<Output = ()> + 'a>>>>,
}

impl<'a> TaskSet<'a> {
    /// No task.
    pub fn new() -> TaskSet<'a> {
        TaskSet::default()
    }

    /// This set with `task` after the others.
    pub fn with(mut self, task: impl Future<Output = ()> + 'a) -> TaskSet<'a> {
        self.tasks.push(FlaggedTask::new(Box::pin(task)));
        self
    }

    /// Polls each task that was woken, in order; one that ends is dropped.
    fn round(&mut self, clock: &FirmwareClock) {
        self.tasks.retain_mut(|task| !task.is_woken() || task.poll(clock).is_pending());
    }

    /// Whether a task was woken since its last poll.
    fn is_woken(&self) -> bool {
        self.tasks.iter().any(FlaggedTask::is_woken)
    }
}

/// The executor over the clock of the firmware's thread.
pub(crate) struct FirmwareExecutor<'a>(pub(crate) &'a FirmwareClock);

impl FirmwareExecutor<'_> {
    /// Runs `future` to its end and gives its value; each poll costs a call of the kind poll.
    pub(crate) fn block_on<F: Future>(&self, future: F) -> F::Output {
        let mut task = FlaggedTask::new(future);
        loop {
            if let Poll::Ready(value) = task.poll(self.0) {
                return value;
            }
            self.sleep_until(&|| task.is_woken());
        }
    }

    /// Runs the tasks of `set` for ever; a task that ends is not polled again, and when all have ended the firmware idles.
    pub(crate) fn run_tasks(&self, mut set: TaskSet<'_>) -> ! {
        loop {
            set.round(self.0);
            self.sleep_until(&|| set.is_woken());
        }
    }

    /// Waits until `woken`, asked first. A wait that the end of the run cuts short gives no wake, and none will ever come:
    /// the firmware goes no further.
    fn sleep_until(&self, woken: &dyn Fn() -> bool) {
        self.0.block_until(None, PadMask::NONE, &mut |_| woken());
        if !woken() {
            FirmwareExecutor::abandon();
        }
    }

    /// Ends the thread of a firmware that waits for a task after the run has ended: by the unwind of the stop, or, inside a
    /// destructor of that very unwind, by waiting until the simulator gives the thread up and says so.
    fn abandon() -> ! {
        if !std::thread::panicking() {
            panic::resume_unwind(Box::new(Stopped));
        }
        loop {
            std::thread::park();
        }
    }
}
