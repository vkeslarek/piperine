//! The link between the circuit's library and the copy a firmware runs in (`crate::firmware_copy`), and the end of a run in it.
//!
//! The two hold the same code and share no value of it: each has its own `static` values, and may have its own allocator. So
//! only bytes, numbers and the C functions of `RawBridge` go between them, a message as `crate::link_messages` writes it. The
//! circuit's library starts the firmware's thread, which enters the copy once and leaves it when the firmware ends; no other
//! thread runs the copy's code. What the copy lends (an answer) is copied before the call returns, and what it is lent (a
//! command) stays until the next one is asked for.
//!
//! `CopyLink` is the device's end. Dropped, it stops and joins the thread, and closes the copy when no code of it can run.

use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use crate::firmware_copy::{FirmwareCopy, FirmwareThreadMark};
use crate::link::{ChannelEnd, DeviceEnd, FirmwareLink, LinkFault, LockstepLink, Resume, ThreadAnswer, ThreadCommand, Yield};
use crate::link_messages::LinkMessage;
use crate::tick::{Tick, TimingParams};

/// The firmware's entry in a copy: runs it until it ends, on the calling thread.
pub type CopyEntry = unsafe extern "C" fn(*const RawStart);

/// Bytes lent by one side to the other.
#[repr(C)]
#[derive(Clone, Copy)]
struct RawBytes {
    /// The first one; null where there is no text at all.
    first: *const u8,
    /// How many.
    length: usize,
}

impl RawBytes {
    /// The bytes of `text`, or none at all.
    fn of(text: Option<&[u8]>) -> RawBytes {
        text.map_or(RawBytes { first: ptr::null(), length: 0 }, |text| RawBytes { first: text.as_ptr(), length: text.len() })
    }

    /// The bytes.
    ///
    /// # Safety
    ///
    /// They are still lent.
    unsafe fn read<'lent>(self) -> Option<&'lent [u8]> {
        // SAFETY: the caller's word, and `of` made them from a slice.
        (!self.first.is_null()).then(|| unsafe { std::slice::from_raw_parts(self.first, self.length) })
    }
}

/// What the copy calls in the circuit's library.
#[repr(C)]
#[derive(Clone, Copy)]
struct RawBridge {
    /// The service these functions are of.
    service: *const CopyService,
    /// The firmware time of the last call.
    time: *const AtomicU64,
    /// Sends an answer; whether the device is there to take it.
    answer: unsafe extern "C" fn(*const CopyService, RawBytes) -> bool,
    /// Blocks for the next command.
    command: unsafe extern "C" fn(*const CopyService) -> RawBytes,
    /// Tells the interrupt whose handler runs.
    interrupt: unsafe extern "C" fn(*const CopyService, RawBytes),
}

/// What a firmware's thread gives the copy when it enters it.
#[repr(C)]
pub struct RawStart {
    /// The way back.
    bridge: RawBridge,
    /// The param `lookahead`.
    lookahead: f64,
    /// The param `watchdog`.
    watchdog: f64,
    /// The seconds of a tick.
    resolution: f64,
    /// Whether the library has the symbols the next two numbers are read from.
    measured: bool,
    /// The bytes of the firmware's code and constant data.
    flash: u64,
    /// The bytes of its writable data.
    ram: u64,
}

impl RawStart {
    /// The params of the core.
    pub fn timing(&self) -> TimingParams {
        TimingParams { lookahead: self.lookahead, watchdog: self.watchdog }
    }

    /// The seconds of a tick.
    pub fn resolution(&self) -> f64 {
        self.resolution
    }

    /// The flash and the static RAM of the library, as `LimitMarks::of_library` gave them.
    pub fn library(&self) -> Option<[u64; 2]> {
        self.measured.then_some([self.flash, self.ram])
    }

    /// The firmware's way to the device.
    pub fn device_end(&self) -> Box<dyn DeviceEnd> {
        Box::new(BridgeEnd(self.bridge))
    }
}

/// What a start of the firmware needs beside its copy.
#[derive(Clone, Copy, Debug)]
pub struct CopyStart {
    /// The params of the core.
    pub timing: TimingParams,
    /// The seconds of a tick.
    pub resolution: f64,
    /// The param `watchdog` as real time.
    pub watchdog: Duration,
    /// The flash and the static RAM of the library, when it has symbols.
    pub library: Option<[u64; 2]>,
}

/// The copy's end of the bridge, on the firmware's thread.
struct BridgeEnd(RawBridge);

impl DeviceEnd for BridgeEnd {
    /// Sends it as a message.
    fn answer(&self, answer: ThreadAnswer) -> bool {
        let message = match answer {
            ThreadAnswer::Yield(answer) => LinkMessage::Yield(answer),
            ThreadAnswer::Panicked { message, at } => LinkMessage::Panicked { message, at },
        };
        let mut bytes = Vec::new();
        // SAFETY: the service lives until the thread is joined, and the bytes until the call returns.
        message.send(&mut bytes).is_ok() && unsafe { (self.0.answer)(self.0.service, RawBytes::of(Some(&bytes))) }
    }

    /// Reads it from its message: a stop when it is none.
    fn command(&self) -> ThreadCommand {
        // SAFETY: the service lives until the thread is joined, and lends the bytes until the next command.
        let bytes = unsafe { (self.0.command)(self.0.service).read() };
        match bytes.map(|mut bytes| LinkMessage::receive(&mut bytes)) {
            Some(Ok(LinkMessage::Resume(resume))) => ThreadCommand::Resume(resume),
            _ => ThreadCommand::Stop,
        }
    }

    /// The place in the circuit's library.
    fn time(&self) -> &AtomicU64 {
        // SAFETY: the service holds it, and lives until the thread is joined.
        unsafe { &*self.0.time }
    }

    /// Sends the text.
    fn set_interrupt(&self, interrupt: Option<&str>) {
        // SAFETY: the service lives until the thread is joined, and the text until the call returns.
        unsafe { (self.0.interrupt)(self.0.service, RawBytes::of(interrupt.map(str::as_bytes))) }
    }
}

/// The circuit's end of the bridge. It outlives the thread, whose thread-local destructors may still call it.
struct CopyService {
    /// The link to the device, until the firmware has ended.
    end: Mutex<Option<ChannelEnd>>,
    /// The firmware time of the last call.
    time: Arc<AtomicU64>,
    /// The bytes of the last command, lent to the copy.
    command: Mutex<Vec<u8>>,
    /// The mark of the thread, once it runs; `None` where no thread can be marked.
    mark: OnceLock<Option<FirmwareThreadMark>>,
}

impl CopyService {
    /// The service of a thread whose end of the link comes with the thread.
    fn new(end: ChannelEnd) -> CopyService {
        CopyService { time: end.shared_time(), end: Mutex::new(Some(end)), command: Mutex::new(Vec::new()), mark: OnceLock::new() }
    }

    /// The whole run of the firmware's thread: marks it, enters the copy, and closes the link when the firmware has ended.
    fn run(&self, entry: CopyEntry, start: CopyStart) {
        self.mark.get_or_init(FirmwareThreadMark::set);
        let [flash, ram] = start.library.unwrap_or_default();
        let start = RawStart {
            bridge: RawBridge {
                service: self,
                time: Arc::as_ptr(&self.time),
                answer: CopyService::take_answer,
                command: CopyService::next_command,
                interrupt: CopyService::take_interrupt,
            },
            lookahead: start.timing.lookahead,
            watchdog: start.timing.watchdog,
            resolution: start.resolution,
            measured: start.library.is_some(),
            flash,
            ram,
        };
        // SAFETY: the entry is that of an open copy, whose `CopyLink` closes it only after this thread is joined.
        unsafe { entry(&start) };
        drop(self.end.lock().unwrap_or_else(PoisonError::into_inner).take());
    }

    /// Hands the answer in `bytes` to the device.
    unsafe extern "C" fn take_answer(service: *const CopyService, bytes: RawBytes) -> bool {
        // SAFETY: the copy calls with the service it was given, and lends the bytes for the call.
        let (service, bytes) = unsafe { (&*service, bytes.read()) };
        let answer = match bytes.map(|mut bytes| LinkMessage::receive(&mut bytes)) {
            Some(Ok(LinkMessage::Yield(answer))) => ThreadAnswer::Yield(answer),
            Some(Ok(LinkMessage::Panicked { message, at })) => ThreadAnswer::Panicked { message, at },
            other => ThreadAnswer::Panicked { message: format!("the firmware's copy sent no answer: {other:?}"), at: Tick(service.time.load(Ordering::Acquire)) },
        };
        service.end.lock().unwrap_or_else(PoisonError::into_inner).as_ref().is_some_and(|end| end.answer(answer))
    }

    /// Waits for the next command and lends its bytes.
    unsafe extern "C" fn next_command(service: *const CopyService) -> RawBytes {
        // SAFETY: the copy calls with the service it was given.
        let service = unsafe { &*service };
        let command = service.end.lock().unwrap_or_else(PoisonError::into_inner).as_ref().map_or(ThreadCommand::Stop, DeviceEnd::command);
        let message = match command {
            ThreadCommand::Resume(resume) => LinkMessage::Resume(resume),
            ThreadCommand::Stop => LinkMessage::Stop,
        };
        let mut lent = service.command.lock().unwrap_or_else(PoisonError::into_inner);
        lent.clear();
        match message.send(&mut *lent) {
            Ok(()) => RawBytes::of(Some(&lent)),
            Err(_) => RawBytes::of(None),
        }
    }

    /// Notes the interrupt whose handler runs, or that it returned.
    unsafe extern "C" fn take_interrupt(service: *const CopyService, text: RawBytes) {
        // SAFETY: the copy calls with the service it was given, and lends the text for the call.
        let (service, text) = unsafe { (&*service, text.read()) };
        if let Some(end) = service.end.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
            end.set_interrupt(text.map(String::from_utf8_lossy).as_deref());
        }
    }
}

/// The device's end of a firmware that runs in a copy of its library.
pub struct CopyLink {
    /// The link to the firmware's thread.
    link: FirmwareLink,
    /// What the copy calls; made by the thread as it starts.
    service: Arc<OnceLock<CopyService>>,
    /// The copy, until this is dropped.
    copy: Option<FirmwareCopy>,
    /// The name of the firmware.
    name: String,
    /// Whether this run has said that it leaves a copy open.
    said: Arc<AtomicBool>,
}

impl CopyLink {
    /// Starts the thread of the firmware `name` in `copy`, parked before its first resume. `said` is the run's own.
    pub fn start(name: &str, copy: FirmwareCopy, start: CopyStart, said: &Arc<AtomicBool>) -> std::io::Result<CopyLink> {
        let service: Arc<OnceLock<CopyService>> = Arc::default();
        let (entry, own) = (copy.entry(), Arc::clone(&service));
        let link = FirmwareLink::start(name, start.watchdog, move |end| own.get_or_init(|| CopyService::new(end)).run(entry, start))?;
        Ok(CopyLink { link, service, copy: Some(copy), name: name.to_string(), said: Arc::clone(said) })
    }

    /// Says on the standard error, once a run, that a copy stays open because the firmware started threads.
    fn say_left_open(&self) {
        if !self.said.swap(true, Ordering::Relaxed) {
            eprintln!(
                "piperine-mcu: the firmware `{}` ended with a thread it had started still running: its copy of the library stays in memory until the process exits",
                self.name
            );
        }
    }
}

impl LockstepLink for CopyLink {
    /// Resumes the thread.
    fn resume(&mut self, resume: Resume) -> Result<Yield, LinkFault> {
        self.link.resume(resume)
    }
}

impl Drop for CopyLink {
    /// Ends the thread and closes the copy. The copy stays open when the thread was not joined, which the link has said, when
    /// a thread of the firmware's still runs, and where no thread can be marked.
    fn drop(&mut self) {
        let joined = self.link.end();
        let Some(copy) = self.copy.take() else { return };
        if !joined {
            // The thread runs on, in the copy and with the service.
            std::mem::forget(Arc::clone(&self.service));
            return copy.leave_open();
        }
        match self.service.get().and_then(|service| service.mark.get()) {
            Some(Some(mark)) if !mark.is_left() => drop(copy),
            Some(Some(_)) => {
                self.say_left_open();
                copy.leave_open();
            }
            _ => copy.leave_open(),
        }
    }
}
