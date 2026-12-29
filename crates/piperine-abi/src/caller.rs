//! The solver side of a call (ABI §8): a `DeviceHandle` owns one instance of a `RawDeviceType` and calls it through
//! the device type's entries, building the frames of ABI §8 from checked buffers: one per read and one per write, in
//! the shape's own order. Both sub-solvers call every device through it, whatever produced the device type.

use std::any::Any;
use std::ffi::c_void;
use std::fmt;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use crate::device::{Fault, ReactionOutcome};
use crate::raw::{
    self, List, RawArrayView, RawCommitQueue, RawDeviceType, RawFailureMessage, RawFunctionFrame, RawInstance, RawParameterValue,
    RawReactionFrame, RawShape, status,
};
use crate::function_kind::FunctionKind;
use crate::shape::frame_lengths::FrameLengths;
use crate::shape::index::{FunctionIndex, ReactionIndex};
use crate::shape::view::ShapeView;
use crate::validate::{ParameterValueCheck, Validator};

mod created_shape;
mod failure_message;
mod status_rule;

use created_shape::CreatedShape;
pub use failure_message::{FailureMessageDefect, FailureMessageReading};
use status_rule::StatusRule;

/// The device types whose default shape passed the validation, by address, with what a handle takes of that shape. A
/// device type is `'static`, so its address names it for good.
static VALID_DEFAULT_SHAPES: std::sync::Mutex<std::collections::BTreeMap<usize, std::sync::Arc<ShapeFacts>>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// What a handle takes of the shape its instance was created with: read once for a device type's default shape, which
/// every instance with that shape then shares, and once for each instance of any other.
#[derive(Debug)]
struct ShapeFacts {
    /// The buffer lengths of each function and reaction; `None` when the view cannot read the shape, and every call
    /// reports it.
    lengths: Option<FrameLengths>,
    /// The kind of each function; empty when the view cannot read the shape.
    function_kinds: Vec<FunctionKind>,
}

impl ShapeFacts {
    /// What a handle takes of `shape`.
    fn of(shape: &RawShape<'_>) -> ShapeFacts {
        let view = ShapeView::of(shape).ok();
        let lengths = view.as_ref().map(FrameLengths::of);
        let function_kinds = view.as_ref().map(|view| view.functions().filter_map(|(index, _)| view.function_kind(index)).collect()).unwrap_or_default();
        ShapeFacts { lengths, function_kinds }
    }
}

/// The check at load of ABI §10: the default shape of a device type passes every rule once, before any instance of
/// it is created.
struct DefaultShapes;

impl DefaultShapes {
    /// Validates the default shape of `device_type`, the first time it is asked, and gives what a handle takes of it.
    fn check(device_type: &'static RawDeviceType) -> Result<std::sync::Arc<ShapeFacts>, CallError> {
        let address = std::ptr::from_ref(device_type).addr();
        let mut valid = VALID_DEFAULT_SHAPES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(facts) = valid.get(&address) {
            return Ok(std::sync::Arc::clone(facts));
        }
        Validator::check(device_type.default_shape())
            .map_err(|refusal| CallError::frame(format!("device type `{}`: the default shape is refused: {refusal}", device_type.name().as_str())))?;
        let facts = std::sync::Arc::new(ShapeFacts::of(device_type.default_shape()));
        valid.insert(address, std::sync::Arc::clone(&facts));
        Ok(facts)
    }
}

/// A call that did not return `OK` (or `FINISH` from a reaction).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallError {
    /// `FAULT` or `RESHAPE` (or the unknown status a device returned).
    pub status: u32,
    /// The failure message's code.
    pub code: u32,
    /// The failure message's text.
    pub message: String,
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.status {
            status::FAULT => "fault",
            status::RESHAPE => "reshape",
            _ => "unknown status",
        };
        write!(f, "{what} (status {}, code {}): {}", self.status, self.code, self.message)
    }
}

impl std::error::Error for CallError {}

impl CallError {
    /// Converts a device status and its failure message into a caller error, which says so when the text breaks ABI §8.1.4.
    fn from_message(status: u32, message: &RawFailureMessage) -> CallError {
        let text = message.text();
        let message_text = match message.defect() {
            Some(defect) => format!("{text} ({defect}, ABI §8.1.4)"),
            None => text,
        };
        CallError { status, code: message.code, message: message_text }
    }

    /// Reports an invalid call frame as a fault with the given message.
    fn frame(message: String) -> CallError {
        CallError { status: status::FAULT, code: 0, message }
    }

    /// The message of the panic the device's code raised, as the thunk reports one; `None` for a fault the device returned.
    pub fn panic(&self) -> Option<&str> {
        self.message.strip_prefix(Fault::PANIC_MARKER)
    }

    /// The status the call returned, in the vocabulary a consumer matches on; `None` for a status the contract does
    /// not have.
    pub fn call_status(&self) -> Option<CallStatus> {
        CallStatus::of(self.status)
    }
}

/// The status of a call (ABI §8), as a consumer matches on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CallStatus {
    /// The call did what was asked.
    Ok,
    /// The call failed; the failure message says why.
    Fault,
    /// The instance needs another shape for the values it was given.
    Reshape,
    /// A reaction ends the run after the present instant.
    Finish,
}

impl CallStatus {
    /// Every status, in the order of their constants.
    const ALL: [CallStatus; 4] = [CallStatus::Ok, CallStatus::Fault, CallStatus::Reshape, CallStatus::Finish];

    /// The status's name in a message.
    pub const fn name(self) -> &'static str {
        match self {
            CallStatus::Ok => "OK",
            CallStatus::Fault => "FAULT",
            CallStatus::Reshape => "RESHAPE",
            CallStatus::Finish => "FINISH",
        }
    }

    /// The contract's `status::*` constant.
    pub const fn value(self) -> u32 {
        match self {
            CallStatus::Ok => status::OK,
            CallStatus::Fault => status::FAULT,
            CallStatus::Reshape => status::RESHAPE,
            CallStatus::Finish => status::FINISH,
        }
    }

    /// The status whose constant is `value`; `None` for a value the contract does not have.
    pub fn of(value: u32) -> Option<CallStatus> {
        Self::ALL.into_iter().find(|candidate| candidate.value() == value)
    }
}

/// One commit a reaction asked for through the commit queue's `commit` entry, as the solver receives it (ABI §8.6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RequestedCommit<'a> {
    /// The index of the commit site, in the calling reaction's `commit_sites`.
    pub commit_site: u32,
    /// The element of the target: 0 for a single value and for an event pin, below the element count for an array.
    pub element: u64,
    /// The first byte written, inside the site's declared range of the target's bytes.
    pub offset: u32,
    /// The bytes committed.
    pub bytes: &'a [u8],
    /// The delay in seconds before the commit is due.
    pub after: f64,
}

/// What a caller serves a [`RawArrayView`] from: the elements of one array pin at the call's snapshot.
pub trait ElementSource {
    /// The number of elements.
    fn element_count(&self) -> u64;
    /// The size of one element in bytes.
    fn element_size(&self) -> u32;
    /// The bytes of `element` for `aspect` (`DISCRETE_PIN_VALUE`, `DISCRETE_PIN_PREVIOUS`, or `DISCRETE_PIN_CHANGED`,
    /// one byte): valid until the call ends.
    fn element(&self, element: u64, aspect: u32) -> &[u8];
}

/// An [`ElementSource`] made into the view a whole-array read holds. The view points into this handle, so the handle
/// stays where it is until the call that reads the view returns.
pub struct ViewHandle<'a> {
    source: &'a dyn ElementSource,
}

impl<'a> ViewHandle<'a> {
    /// A handle serving `source`.
    pub fn new(source: &'a dyn ElementSource) -> ViewHandle<'a> {
        ViewHandle { source }
    }

    /// The view of the source: its element count and size, reading through `source`.
    pub fn view(&self) -> RawArrayView {
        RawArrayView {
            context: (&self.source as *const &dyn ElementSource).cast::<c_void>(),
            element_count: self.source.element_count(),
            element_size: self.source.element_size(),
            read: Self::read,
        }
    }

    /// `ArrayView.read`: the bytes of one element, from the source `context` points at.
    unsafe extern "C" fn read(context: *const c_void, element: u64, aspect: u32) -> *const u8 {
        // SAFETY: `context` is the `source` field of a live `ViewHandle` (`view` above), kept in place until the call
        // that reads the view returns (ABI §8.6).
        let source = unsafe { *context.cast::<&dyn ElementSource>() };
        source.element(element, aspect).as_ptr()
    }
}

/// One live instance of a device type.
///
/// `DeviceHandle` is `Send`: calls on different instances may run on different threads (ABI §12). No two calls on
/// one instance may overlap: [`share`](DeviceHandle::share)d handles of one instance take a lock for the length of
/// each call, or once for all the calls a [`hold`](DeviceHandle::hold) makes, so they are `Sync` too. A handle nobody
/// shares calls through `&mut self` with no lock.
#[derive(Debug)]
pub struct DeviceHandle {
    inner: std::sync::Arc<Inner>,
    /// The buffers the calls of this share reuse when it calls through `&mut self`.
    buffers: CallBuffers,
    /// What this share may do, and whether another share may call the instance.
    role: ShareRole,
}

/// What one share of an instance may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShareRole {
    /// It calls the instance, and no other share calls it or can: every other share is a [`ShareRole::Shape`] one,
    /// and so is every share made of it ([`DeviceHandle::calling_alone`]).
    Alone,
    /// It calls the instance, and another share may call it too: its calls take the instance's lock.
    Caller,
    /// It reads the shape and makes no call ([`DeviceHandle::share_shape`]).
    Shape,
}

/// The instance behind every share of one handle.
#[derive(Debug)]
struct Inner {
    /// What a call reads of the instance.
    target: CallTarget,
    /// Calls on one instance never overlap (ABI §12): shares of a handle take this for the length of each call, or of
    /// a hold. It holds the buffers the calls through `&self` and through a hold reuse, so a call after the first
    /// allocates nothing.
    calls: std::sync::Mutex<CallBuffers>,
    /// How many times `calls` was taken.
    locks: std::sync::atomic::AtomicUsize,
    /// How many shares that call the instance exist (every share but the shape shares).
    callers: std::sync::atomic::AtomicUsize,
}

/// What every call of one instance reads: the device type, the instance, its shape, and what the handle took of the
/// shape once at `create`.
#[derive(Debug)]
struct CallTarget {
    device_type: &'static RawDeviceType,
    instance: *mut RawInstance,
    shape: *const RawShape<'static>,
    /// What the handle took of the shape at `create`.
    facts: std::sync::Arc<ShapeFacts>,
}

/// What one call of one function or reaction needs of its instance, taken once: the device type, the instance, the
/// entry's index, and, of a function, whether it is digital and how many partials it declares.
#[derive(Clone, Copy, Debug)]
struct CallSite {
    device_type: &'static RawDeviceType,
    instance: *mut RawInstance,
    /// The function's or the reaction's index.
    index: u32,
    /// Whether the function is a digital one (what its statuses may be).
    digital: bool,
    /// The partials the function declares.
    partials: usize,
}

/// The buffers every call of one instance reuses: the pointer list of the reads of a function or a reaction, the
/// pointer list of a function's writes, and the failure message, of which a call resets only `code` and `length`.
#[derive(Debug)]
struct CallBuffers {
    reads: Vec<*const u8>,
    writes: Vec<*mut u8>,
    message: RawFailureMessage,
}

// SAFETY: ABI §12.5: an instance is not bound to the thread that created it, so successive calls on it, `destroy`
// included, may come from different threads. ABI §12.1: the instance is only called while `calls` is held, or through the
// `&mut` of the one handle on it, so no two calls on it overlap whichever share or thread makes them.
unsafe impl Send for Inner {}
// SAFETY: as for `Send`; `calls` serializes every call through a shared reference.
unsafe impl Sync for Inner {}
// SAFETY: the pointers of `CallBuffers` are written by a call and read only by the device during that call; between
// calls they are stale and never read, so moving the buffers to another thread moves no live borrow.
unsafe impl Send for CallBuffers {}
// SAFETY: as for `Send`; a shared `CallBuffers` is never read through.
unsafe impl Sync for CallBuffers {}

/// The read cells of one function of one instance, one after the other, and the pointer to each as a call passes them
/// ([`DeviceHandle::read_frame`]). Both are laid down once: the cells never move, so their pointers stay good while the
/// caller writes new values into them.
pub struct ReadFrame {
    /// The cells, a boxed slice this frame owns. Every reference to them and every pointer in `pointers` is derived from
    /// this one raw pointer.
    cells: std::ptr::NonNull<[u8]>,
    /// The start of each read's cell, by read position.
    pointers: Box<[*const u8]>,
    function: u32,
    /// The instance whose lengths laid the cells down. A weak share keeps its block from being handed to another.
    owner: std::sync::Weak<Inner>,
}

// SAFETY: the frame owns its cells, and `pointers` point into them alone: it moves between threads as the box would.
unsafe impl Send for ReadFrame {}
// SAFETY: as for `Send`; through `&ReadFrame` the cells are only read.
unsafe impl Sync for ReadFrame {}

impl ReadFrame {
    /// The frame over `cells`, the read at position `i` starting `offsets[i]` bytes in.
    fn new(cells: Box<[u8]>, offsets: &[usize], function: u32, owner: std::sync::Weak<Inner>) -> ReadFrame {
        let cells = std::ptr::NonNull::from(Box::leak(cells));
        let base = cells.as_ptr().cast::<u8>().cast_const();
        // each offset is at most the length of the cells, so each pointer is inside them or at their end
        let pointers = offsets.iter().map(|offset| base.wrapping_add(*offset)).collect();
        ReadFrame { cells, pointers, function, owner }
    }

    /// The bytes of every read, one after the other.
    pub fn bytes(&self) -> &[u8] {
        // SAFETY: `cells` is the leaked box this frame owns until it drops; `&self` allows no write.
        unsafe { self.cells.as_ref() }
    }

    /// The bytes of every read, to write values into.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as in `bytes`; `&mut self` is the one access.
        unsafe { self.cells.as_mut() }
    }
}

impl Clone for ReadFrame {
    fn clone(&self) -> ReadFrame {
        let base = self.cells.as_ptr().cast::<u8>().cast_const();
        let offsets: Vec<usize> = self.pointers.iter().map(|pointer| *pointer as usize - base as usize).collect();
        ReadFrame::new(self.bytes().into(), &offsets, self.function, self.owner.clone())
    }
}

impl Drop for ReadFrame {
    fn drop(&mut self) {
        // SAFETY: `cells` came from `Box::leak` in `new` and is freed only here.
        drop(unsafe { Box::from_raw(self.cells.as_ptr()) });
    }
}

impl std::fmt::Debug for ReadFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadFrame").field("function", &self.function).field("reads", &self.pointers.len()).field("bytes", &self.bytes()).finish()
    }
}

/// The context of the commit queue a `react` call passes: the solver's closure, and a panic it raised, resumed once
/// the device has returned.
struct CommitQueueContext<'f> {
    commit: &'f mut dyn FnMut(RequestedCommit<'_>) -> u32,
    panic: Option<Box<dyn Any + Send>>,
}

impl CommitQueueContext<'_> {
    /// The commit queue every `react` call passes: its one entry hands each commit to the context.
    const QUEUE: RawCommitQueue = RawCommitQueue { size: size_of::<RawCommitQueue>() as u32, commit: Self::commit };

    /// `CommitQueue.commit`: hands one commit to the solver's closure. A panic it raises is kept (resumed once the
    /// device returned) and the device is answered `FAULT` (ABI §8.1.1).
    unsafe extern "C" fn commit(context: *mut c_void, commit_site: u32, element: u64, offset: u32, length: u32, bytes: *const u8, after: f64) -> u32 {
        // SAFETY: ABI §8.5: `commit_queue_context` is what `CallSite::react` passed, a live
        // `CommitQueueContext` for this call.
        let context = unsafe { &mut *context.cast::<CommitQueueContext<'_>>() };
        if context.panic.is_some() {
            return status::FAULT;
        }
        let bytes: &[u8] = if length == 0 {
            &[]
        } else {
            // SAFETY: ABI §8.6: `bytes` holds `length` bytes for this call.
            unsafe { core::slice::from_raw_parts(bytes, length as usize) }
        };
        let commit = &mut context.commit;
        match catch_unwind(AssertUnwindSafe(|| commit(RequestedCommit { commit_site, element, offset, bytes, after }))) {
            Ok(returned) => returned,
            Err(payload) => {
                context.panic = Some(payload);
                status::FAULT
            }
        }
    }
}

impl CallBuffers {
    /// Buffers with no pointer and an empty failure message.
    fn new() -> CallBuffers {
        CallBuffers { reads: Vec::new(), writes: Vec::new(), message: RawFailureMessage::EMPTY }
    }

    /// Readies the pointer lists for a frame of `reads` reads and `writes` writes, no position given yet; they
    /// allocate only while they grow.
    fn prepare(&mut self, reads: usize, writes: usize) {
        self.reads.clear();
        self.reads.resize(reads, core::ptr::null());
        self.writes.clear();
        self.writes.resize(writes, core::ptr::null_mut());
    }

    /// Readies the failure message for a call: a device that fails writes it; one that does not leaves it empty.
    fn clear_message(&mut self) {
        self.message.code = 0;
        self.message.length = 0;
    }

    /// The number of reads and of writes a position was given for.
    fn given(&self) -> (usize, usize) {
        (self.reads.iter().filter(|pointer| !pointer.is_null()).count(), self.writes.iter().filter(|pointer| !pointer.is_null()).count())
    }
}

impl CallTarget {
    /// The instance's shape.
    fn shape(&self) -> &RawShape<'_> {
        // SAFETY: ABI §8.3: the shape lives until the instance created with it is destroyed, and the instance lives
        // as long as the `Inner` that holds this target.
        unsafe { &*self.shape }
    }

    /// The lengths of the buffers function `function` reads and writes.
    fn lengths(&self, function: u32) -> Result<(&[usize], &[usize]), CallError> {
        if function as usize >= self.shape().functions.len() {
            return Err(CallError::frame(format!("function {function} does not exist")));
        }
        let index = FunctionIndex::at(function);
        let lengths = self.facts.lengths.as_ref();
        match lengths.and_then(|lengths| lengths.read_lengths_of(index).zip(lengths.write_lengths_of(index))) {
            Some(both) => Ok(both),
            None => Err(CallError::frame(format!("function {function} names a cell its shape does not have"))),
        }
    }

    /// The lengths of the buffers reaction `reaction` reads.
    fn reaction_lengths(&self, reaction: u32) -> Result<&[usize], CallError> {
        if reaction as usize >= self.shape().reactions.len() {
            return Err(CallError::frame(format!("reaction {reaction} does not exist")));
        }
        let lengths = self.facts.lengths.as_ref().and_then(|lengths| lengths.reaction_read_lengths_of(ReactionIndex::at(reaction)));
        lengths.ok_or_else(|| CallError::frame(format!("reaction {reaction} names a cell its shape does not have")))
    }

    /// The site of a call of function `function`.
    fn function_site(&self, function: u32) -> CallSite {
        let partials = self.shape().functions.get(function as usize).map_or(0, |entry| entry.partials.len());
        let digital = self.facts.function_kinds.get(function as usize) == Some(&FunctionKind::Digital);
        CallSite { device_type: self.device_type, instance: self.instance, index: function, digital, partials }
    }

    /// The site of a call of reaction `reaction`.
    fn reaction_site(&self, reaction: u32) -> CallSite {
        CallSite { device_type: self.device_type, instance: self.instance, index: reaction, digital: true, partials: 0 }
    }
}

impl CallSite {
    /// Calls the site's function with the pointers in `buffers`, whose buffers the caller checked against the
    /// function's lengths.
    fn evaluate(&self, buffers: &mut CallBuffers, wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        let reads = buffers.reads.as_ptr();
        self.evaluate_over(reads, buffers, wanted, partials)
    }

    /// Calls the site's function with the read pointers at `reads`, one for each read of the function, and the write
    /// pointers in `buffers`.
    fn evaluate_over(&self, reads: *const *const u8, buffers: &mut CallBuffers, wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        let (function, declared) = (self.index, self.partials);
        if wanted.len() != declared || partials.len() != declared {
            return Err(CallError::frame(format!(
                "function {function} declares {declared} partials; seed has {}, jac {}",
                wanted.len(),
                partials.len()
            )));
        }
        buffers.clear_message();
        let frame = RawFunctionFrame {
            size: size_of::<RawFunctionFrame>() as u32,
            reads,
            writes: buffers.writes.as_ptr(),
            wanted: wanted.as_ptr(),
            partials: partials.as_mut_ptr(),
            message: &mut buffers.message,
        };
        // SAFETY: ABI §8.4: the caller checked the buffers against the function's lengths, and the buffers are
        // held for the call.
        let returned = unsafe { (self.device_type.evaluate)(self.instance, function, &frame) };
        if let Some(refusal) = StatusRule::evaluate(self.device_type.name().as_str(), function, self.digital).refusal(returned) {
            return Err(refusal);
        }
        match returned {
            status::OK => Ok(()),
            _ => Err(CallError::from_message(returned, &buffers.message)),
        }
    }

    /// Calls the site's reaction with the read pointers in `buffers`, whose buffers the caller checked; `commit`
    /// receives each commit the reaction asks for. A panic `commit` raised is resumed once the device returned.
    fn react(&self, buffers: &mut CallBuffers, commit: &mut dyn FnMut(RequestedCommit<'_>) -> u32) -> Result<ReactionOutcome, CallError> {
        let reaction = self.index;
        let queue = CommitQueueContext::QUEUE;
        let mut context = CommitQueueContext { commit, panic: None };
        buffers.clear_message();
        let frame = RawReactionFrame {
            size: size_of::<RawReactionFrame>() as u32,
            reads: buffers.reads.as_ptr(),
            commit_queue: &queue,
            commit_queue_context: (&mut context as *mut CommitQueueContext<'_>).cast::<c_void>(),
            message: &mut buffers.message,
        };
        // SAFETY: ABI §8.5: the reads match the reaction's reads (the caller checked them); the queue and its context
        // outlive the call, and the buffers are held for it.
        let returned = unsafe { (self.device_type.react)(self.instance, reaction, &frame) };
        if let Some(payload) = context.panic.take() {
            resume_unwind(payload);
        }
        if let Some(refusal) = StatusRule::react(self.device_type.name().as_str(), reaction).refusal(returned) {
            return Err(refusal);
        }
        match returned {
            status::OK => Ok(ReactionOutcome::Continue),
            status::FINISH => Ok(ReactionOutcome::Finish),
            _ => Err(CallError::from_message(returned, &buffers.message)),
        }
    }

    /// Checks a frame's buffers against the lengths the shape gives them.
    fn check_buffers(what: &str, got: impl ExactSizeIterator<Item = usize>, want: &[usize]) -> Result<(), CallError> {
        if got.len() != want.len() {
            return Err(CallError::frame(format!("{} {what} buffers for {} {what} cells", got.len(), want.len())));
        }
        for (position, (given, wanted)) in got.zip(want).enumerate() {
            Self::check_buffer(what, position, given, *wanted)?;
        }
        Ok(())
    }

    /// Checks the buffer at `position` of `given` bytes against its cell of `wanted` bytes.
    fn check_buffer(what: &str, position: usize, given: usize, wanted: usize) -> Result<(), CallError> {
        if given < wanted {
            return Err(CallError::frame(format!("{what} {position} has {given} bytes, its cell {wanted}")));
        }
        Ok(())
    }

    /// Checks that every one of `want` buffers was given: `given` of them were.
    fn check_given(what: &str, given: usize, want: usize) -> Result<(), CallError> {
        if given != want {
            return Err(CallError::frame(format!("{given} {what} buffers for {want} {what} cells")));
        }
        Ok(())
    }
}

/// One call of a function, built a buffer at a time over the buffers its handle reuses (ABI §8.4): each read and
/// each write is lent for `'b`, checked against the length the shape gives its aspect, and [`run`](Self::run) calls
/// the function. A buffer refused is the call's error, as [`DeviceHandle::evaluate`] reports it.
pub struct FunctionCall<'h, 'b> {
    site: CallSite,
    buffers: &'h mut CallBuffers,
    /// The instance's lock, held for the call when another share may call it.
    lock: Option<std::sync::MutexGuard<'h, CallBuffers>>,
    function: u32,
    read_lengths: &'h [usize],
    write_lengths: &'h [usize],
    /// The first buffer refused.
    refusal: Option<CallError>,
    lent: PhantomData<&'b mut [u8]>,
}

impl<'h, 'b> FunctionCall<'h, 'b> {
    /// A call of function `function` of `target` over `buffers`, `lock` held for its length.
    fn over(target: &'h CallTarget, buffers: &'h mut CallBuffers, lock: Option<std::sync::MutexGuard<'h, CallBuffers>>, function: u32) -> Result<Self, CallError> {
        let (read_lengths, write_lengths) = target.lengths(function)?;
        Ok(Self::at(target.function_site(function), buffers, lock, read_lengths, write_lengths))
    }

    /// A call at `site` over `buffers`, its reads and writes at least `read_lengths` and `write_lengths` long, `lock`
    /// held for its length.
    fn at(site: CallSite, buffers: &'h mut CallBuffers, lock: Option<std::sync::MutexGuard<'h, CallBuffers>>, read_lengths: &'h [usize], write_lengths: &'h [usize]) -> Self {
        buffers.prepare(read_lengths.len(), write_lengths.len());
        FunctionCall { site, buffers, lock, function: site.index, read_lengths, write_lengths, refusal: None, lent: PhantomData }
    }

    /// Lends `buffer` as the read at `position`; it is at least as long as its cell.
    pub fn read(&mut self, position: usize, buffer: &'b [u8]) {
        match self.read_lengths.get(position) {
            Some(wanted) => match CallSite::check_buffer("read", position, buffer.len(), *wanted) {
                Ok(()) => self.buffers.reads[position] = buffer.as_ptr(),
                Err(refusal) => self.refuse(refusal),
            },
            None => self.refuse(CallError::frame(format!("read {position} does not exist: function {} has {} read cells", self.function, self.read_lengths.len()))),
        }
    }

    /// Lends `buffer` as the write at `position`, holding the bytes the last call left in it; it is at least as long
    /// as its cell.
    pub fn write(&mut self, position: usize, buffer: &'b mut [u8]) {
        match self.write_lengths.get(position) {
            Some(wanted) => match CallSite::check_buffer("write", position, buffer.len(), *wanted) {
                Ok(()) => self.buffers.writes[position] = buffer.as_mut_ptr(),
                Err(refusal) => self.refuse(refusal),
            },
            None => self.refuse(CallError::frame(format!("write {position} does not exist: function {} has {} write cells", self.function, self.write_lengths.len()))),
        }
    }

    /// Keeps the first refusal of a buffer.
    fn refuse(&mut self, refusal: CallError) {
        self.refusal.get_or_insert(refusal);
    }

    /// Runs the function with the buffers lent, `wanted` and `partials` one entry per declared partial (`partials`
    /// zeroed). A buffer refused, or a read or a write never lent, is the error.
    pub fn run(mut self, wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        self.call(wanted, partials)
    }

    /// [`run`](Self::run), and the failure message as the device left it: its code, its length and its bytes, whatever the call answered (ABI §8.1.4).
    /// It is empty when the function was not called.
    pub fn run_with_message(mut self, wanted: &[u8], partials: &mut [f64]) -> (Result<(), CallError>, RawFailureMessage) {
        self.buffers.clear_message();
        let returned = self.call(wanted, partials);
        (returned, self.buffers.message)
    }

    /// The call of [`run`](Self::run).
    fn call(&mut self, wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        if let Some(refusal) = self.refusal.take() {
            return Err(refusal);
        }
        let (reads, writes) = self.buffers.given();
        CallSite::check_given("read", reads, self.read_lengths.len())?;
        CallSite::check_given("write", writes, self.write_lengths.len())?;
        let returned = self.site.evaluate(self.buffers, wanted, partials);
        drop(self.lock.take());
        returned
    }
}

/// One call of a reaction, built a read at a time over the buffers its handle reuses (ABI §8.5): each read is lent
/// for `'b` and checked against the length the shape gives its aspect, and [`run`](Self::run) calls the reaction.
pub struct ReactionCall<'h, 'b> {
    site: CallSite,
    buffers: &'h mut CallBuffers,
    /// The instance's lock, held for the call when another share may call it.
    lock: Option<std::sync::MutexGuard<'h, CallBuffers>>,
    reaction: u32,
    read_lengths: &'h [usize],
    /// The first buffer refused.
    refusal: Option<CallError>,
    lent: PhantomData<&'b [u8]>,
}

impl<'h, 'b> ReactionCall<'h, 'b> {
    /// A call of reaction `reaction` of `target` over `buffers`, `lock` held for its length.
    fn over(target: &'h CallTarget, buffers: &'h mut CallBuffers, lock: Option<std::sync::MutexGuard<'h, CallBuffers>>, reaction: u32) -> Result<Self, CallError> {
        let read_lengths = target.reaction_lengths(reaction)?;
        Ok(Self::at(target.reaction_site(reaction), buffers, lock, read_lengths))
    }

    /// A call at `site` over `buffers`, its reads at least `read_lengths` long, `lock` held for its length.
    fn at(site: CallSite, buffers: &'h mut CallBuffers, lock: Option<std::sync::MutexGuard<'h, CallBuffers>>, read_lengths: &'h [usize]) -> Self {
        buffers.prepare(read_lengths.len(), 0);
        ReactionCall { site, buffers, lock, reaction: site.index, read_lengths, refusal: None, lent: PhantomData }
    }

    /// Lends `buffer` as the read at `position`; it is at least as long as its cell.
    pub fn read(&mut self, position: usize, buffer: &'b [u8]) {
        match self.read_lengths.get(position) {
            Some(wanted) => match CallSite::check_buffer("read", position, buffer.len(), *wanted) {
                Ok(()) => self.buffers.reads[position] = buffer.as_ptr(),
                Err(refusal) => {
                    self.refusal.get_or_insert(refusal);
                }
            },
            None => {
                let refusal = CallError::frame(format!("read {position} does not exist: reaction {} has {} read cells", self.reaction, self.read_lengths.len()));
                self.refusal.get_or_insert(refusal);
            }
        }
    }

    /// Runs the reaction with the reads lent; `commit` receives each commit it asks for through the commit queue and
    /// returns its status. A buffer refused, or a read never lent, is the error.
    pub fn run(mut self, commit: &mut dyn FnMut(RequestedCommit<'_>) -> u32) -> Result<ReactionOutcome, CallError> {
        self.call(commit)
    }

    /// [`run`](Self::run), and the failure message as the device left it, as [`FunctionCall::run_with_message`] gives it.
    pub fn run_with_message(mut self, commit: &mut dyn FnMut(RequestedCommit<'_>) -> u32) -> (Result<ReactionOutcome, CallError>, RawFailureMessage) {
        self.buffers.clear_message();
        let returned = self.call(commit);
        (returned, self.buffers.message)
    }

    /// The call of [`run`](Self::run).
    fn call(&mut self, commit: &mut dyn FnMut(RequestedCommit<'_>) -> u32) -> Result<ReactionOutcome, CallError> {
        if let Some(refusal) = self.refusal.take() {
            return Err(refusal);
        }
        CallSite::check_given("read", self.buffers.given().0, self.read_lengths.len())?;
        let returned = self.site.react(self.buffers, commit);
        drop(self.lock.take());
        returned
    }
}

/// A shared instance held for an instant: the lock is taken once, by [`DeviceHandle::hold`], and every call made
/// through the hold runs under it with no further lock. Dropping the hold releases the instance.
pub struct HeldDevice<'h> {
    target: &'h CallTarget,
    buffers: std::sync::MutexGuard<'h, CallBuffers>,
    /// The role of the share held: a shape share's calls are refused.
    role: ShareRole,
}

impl HeldDevice<'_> {
    /// A call of function `function` under the hold, as [`DeviceHandle::function_call`] makes it.
    pub fn function_call<'b>(&mut self, function: u32) -> Result<FunctionCall<'_, 'b>, CallError> {
        ShareRole::check_calls(self.role)?;
        FunctionCall::over(self.target, &mut self.buffers, None, function)
    }

    /// A call of reaction `reaction` under the hold, as [`DeviceHandle::reaction_call`] makes it.
    pub fn reaction_call<'b>(&mut self, reaction: u32) -> Result<ReactionCall<'_, 'b>, CallError> {
        ShareRole::check_calls(self.role)?;
        ReactionCall::over(self.target, &mut self.buffers, None, reaction)
    }
}

impl ShareRole {
    /// Refuses a call through a share of `role` when it is a shape share.
    fn check_calls(role: ShareRole) -> Result<(), CallError> {
        match role {
            ShareRole::Shape => Err(ShareRole::refusal()),
            ShareRole::Alone | ShareRole::Caller => Ok(()),
        }
    }

    /// The refusal of a call through a shape share.
    fn refusal() -> CallError {
        CallError::frame("a shape share of an instance makes no call".to_string())
    }
}

impl Inner {
    /// Takes the instance's lock, counting it.
    fn lock(&self) -> std::sync::MutexGuard<'_, CallBuffers> {
        self.locks.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.calls.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl DeviceHandle {
    /// Creates an instance with initial values `(discrete pin of a parameter in the default shape, bytes)`.
    pub fn create(device_type: &'static RawDeviceType, values: &[(u32, &[u8])]) -> Result<DeviceHandle, CallError> {
        Self::create_with_message(device_type, values).0
    }

    /// [`create`](Self::create), and the failure message as the device left it: its code, its length and its bytes, whatever `create` answered
    /// (ABI §8.1.4). It is empty when `create` was not called.
    pub fn create_with_message(device_type: &'static RawDeviceType, values: &[(u32, &[u8])]) -> (Result<DeviceHandle, CallError>, RawFailureMessage) {
        let mut message = RawFailureMessage::EMPTY;
        let created = Self::created(device_type, values, &mut message);
        (created, message)
    }

    /// The instance `create` makes, `message` lent to the call.
    fn created(device_type: &'static RawDeviceType, values: &[(u32, &[u8])], message: &mut RawFailureMessage) -> Result<DeviceHandle, CallError> {
        let of_default = DefaultShapes::check(device_type)?;
        Self::check_values(device_type, values)?;
        let values: Vec<RawParameterValue> =
            values.iter().map(|(discrete_pin, bytes)| RawParameterValue { discrete_pin: *discrete_pin, bytes: raw::Bytes::from_slice(bytes) }).collect();
        // SAFETY: ABI §8.2: `device_type` is a live device type; `values` and `message` live for the call.
        let made = unsafe { (device_type.create)(device_type, List::from_slice(&values), message) };
        if let Some(refusal) = StatusRule::create(device_type.name().as_str()).refusal(made.status) {
            return Err(refusal);
        }
        if made.status != status::OK || made.instance.is_null() || made.shape.is_null() {
            return Err(CallError::from_message(made.status, message));
        }
        // SAFETY: ABI §8.3: the shape lives until the instance created with it is destroyed.
        let shape: &RawShape<'_> = unsafe { &*made.shape };
        // the default shape itself, which most instances of a device type are created with: what was checked and taken
        // of it holds for each of them, and an instance costs no more for a longer shape
        let is_default = std::ptr::eq(made.shape, device_type.default_shape_pointer());
        let facts = if is_default { of_default } else { std::sync::Arc::new(ShapeFacts::of(shape)) };
        let target = CallTarget { device_type, instance: made.instance, shape: made.shape, facts };
        let calls = std::sync::Mutex::new(CallBuffers::new());
        let inner = Inner { target, calls, locks: std::sync::atomic::AtomicUsize::new(0), callers: std::sync::atomic::AtomicUsize::new(1) };
        let handle = DeviceHandle { inner: std::sync::Arc::new(inner), buffers: CallBuffers::new(), role: ShareRole::Caller };
        if !is_default {
            handle.check_created_shape()?;
        }
        Ok(handle)
    }

    /// The caller's check of ABI §2.5 on the values, before the call: each names a parameter of the default shape and has a size
    /// it accepts.
    fn check_values(device_type: &RawDeviceType, values: &[(u32, &[u8])]) -> Result<(), CallError> {
        values.iter().try_for_each(|(discrete_pin, bytes)| {
            ParameterValueCheck { discrete_pin: *discrete_pin, length: bytes.len() }
                .against(device_type.default_shape())
                .map_err(|refused| CallError::frame(format!("device type `{}`: {refused}", device_type.name().as_str())))
        })
    }

    /// The caller's checks of ABI §8.2 on the shape `create` returned: it is valid, and it keeps ABI §3.3 against
    /// the default shape. A refusal drops the handle, which destroys the instance.
    fn check_created_shape(&self) -> Result<(), CallError> {
        let default: &RawShape<'_> = self.inner.target.device_type.default_shape();
        CreatedShape::of(self.shape(), default).check().map_err(|detail| {
            CallError::frame(format!("instance of device type `{}`: {detail}", self.inner.target.device_type.name().as_str()))
        })
    }

    /// Whether what this handle takes of its shape is what `other` takes of its own, read once for both: so for two
    /// instances created with their device type's default shape.
    pub fn shares_shape_facts(&self, other: &DeviceHandle) -> bool {
        std::sync::Arc::ptr_eq(&self.inner.target.facts, &other.inner.target.facts)
    }

    /// Another handle on the same instance (one `create`, several callers: the two sub-solvers of one placement). The
    /// instance is destroyed when the last share is dropped; calls through any share are serialized. A share of a
    /// shape share, or of a share that calls alone ([`calling_alone`](Self::calling_alone)), is a shape share.
    pub fn share(&self) -> DeviceHandle {
        let role = match self.role {
            ShareRole::Caller => ShareRole::Caller,
            ShareRole::Alone | ShareRole::Shape => ShareRole::Shape,
        };
        if role == ShareRole::Caller {
            self.inner.callers.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        }
        DeviceHandle { inner: std::sync::Arc::clone(&self.inner), buffers: CallBuffers::new(), role }
    }

    /// This share, calling the instance alone when no other share calls it: its calls through [`BoundFrames`] then take
    /// no lock, and every share made of it from here on is a shape share. A share that another share may call stays as
    /// it was.
    pub fn calling_alone(mut self) -> DeviceHandle {
        if self.role == ShareRole::Caller && self.inner.callers.load(std::sync::atomic::Ordering::Acquire) == 1 {
            self.role = ShareRole::Alone;
        }
        self
    }

    /// Another handle on the same instance that reads its shape and makes no call: every call through it is refused.
    /// The instance is destroyed when the last share is dropped; a share that called alone still calls alone.
    pub fn share_shape(&self) -> DeviceHandle {
        DeviceHandle { inner: std::sync::Arc::clone(&self.inner), buffers: CallBuffers::new(), role: ShareRole::Shape }
    }

    /// The device type this instance came from.
    pub fn device_type(&self) -> &'static RawDeviceType {
        self.inner.target.device_type
    }

    /// The instance's shape.
    pub fn shape(&self) -> &RawShape<'_> {
        self.inner.target.shape()
    }

    /// The buffer lengths of the instance's frames, as the shape gives them; `None` when the view cannot read the
    /// shape.
    pub fn frame_lengths(&self) -> Option<&FrameLengths> {
        self.inner.target.facts.lengths.as_ref()
    }

    /// The buffers of a call through `&self`, held for its length.
    fn buffers(&self) -> std::sync::MutexGuard<'_, CallBuffers> {
        self.inner.lock()
    }

    /// How many times a call or a hold took the instance's lock, over every share: a diagnostic counter.
    pub fn locks_taken(&self) -> usize {
        self.inner.locks.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The instance held for an instant: its lock is taken once, here, and every call made through the hold runs under
    /// it. A shared handle calls through a hold to take its lock once per instant.
    pub fn hold(&self) -> HeldDevice<'_> {
        HeldDevice { target: &self.inner.target, buffers: self.inner.lock(), role: self.role }
    }

    /// The target, this share's buffers, and the instance's lock when another share may call it: a handle nobody
    /// shares takes no lock.
    fn exclusive_parts(&mut self) -> (&CallTarget, &mut CallBuffers, Option<std::sync::MutexGuard<'_, CallBuffers>>) {
        let unshared = std::sync::Arc::get_mut(&mut self.inner).is_some();
        let DeviceHandle { inner, buffers, .. } = self;
        let lock = if unshared { None } else { Some(inner.lock()) };
        (&inner.target, buffers, lock)
    }

    /// A call of function `function`, to lend its buffers to one at a time and run: nothing is allocated once the
    /// handle has made a call of a frame as large, and a handle nobody shares takes no lock. A function the shape does
    /// not have is the error.
    pub fn function_call<'b>(&mut self, function: u32) -> Result<FunctionCall<'_, 'b>, CallError> {
        ShareRole::check_calls(self.role)?;
        let (target, buffers, lock) = self.exclusive_parts();
        FunctionCall::over(target, buffers, lock, function)
    }

    /// A call of reaction `reaction`, to lend its reads to one at a time and run: nothing is allocated once the
    /// handle has made a call of a frame as large, and a handle nobody shares takes no lock. A reaction the shape does
    /// not have is the error.
    pub fn reaction_call<'b>(&mut self, reaction: u32) -> Result<ReactionCall<'_, 'b>, CallError> {
        ShareRole::check_calls(self.role)?;
        let (target, buffers, lock) = self.exclusive_parts();
        ReactionCall::over(target, buffers, lock, reaction)
    }

    /// Runs function `function`. `reads` holds one buffer per read, `writes` one buffer per write holding the bytes
    /// the last call left in it, `wanted` and `partials` one entry per declared partial (`partials` zeroed). Each
    /// buffer is at least the length the shape gives its aspect ([`FrameLengths`]): a stimulus strength is one write
    /// of 16 bytes.
    pub fn evaluate(&self, function: u32, reads: &[&[u8]], writes: &mut [&mut [u8]], wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        ShareRole::check_calls(self.role)?;
        let target = &self.inner.target;
        let (read_lengths, write_lengths) = target.lengths(function)?;
        CallSite::check_buffers("read", reads.iter().map(|buffer| buffer.len()), read_lengths)?;
        CallSite::check_buffers("write", writes.iter().map(|buffer| buffer.len()), write_lengths)?;
        let mut buffers = self.buffers();
        buffers.prepare(0, 0);
        buffers.reads.extend(reads.iter().map(|buffer| buffer.as_ptr()));
        buffers.writes.extend(writes.iter_mut().map(|buffer| buffer.as_mut_ptr()));
        target.function_site(function).evaluate(&mut buffers, wanted, partials)
    }

    /// [`evaluate`](Self::evaluate) over buffers kept the way a caller that calls the same function every iteration
    /// keeps them: `reads` is the bytes of every read one after the other, each as long as the shape gives it, and
    /// `writes` is one buffer per write. Nothing is allocated once the handle has made a call.
    pub fn evaluate_packed(&self, function: u32, reads: &[u8], writes: &mut [Vec<u8>], wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        ShareRole::check_calls(self.role)?;
        let target = &self.inner.target;
        let (read_lengths, write_lengths) = target.lengths(function)?;
        let needed: usize = read_lengths.iter().sum();
        if reads.len() < needed {
            return Err(CallError::frame(format!("{} input bytes for {needed} bytes of read cells", reads.len())));
        }
        CallSite::check_buffers("write", writes.iter().map(Vec::len), write_lengths)?;
        let mut buffers = self.buffers();
        buffers.prepare(0, 0);
        // the lengths sum to at most `reads.len()`, checked above, so each pointer is inside `reads` or at its end
        let (base, mut at) = (reads.as_ptr(), 0);
        buffers.reads.extend(read_lengths.iter().map(|length| {
            let read = base.wrapping_add(at);
            at += length;
            read
        }));
        buffers.writes.extend(writes.iter_mut().map(|buffer| buffer.as_mut_ptr()));
        target.function_site(function).evaluate(&mut buffers, wanted, partials)
    }

    /// The read cells of function `function`, all zero, with the pointer to each as a call passes them, laid down here
    /// once: what a caller that calls the function every iteration keeps, writes its values into and runs with
    /// [`evaluate_frame`](Self::evaluate_frame). Of a function or a shape the view cannot read it has no cell, and the
    /// call reports why.
    pub fn read_frame(&self, function: u32) -> ReadFrame {
        let lengths = self.inner.target.lengths(function).map_or(&[][..], |(reads, _)| reads);
        let mut length = 0;
        let offsets = lengths.iter().map(|cell| {
            let start = length;
            length += cell;
            start
        });
        let offsets: Vec<usize> = offsets.collect();
        ReadFrame::new(vec![0; length].into_boxed_slice(), &offsets, function, std::sync::Arc::downgrade(&self.inner))
    }

    /// [`evaluate`](Self::evaluate) over the reads `frame` holds: no list of them is built and no length of one is read,
    /// whatever their number. The frame of another instance is refused.
    pub fn evaluate_frame(&self, frame: &ReadFrame, writes: &mut [Vec<u8>], wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        ShareRole::check_calls(self.role)?;
        if !std::ptr::eq(frame.owner.as_ptr(), std::sync::Arc::as_ptr(&self.inner)) {
            return Err(CallError::frame(format!("the reads of function {} are those of another instance", frame.function)));
        }
        let target = &self.inner.target;
        let (_, write_lengths) = target.lengths(frame.function)?;
        CallSite::check_buffers("write", writes.iter().map(Vec::len), write_lengths)?;
        let mut buffers = self.buffers();
        buffers.prepare(0, 0);
        buffers.writes.extend(writes.iter_mut().map(|buffer| buffer.as_mut_ptr()));
        target.function_site(frame.function).evaluate_over(frame.pointers.as_ptr(), &mut buffers, wanted, partials)
    }

    /// Runs reaction `reaction`. `reads` holds one buffer per read; `commit` receives each commit the reaction asks
    /// for through the commit queue and returns its status.
    pub fn react(&mut self, reaction: u32, reads: &[&[u8]], commit: &mut dyn FnMut(RequestedCommit<'_>) -> u32) -> Result<ReactionOutcome, CallError> {
        ShareRole::check_calls(self.role)?;
        let (target, buffers, lock) = self.exclusive_parts();
        let read_lengths = target.reaction_lengths(reaction)?;
        CallSite::check_buffers("read", reads.iter().map(|buffer| buffer.len()), read_lengths)?;
        buffers.prepare(0, 0);
        buffers.reads.extend(reads.iter().map(|buffer| buffer.as_ptr()));
        let returned = target.reaction_site(reaction).react(buffers, commit);
        drop(lock);
        returned
    }
}

/// One function's or reaction's frame, bound once by [`BoundFrames`]: its instance, its call site and where its
/// buffer lengths sit in the frames' table.
#[derive(Debug)]
struct BoundFrame {
    /// The instance the frame was bound on: a call names a handle on it. A weak share keeps the instance's block
    /// from being handed to another instance while the frame lives, so the block's address names this instance alone.
    owner: std::sync::Weak<Inner>,
    site: CallSite,
    /// Whether it is a function's frame (else a reaction's).
    function: bool,
    /// The first of its read lengths in the table, and how many.
    reads: (u32, u32),
    /// The first of its write lengths in the table, and how many.
    writes: (u32, u32),
}

/// The frame of a call bound by [`BoundFrames::bind_function`] or [`BoundFrames::bind_reaction`]: an index into its
/// frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundFrameId(u32);

/// The frames of the calls one caller makes, bound once (at bind) instead of looked up at every call: each frame
/// keeps its instance's call site, and the buffer lengths of every frame sit in one table, in the order they were
/// bound; the pointer lists of a call are one set of buffers every call reuses. A call through a frame reads no
/// part of its handle but the handle's role, and takes no lock when the handle calls its instance alone.
#[derive(Debug)]
pub struct BoundFrames {
    frames: Vec<BoundFrame>,
    /// The buffer lengths of every frame: of each, its reads, then its writes.
    lengths: Vec<usize>,
    /// The pointer lists and the failure message every call reuses.
    buffers: CallBuffers,
}

// SAFETY: the pointers of a `BoundFrame` are dereferenced only by a call made through a `&mut DeviceHandle` on the
// same instance: `owner` is a weak share of the instance's block, so no other instance takes its address while the
// frame lives, and a handle whose block is at that address is a share of that instance, which keeps it alive and is
// the only share that calls it, or holds its lock; the `CallBuffers` are as `Send` as their own impl says.
unsafe impl Send for BoundFrames {}
// SAFETY: as for `Send`; a call needs `&mut BoundFrames`, so a shared one is never called through.
unsafe impl Sync for BoundFrames {}

impl Default for BoundFrames {
    fn default() -> BoundFrames {
        BoundFrames::new()
    }
}

impl BoundFrames {
    /// No frame bound.
    pub fn new() -> BoundFrames {
        BoundFrames { frames: Vec::new(), lengths: Vec::new(), buffers: CallBuffers::new() }
    }

    /// Binds the frame of function `function` of `handle`'s instance: its lengths are taken from the shape now, once.
    /// A function the shape does not have, a shape the view cannot read, or a shape share is the refusal.
    pub fn bind_function(&mut self, handle: &DeviceHandle, function: u32) -> Result<BoundFrameId, CallError> {
        ShareRole::check_calls(handle.role)?;
        let target = &handle.inner.target;
        let (read_lengths, write_lengths) = target.lengths(function)?;
        Ok(self.push(handle, target.function_site(function), true, read_lengths, write_lengths))
    }

    /// Binds the frame of reaction `reaction` of `handle`'s instance, as [`bind_function`](Self::bind_function) does.
    pub fn bind_reaction(&mut self, handle: &DeviceHandle, reaction: u32) -> Result<BoundFrameId, CallError> {
        ShareRole::check_calls(handle.role)?;
        let target = &handle.inner.target;
        let read_lengths = target.reaction_lengths(reaction)?;
        Ok(self.push(handle, target.reaction_site(reaction), false, read_lengths, &[]))
    }

    /// Appends a frame and its lengths.
    fn push(&mut self, handle: &DeviceHandle, site: CallSite, function: bool, read_lengths: &[usize], write_lengths: &[usize]) -> BoundFrameId {
        let first_read = self.lengths.len() as u32;
        self.lengths.extend_from_slice(read_lengths);
        let first_write = self.lengths.len() as u32;
        self.lengths.extend_from_slice(write_lengths);
        let owner = std::sync::Arc::downgrade(&handle.inner);
        let reads = (first_read, read_lengths.len() as u32);
        let writes = (first_write, write_lengths.len() as u32);
        self.frames.push(BoundFrame { owner, site, function, reads, writes });
        BoundFrameId(self.frames.len() as u32 - 1)
    }

    /// The frame `id` names, refused when it is not of the kind asked or `handle` is not on its instance; with the
    /// lock of `handle`'s instance when another share may call it.
    fn frame<'s>(frames: &'s [BoundFrame], handle: &'s mut DeviceHandle, id: BoundFrameId, function: bool) -> Result<(&'s BoundFrame, Option<std::sync::MutexGuard<'s, CallBuffers>>), CallError> {
        let frame = frames.get(id.0 as usize).filter(|frame| frame.function == function);
        let Some(frame) = frame else { return Err(CallError::frame(format!("frame {} is not a bound frame of that kind", id.0))) };
        if !std::ptr::eq(frame.owner.as_ptr(), std::sync::Arc::as_ptr(&handle.inner)) {
            return Err(CallError::frame(format!("frame {} was bound on another instance", id.0)));
        }
        let lock = match handle.role {
            ShareRole::Alone => None,
            ShareRole::Caller => Some(handle.inner.lock()),
            ShareRole::Shape => return Err(ShareRole::refusal()),
        };
        Ok((frame, lock))
    }

    /// A call of the function frame `id` binds, on `handle`'s instance: built and run as
    /// [`DeviceHandle::function_call`]'s is, its lengths read from the frames' table.
    pub fn function_call<'s, 'b>(&'s mut self, handle: &'s mut DeviceHandle, id: BoundFrameId) -> Result<FunctionCall<'s, 'b>, CallError> {
        let BoundFrames { frames, lengths, buffers } = self;
        let (frame, lock) = Self::frame(frames, handle, id, true)?;
        let (read, reads, write, writes) = (frame.reads.0 as usize, frame.reads.1 as usize, frame.writes.0 as usize, frame.writes.1 as usize);
        Ok(FunctionCall::at(frame.site, buffers, lock, &lengths[read..read + reads], &lengths[write..write + writes]))
    }

    /// A call of the reaction frame `id` binds, on `handle`'s instance, as [`function_call`](Self::function_call).
    pub fn reaction_call<'s, 'b>(&'s mut self, handle: &'s mut DeviceHandle, id: BoundFrameId) -> Result<ReactionCall<'s, 'b>, CallError> {
        let BoundFrames { frames, lengths, buffers } = self;
        let (frame, lock) = Self::frame(frames, handle, id, false)?;
        let (read, reads) = (frame.reads.0 as usize, frame.reads.1 as usize);
        Ok(ReactionCall::at(frame.site, buffers, lock, &lengths[read..read + reads]))
    }
}

impl Drop for DeviceHandle {
    /// A share that calls the instance is one caller fewer.
    fn drop(&mut self) {
        if self.role != ShareRole::Shape {
            self.inner.callers.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
        }
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        // SAFETY: ABI §8.3: the instance came from this device type's `create` and is destroyed once, here.
        unsafe { (self.target.device_type.destroy)(self.target.instance) }
    }
}
