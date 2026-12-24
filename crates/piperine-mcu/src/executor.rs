//! The simulator's executor: futures of the firmware polled on its own thread. While every one is pending the thread is in
//! the one wait of the clock.

use std::future::Future;
use std::pin::Pin;

use crate::simulated::Simulated;

/// A fixed set of tasks, polled in the order they were added.
#[derive(Default)]
pub struct TaskSet<'a> {
    /// The tasks.
    tasks: Vec<Pin<Box<dyn Future<Output = ()> + 'a>>>,
}

impl<'a> TaskSet<'a> {
    /// No task.
    pub fn new() -> TaskSet<'a> {
        TaskSet::default()
    }

    /// This set with `task` after the others.
    pub fn with(mut self, task: impl Future<Output = ()> + 'a) -> TaskSet<'a> {
        self.tasks.push(Box::pin(task));
        self
    }
}

impl Simulated {
    /// Runs `future` to its end and gives its value; each poll costs a call of the kind poll.
    pub fn block_on<F: Future>(&self, _future: F) -> F::Output {
        panic!("not built yet (mcu-toolkit T51): a future of the firmware")
    }

    /// Runs the tasks of `set` for ever; a task that ends is not polled again, and when all have ended the firmware idles.
    pub fn run_tasks(&self, _set: TaskSet<'_>) -> ! {
        panic!("not built yet (mcu-toolkit T51): the tasks of the firmware")
    }
}
