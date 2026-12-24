//! The link between the solver thread and one firmware thread: the firmware runs as a coroutine on a stack of its
//! own, and only between a `Resume` and its `Yield`.
//!
//! The device (on the solver thread, inside its reaction) sends `ThreadCommand::Resume` and blocks until the thread
//! answers with a `Yield` (the outputs it buffered and what it waits for) or a panic. Meanwhile the thread runs the
//! firmware; when the firmware waits or passes its horizon it sends the `Yield` and blocks for the next
//! command. So the firmware and the solver never run at once, and every commit is made on the reaction's thread.
//!
//! A `ThreadCommand::Stop` reaches the thread while it is parked in a HAL call; the call unwinds with the payload
//! `Stopped`, which the thread's top `catch_unwind` recognises as an orderly end. The port unwinds once: from the
//! stop on, and while the thread unwinds, a HAL call neither blocks nor unwinds again (a destructor that writes a
//! pin would otherwise abort the process); the firmware runs on alone. A thread that answers nothing
//! within the watchdog is left alone: it cannot be stopped, and on drop it is detached and the log says so. A drop
//! never waits longer than the watchdog: a thread that has not ended one watchdog after its stop is detached too.
//! A detached thread holds one core until the process exits; `DetachedThreads` counts them for this library, and the
//! fault of a hang states it.

use std::any::Any;
use std::cell::Cell;
use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use piperine_embedded::interrupt::InterruptSource;

use crate::peripheral::PadMask;
use crate::tick::Tick;

/// The stack of a firmware thread: a firmware written for a chip expects a few KiB; this leaves room for a
/// debug build of a deep driver.
const FIRMWARE_STACK_BYTES: usize = 8 * 1024 * 1024;

/// The pads of the core.
pub const PAD_COUNT: usize = 64;

/// The ADC channels of the core.
pub const ADC_CHANNELS: usize = 16;

/// The DAC channels of the core.
pub const DAC_CHANNELS: usize = 4;

/// A record stream of the core.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecordStream {
    /// `serial`: the lines of the console.
    Serial,
    /// `limits`: what the firmware takes of the chip's memory.
    Limits,
    /// `reset`: each restart of the firmware.
    Reset,
}

/// Where a commit goes: an `out` field of `McuIo`, or a record stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Site {
    /// `drive[pad]`, one byte.
    Drive,
    /// `pull[pad]`, one byte.
    Pull,
    /// `sense[pad]`, one byte.
    Sense,
    /// `watch[pad]`, one byte.
    Watch,
    /// `adc_sample[channel]`, one byte.
    AdcSample,
    /// `adc_convert[channel]`, a little-endian `u32`.
    AdcConvert,
    /// `dac_code[channel]`, a little-endian `u32`: the code, and bit 31 while the firmware has the channel.
    DacCode,
    /// One record of a stream, its bytes whole.
    Record(RecordStream),
}

/// The bytes of a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SiteBytes {
    /// One byte.
    Byte(u8),
    /// Four bytes, little-endian.
    Word(u32),
    /// A record.
    Record(Vec<u8>),
}

/// One output of the firmware: bytes on an element of a site, at an instant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    /// The site.
    pub site: Site,
    /// The pad or the channel; 0 for a record.
    pub element: u16,
    /// The bytes.
    pub bytes: SiteBytes,
    /// The firmware instant it is due at. A commit replaces every one of its site and element due at or after it.
    pub at: Tick,
}

/// What the firmware waits for: the first of these.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wake {
    /// An instant.
    pub at: Option<Tick>,
    /// A crossing of one of these pads. The core watches these pads and no other.
    pub pads: PadMask,
    /// The end of a conversion.
    pub conversions: bool,
}

/// The firmware's answer to a `Resume`: its outputs, in firmware order, and what it waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Yield {
    /// The outputs since the last yield.
    pub commits: Vec<Commit>,
    /// What it waits for.
    pub wake: Wake,
}

/// Why the core ran: more than one may hold at one instant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cause {
    /// The analysis started.
    pub start: bool,
    /// The instant waited for came.
    pub wake: bool,
    /// A watched pad crossed a threshold.
    pub edge: bool,
    /// A conversion ended.
    pub converted: bool,
    /// The supply crossed its brown-out level.
    pub supply: bool,
}

/// What the device gives the firmware when it lets it run: the instant and the inputs in the microstep of the reaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resume {
    /// The instant of the reaction.
    pub now: Tick,
    /// Why it ran.
    pub cause: Cause,
    /// The level of each pad: 0, 1, or 2 when it never crossed a threshold.
    pub levels: [u8; PAD_COUNT],
    /// The crossings counted on each pad while it was watched.
    pub edges: [u32; PAD_COUNT],
    /// The number of the last conversion of each ADC channel.
    pub done: [u32; ADC_CHANNELS],
    /// Its code.
    pub codes: [u32; ADC_CHANNELS],
    /// The latest firmware instant the firmware may reach before it yields.
    pub horizon: Tick,
}

/// What the device sends the firmware thread.
#[derive(Debug)]
pub enum ThreadCommand {
    /// Run until the next yield.
    Resume(Resume),
    /// Unwind and end.
    Stop,
}

/// What the firmware thread sends the device.
#[derive(Debug)]
pub enum ThreadAnswer {
    /// The firmware waits.
    Yield(Yield),
    /// The firmware panicked; the thread has ended.
    Panicked {
        /// The panic's message.
        message: String,
        /// The firmware time of the panic.
        at: Tick,
    },
}

/// Why the firmware did not yield.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkFault {
    /// The firmware panicked (or returned, which a firmware never does).
    Panicked {
        /// The panic's message.
        message: String,
        /// The firmware time of the panic.
        at: Tick,
    },
    /// The firmware answered nothing within the watchdog: a loop with no HAL call. Its thread cannot be stopped
    /// in-process: it is detached and holds one core until the process exits.
    Hang {
        /// The wall time waited.
        watchdog: Duration,
        /// The firmware time of its last call.
        at: Tick,
        /// The interrupt whose handler ran, if one did, as the text of its source.
        interrupt: Option<String>,
        /// The firmware threads this library has detached so far, this one included.
        detached: usize,
    },
    /// The process of an isolated firmware answered nothing within the watchdog, and was killed.
    Killed {
        /// The watchdog.
        watchdog: Duration,
        /// The last firmware time.
        at: Tick,
        /// The interrupt whose handler was running, as the text of its source.
        interrupt: Option<String>,
    },
    /// The process of an isolated firmware ended by itself.
    Died {
        /// How it ended, as the system says it.
        status: String,
        /// The firmware time of the last resume.
        at: Tick,
    },
    /// The process of an isolated firmware sent what is no answer, and was killed.
    Broken {
        /// What it sent.
        reason: String,
        /// The firmware time of the last resume.
        at: Tick,
    },
    /// The firmware thread had already ended or hung: it runs no more.
    Ended,
}

/// The firmware threads this library has detached: a thread that made no HAL call within the watchdog, or that did not
/// end one watchdog after its stop. Rust cannot stop such a thread in-process, so it holds one core until the process
/// exits. The count is this library's (each firmware library is a `cdylib` with its own copy of this crate), not the
/// process's.
pub struct DetachedThreads;

/// The count of `DetachedThreads`, shared by every core of this library.
static DETACHED_THREADS: AtomicUsize = AtomicUsize::new(0);

impl DetachedThreads {
    /// Counts one more detached thread and returns the count, this one included.
    pub fn detach() -> usize {
        DETACHED_THREADS.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// What a hang's fault says of its thread, with the library's count `detached`.
    pub fn sentence(detached: usize) -> String {
        format!("its thread is detached and holds one core until the process exits ({detached} detached in this firmware library)")
    }
}

impl LinkFault {
    /// Where in the firmware a hang was: nothing in its main program, the source when a handler ran.
    pub fn inside(interrupt: Option<&str>) -> String {
        interrupt.map(|source| format!(", inside the handler of the interrupt {source}")).unwrap_or_default()
    }
}

impl fmt::Display for LinkFault {
    /// Says what happened and at which firmware tick.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkFault::Panicked { message, at } => write!(formatter, "the firmware panicked at tick {}: {message}", at.0),
            LinkFault::Hang { watchdog, at, interrupt, detached } => write!(
                formatter,
                "the firmware made no HAL call for {} s of real time after tick {}{} (a loop with no HAL call?); {}",
                watchdog.as_secs_f64(),
                at.0,
                LinkFault::inside(interrupt.as_deref()),
                DetachedThreads::sentence(*detached)
            ),
            LinkFault::Killed { watchdog, at, interrupt } => write!(
                formatter,
                "the firmware made no HAL call for {} s of real time after tick {}{} (a loop with no HAL call?); its process was killed",
                watchdog.as_secs_f64(),
                at.0,
                LinkFault::inside(interrupt.as_deref())
            ),
            LinkFault::Died { status, at } => write!(formatter, "the firmware's process ended by itself after tick {}: {status}", at.0),
            LinkFault::Broken { reason, at } => write!(formatter, "{reason}, after tick {}; it was killed", at.0),
            LinkFault::Ended => write!(formatter, "the firmware already failed and runs no more"),
        }
    }
}

/// The payload of the orderly unwind a `Stop` starts in the firmware thread.
#[derive(Debug)]
pub struct Stopped;

/// Where the firmware thread is, as the device sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ThreadState {
    /// Blocked for the next command: before its first resume, or in a HAL call after a yield.
    Parked,
    /// Gave no answer within the watchdog: it runs on its own and cannot be stopped.
    Spinning,
    /// Ended after a panic.
    Ended,
}

/// The device's end of a firmware run in lockstep: a thread of this process, or a process of its own.
pub trait LockstepLink: Send {
    /// Lets the firmware run to its next yield.
    fn resume(&mut self, resume: Resume) -> Result<Yield, LinkFault>;
}

impl LockstepLink for FirmwareLink {
    /// Resumes the thread.
    fn resume(&mut self, resume: Resume) -> Result<Yield, LinkFault> {
        FirmwareLink::resume(self, resume)
    }
}

/// The device's end of the link to one firmware thread.
pub struct FirmwareLink {
    /// The instance path, for the thread's name and the log.
    instance: String,
    /// The commands to the thread; `None` once dropped, which also stops a parked thread.
    commands: Option<Sender<ThreadCommand>>,
    /// The answers of the thread.
    answers: Receiver<ThreadAnswer>,
    /// The thread, until it is joined or detached.
    thread: Option<JoinHandle<()>>,
    /// The firmware time of the last call, written by the thread.
    time: Arc<AtomicU64>,
    /// The interrupt whose handler runs, as the text of its source, written by the thread.
    interrupt: Arc<Mutex<Option<String>>>,
    /// How long a resume waits for an answer.
    watchdog: Duration,
    /// Where the thread is.
    state: ThreadState,
}

impl FirmwareLink {
    /// Starts the thread `mcu:<instance>` for `body`, which runs at the first `resume` with the port and that
    /// resume, and never before. A thread the system cannot start is the `io::Error`.
    pub fn spawn<B>(instance: &str, watchdog: Duration, body: B) -> std::io::Result<FirmwareLink>
    where
        B: FnOnce(Rc<FirmwarePort>, Resume) + Send + 'static,
    {
        FirmwareLink::start(instance, watchdog, move |end| FirmwareThread::run(FirmwarePort::over(Box::new(end)), body))
    }

    /// Starts the thread `mcu:<instance>` for `body`, which has the thread's end of the link and ends when it drops it.
    pub fn start<B>(instance: &str, watchdog: Duration, body: B) -> std::io::Result<FirmwareLink>
    where
        B: FnOnce(ChannelEnd) + Send + 'static,
    {
        let (commands, command_receiver) = mpsc::channel();
        let (answer_sender, answers) = mpsc::channel();
        let time = Arc::new(AtomicU64::new(0));
        let interrupt = Arc::new(Mutex::new(None));
        let end = ChannelEnd { commands: command_receiver, answers: answer_sender, time: Arc::clone(&time), interrupt: Arc::clone(&interrupt) };
        let thread = thread::Builder::new().name(format!("mcu:{instance}")).stack_size(FIRMWARE_STACK_BYTES).spawn(move || body(end))?;
        Ok(FirmwareLink { instance: instance.to_string(), commands: Some(commands), answers, thread: Some(thread), time, interrupt, watchdog, state: ThreadState::Parked })
    }

    /// Lets the firmware run from `resume` to its next yield and returns the yield. The thread runs only inside
    /// this call. A panic, no answer within the watchdog, or a thread that already failed is the `LinkFault`.
    pub fn resume(&mut self, resume: Resume) -> Result<Yield, LinkFault> {
        if self.state != ThreadState::Parked {
            return Err(LinkFault::Ended);
        }
        let sent = self.commands.as_ref().is_some_and(|commands| commands.send(ThreadCommand::Resume(resume)).is_ok());
        if !sent {
            self.state = ThreadState::Ended;
            return Err(LinkFault::Ended);
        }
        match self.answers.recv_timeout(self.watchdog) {
            Ok(ThreadAnswer::Yield(answer)) => Ok(answer),
            Ok(ThreadAnswer::Panicked { message, at }) => {
                self.state = ThreadState::Ended;
                Err(LinkFault::Panicked { message, at })
            }
            Err(RecvTimeoutError::Timeout) => {
                // a spinning thread is never joined: it is detached from here on
                self.state = ThreadState::Spinning;
                Err(LinkFault::Hang {
                    watchdog: self.watchdog,
                    at: Tick(self.time.load(Ordering::Acquire)),
                    interrupt: self.interrupt.lock().unwrap_or_else(PoisonError::into_inner).clone(),
                    detached: DetachedThreads::detach(),
                })
            }
            Err(RecvTimeoutError::Disconnected) => {
                self.state = ThreadState::Ended;
                Err(LinkFault::Ended)
            }
        }
    }
}

impl FirmwareLink {
    /// Waits, at most one watchdog of wall time, for the thread to end: it has ended when its end of the answers
    /// is gone. Answers it still sends (a firmware that caught the stop and called the HAL again) are dropped.
    fn ends_within_watchdog(&self) -> bool {
        let deadline = Instant::now() + self.watchdog;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.answers.recv_timeout(remaining) {
                Ok(_) => continue,
                Err(RecvTimeoutError::Disconnected) => return true,
                Err(RecvTimeoutError::Timeout) => return false,
            }
        }
    }
}

impl FirmwareLink {
    /// Stops a parked thread and closes the commands, then joins the thread once it has ended, and says whether it was
    /// joined. A thread that hung (it made no HAL call within the watchdog), or that does not end within one more watchdog
    /// after the stop (a firmware that caught the stop and calls the HAL no more), is never waited for: it is detached and
    /// the log names it. So this never blocks longer than the watchdog. A second call does nothing.
    pub fn end(&mut self) -> bool {
        let commands = self.commands.take();
        if self.state == ThreadState::Parked {
            // A parked thread is blocked in `recv`: the `Stop` (or the closed channel) unwinds it at once.
            if let Some(commands) = &commands {
                let _ = commands.send(ThreadCommand::Stop);
            }
        }
        drop(commands);
        let Some(thread) = self.thread.take() else { return false };
        if self.state == ThreadState::Spinning {
            eprintln!("piperine-mcu: the firmware thread `mcu:{}` made no HAL call within the watchdog; it is detached and runs until the process exits", self.instance);
            return false;
        }
        if !self.ends_within_watchdog() {
            eprintln!(
                "piperine-mcu: the firmware thread `mcu:{}` did not end within the watchdog of {} s after it was stopped (does the firmware catch the stop?); {}",
                self.instance,
                self.watchdog.as_secs_f64(),
                DetachedThreads::sentence(DetachedThreads::detach())
            );
            return false;
        }
        // The thread has ended its run; it catches every unwind of the firmware, so joining it reports no panic.
        let _ = thread.join();
        true
    }
}

impl Drop for FirmwareLink {
    /// Ends the thread.
    fn drop(&mut self) {
        self.end();
    }
}

/// How the firmware's thread reaches the device: over channels, or from a copy of the library (`crate::copy_bridge`).
pub trait DeviceEnd {
    /// Sends `answer`; whether the device is there to take it.
    fn answer(&self, answer: ThreadAnswer) -> bool;
    /// Blocks for the next command: a stop when the device is gone.
    fn command(&self) -> ThreadCommand;
    /// The firmware time of the last call, which the device reads for a hang's message.
    fn time(&self) -> &AtomicU64;
    /// Tells the device the interrupt whose handler runs, for a hang's message.
    fn set_interrupt(&self, interrupt: Option<&str>);
}

/// The thread's end of the link, over channels.
pub struct ChannelEnd {
    /// The commands of the device.
    commands: Receiver<ThreadCommand>,
    /// The answers to the device.
    answers: Sender<ThreadAnswer>,
    /// The firmware time of the last call.
    time: Arc<AtomicU64>,
    /// The interrupt whose handler runs.
    interrupt: Arc<Mutex<Option<String>>>,
}

impl ChannelEnd {
    /// The place of the firmware time, which outlives this end.
    pub fn shared_time(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.time)
    }
}

impl DeviceEnd for ChannelEnd {
    /// Sends it on the channel.
    fn answer(&self, answer: ThreadAnswer) -> bool {
        self.answers.send(answer).is_ok()
    }

    /// Receives it from the channel.
    fn command(&self) -> ThreadCommand {
        self.commands.recv().unwrap_or(ThreadCommand::Stop)
    }

    /// The shared place.
    fn time(&self) -> &AtomicU64 {
        &self.time
    }

    /// Writes the shared place.
    fn set_interrupt(&self, interrupt: Option<&str>) {
        *self.interrupt.lock().unwrap_or_else(PoisonError::into_inner) = interrupt.map(str::to_string);
    }
}

/// The firmware thread's end of the link, shared by the firmware's clock (`Rc`: it never leaves the thread).
pub struct FirmwarePort {
    /// The way to the device.
    end: Box<dyn DeviceEnd>,
    /// Whether the stop has reached the thread: from then on no call yields or unwinds again.
    stopped: Cell<bool>,
    /// The firmware time at which the panic unwinding the thread began: the time of the first call made while
    /// unwinding. A call made while not unwinding clears it, so a panic the firmware catches leaves none behind.
    panicked_at: Cell<Option<Tick>>,
}

impl FirmwarePort {
    /// The port of a firmware that reaches the device over `end`.
    pub fn over(end: Box<dyn DeviceEnd>) -> FirmwarePort {
        FirmwarePort { end, stopped: Cell::new(false), panicked_at: Cell::new(None) }
    }

    /// The firmware time of the last call.
    pub fn now(&self) -> Tick {
        Tick(self.end.time().load(Ordering::Acquire))
    }

    /// Records the firmware time of a call. The first call made while the thread unwinds keeps the time before it
    /// as the time of the panic.
    pub fn set_now(&self, now: Tick) {
        if !thread::panicking() {
            self.panicked_at.set(None);
        } else if self.panicked_at.get().is_none() {
            self.panicked_at.set(Some(self.now()));
        }
        self.end.time().store(now.0, Ordering::Release);
    }

    /// Records the interrupt whose handler runs from here on; `None` when it returned.
    pub fn set_interrupt(&self, interrupt: Option<InterruptSource>) {
        self.end.set_interrupt(interrupt.map(|source| format!("{source:?}")).as_deref());
    }

    /// The firmware time of the panic that ends the thread: the time when it began to unwind, before any call a
    /// destructor made while unwinding.
    fn time_of_panic(&self) -> Tick {
        self.panicked_at.get().unwrap_or_else(|| self.now())
    }

    /// Sends `answer` to the device and blocks until it resumes the firmware; returns that resume. A `Stop`, or a
    /// device that is gone, unwinds the firmware with the payload `Stopped`, once; when the thread already unwinds (a
    /// destructor's call during a panic) it releases the port instead, since a second unwind would abort the process.
    /// A released port (`is_released`) sends nothing and returns `None` at once: the caller goes on without the
    /// device.
    pub fn yield_until_resumed(&self, answer: Yield) -> Option<Resume> {
        if self.is_released() {
            return None;
        }
        if !self.end.answer(ThreadAnswer::Yield(answer)) {
            return self.stop();
        }
        match self.end.command() {
            ThreadCommand::Resume(resume) => Some(resume),
            ThreadCommand::Stop => self.stop(),
        }
    }

    /// Whether the firmware runs on without the device: the stop has reached it. A HAL call (in a destructor the stop
    /// unwinds, or in a firmware that catches the stop) then neither blocks nor unwinds again. A panic alone does not
    /// release the port: a destructor's calls during it, or the calls after a panic the firmware catches, still reach
    /// the circuit and read it.
    pub fn is_released(&self) -> bool {
        self.stopped.get()
    }

    /// Releases the port without a stop: from now on no call yields. For an answer that would panic a firmware that
    /// already unwinds from a panic (a second panic would abort the process).
    pub fn release(&self) {
        self.stopped.set(true);
    }

    /// Marks the port stopped and unwinds the firmware with `Stopped`; when the thread already unwinds, returns
    /// `None` (the port released) instead.
    fn stop(&self) -> Option<Resume> {
        self.stopped.set(true);
        if thread::panicking() {
            return None;
        }
        panic::resume_unwind(Box::new(Stopped))
    }
}

/// The top of a firmware thread: waits for the first resume, runs the body, and turns every unwind into an
/// answer.
pub struct FirmwareThread;

impl FirmwareThread {
    /// Runs `body` from the first resume; a `Stop` before it ends the thread without running anything.
    pub fn run<B>(port: FirmwarePort, body: B)
    where
        B: FnOnce(Rc<FirmwarePort>, Resume),
    {
        let ThreadCommand::Resume(first) = port.end.command() else { return };
        port.set_now(first.now);
        let port = Rc::new(port);
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| body(Rc::clone(&port), first)));
        let message = match outcome {
            Ok(()) => "the firmware returned; a firmware runs until it is stopped".to_string(),
            Err(payload) if payload.is::<Stopped>() => return,
            Err(payload) => FirmwareThread::message_of(payload.as_ref()),
        };
        // A device that is gone waits for nothing: the answer is dropped with the channel.
        port.end.answer(ThreadAnswer::Panicked { message, at: port.time_of_panic() });
    }

    /// The text of a panic's payload: the message of `panic!`, or a note that it carries no text.
    fn message_of(payload: &(dyn Any + Send)) -> String {
        if let Some(text) = payload.downcast_ref::<&str>() {
            return (*text).to_string();
        }
        if let Some(text) = payload.downcast_ref::<String>() {
            return text.clone();
        }
        "a panic whose payload is not text".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{ADC_CHANNELS, Cause, Commit, FirmwareLink, FirmwarePort, LinkFault, PAD_COUNT, Resume, Site, SiteBytes, Wake, Yield};
    use crate::peripheral::{PadIndex, PadMask};
    use crate::tick::Tick;
    use piperine_embedded::configuration::Edge;
    use piperine_embedded::description::PinId;
    use piperine_embedded::interrupt::InterruptSource;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    /// A watchdog no test reaches unless the firmware hangs on purpose.
    const PATIENT: Duration = Duration::from_secs(30);

    /// The resumes and yields the tests exchange.
    struct Script;

    impl Script {
        /// A resume at `now` with every pad low, no conversion and a horizon far away.
        fn resume_at(now: u64) -> Resume {
            Resume {
                now: Tick(now),
                cause: Cause { wake: true, ..Cause::default() },
                levels: [0; PAD_COUNT],
                edges: [0; PAD_COUNT],
                done: [0; ADC_CHANNELS],
                codes: [0; ADC_CHANNELS],
                horizon: Tick(u64::MAX),
            }
        }

        /// A yield with no output that waits for the instant `at`.
        fn wait_until(at: u64) -> Yield {
            Yield { commits: Vec::new(), wake: Wake { at: Some(Tick(at)), pads: PadMask::NONE, conversions: false } }
        }

        /// Sleeps long enough for a thread that could run to have run.
        fn pause() {
            thread::sleep(Duration::from_millis(30));
        }
    }

    /// Sets its flag when dropped: proves the firmware's stack was unwound.
    struct DropFlag(Arc<AtomicBool>);

    impl Drop for DropFlag {
        /// Raises the flag.
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn firmware_runs_only_between_resume_and_yield() {
        let passes = Arc::new(AtomicU64::new(0));
        let running = Arc::new(AtomicBool::new(false));
        let (thread_passes, thread_running) = (Arc::clone(&passes), Arc::clone(&running));
        let body = move |port: Rc<FirmwarePort>, _first: Resume| loop {
            thread_running.store(true, Ordering::SeqCst);
            let pass = thread_passes.fetch_add(1, Ordering::SeqCst) + 1;
            thread::sleep(Duration::from_millis(5));
            thread_running.store(false, Ordering::SeqCst);
            let resume = port.yield_until_resumed(Script::wait_until(pass * 10)).expect("the device resumes the firmware");
            assert_eq!(resume.now, Tick(pass * 10), "the device resumes where the firmware waits");
        };
        let mut link = FirmwareLink::spawn("top.mcu", PATIENT, body).expect("the thread starts");
        Script::pause();
        assert_eq!(passes.load(Ordering::SeqCst), 0, "the firmware ran before its first resume");
        let mut now = 0;
        for pass in 1..=3 {
            let answer = link.resume(Script::resume_at(now)).expect("the firmware yields");
            assert!(!running.load(Ordering::SeqCst), "the firmware still runs after its yield");
            assert_eq!(passes.load(Ordering::SeqCst), pass, "one pass per resume");
            assert_eq!(answer, Script::wait_until(pass * 10));
            Script::pause();
            assert_eq!(passes.load(Ordering::SeqCst), pass, "the firmware ran between a yield and the next resume");
            now = pass * 10;
        }
    }

    #[test]
    fn stop_unwinds_and_joins_the_thread() {
        let unwound = Arc::new(AtomicBool::new(false));
        let thread_unwound = Arc::clone(&unwound);
        let body = move |port: Rc<FirmwarePort>, _first: Resume| {
            let _flag = DropFlag(thread_unwound);
            loop {
                port.yield_until_resumed(Script::wait_until(1));
            }
        };
        let mut link = FirmwareLink::spawn("top.mcu", PATIENT, body).expect("the thread starts");
        link.resume(Script::resume_at(0)).expect("the firmware yields");
        assert!(!unwound.load(Ordering::SeqCst));
        drop(link);
        assert!(unwound.load(Ordering::SeqCst), "the drop returned before the firmware unwound and its thread was joined");
    }

    #[test]
    fn a_firmware_that_ignores_the_stop_is_detached_after_the_watchdog() {
        let (release, released) = mpsc::channel::<()>();
        let ended = Arc::new(AtomicBool::new(false));
        let thread_ended = Arc::clone(&ended);
        let body = move |port: Rc<FirmwarePort>, _first: Resume| {
            let _flag = DropFlag(thread_ended);
            // The firmware catches the orderly unwind of the stop and then calls the HAL no more.
            let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| loop {
                port.yield_until_resumed(Script::wait_until(1));
            }));
            assert!(caught.is_err(), "only the stop ends the loop");
            let _ = released.recv();
        };
        let watchdog = Duration::from_millis(50);
        let mut link = FirmwareLink::spawn("top.mcu", watchdog, body).expect("the thread starts");
        link.resume(Script::resume_at(0)).expect("the firmware yields");
        let started = Instant::now();
        drop(link);
        let waited = started.elapsed();
        assert!(waited >= watchdog, "the drop gave up before the watchdog ran out: {waited:?}");
        assert!(waited < PATIENT, "the drop waited for a thread that never ends: {waited:?}");
        assert!(!ended.load(Ordering::SeqCst), "the firmware ended although it waits for the test");
        release.send(()).expect("the detached thread still waits");
        let deadline = Instant::now() + PATIENT;
        while !ended.load(Ordering::SeqCst) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(ended.load(Ordering::SeqCst), "the detached firmware did not end once released");
    }

    #[test]
    fn a_firmware_that_catches_every_stop_is_detached_after_the_watchdog() {
        // A "resilient" firmware wraps each HAL call in `catch_unwind` and goes on: no stop ever ends its loop.
        let (release, released) = mpsc::channel::<()>();
        let ended = Arc::new(AtomicBool::new(false));
        let caught = Arc::new(AtomicU64::new(0));
        let (thread_ended, thread_caught) = (Arc::clone(&ended), Arc::clone(&caught));
        let body = move |port: Rc<FirmwarePort>, _first: Resume| {
            let _flag = DropFlag(thread_ended);
            while released.try_recv().is_err() {
                let call = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| port.yield_until_resumed(Script::wait_until(1))));
                if call.is_err() {
                    thread_caught.fetch_add(1, Ordering::SeqCst);
                }
            }
        };
        let watchdog = Duration::from_millis(50);
        let mut link = FirmwareLink::spawn("top.mcu", watchdog, body).expect("the thread starts");
        link.resume(Script::resume_at(0)).expect("the firmware yields");
        let started = Instant::now();
        drop(link);
        let waited = started.elapsed();
        assert!(waited >= watchdog, "the drop gave up before the watchdog ran out: {waited:?}");
        assert!(waited < PATIENT, "the drop waited for a thread that never ends: {waited:?}");
        assert!(caught.load(Ordering::SeqCst) >= 1, "the firmware caught the stop");
        assert!(!ended.load(Ordering::SeqCst), "the firmware ended although it waits for the test");
        release.send(()).expect("the detached thread still runs");
        let deadline = Instant::now() + PATIENT;
        while !ended.load(Ordering::SeqCst) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(ended.load(Ordering::SeqCst), "the detached firmware did not end once released");
    }

    #[test]
    fn a_stop_before_the_first_resume_runs_nothing() {
        let ran = Arc::new(AtomicBool::new(false));
        let thread_ran = Arc::clone(&ran);
        let witness = Arc::new(());
        let thread_witness = Arc::clone(&witness);
        let body = move |_port: Rc<FirmwarePort>, _first: Resume| {
            let _held = thread_witness;
            thread_ran.store(true, Ordering::SeqCst);
        };
        let link = FirmwareLink::spawn("top.mcu", PATIENT, body).expect("the thread starts");
        drop(link);
        assert!(!ran.load(Ordering::SeqCst), "the body ran with no resume");
        assert_eq!(Arc::strong_count(&witness), 1, "the thread still holds its body after the drop: it was not joined");
    }

    #[test]
    fn panic_becomes_panicked_with_message_and_time() {
        let body = |port: Rc<FirmwarePort>, _first: Resume| {
            port.set_now(Tick(42));
            port.yield_until_resumed(Script::wait_until(50));
            port.set_now(Tick(77));
            panic!("pin {} is taken", 3);
        };
        let mut link = FirmwareLink::spawn("top.mcu", PATIENT, body).expect("the thread starts");
        assert_eq!(link.resume(Script::resume_at(0)), Ok(Script::wait_until(50)));
        assert_eq!(link.resume(Script::resume_at(50)), Err(LinkFault::Panicked { message: "pin 3 is taken".to_string(), at: Tick(77) }));
        assert_eq!(link.resume(Script::resume_at(50)), Err(LinkFault::Ended), "a firmware that panicked runs no more");
        let text = LinkFault::Panicked { message: "pin 3 is taken".to_string(), at: Tick(77) }.to_string();
        assert_eq!(text, "the firmware panicked at tick 77: pin 3 is taken");
    }

    #[test]
    fn a_panic_of_static_text_or_of_no_text_is_reported() {
        let mut link = FirmwareLink::spawn("top.mcu", PATIENT, |_port: Rc<FirmwarePort>, _first: Resume| panic!("plain")).expect("the thread starts");
        assert_eq!(link.resume(Script::resume_at(5)), Err(LinkFault::Panicked { message: "plain".to_string(), at: Tick(5) }));
        let mut link = FirmwareLink::spawn("top.mcu", PATIENT, |_port: Rc<FirmwarePort>, _first: Resume| std::panic::panic_any(7_u8)).expect("the thread starts");
        assert_eq!(link.resume(Script::resume_at(0)), Err(LinkFault::Panicked { message: "a panic whose payload is not text".to_string(), at: Tick(0) }));
        let mut link = FirmwareLink::spawn("top.mcu", PATIENT, |_port: Rc<FirmwarePort>, _first: Resume| ()).expect("the thread starts");
        let returned = link.resume(Script::resume_at(0));
        assert!(matches!(&returned, Err(LinkFault::Panicked { message, .. }) if message.contains("the firmware returned")), "{returned:?}");
    }

    #[test]
    fn no_yield_within_watchdog_is_reported() {
        let (release, released) = mpsc::channel::<()>();
        let unwound = Arc::new(AtomicBool::new(false));
        let thread_unwound = Arc::clone(&unwound);
        let body = move |port: Rc<FirmwarePort>, _first: Resume| {
            let _flag = DropFlag(thread_unwound);
            port.set_now(Tick(9));
            // A loop with no HAL call, until the test lets it go.
            let _ = released.recv();
            port.yield_until_resumed(Script::wait_until(10));
        };
        let watchdog = Duration::from_millis(50);
        let mut link = FirmwareLink::spawn("top.mcu", watchdog, body).expect("the thread starts");
        let started = Instant::now();
        // the count is this library's, shared by the tests that run at once: at least this one
        match link.resume(Script::resume_at(0)) {
            Err(LinkFault::Hang { watchdog: waited, at, interrupt, detached }) => {
                assert!(waited == watchdog && at == Tick(9) && interrupt.is_none() && detached >= 1, "{waited:?} {at:?} {interrupt:?} {detached}");
            }
            other => panic!("a hang, not {other:?}"),
        }
        assert!(started.elapsed() >= watchdog, "the hang was reported before the watchdog ran out");
        assert_eq!(link.resume(Script::resume_at(0)), Err(LinkFault::Ended), "a hung firmware is not resumed");
        let text = LinkFault::Hang { watchdog: Duration::from_secs(10), at: Tick(9), interrupt: None, detached: 2 }.to_string();
        assert_eq!(
            text,
            "the firmware made no HAL call for 10 s of real time after tick 9 (a loop with no HAL call?); its thread is detached and holds one core until the process exits (2 detached in this firmware library)"
        );
        // The drop detaches the hung thread: if it joined, this test would never end.
        drop(link);
        assert!(!unwound.load(Ordering::SeqCst), "the hung firmware was unwound while it still spun");
        release.send(()).expect("the detached thread still waits");
        // Its next HAL call finds the device gone and unwinds.
        let deadline = Instant::now() + PATIENT;
        while !unwound.load(Ordering::SeqCst) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(unwound.load(Ordering::SeqCst), "the detached firmware did not end at its next HAL call");
    }

    #[test]
    fn a_hang_inside_a_handler_names_the_interrupt() {
        let (release, released) = mpsc::channel::<()>();
        let body = move |port: Rc<FirmwarePort>, _first: Resume| {
            // One handler returned before; the second never does.
            port.set_interrupt(Some(InterruptSource::Alarm));
            port.set_interrupt(None);
            port.yield_until_resumed(Script::wait_until(4));
            port.set_now(Tick(4));
            port.set_interrupt(Some(InterruptSource::Pin(PinId(3), Edge::Falling)));
            let _ = released.recv();
        };
        let mut link = FirmwareLink::spawn("top.mcu", Duration::from_millis(50), body).expect("the thread starts");
        assert_eq!(link.resume(Script::resume_at(0)), Ok(Script::wait_until(4)));
        let fault = link.resume(Script::resume_at(4)).expect_err("the handler hangs");
        assert!(matches!(&fault, LinkFault::Hang { at: Tick(4), interrupt: Some(source), .. } if source == "Pin(PinId(3), Falling)"), "{fault:?}");
        let text = fault.to_string();
        assert!(text.contains("after tick 4, inside the handler of the interrupt Pin(PinId(3), Falling) (a loop with no HAL call?)"), "{text}");
        release.send(()).expect("the detached thread still waits");
    }

    #[test]
    fn a_yield_carries_its_commits_in_order_and_one_wake() {
        let drive = |element: u16, code: u8, at: u64| Commit { site: Site::Drive, element, bytes: SiteBytes::Byte(code), at: Tick(at) };
        let wake = Wake { at: Some(Tick(90)), pads: PadMask::of(PadIndex::of(PinId(7))), conversions: true };
        let given = Yield { commits: vec![drive(1, 1, 20), drive(0, 0, 5), drive(1, 0, 20)], wake };
        let sent = given.clone();
        // The resume reaches the firmware whole: the levels, the counts, the codes, the cause and the horizon.
        let mut resume = Script::resume_at(3);
        resume.levels[63] = 2;
        resume.edges[62] = 0x0102_0304;
        resume.done[15] = 9;
        resume.codes[15] = 4095;
        resume.horizon = Tick(103);
        let expected = resume.clone();
        let mut link = FirmwareLink::spawn("top.mcu", PATIENT, move |port: Rc<FirmwarePort>, first: Resume| {
            assert_eq!(first, expected);
            port.yield_until_resumed(sent);
        })
        .expect("the thread starts");
        assert_eq!(link.resume(resume), Ok(given), "the commits in the order they were made, and the wake");
    }
}
