//! Tasks of Embassy on the simulated clock: when each wakes, by the tick. The solver's side is played by hand: the firmware is
//! resumed at each instant it waits for, on the generic chip with 1 ns a tick, 10 ticks a call and a lookahead of 100.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::task::Poll;

use embassy_executor::Spawner;
use embassy_executor::raw::TaskStorage;
use embassy_time::{Instant, Timer};
use piperine_mcu::clock::FirmwareClock;
use piperine_mcu::link::{ADC_CHANNELS, Cause, FirmwareLink, PAD_COUNT, Resume};
use piperine_mcu::piperine_embedded::description::CostTable;
use piperine_mcu::tick::{FirmwareTiming, Tick, TickLength, TimingParams};
use piperine_mcu_embassy::Executor;

/// What the tasks noted, each with the tick of its note.
#[derive(Clone, Default)]
struct TaskNotes(Arc<Mutex<Vec<(&'static str, u64)>>>);

impl TaskNotes {
    /// Notes `what` at the firmware time.
    fn note(&self, what: &'static str) {
        let now = FirmwareClock::current().expect("a task runs on a firmware's thread").now();
        self.0.lock().expect("no task panicked").push((what, now.0));
    }

    /// The notes.
    fn taken(&self) -> Vec<(&'static str, u64)> {
        std::mem::take(&mut self.0.lock().expect("no task panicked"))
    }

    /// Waits 10 ms from its first instant, then to the instant 20 ms.
    async fn sleep_twice(self) {
        Timer::after_millis(10).await;
        self.note("10 ms");
        Timer::at(Instant::from_millis(20)).await;
        self.note("20 ms");
    }

    /// Waits to 3 ms, then wakes itself inside its own poll.
    async fn wake_itself(self) {
        Timer::at(Instant::from_millis(3)).await;
        self.note("3 ms");
        let mut is_woken = false;
        std::future::poll_fn(|context| {
            if std::mem::replace(&mut is_woken, true) {
                return Poll::Ready(());
            }
            context.waker().wake_by_ref();
            Poll::Pending
        })
        .await;
        self.note("woken");
    }
}

/// A firmware under Embassy, and the solver's side of its link.
struct EmbassyRun;

impl EmbassyRun {
    /// The timing of the test.
    fn timing() -> FirmwareTiming {
        let resolution = TickLength::new(1e-9).expect("1 ns is a resolution");
        FirmwareTiming::of(resolution, TimingParams { lookahead: 100e-9, watchdog: 30.0 }, &CostTable::uniform(10)).expect("the timing runs")
    }

    /// Spawns `task` on `spawner`, in a storage of its own that is never freed.
    fn spawn<F: Future + 'static>(spawner: Spawner, task: F) {
        let storage: &'static TaskStorage<F> = Box::leak(Box::new(TaskStorage::new()));
        spawner.spawn(storage.spawn(|| task).expect("a new storage is free"));
    }

    /// Resumes the firmware at each instant it waits for until it waits for none; gives those instants.
    fn instants(link: &mut FirmwareLink) -> Vec<u64> {
        let mut instants = Vec::new();
        let mut now = 0;
        loop {
            let resume = Resume {
                now: Tick(now),
                cause: Cause { start: now == 0, wake: now != 0, ..Cause::default() },
                levels: [0; PAD_COUNT],
                edges: [0; PAD_COUNT],
                done: [0; ADC_CHANNELS],
                codes: [0; ADC_CHANNELS],
                horizon: Tick(now + 100),
            };
            let Some(at) = link.resume(resume).expect("the firmware waits").wake.at else { return instants };
            now = at.0;
            instants.push(now);
        }
    }
}

#[test]
fn an_embassy_task_waits_in_simulated_time() {
    let notes = TaskNotes::default();
    let tasks = notes.clone();
    let mut link = FirmwareLink::spawn("top.mcu", EmbassyRun::timing().watchdog, move |port, first| {
        let _clock = FirmwareClock::start(port, EmbassyRun::timing(), first);
        Executor::run(|spawner| {
            EmbassyRun::spawn(spawner, tasks.clone().sleep_twice());
            EmbassyRun::spawn(spawner, tasks.wake_itself());
        })
    })
    .expect("the firmware thread starts");
    // both tasks ask for the time within the first microsecond, so 10 ms from then is the instant 10 ms. The thread waits for
    // the three instants and no other
    assert_eq!(EmbassyRun::instants(&mut link), [3_000_000, 10_000_000, 20_000_000]);
    // a wake is followed by a poll of 10 ticks and by the timer's question for the time, 10 more; the wake inside a poll by a
    // poll alone
    assert_eq!(notes.taken(), [("3 ms", 3_000_020), ("woken", 3_000_030), ("10 ms", 10_000_020), ("20 ms", 20_000_020)]);
}
