//! The solver side of a call (ABI §15): a `DeviceHandle` owns one instance of a `RawDeviceType` and calls it through
//! the device type's entries, building the frames of ABI §15 from checked buffers: one per read and one per write, in
//! the shape's own order. Both sub-solvers call every device through it, whatever produced the device type.

use std::any::Any;
use std::ffi::c_void;
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

use crate::device::ReactionOutcome;
use crate::raw::{
    self, List, RawArrayView, RawCommitQueue, RawDeviceType, RawFailureMessage, RawFunctionFrame, RawInstance, RawParameterValue,
    RawReactionFrame, RawShape, status,
};
use crate::function_kind::FunctionKind;
use crate::shape::frame_lengths::FrameLengths;
use crate::shape::index::{FunctionIndex, ReactionIndex};
use crate::shape::view::ShapeView;

mod created_shape;
mod status_rule;

use created_shape::CreatedShape;
use status_rule::StatusRule;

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
    /// Converts a device status and its failure message into a caller error.
    fn from_message(status: u32, message: &RawFailureMessage) -> CallError {
        CallError { status, code: message.code, message: message.text() }
    }

    /// Reports an invalid call frame as a fault with the given message.
    fn frame(message: String) -> CallError {
        CallError { status: status::FAULT, code: 0, message }
    }

    /// The status the call returned, in the vocabulary a consumer matches on; `None` for a status the contract does
    /// not have.
    pub fn call_status(&self) -> Option<CallStatus> {
        CallStatus::of(self.status)
    }
}

/// The status of a call (ABI §15), as a consumer matches on it.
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

/// One commit a reaction asked for through the commit queue's `commit` entry, as the solver receives it (ABI §15.6).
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
        // that reads the view returns (ABI §15.6).
        let source = unsafe { *context.cast::<&dyn ElementSource>() };
        source.element(element, aspect).as_ptr()
    }
}

/// One live instance of a device type.
///
/// `DeviceHandle` is `Send`: calls on different instances may run on different threads (ABI §19). No two calls on
/// one instance may overlap: [`share`](DeviceHandle::share)d handles of one instance take a lock for the length of
/// each call, so they are `Sync` too.
#[derive(Debug)]
pub struct DeviceHandle {
    inner: std::sync::Arc<Inner>,
}

/// The instance behind every share of one handle.
#[derive(Debug)]
struct Inner {
    device_type: &'static RawDeviceType,
    instance: *mut RawInstance,
    shape: *const RawShape<'static>,
    /// The buffer lengths of each function and reaction, computed once at `create`; `None` when the view cannot read
    /// the shape, and every call reports it.
    lengths: Option<FrameLengths>,
    /// The kind of each function, computed once at `create`; empty when the view cannot read the shape.
    function_kinds: Vec<FunctionKind>,
    /// Calls on one instance never overlap (ABI §19): shares of a handle take this for the length of each `evaluate`
    /// and `react`. It holds the pointer lists an `evaluate` builds, so a call after the first allocates nothing.
    calls: std::sync::Mutex<EvaluateBuffers>,
}

/// The pointer lists of one function frame, kept between calls so that building them allocates only while they grow.
#[derive(Debug, Default)]
struct EvaluateBuffers {
    reads: Vec<*const u8>,
    writes: Vec<*mut u8>,
}

// SAFETY: ABI §19 "Calls on different instances may run on different threads": the instance is only called while
// `calls` is held, so no two calls on it overlap whichever share or thread makes them.
unsafe impl Send for Inner {}
// SAFETY: as for `Send`; `calls` serializes every call through a shared reference.
unsafe impl Sync for Inner {}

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
    /// device returned) and the device is answered `FAULT` (ABI §15.1.1).
    unsafe extern "C" fn commit(context: *mut c_void, commit_site: u32, element: u64, offset: u32, length: u32, bytes: *const u8, after: f64) -> u32 {
        // SAFETY: ABI §15.5: `commit_queue_context` is what `DeviceHandle::react` passed, a live
        // `CommitQueueContext` for this call.
        let context = unsafe { &mut *context.cast::<CommitQueueContext<'_>>() };
        if context.panic.is_some() {
            return status::FAULT;
        }
        let bytes: &[u8] = if length == 0 {
            &[]
        } else {
            // SAFETY: ABI §15.6: `bytes` holds `length` bytes for this call.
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

impl DeviceHandle {
    /// Creates an instance with initial values `(discrete pin of a parameter in the default shape, bytes)`.
    pub fn create(device_type: &'static RawDeviceType, values: &[(u32, &[u8])]) -> Result<DeviceHandle, CallError> {
        let values: Vec<RawParameterValue> =
            values.iter().map(|(discrete_pin, bytes)| RawParameterValue { discrete_pin: *discrete_pin, bytes: raw::Bytes::from_slice(bytes) }).collect();
        let mut message = RawFailureMessage::EMPTY;
        // SAFETY: ABI §15.2: `device_type` is a live device type; `values` and `message` live for the call.
        let made = unsafe { (device_type.create)(device_type, List::from_slice(&values), &mut message) };
        if let Some(refusal) = StatusRule::create(device_type.name().as_str()).refusal(made.status) {
            return Err(refusal);
        }
        if made.status != status::OK || made.instance.is_null() || made.shape.is_null() {
            return Err(CallError::from_message(made.status, &message));
        }
        // SAFETY: ABI §15.3: the shape lives until the instance created with it is destroyed.
        let shape: &RawShape<'_> = unsafe { &*made.shape };
        let view = ShapeView::of(shape).ok();
        let lengths = view.as_ref().map(FrameLengths::of);
        let function_kinds = view.as_ref().map(|view| view.functions().filter_map(|(index, _)| view.function_kind(index)).collect()).unwrap_or_default();
        let handle = DeviceHandle {
            inner: std::sync::Arc::new(Inner {
                device_type,
                instance: made.instance,
                shape: made.shape,
                lengths,
                function_kinds,
                calls: std::sync::Mutex::new(EvaluateBuffers::default()),
            }),
        };
        handle.check_created_shape()?;
        Ok(handle)
    }

    /// The caller's checks of ABI §8.2 on the shape `create` returned: it is valid, and it keeps ABI §3.3 against
    /// the default shape. A refusal drops the handle, which destroys the instance.
    fn check_created_shape(&self) -> Result<(), CallError> {
        let default: &RawShape<'_> = self.inner.device_type.default_shape();
        CreatedShape::of(self.shape(), default).check().map_err(|detail| {
            CallError::frame(format!("instance of device type `{}`: {detail}", self.inner.device_type.name().as_str()))
        })
    }

    /// Another handle on the same instance (one `create`, several callers: the two sub-solvers of one placement). The
    /// instance is destroyed when the last share is dropped; calls through any share are serialized.
    pub fn share(&self) -> DeviceHandle {
        DeviceHandle { inner: std::sync::Arc::clone(&self.inner) }
    }

    /// The device type this instance came from.
    pub fn device_type(&self) -> &'static RawDeviceType {
        self.inner.device_type
    }

    /// The instance's shape.
    pub fn shape(&self) -> &RawShape<'_> {
        // SAFETY: ABI §15.3: the shape lives until the instance created with it is destroyed, and the instance lives
        // as long as `self`.
        unsafe { &*self.inner.shape }
    }

    /// The buffer lengths of the instance's frames, as the shape gives them; `None` when the view cannot read the
    /// shape.
    pub fn frame_lengths(&self) -> Option<&FrameLengths> {
        self.inner.lengths.as_ref()
    }

    /// Runs function `function`. `reads` holds one buffer per read, `writes` one buffer per write holding the bytes
    /// the last call left in it, `wanted` and `partials` one entry per declared partial (`partials` zeroed). Each
    /// buffer is at least the length the shape gives its aspect ([`FrameLengths`]): a stimulus strength is one write
    /// of 16 bytes.
    pub fn evaluate(&self, function: u32, reads: &[&[u8]], writes: &mut [&mut [u8]], wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        let (read_lengths, write_lengths) = self.lengths(function)?;
        Self::check_buffers("read", reads.iter().map(|buffer| buffer.len()), read_lengths)?;
        Self::check_buffers("write", writes.iter().map(|buffer| buffer.len()), write_lengths)?;
        let mut buffers = self.inner.calls.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        buffers.reads.clear();
        buffers.reads.extend(reads.iter().map(|buffer| buffer.as_ptr()));
        buffers.writes.clear();
        buffers.writes.extend(writes.iter_mut().map(|buffer| buffer.as_mut_ptr()));
        self.invoke(function, &buffers, wanted, partials)
    }

    /// [`evaluate`](Self::evaluate) over buffers kept the way a caller that calls the same function every iteration
    /// keeps them: `reads` is the bytes of every read one after the other, each as long as the shape gives it, and
    /// `writes` is one buffer per write. Nothing is allocated once the handle has made a call.
    pub fn evaluate_packed(&self, function: u32, reads: &[u8], writes: &mut [Vec<u8>], wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        let (read_lengths, write_lengths) = self.lengths(function)?;
        let needed: usize = read_lengths.iter().sum();
        if reads.len() < needed {
            return Err(CallError::frame(format!("{} input bytes for {needed} bytes of read cells", reads.len())));
        }
        Self::check_buffers("write", writes.iter().map(Vec::len), write_lengths)?;
        let mut buffers = self.inner.calls.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        buffers.reads.clear();
        let mut at = 0;
        for length in read_lengths {
            buffers.reads.push(reads[at..].as_ptr());
            at += length;
        }
        buffers.writes.clear();
        buffers.writes.extend(writes.iter_mut().map(|buffer| buffer.as_mut_ptr()));
        self.invoke(function, &buffers, wanted, partials)
    }

    /// The lengths of the buffers function `function` reads and writes.
    fn lengths(&self, function: u32) -> Result<(&[usize], &[usize]), CallError> {
        if function as usize >= self.shape().functions.len() {
            return Err(CallError::frame(format!("function {function} does not exist")));
        }
        let index = FunctionIndex::at(function);
        let lengths = self.inner.lengths.as_ref();
        match lengths.and_then(|lengths| lengths.read_lengths_of(index).zip(lengths.write_lengths_of(index))) {
            Some(both) => Ok(both),
            None => Err(CallError::frame(format!("function {function} names a cell its shape does not have"))),
        }
    }

    /// Calls function `function` with the pointers in `buffers`, whose lengths the caller checked.
    fn invoke(&self, function: u32, buffers: &EvaluateBuffers, wanted: &[u8], partials: &mut [f64]) -> Result<(), CallError> {
        let declared = self.shape().functions.get(function as usize).map_or(0, |entry| entry.partials.len());
        if wanted.len() != declared || partials.len() != declared {
            return Err(CallError::frame(format!(
                "function {function} declares {declared} partials; seed has {}, jac {}",
                wanted.len(),
                partials.len()
            )));
        }
        let mut message = RawFailureMessage::EMPTY;
        let frame = RawFunctionFrame {
            size: size_of::<RawFunctionFrame>() as u32,
            reads: buffers.reads.as_ptr(),
            writes: buffers.writes.as_ptr(),
            wanted: wanted.as_ptr(),
            partials: partials.as_mut_ptr(),
            message: &mut message,
        };
        // SAFETY: ABI §15.4: the caller checked the buffers against the function's lengths, and the buffers are
        // locked for the call.
        let returned = unsafe { (self.inner.device_type.evaluate)(self.inner.instance, function, &frame) };
        let digital = self.inner.function_kinds.get(function as usize) == Some(&FunctionKind::Digital);
        if let Some(refusal) = StatusRule::evaluate(self.inner.device_type.name().as_str(), function, digital).refusal(returned) {
            return Err(refusal);
        }
        match returned {
            status::OK => Ok(()),
            _ => Err(CallError::from_message(returned, &message)),
        }
    }

    /// Runs reaction `reaction`. `reads` holds one buffer per read; `commit` receives each commit the reaction asks
    /// for through the commit queue and returns its status.
    pub fn react(&mut self, reaction: u32, reads: &[&[u8]], commit: &mut dyn FnMut(RequestedCommit<'_>) -> u32) -> Result<ReactionOutcome, CallError> {
        if reaction as usize >= self.shape().reactions.len() {
            return Err(CallError::frame(format!("reaction {reaction} does not exist")));
        }
        let lengths = self.inner.lengths.as_ref().and_then(|lengths| lengths.reaction_read_lengths_of(ReactionIndex::at(reaction)));
        let Some(read_lengths) = lengths else {
            return Err(CallError::frame(format!("reaction {reaction} names a cell its shape does not have")));
        };
        Self::check_buffers("read", reads.iter().map(|buffer| buffer.len()), read_lengths)?;
        let reads: Vec<*const u8> = reads.iter().map(|buffer| buffer.as_ptr()).collect();
        let queue = CommitQueueContext::QUEUE;
        let mut context = CommitQueueContext { commit, panic: None };
        let mut message = RawFailureMessage::EMPTY;
        let frame = RawReactionFrame {
            size: size_of::<RawReactionFrame>() as u32,
            reads: reads.as_ptr(),
            commit_queue: &queue,
            commit_queue_context: (&mut context as *mut CommitQueueContext<'_>).cast::<c_void>(),
            message: &mut message,
        };
        let returned = {
            let _calls = self.inner.calls.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            // SAFETY: ABI §15.5: `reads` matches the reaction's reads (checked above); the queue and its context
            // outlive the call.
            unsafe { (self.inner.device_type.react)(self.inner.instance, reaction, &frame) }
        };
        if let Some(payload) = context.panic.take() {
            resume_unwind(payload);
        }
        if let Some(refusal) = StatusRule::react(self.inner.device_type.name().as_str(), reaction).refusal(returned) {
            return Err(refusal);
        }
        match returned {
            status::OK => Ok(ReactionOutcome::Continue),
            status::FINISH => Ok(ReactionOutcome::Finish),
            _ => Err(CallError::from_message(returned, &message)),
        }
    }

    /// Checks a frame's buffers against the lengths the shape gives them.
    fn check_buffers(what: &str, got: impl ExactSizeIterator<Item = usize>, want: &[usize]) -> Result<(), CallError> {
        if got.len() != want.len() {
            return Err(CallError::frame(format!("{} {what} buffers for {} {what} cells", got.len(), want.len())));
        }
        for (position, (given, wanted)) in got.zip(want).enumerate() {
            if given < *wanted {
                return Err(CallError::frame(format!("{what} {position} has {given} bytes, its cell {wanted}")));
            }
        }
        Ok(())
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        // SAFETY: ABI §15.3: the instance came from this device type's `create` and is destroyed once, here.
        unsafe { (self.device_type.destroy)(self.instance) }
    }
}
